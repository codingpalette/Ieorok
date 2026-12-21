//! The old hashed filenames identify assets, never paths to read on behalf of an AI.
use rusqlite::{Connection, OptionalExtension, params};
use std::{fs, io, path::Path, time::Duration};

pub const DB: &str = "Ieorok.sqlite3";
fn err(e: rusqlite::Error) -> io::Error {
    io::Error::other(e)
}
fn asset(path: &Path) -> Option<(&str, &str)> {
    let (key, suffix) = path.file_name()?.to_str()?.split_once('.')?;
    (key.len() == 64
        && key.bytes().all(|b| b.is_ascii_hexdigit())
        && matches!(suffix, "json" | "draft.json" | "writer.txt" | "refs.json"))
    .then_some((key, suffix))
}
pub fn open(root: &Path) -> io::Result<Connection> {
    fs::create_dir_all(root)?;
    let mut db = Connection::open(root.join(DB)).map_err(err)?;
    db.busy_timeout(Duration::from_secs(2)).map_err(err)?;
    db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA trusted_schema=OFF;")
        .map_err(err)?;
    let version: i64 = db
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(err)?;
    if version > 1 {
        return Err(io::Error::other("더 새로운 버전의 보관함이에요."));
    }
    if version == 0 {
        let tx = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(err)?;
        tx.execute_batch("CREATE TABLE IF NOT EXISTS folders(id INTEGER PRIMARY KEY,name TEXT NOT NULL UNIQUE);
        CREATE TABLE IF NOT EXISTS notes(
         id TEXT PRIMARY KEY NOT NULL,kind TEXT NOT NULL CHECK(kind IN ('markdown','video')),
         title TEXT NOT NULL,body TEXT NOT NULL DEFAULT '',folder INTEGER REFERENCES folders(id) ON DELETE SET NULL,
         movie TEXT, revision INTEGER NOT NULL DEFAULT 1, updated INTEGER NOT NULL DEFAULT(unixepoch()),
         trashed INTEGER NOT NULL DEFAULT 0);
        CREATE TABLE IF NOT EXISTS assets(note TEXT NOT NULL REFERENCES notes(id),part TEXT NOT NULL,
          data BLOB NOT NULL, PRIMARY KEY(note,part));
        PRAGMA user_version=1;").map_err(err)?;
        for entry in fs::read_dir(root)? {
            let file = entry?;
            let path = file.path();
            if let Some((key, part)) = asset(&path)
                && file.file_type()?.is_file()
            {
                ensure_video(&tx, key)?;
                tx.execute(
                    "INSERT OR IGNORE INTO assets VALUES(?1,?2,?3)",
                    params![key, part, fs::read(path.as_path())?],
                )
                .map_err(err)?;
            }
        }
        if let Ok(movie) = fs::read_to_string(root.join("last")) {
            let hashed = crate::script::script_path(Path::new(&movie));
            if let Some((key, _)) = asset(&hashed) {
                bind(&tx, key, Path::new(&movie))?;
            }
        }
        tx.commit().map_err(err)?;
    }
    Ok(db)
}
fn ensure_video(db: &Connection, key: &str) -> io::Result<()> {
    db.execute(
        "INSERT OR IGNORE INTO notes(id,kind,title) VALUES(?1,'video',?2)",
        params![key, format!("이전 영상 · {}", &key[..8])],
    )
    .map_err(err)?;
    Ok(())
}
fn bind(db: &Connection, key: &str, movie: &Path) -> io::Result<()> {
    let title = movie.file_stem().unwrap_or_default().to_string_lossy();
    db.execute(
        "UPDATE notes SET movie=?1,title=CASE WHEN title=?4 THEN ?2 ELSE title END WHERE id=?3 AND movie IS NULL",
        params![movie.to_string_lossy(), title, key,format!("이전 영상 · {}",&key[..8])],
    )
    .map_err(err)?;
    Ok(())
}

// A movie's path chooses a note when opening a file, but never determines
// where an already open note writes. The original asset key stays immutable.
fn owner(db: &Connection, movie: &Path) -> io::Result<Option<String>> {
    let name = movie.to_str().ok_or(io::ErrorKind::InvalidInput)?;
    let sql = if cfg!(windows) {
        "SELECT id FROM notes WHERE kind='video' AND movie=? COLLATE NOCASE"
    } else {
        "SELECT id FROM notes WHERE kind='video' AND movie=?"
    };
    db.query_row(sql, [name], |row| row.get(0))
        .optional()
        .map_err(err)
}
pub fn video_script(root: &Path, id: &str) -> io::Result<std::path::PathBuf> {
    if id.len() != 64 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(root.join(format!("{id}.json")))
}
pub fn attach(root: &Path, movie: &Path) -> io::Result<std::path::PathBuf> {
    let mut db = open(root)?;
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(err)?;
    let id = if let Some(id) = owner(&tx, movie)? {
        id
    } else {
        let hashed = crate::script::script_path(movie);
        let (original, _) = asset(&hashed).ok_or(io::ErrorKind::InvalidInput)?;
        let reserved:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM notes WHERE id=? AND (movie IS NOT NULL OR kind!='video'))",[original],|r|r.get(0)).map_err(err)?;
        let id = if reserved {
            // The old filename was reused after its note moved elsewhere.
            use sha2::{Digest, Sha256};
            format!("{:x}", Sha256::digest(uuid::Uuid::new_v4().as_bytes()))
        } else {
            original.to_owned()
        };
        ensure_video(&tx, &id)?;
        bind(&tx, &id, movie)?;
        id
    };
    let path = video_script(root, &id)?;
    tx.commit().map_err(err)?;
    Ok(path)
}

pub fn relink(db: &mut Connection, note: &crate::notes::Note, movie: &Path) -> Result<(), String> {
    use crate::notes::failed;
    if !movie.is_file() {
        return Err("선택한 영상 파일을 찾을 수 없어요.".into());
    }
    let name = movie.to_str().ok_or("영상 경로를 읽을 수 없어요.")?;
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(failed)?;
    if let Some(other) = owner(&tx, movie).map_err(|_| "영상 연결 정보를 확인할 수 없어요.")?
        && other != note.id
    {
        return Err(
            "다른 영상 노트에 연결된 파일이에요. 원본을 확인하거나 복사본을 선택하세요.".into(),
        );
    }
    let count = tx
        .execute(
            "UPDATE notes SET movie=?1, revision=revision+1, updated=unixepoch()
        WHERE id=?2 AND revision=?3 AND kind='video' AND trashed=0",
            params![name, note.id, note.revision],
        )
        .map_err(failed)?;
    if count != 1 {
        return Err("영상 노트가 변경됐어요. 다시 열고 연결하세요.".into());
    }
    tx.commit().map_err(failed)
}
pub fn read(path: &Path) -> io::Result<Vec<u8>> {
    let Some((key, part)) = asset(path) else {
        return fs::read(path);
    };
    let db = open(path.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
    db.query_row(
        "SELECT data FROM assets WHERE note=?1 AND part=?2",
        [key, part],
        |r| r.get(0),
    )
    .optional()
    .map_err(err)?
    .ok_or_else(|| io::ErrorKind::NotFound.into())
}
pub fn text(path: &Path) -> io::Result<String> {
    String::from_utf8(read(path)?).map_err(|_| io::ErrorKind::InvalidData.into())
}
pub fn save(path: &Path, data: &[u8]) -> io::Result<()> {
    if asset(path).is_none() {
        return crate::script::write_atomic(path, data);
    }
    save_all(path, &[data])
}
pub fn apply(path: &Path, cues: &[crate::Cue], draft: &crate::draft::Draft) -> io::Result<()> {
    save_all(
        path,
        &[&serde_json::to_vec(cues)?, &serde_json::to_vec(draft)?],
    )
}
fn save_all(path: &Path, values: &[&[u8]]) -> io::Result<()> {
    let (key, part) = asset(path).ok_or(io::ErrorKind::InvalidInput)?;
    let mut db = open(path.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
    let tx = db.transaction().map_err(err)?;
    ensure_video(&tx, key)?;
    for (suffix, value) in [part, "draft.json"].into_iter().zip(values) {
        tx.execute("INSERT INTO assets VALUES(?1,?2,?3) ON CONFLICT(note,part) DO UPDATE SET data=excluded.data",params![key,suffix,value]).map_err(err)?;
    }

    tx.execute(
        "UPDATE notes SET updated=unixepoch(),revision=revision+1 WHERE id=?1",
        [key],
    )
    .map_err(err)?;
    tx.commit().map_err(err)
}

/// A snapshot includes committed WAL pages. Never overwrite the live database or an earlier backup.
pub fn backup(root: &Path, dest: &Path) -> Result<(), &'static str> {
    if !dest.extension().is_some_and(|ext| ext == "sqlite3") || dest.try_exists().unwrap_or(true) {
        return Err("기존 파일과 겹치지 않는 새 .sqlite3 파일 이름을 지정하세요.");
    }
    let source = root.join(DB);
    let db = Connection::open_with_flags(&source, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|_| "원본 보관함을 열 수 없어요.")?;
    let tmp = tempfile::NamedTempFile::new_in(dest.parent().ok_or("폴더를 선택하세요.")?)
        .map_err(|_| "선택한 폴더의 쓰기 권한을 확인하세요.")?;
    db.execute(
        "VACUUM INTO ?1",
        [tmp.path().to_str().ok_or("저장 위치를 확인하세요.")?],
    )
    .map_err(|_| "저장 공간을 확인하고 잠시 후 다시 시도하세요.")?;
    let check = Connection::open_with_flags(tmp.path(), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .and_then(|conn| {
            conn.query_row("PRAGMA integrity_check", [], |row| row.get::<_, String>(0))
        });
    if !matches!(check.as_deref(), Ok("ok")) {
        return Err("백업 무결성 검사에 실패했어요.");
    }
    tmp.as_file()
        .sync_all()
        .map_err(|_| "저장 공간을 확인하세요.")?;
    tmp.persist_noclobber(dest)
        .map_err(|_| "새 파일 이름과 저장 권한을 확인하세요.")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn moved_video_keeps_script_identity_and_all_sidecars() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let old = root.join("녹화.mp4");
        let new = root.join("편집/새 이름.mp4");
        fs::create_dir(new.parent().unwrap()).unwrap();
        fs::write(&old, b"video").unwrap();
        let script = attach(root, &old).unwrap();
        let mut db = crate::notes::Store::open(root).unwrap();
        let mut note = db
            .get(script.file_stem().unwrap().to_str().unwrap())
            .unwrap();
        note.title = "내 대본".into();
        note.body = "참고 사항".into();
        note.folder = Some(db.add_folder("촬영").unwrap());
        db.update(&mut note).unwrap();
        let child = db.create_child(&note.id).unwrap();
        let cue = crate::Cue {
            ms: 3001,
            text: "시작".into(),
        };
        save(&script, &serde_json::to_vec(&[&cue]).unwrap()).unwrap();
        for ext in ["draft.json", "refs.json", "writer.txt"] {
            save(&script.with_extension(ext), ext.as_bytes()).unwrap();
        }
        let note = db.get(&note.id).unwrap();
        fs::rename(&old, &new).unwrap();
        relink(&mut db.0, &note, &new).unwrap();
        let reopened = attach(root, &new).unwrap();
        assert_eq!(reopened, script);
        let current = db.get(&note.id).unwrap();
        assert_eq!(current.title, "내 대본");
        assert_eq!(current.body, "참고 사항");
        assert_eq!(current.folder, note.folder);
        assert_eq!(current.movie.as_deref(), new.to_str());
        assert_eq!(db.tree().unwrap().children(&note.id), &[child.id]);
        assert_eq!(db.cues(&note.id).unwrap(), vec![cue]);
        for ext in ["draft.json", "refs.json", "writer.txt"] {
            assert_eq!(text(&reopened.with_extension(ext)).unwrap(), ext);
        }
        assert_eq!(db.list(crate::notes::Scope::Videos).unwrap().len(), 1);
        fs::write(&old, b"unrelated").unwrap();
        let other = attach(root, &old).unwrap();
        assert_ne!(other, script);
        assert!(crate::script::load(&other).unwrap().is_empty());
        assert_eq!(attach(root, &old).unwrap(), other);
        save(&reopened, b"[]").unwrap();
        assert!(db.cues(&note.id).unwrap().is_empty());
    }

    #[test]
    fn relink_rejects_conflicts_missing_files_and_stale_or_trashed_notes() {
        let tmp = tempfile::tempdir().unwrap();
        let (a, b, c) = (
            tmp.path().join("a.mov"),
            tmp.path().join("b.mov"),
            tmp.path().join("c.mov"),
        );
        let key = attach(tmp.path(), &a).unwrap();
        let mut db = crate::notes::Store::open(tmp.path()).unwrap();
        let mut n = db.get(key.file_stem().unwrap().to_str().unwrap()).unwrap();
        assert!(relink(&mut db.0, &n, &b).is_err());
        fs::write(&b, b"other").unwrap();
        attach(tmp.path(), &b).unwrap();
        assert!(relink(&mut db.0, &n, &b).is_err());
        fs::write(&c, b"video").unwrap();
        let stale = n.clone();
        n.title = "edited".into();
        db.update(&mut n).unwrap();
        assert!(relink(&mut db.0, &stale, &c).is_err());
        n.trashed = true;
        db.update(&mut n).unwrap();
        assert!(relink(&mut db.0, &n, &c).is_err());
        assert_eq!(db.get(&n.id).unwrap().movie.as_deref(), a.to_str());
    }

    #[test]
    fn snapshot_includes_wal_and_preserves_existing_files() {
        let root = tempfile::tempdir().unwrap();
        let root = root.path();
        let dest = root.join("보관함 사본.sqlite3");
        assert!(backup(root, &dest).is_err());
        let db = open(root).unwrap();
        db.execute_batch("PRAGMA journal_mode=WAL; INSERT INTO folders(name) VALUES('첫 폴더');")
            .unwrap();
        let script = root.join(format!("{}.json", "a".repeat(64)));
        save(&script, b"[]").unwrap();
        backup(root, &dest).unwrap();
        db.execute_batch("DELETE FROM folders").unwrap();
        assert!(backup(root, &dest).is_err());
        assert!(backup(root, &root.join(DB)).is_err());
        let copy = Connection::open(&dest).unwrap();
        assert_eq!(
            copy.query_row("SELECT name FROM folders", [], |r| r.get::<_, String>(0))
                .unwrap(),
            "첫 폴더"
        );
        assert_eq!(
            copy.query_row("SELECT data FROM assets", [], |r| r.get::<_, Vec<u8>>(0))
                .unwrap(),
            b"[]"
        );
    }
    #[test]
    fn imports_old_files_once_and_keeps_original_bytes() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join(format!("{}.json", "a".repeat(64)));
        for (ext, bytes) in [
            ("json", "[]"),
            ("draft.json", "{\"step\":30,\"rows\":[]}"),
            ("refs.json", "[]"),
            ("writer.txt", "짧게"),
        ] {
            fs::write(path.with_extension(ext), bytes).unwrap();
        }
        fs::write(root.path().join("bots.json"), "unrelated").unwrap();
        let db = open(root.path()).unwrap();
        assert_eq!(
            db.query_row("SELECT count(*) FROM assets", [], |r| r.get::<_, usize>(0))
                .unwrap(),
            4
        );
        assert_eq!(text(&path.with_extension("writer.txt")).unwrap(), "짧게");
        let row = crate::Cue {
            ms: 1003,
            text: "보관".into(),
        };
        apply(&path, std::slice::from_ref(&row), &Default::default()).unwrap();
        assert_eq!(crate::script::load(&path).unwrap(), vec![row]);
        assert_eq!(fs::read(path).unwrap(), b"[]");
    }
    #[test]
    fn damaged_or_future_library_is_never_replaced() {
        let root = tempfile::tempdir().unwrap();
        let db = open(root.path()).unwrap();
        db.execute_batch("PRAGMA user_version=999").unwrap();
        assert!(open(root.path()).is_err());
        assert_eq!(
            db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            999
        );
    }
}
