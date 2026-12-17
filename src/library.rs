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
        "UPDATE notes SET movie=?1,title=?2 WHERE id=?3 AND movie IS NULL",
        params![movie.to_string_lossy(), title, key],
    )
    .map_err(err)?;
    Ok(())
}
pub fn attach(root: &Path, movie: &Path) -> io::Result<()> {
    let path = crate::script::script_path(movie);
    let (key, _) = asset(&path).ok_or(io::ErrorKind::InvalidInput)?;
    let mut db = open(root)?;
    let tx = db.transaction().map_err(err)?;
    ensure_video(&tx, key)?;
    bind(&tx, key, movie)?;
    tx.commit().map_err(err)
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
