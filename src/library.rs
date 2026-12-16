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

#[cfg(test)]
mod tests {
    use super::*;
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
