use rusqlite::{Connection, params};
use serde::Serialize;
use std::path::Path;

type Result<T> = std::result::Result<T, String>;
fn failed(_: rusqlite::Error) -> String {
    "보관함에 접근할 수 없어요. 저장 공간과 권한을 확인하세요.".into()
}
pub struct Store(pub Connection);

#[derive(Clone, Debug, Serialize)]
pub struct Note {
    pub id: String,
    pub title: String,
    pub body: String,
    pub folder: Option<i64>,
    pub revision: i64,
    pub trashed: bool,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Scope {
    All,
    Folder(i64),
    Trash,
}
impl Store {
    pub fn open(root: &Path) -> Result<Self> {
        crate::library::open(root)
            .map(Self)
            .map_err(|_| "보관함을 열 수 없어요.".into())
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
            .prepare(
                "SELECT id,title,substr(body,1,96),folder,revision,trashed FROM notes
            WHERE kind='markdown' AND trashed=?1 AND (?2 IS NULL OR folder=?2)
            ORDER BY updated DESC,rowid DESC",
            )
            .and_then(|mut q| {
                q.query_map(params![scope == Scope::Trash, folder], row)?
                    .collect()
            })
            .map_err(failed)
    }
    pub fn get(&self, id: &str) -> Result<Note> {
        self.0.query_row("SELECT id,title,body,folder,revision,trashed FROM notes WHERE id=? AND kind='markdown'",[id],row).map_err(|_|"노트를 찾을 수 없어요.".into())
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
            WHERE id=? AND revision=? AND kind='markdown'",params![note.title,note.body,note.folder,note.trashed,note.id,note.revision]).map_err(failed)?;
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
    })
}
#[cfg(test)]
mod tests {
    use super::*;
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
