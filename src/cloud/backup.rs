//! Daily device-only snapshots. Only files listed in our own index can be pruned.
use crate::{library, script::write_atomic};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Serialize, Deserialize)]
struct Snapshot {
    day: String,
    id: String,
}
impl Snapshot {
    fn path(&self, dir: &Path) -> Result<PathBuf, String> {
        let day = self.day.parse::<NaiveDate>().map_err(super::err)?;
        let id = uuid::Uuid::parse_str(&self.id).map_err(super::err)?;
        Ok(dir.join(format!("Ieorok-{day}-{id}.sqlite3")))
    }
}

pub fn daily(root: &Path, day: NaiveDate) -> Result<PathBuf, String> {
    let dir = root.join("Backups");
    fs::create_dir_all(&dir).map_err(super::err)?;
    if !fs::symlink_metadata(&dir).map_err(super::err)?.is_dir() {
        return Err("로컬 백업 폴더를 확인하세요.".into());
    }
    let index = dir.join("index.json");
    let mut list: Vec<Snapshot> = match fs::symlink_metadata(&index) {
        Ok(m) if m.is_file() && m.len() < 65536 => {
            serde_json::from_slice(&fs::read(&index).map_err(super::err)?).map_err(super::err)?
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => vec![],
        _ => return Err("백업 목록을 확인하세요.".into()),
    };
    let date = day.to_string();
    for entry in &list {
        let path = entry.path(&dir)?;
        if entry.day == date && path.try_exists().map_err(super::err)? {
            let m = fs::symlink_metadata(&path).map_err(super::err)?;
            if !m.is_file() || m.len() == 0 {
                return Err("오늘의 백업 파일을 확인하세요.".into());
            }
            return Ok(path);
        }
    }
    let entry = Snapshot {
        day: date,
        id: uuid::Uuid::new_v4().to_string(),
    };
    let path = entry.path(&dir)?;
    library::backup(root, &path)?;
    list.push(entry);
    while list.len() > 7 {
        let old = list.remove(0).path(&dir)?;
        match fs::symlink_metadata(&old) {
            Ok(m) if m.is_file() => fs::remove_file(old).map_err(super::err)?,
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(super::err(e)),
        }
    }
    write_atomic(&index, &serde_json::to_vec(&list).map_err(super::err)?).map_err(super::err)?;
    Ok(path)
}

impl super::Cloud {
    pub fn badge(&self) -> String {
        if self.busy {
            "동기화 중…".into()
        } else if self.failed {
            "보관함 확인 필요".into()
        } else if self.conflicts > 0 {
            format!("동기화 충돌 {}", self.conflicts)
        } else if self.waiting > 0 {
            format!("동기화 대기 {}", self.waiting)
        } else if self.vault.as_ref().is_some_and(|v| v.auto) {
            "보관함 · 자동".into()
        } else {
            "보관함 및 동기화".into()
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::notes::Store;
    #[test]
    fn rotating_backups_are_daily_verified_and_leave_other_files_untouched() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let db = Store::open(root).unwrap();
        let mut n = db.create("노트", "처음", None).unwrap();
        let day = chrono::NaiveDate::from_ymd_opt(2026, 12, 15).unwrap();
        let first = daily(root, day).unwrap();
        n.body = "수정".into();
        db.update(&mut n).unwrap();
        assert_eq!(daily(root, day).unwrap(), first);
        let body = rusqlite::Connection::open(&first)
            .unwrap()
            .query_row("SELECT body FROM notes", [], |r| r.get::<_, String>(0))
            .unwrap();
        assert_eq!(body, "처음");
        let manual = root.join("Backups/manual.sqlite3");
        fs::write(&manual, b"keep").unwrap();
        for days in 1..=7 {
            daily(root, day + chrono::Days::new(days)).unwrap();
        }
        assert!(!first.exists());
        assert_eq!(fs::read(manual).unwrap(), b"keep");
        assert_eq!(
            fs::read_dir(root.join("Backups"))
                .unwrap()
                .flatten()
                .filter(|e| e.path().extension().is_some_and(|ext| ext == "sqlite3"))
                .count(),
            8
        );
    }
    #[cfg(unix)]
    #[test]
    fn never_send_backups_through_symlinks() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        Store::open(root).unwrap();
        fs::create_dir(root.join("shared")).unwrap();
        std::os::unix::fs::symlink(root.join("shared"), root.join("Backups")).unwrap();
        assert!(daily(root, chrono::Local::now().date_naive()).is_err());
        assert_eq!(fs::read_dir(root.join("shared")).unwrap().count(), 0);
    }
    #[test]
    fn conflict_and_pending_are_visible_without_opening_panel() {
        let mut c = super::super::Cloud::default();
        c.conflicts = 2;
        c.waiting = 3;
        assert!(c.badge().contains("충돌"));
        c.conflicts = 0;
        assert!(c.badge().contains("대기"));
        c.failed = true;
        assert!(c.badge().contains("확인"));
    }
}
