use gpui::Focusable;
// A user-selected folder is a transport, never the live SQLite location.
use crate::{
    Studio,
    script::{folder, write_atomic},
};
use gpui::{Context, PathPromptOptions, Window};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};
const MARK: &str = "Ieorok-vault.json";
fn err(e: impl std::fmt::Display) -> String {
    format!("보관함을 확인하세요. {e}")
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Vault {
    #[serde(default)]
    pub auto: bool,
    #[serde(default)]
    pub video: bool,
    pub path: PathBuf,
    pub id: String,
}
#[derive(Serialize, Deserialize)]
struct Identity {
    format: u32,
    id: String,
}
fn identity(dir: &Path) -> Result<String, String> {
    let file = dir.join(MARK);
    let info = fs::symlink_metadata(&file).map_err(err)?;
    if !info.is_file() || info.len() > 4096 {
        return Err("보관함 표시 파일을 확인하세요.".into());
    }
    let data: Identity = serde_json::from_slice(&fs::read(file).map_err(err)?).map_err(err)?;
    if data.format != 1 || uuid::Uuid::parse_str(&data.id).is_err() {
        return Err("지원하지 않는 보관함이에요.".into());
    }
    Ok(data.id)
}
impl Vault {
    fn connect(root: &Path, path: &Path) -> Result<Self, String> {
        let path = path.canonicalize().map_err(err)?;
        let local = root.canonicalize().map_err(err)?;
        if !path.is_dir() || path.starts_with(&local) || local.starts_with(&path) {
            return Err("로컬 데이터와 별도의 폴더를 선택하세요.".into());
        }
        if !path.join(MARK).try_exists().map_err(err)? {
            for entry in fs::read_dir(&path).map_err(err)? {
                if entry.map_err(err)?.file_name() != ".DS_Store" {
                    return Err("빈 폴더 또는 기존 이어록 보관함을 선택하세요.".into());
                }
            }
            let data = Identity {
                format: 1,
                id: uuid::Uuid::new_v4().to_string(),
            };
            let mut tmp = tempfile::NamedTempFile::new_in(&path).map_err(err)?;
            serde_json::to_writer(&mut tmp, &data).map_err(err)?;
            tmp.as_file().sync_all().map_err(err)?;
            tmp.persist_noclobber(path.join(MARK)).map_err(err)?;
        }
        let id = identity(&path)?;
        Ok(Self {
            path,
            id,
            auto: false,
            video: false,
        })
    }
    pub fn verify(&self) -> Result<(), String> {
        if self.path.canonicalize().map_err(err)? != self.path || identity(&self.path)? != self.id {
            return Err("연결된 보관함이 달라졌어요. 폴더를 다시 선택하세요.".into());
        }
        Ok(())
    }
}
fn config(root: &Path) -> Result<Option<Vault>, String> {
    match fs::read(root.join("vault-location.json")) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(err),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(err(e)),
    }
}
fn save_config(root: &Path, v: Option<&Vault>) -> Result<(), String> {
    write_atomic(
        &root.join("vault-location.json"),
        &serde_json::to_vec(&v).map_err(err)?,
    )
    .map_err(err)
}
#[derive(Default)]
pub struct Cloud {
    pub busy: bool,
    pub conflicts: usize,
    pub waiting: usize,
    pub failed: bool,
    pub snapshot: Option<(chrono::NaiveDate, PathBuf)>,
    pub backup_preference: Option<bool>,
    pub history: Option<Vec<mirror::Version>>,
    pub panel: bool,
    pub vault: Option<Vault>,
    pub status: String,
}
impl Cloud {
    pub fn new() -> Self {
        let mut c = Self::default();
        match config(&folder()) {
            Ok(v) => c.vault = v,
            Err(msg) => {
                c.failed = true;
                c.status = msg
            }
        }
        c.backup_preference = fs::read(folder().join("daily-backup.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok());
        c
    }
    pub fn automatic_backup(&self) -> bool {
        self.backup_preference
            .unwrap_or_else(|| self.vault.as_ref().is_some_and(|v| v.auto))
    }
    fn set(&mut self, v: Option<Vault>) -> Result<String, String> {
        save_config(&folder(), v.as_ref())?;
        self.history = None;
        self.vault = v;
        self.failed = false;
        self.conflicts = 0;
        self.waiting = 0;
        Ok(if self.vault.is_some() {
            "폴더가 연결됐어요."
        } else {
            "연결을 해제했어요. 파일과 로컬 노트는 유지됩니다."
        }
        .into())
    }
}
impl Studio {
    pub fn choose_vault(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let select = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("보관함 폴더 선택".into()),
        });
        cx.spawn_in(w, async move |this, cx| {
            let path = match select.await {
                Ok(Ok(Some(mut paths))) => paths.pop(),
                _ => None,
            };
            if let Some(path) = path {
                let result = cx
                    .background_executor()
                    .spawn(async move { Vault::connect(&folder(), &path) })
                    .await;
                let _ = this.update(cx, |s, cx| {
                    s.cloud.status = result
                        .and_then(|v| s.cloud.set(Some(v)))
                        .unwrap_or_else(|e| e);
                    cx.notify()
                });
            }
        })
        .detach()
    }
    pub fn disconnect_vault(&mut self, cx: &mut Context<Self>) {
        if self.cloud.busy {
            return;
        }
        self.cloud.status = self.cloud.set(None).unwrap_or_else(|e| e);
        cx.notify();
    }
    pub fn check_vault(&mut self, cx: &mut Context<Self>) {
        if let Some(v) = &self.cloud.vault {
            self.cloud.status = v
                .verify()
                .map(|_| "같은 보관함을 확인했어요.".to_owned())
                .unwrap_or_else(|e| e);
            cx.notify()
        }
    }
}

impl Studio {
    pub fn toggle_video_sync(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(mut v) = self.cloud.vault.clone().filter(|_| !self.cloud.busy) else {
            return;
        };
        v.video = !v.video;
        let enabled = v.video;
        self.cloud.status = match self.cloud.set(Some(v)) {
            Ok(_) if enabled => "자동 동기화에 영상 대본을 포함합니다.",
            Ok(_) => "영상 대본 동기화를 멈췄어요. 기존 파일은 유지됩니다.",
            Err(e) => {
                self.cloud.status = e;
                cx.notify();
                return;
            }
        }
        .into();
        if enabled {
            self.sync_cloud(w, cx)
        }
        cx.notify();
    }
    pub fn enable_cloud(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.cloud.busy {
            return;
        }
        let Some(mut v) = self.cloud.vault.clone() else {
            return;
        };
        v.auto = !v.auto;
        let enabled = v.auto;
        if let Err(msg) = self.cloud.set(Some(v)) {
            self.cloud.status = msg;
            cx.notify();
            return;
        }
        if enabled {
            self.sync_cloud(w, cx)
        } else {
            self.cloud.status = "자동 동기화를 멈췄어요.".into();
            cx.notify()
        }
    }
    pub fn toggle_backup(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.cloud.busy {
            return;
        }
        let enabled = !self.cloud.automatic_backup();
        if let Err(e) = write_atomic(
            &folder().join("daily-backup.json"),
            enabled.to_string().as_bytes(),
        ) {
            self.cloud.status = err(e);
        } else {
            self.cloud.backup_preference = Some(enabled);
            self.cloud.failed = false;
            self.cloud.status = if enabled {
                "매일 자동으로 백업합니다."
            } else {
                "자동 백업을 껐어요. 기존 백업은 보관됩니다."
            }
            .into();
            if enabled {
                self.sync_cloud(w, cx)
            }
        }
        cx.notify()
    }
    pub fn sync_cloud(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.cloud.busy
            || (self.cloud.panel && self.cloud.history.is_some() && self.desk.is_some())
        {
            return;
        }
        let v = self.cloud.vault.clone().filter(|v| v.auto);
        let today = chrono::Local::now().date_naive();
        let due = self.cloud.automatic_backup()
            && self
                .cloud
                .snapshot
                .as_ref()
                .is_none_or(|(day, path)| *day != today || !path.is_file());
        if v.is_none() && !due {
            return;
        }
        let protected = self
            .desk
            .as_ref()
            .and_then(|d| d.editor.as_ref())
            .filter(|e| {
                e.ai.is_some()
                    || e.line.is_some()
                    || e.body.focus_handle(cx).is_focused(w)
                    || e.title.focus_handle(cx).is_focused(w)
            })
            .map(|e| e.note.id.clone())
            .or_else(|| {
                self.movie
                    .as_ref()
                    .and_then(|m| m.script.file_stem())
                    .map(|s| s.to_string_lossy().into_owned())
            });
        self.cloud.busy = true;
        cx.notify();
        cx.spawn_in(w, async move |this, cx| {
            let (saved, result) = cx
                .background_executor()
                .spawn(async move {
                    let root = folder();
                    let saved = if due {
                        match backup::daily(&root, today) {
                            Ok(path) => Some((today, path)),
                            Err(msg) => {
                                return (
                                    None,
                                    Err(format!("자동 백업 실패 · 동기화를 보류했어요. {msg}")),
                                );
                            }
                        }
                    } else {
                        None
                    };
                    let result = v
                        .map(|vault| mirror::run(&root, &vault, protected.as_deref()))
                        .transpose();
                    (saved, result)
                })
                .await;
            let _ = this.update_in(cx, |s, w, cx| {
                s.cloud.busy = false;
                if saved.is_some() {
                    s.cloud.snapshot = saved
                }
                s.cloud.failed = result.is_err();
                match result {
                    Ok(None) => s.cloud.status = "오늘의 자동 백업을 확인했어요.".into(),
                    Ok(Some(report)) => {
                        s.cloud.conflicts = report.conflicts;
                        s.cloud.waiting = report.waiting;
                        s.cloud.status = format!(
                            "폴더 확인 {}  ·  보냄 {}  ·  받음 {}  ·  충돌 {}  ·  대기 {}",
                            chrono::Local::now().format("%H:%M:%S"),
                            report.sent,
                            report.received,
                            report.conflicts,
                            report.waiting
                        );
                        if let Some(d) = &mut s.desk {
                            let mut reload = None;
                            if report.received > 0
                                && let Err(msg) = d.refresh()
                            {
                                s.cloud.status = msg
                            }
                            if let Some(e) = &d.editor
                                && e.ai.is_none()
                                && e.line.is_none()
                                && !e.body.focus_handle(cx).is_focused(w)
                                && !e.title.focus_handle(cx).is_focused(w)
                                && e.body.read(cx).value().as_str() == e.note.body
                                && e.title.read(cx).value().as_str() == e.note.title
                                && d.db
                                    .get(&e.note.id)
                                    .is_ok_and(|n| n.revision != e.note.revision)
                            {
                                reload = Some(e.note.id.clone());
                            }
                            if let Some(id) = reload {
                                s.select_note(&id, w, cx)
                            } else if d.board.as_ref().is_some_and(|b| b.editing.is_none())
                                && report.received > 0
                            {
                                s.show_tasks(w, cx)
                            } else if d.editor.is_none() && d.board.is_none() && report.received > 0
                            {
                                let scope = d.scope;
                                s.filter(scope, w, cx)
                            }
                        }
                    }
                    Err(msg) => s.cloud.status = msg,
                }
                cx.notify()
            });
        })
        .detach()
    }
}

#[cfg(test)]
mod tests {
    use super::{Vault, config, save_config};
    use std::fs;
    #[test]
    fn two_computers_recognize_same_folder_and_disconnect_keeps_it() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let a = root.join("mac");
        let b = root.join("other");
        let shared = root.join("공유 폴더");
        for p in [&a, &b, &shared] {
            fs::create_dir(p).unwrap();
        }
        let first = Vault::connect(&a, &shared).unwrap();
        save_config(&a, Some(&first)).unwrap();
        assert_eq!(config(&a).unwrap().unwrap().id, first.id);
        let second = Vault::connect(&b, &shared).unwrap();
        assert_eq!(second.id, first.id);
        save_config(&a, None).unwrap();
        assert!(config(&a).unwrap().is_none());
        assert!(second.verify().is_ok());
        fs::rename(&shared, root.join("moved")).unwrap();
        fs::create_dir(&shared).unwrap();
        assert!(second.verify().is_err());
    }
    #[test]
    fn reject_database_and_unrelated_folders() {
        let t = tempfile::tempdir().unwrap();
        let a = t.path().join("local");
        fs::create_dir(&a).unwrap();
        assert!(Vault::connect(&a, &a).is_err());
        let other = t.path().join("personal");
        fs::create_dir(&other).unwrap();
        fs::write(other.join("memo.txt"), "keep").unwrap();
        assert!(Vault::connect(&a, &other).is_err());
        assert_eq!(fs::read_dir(&other).unwrap().count(), 1);
    }
}
mod mirror;

impl Studio {
    pub fn show_history(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.cloud.busy || !self.sync_note(cx) {
            return;
        }
        let Some(v) = self.cloud.vault.clone() else {
            return;
        };
        let selected = self
            .desk
            .as_ref()
            .and_then(|d| d.editor.as_ref())
            .map(|e| e.note.id.clone());
        self.cloud.busy = true;
        cx.notify();
        cx.spawn_in(w, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { mirror::history(&v, selected.as_deref()) })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.cloud.busy = false;
                match result {
                    Ok(items) if s.cloud.panel => {
                        s.cloud.history = Some(items);
                        s.cloud.status.clear();
                    }
                    Ok(_) => {}
                    Err(msg) => s.cloud.status = msg,
                }
                cx.notify()
            });
        })
        .detach()
    }
    pub fn restore_version(&mut self, i: usize, w: &mut Window, cx: &mut Context<Self>) {
        if self.cloud.busy || !self.sync_note(cx) {
            return;
        }
        let Some(version) = self.cloud.history.as_ref().and_then(|h| h.get(i)).cloned() else {
            return;
        };
        let Some(v) = self.cloud.vault.clone() else {
            return;
        };
        let with_backup = self.cloud.automatic_backup();
        let prompt = w.prompt(
            gpui::PromptLevel::Warning,
            "이 버전을 사용하시겠어요?",
            Some(&format!(
                "{}\n{}\n선택한 내용이 새 버전으로 공유됩니다. 이전 기록은 유지됩니다.",
                version.title, version.preview
            )),
            &["이 버전 사용", "취소"],
            cx,
        );
        self.cloud.busy = true;
        cx.notify();
        cx.spawn_in(w, async move |this, cx| {
            if !matches!(prompt.await, Ok(0)) {
                let _ = this.update(cx, |s, cx| {
                    s.cloud.busy = false;
                    cx.notify()
                });
                return;
            }
            let id = version.id.clone();
            let resolving = version.conflict;
            let result = cx
                .background_executor()
                .spawn(async move {
                    if with_backup {
                        backup::daily(&folder(), chrono::Local::now().date_naive())?;
                    }
                    mirror::restore(&folder(), &v, &version)
                })
                .await;
            let _ = this.update_in(cx, |s, w, cx| {
                s.cloud.busy = false;
                s.cloud.history = None;
                match result {
                    Ok(()) => {
                        s.cloud.status = "선택한 내용을 새 버전으로 저장했어요.".into();
                        if resolving {
                            s.cloud.conflicts = s.cloud.conflicts.saturating_sub(1)
                        }
                        if let Some(d) = &mut s.desk {
                            if let Err(msg) = d.refresh() {
                                s.cloud.status = msg
                            }
                            if d.board.is_none()
                                && d.editor.as_ref().is_none_or(|e| {
                                    e.note.id == id && e.ai.is_none() && e.line.is_none()
                                })
                            {
                                s.select_note(&id, w, cx)
                            }
                        }
                    }
                    Err(msg) => s.cloud.status = msg,
                }
                cx.notify()
            });
        })
        .detach()
    }
}

mod backup;
