use rusqlite::{Connection, params};
use serde::Serialize;
use std::path::Path;

type Result<T> = std::result::Result<T, String>;
pub(crate) fn failed(_: rusqlite::Error) -> String {
    "보관함에 접근할 수 없어요. 저장 공간과 권한을 확인하세요.".into()
}

const MODIFIED: &str = "CASE WHEN date(updated,'unixepoch','localtime')=date('now','localtime')
                  THEN strftime('%H:%M',updated,'unixepoch','localtime')
                  WHEN date(updated,'unixepoch','localtime')=date('now','localtime','-1 day') THEN '어제'
                  ELSE substr(strftime('%Y.%m.%d',updated,'unixepoch','localtime'),3) END";

pub struct Store(pub Connection);

pub fn summary(title: &str, body: &str) -> (String, String) {
    let mut lines = body.lines().map(str::trim).filter(|v| !v.is_empty());
    let title = if title.trim().is_empty() {
        lines
            .next()
            .map(|v| v.trim_start_matches('#').trim())
            .filter(|v| !v.is_empty())
            .unwrap_or("제목 없음")
    } else {
        title.trim()
    };
    let snippet = lines
        .find(|line| !line.split_whitespace().all(|word| word.starts_with('#')))
        .unwrap_or("")
        .to_owned();
    (title.into(), snippet)
}

#[derive(Clone, Debug, Serialize)]
pub struct Note {
    pub id: String,
    pub kind: String,
    #[serde(skip)]
    pub movie: Option<String>,
    pub title: String,
    pub body: String,
    pub folder: Option<i64>,
    #[serde(skip)]
    pub modified: String,
    pub revision: i64,
    pub trashed: bool,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Scope {
    All,
    Videos,
    Folder(i64),
    Trash,
}
impl Store {
    pub fn open(root: &Path) -> Result<Self> {
        let db = crate::library::open(root).map_err(|_| "보관함을 열 수 없어요.")?;
        // Additive side table keeps existing note IDs, legacy libraries and MCP readers intact.
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS note_images(name TEXT PRIMARY KEY NOT NULL,png BLOB NOT NULL);
            CREATE TABLE IF NOT EXISTS note_parents(
            child TEXT PRIMARY KEY NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
            parent TEXT NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
            CHECK(child <> parent));
            CREATE INDEX IF NOT EXISTS note_children ON note_parents(parent);",
        )
        .map_err(failed)?;
        Ok(Self(db))
    }
    pub fn cues(&self, id: &str) -> Result<Vec<crate::Cue>> {
        use rusqlite::OptionalExtension;
        let bytes: Option<Vec<u8>> = self
            .0
            .query_row(
                "SELECT data FROM assets WHERE note=? AND part='json'",
                [id],
                |r| r.get(0),
            )
            .optional()
            .map_err(failed)?;
        match bytes {
            None => Ok(vec![]),
            Some(data) => {
                serde_json::from_slice(&data).map_err(|_| "대사 데이터를 읽을 수 없어요.".into())
            }
        }
    }
    pub fn folders(&self) -> Result<Vec<(i64, String)>> {
        self.0
            .prepare("SELECT id,name FROM folders ORDER BY name COLLATE NOCASE")
            .and_then(|mut q| q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect())
            .map_err(failed)
    }
    pub fn add_folder(&self, name: &str) -> Result<i64> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 64 {
            return Err("폴더 이름은 1~64자로 적어 주세요.".into());
        }
        self.0
            .execute("INSERT INTO folders(name) VALUES(?)", [name])
            .map_err(|_| "폴더 이름이 중복되거나 저장할 수 없어요.")?;
        Ok(self.0.last_insert_rowid())
    }
    pub fn list(&self, scope: Scope) -> Result<Vec<Note>> {
        let folder = if let Scope::Folder(id) = scope {
            Some(id)
        } else {
            None
        };
        self.0
            .prepare(&format!(
                "SELECT id,title,substr(body,1,96),folder,revision,trashed,kind,movie,
             {MODIFIED}
             FROM notes
            WHERE (?3=0 OR kind='video') AND trashed=?1 AND (?2 IS NULL OR folder=?2)
            ORDER BY updated DESC,rowid DESC"
            ))
            .and_then(|mut q| {
                q.query_map(
                    params![scope == Scope::Trash, folder, scope == Scope::Videos],
                    row,
                )?
                .collect()
            })
            .map_err(failed)
    }
    pub fn get(&self, id: &str) -> Result<Note> {
        self.0
            .query_row(
                &format!("SELECT id,title,body,folder,revision,trashed,kind,movie,{MODIFIED} FROM notes WHERE id=?"),
                [id],
                row,
            )
            .map_err(|_| "노트를 찾을 수 없어요.".into())
    }
    pub fn create(&self, title: &str, body: &str, folder: Option<i64>) -> Result<Note> {
        let id = uuid::Uuid::new_v4().to_string();
        self.0
            .execute(
                "INSERT INTO notes(id,kind,title,body,folder) VALUES(?,'markdown',?,?,?)",
                params![id, title, body, folder],
            )
            .map_err(failed)?;
        self.get(&id)
    }
    pub fn update(&self, note: &mut Note) -> Result<()> {
        let count=self.0.execute("UPDATE notes SET title=?,body=?,folder=?,trashed=?,revision=revision+1,updated=unixepoch()
            WHERE id=? AND revision=?",params![note.title,note.body,note.folder,note.trashed,note.id,note.revision]).map_err(failed)?;
        if count != 1 {
            return Err("다른 곳에서 수정했어요. 지금 편집한 내용을 복사한 뒤 새로 여세요.".into());
        }
        note.revision += 1;
        Ok(())
    }
}
fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Note> {
    Ok(Note {
        id: r.get(0)?,
        title: r.get(1)?,
        body: r.get(2)?,
        folder: r.get(3)?,
        revision: r.get(4)?,
        trashed: r.get(5)?,
        kind: r.get(6)?,
        movie: r.get(7)?,
        modified: r.get(8)?,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn video_note_keeps_cues_separate_from_commentary() {
        let tmp = tempfile::tempdir().unwrap();
        let movie = tmp.path().join("방송.mp4");
        crate::library::attach(tmp.path(), &movie).unwrap();
        let db = Store::open(tmp.path()).unwrap();
        let mut n = db.list(Scope::Videos).unwrap().pop().unwrap();
        assert_eq!(n.title, "방송");
        n.body = "설정".into();
        n.title = "새 제목".into();
        db.update(&mut n).unwrap();
        let p = tmp.path().join(format!("{}.json", n.id));
        crate::library::save(&p, br#"[{"ms":1201,"text":"hello"}]"#).unwrap();
        crate::library::attach(tmp.path(), &movie).unwrap();
        assert_eq!(db.cues(&n.id).unwrap()[0].ms, 1201);
        assert_eq!(db.search(Scope::All, "hello").unwrap().len(), 1);
        let n = db.get(&n.id).unwrap();
        assert_eq!(n.body, "설정");
        assert_eq!(n.title, "새 제목");
        assert!(!serde_json::to_string(&n).unwrap().contains("mp4"));
    }
    #[test]
    fn markdown_folder_move_reopen_and_restore() {
        let root = tempfile::tempdir().unwrap();
        let db = Store::open(root.path()).unwrap();
        let f = db.add_folder("대본").unwrap();
        assert!(db.add_folder(" 대본 ").is_err());
        let mut n = db.create("메모", "# 첫 장면\n\n**시작**", Some(f)).unwrap();
        let mut stale = n.clone();
        n.folder = None;
        db.update(&mut n).unwrap();
        assert!(db.update(&mut stale).is_err());
        assert!(db.list(Scope::Folder(f)).unwrap().is_empty());
        n.trashed = true;
        db.update(&mut n).unwrap();
        drop(db);
        let db = Store::open(root.path()).unwrap();
        assert_eq!(db.list(Scope::Trash).unwrap().len(), 1);
        assert!(db.list(Scope::All).unwrap().is_empty());
        n.trashed = false;
        db.update(&mut n).unwrap();
        assert_eq!(db.get(&n.id).unwrap().body, "# 첫 장면\n\n**시작**");
    }
}

#[test]
fn portable_notebook_survives_reopen_and_backup() {
    let home = tempfile::tempdir().unwrap();
    let db = Store::open(home.path()).unwrap();
    let folder = db.add_folder("게임 노트").unwrap();
    let intro = db.create("도입", "#공략 첫 장면", Some(folder)).unwrap();
    let mut next = db.create("본편", "", None).unwrap();
    next.body = format!("**중간 보스** {}", intro.link());
    db.update(&mut next).unwrap();
    drop(db);
    let db = Store::open(home.path()).unwrap();
    assert_eq!(
        db.search(Scope::Folder(folder), "#공략").unwrap()[0].id,
        intro.id
    );
    assert_eq!(db.search(Scope::All, "중간 보스").unwrap()[0].id, next.id);
    assert_eq!(db.links(&db.get(&intro.id).unwrap()).unwrap().len(), 1);
    let restored = tempfile::tempdir().unwrap();
    crate::library::backup(home.path(), &restored.path().join(crate::library::DB)).unwrap();
    let copy = Store::open(restored.path()).unwrap();
    assert_eq!(copy.get(&next.id).unwrap().body, next.body);
}
