use serde::{Deserialize, Serialize};
use std::path::Path;
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub check_updates: bool,
    pub mode: Mode,
    pub accent: Accent,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            check_updates: true,
            mode: Mode::Light,
            accent: Accent::Indigo,
        }
    }
}
impl Preferences {
    pub fn load(root: &Path) -> Result<Self, String> {
        match std::fs::read(root.join("preferences.json")) {
            Ok(b) => serde_json::from_slice(&b)
                .map_err(|_| "preferences.json 설정 파일을 확인하세요.".to_owned()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.to_string()),
        }
    }
    pub fn save(&self, root: &Path) -> Result<(), String> {
        let data = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        crate::script::write_atomic(&root.join("preferences.json"), &data)
            .map_err(|e| e.to_string())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    General,
    Appearance,
    Sync,
    Backup,
    Mcp,
}
impl Tab {
    pub fn available(self, notebook: bool) -> bool {
        self != Self::Mcp || notebook
    }
}
#[test]
fn settings_persist_and_bad_json_is_reported() {
    let t = tempfile::tempdir().unwrap();
    let mut p = Preferences::load(t.path()).unwrap();
    assert!(p.check_updates);
    p.check_updates = false;
    p.save(t.path()).unwrap();
    assert!(!Preferences::load(t.path()).unwrap().check_updates);
    std::fs::write(t.path().join("preferences.json"), "{").unwrap();
    assert!(Preferences::load(t.path()).is_err());
}
#[test]
fn notebook_share_is_only_available_in_notebook() {
    assert!(!Tab::Mcp.available(false));
    assert!(Tab::Mcp.available(true));
    assert!(Tab::Sync.available(false));
}
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    #[default]
    Light,
    Dark,
    System,
}
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Accent {
    #[default]
    Indigo,
    Ocean,
    Jade,
    Plum,
}
impl Mode {
    pub fn dark(self, system: bool) -> bool {
        self == Self::Dark || (self == Self::System && system)
    }
}
#[test]
fn settings_theme_modes_and_migration() {
    assert!(Mode::System.dark(true));
    assert!(!Mode::System.dark(false));
    assert!(!Mode::Light.dark(true));
    assert!(Mode::Dark.dark(false));
    let t = tempfile::tempdir().unwrap();
    std::fs::write(
        t.path().join("preferences.json"),
        r#"{"check_updates":false}"#,
    )
    .unwrap();
    let mut p = Preferences::load(t.path()).unwrap();
    assert_eq!(p.mode, Mode::Light);
    assert!(!p.check_updates);
    p.mode = Mode::System;
    p.accent = Accent::Jade;
    p.save(t.path()).unwrap();
    let p = Preferences::load(t.path()).unwrap();
    assert_eq!((p.mode, p.accent), (Mode::System, Accent::Jade));
}
