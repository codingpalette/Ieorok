use serde::{Deserialize, Serialize};
use std::path::Path;
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub check_updates: bool,
    pub mode: Mode,
    pub accent: Accent,
    pub editor: EditorOptions,
    pub playback: Playback,
    pub codex_default: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            check_updates: true,
            mode: Mode::Light,
            accent: Accent::Indigo,
            editor: EditorOptions::default(),
            playback: Playback::default(),
            codex_default: cfg!(windows),
        }
    }
}
impl Preferences {
    pub fn load(root: &Path) -> Result<Self, String> {
        match std::fs::read(root.join("preferences.json")) {
            Ok(b) => serde_json::from_slice::<Self>(&b)
                .map(|mut p| {
                    p.editor.normalize();
                    p.playback.normalize();
                    p
                })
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
    Editor,
    Sync,
    Backup,
    Video,
    Ai,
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Typeface {
    #[default]
    System,
    Gothic,
    Serif,
    Mono,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct EditorOptions {
    pub font: Typeface,
    pub size: u8,
    pub spacing: u16,
    pub source: bool,
}
impl Default for EditorOptions {
    fn default() -> Self {
        Self {
            font: Typeface::System,
            size: 16,
            spacing: 175,
            source: false,
        }
    }
}
impl EditorOptions {
    pub fn normalize(&mut self) {
        self.size = self.size.clamp(13, 24);
        self.spacing = self.spacing.clamp(135, 220);
    }
    pub fn height(self) -> f32 {
        self.size as f32 * self.spacing as f32 / 100.
    }
}
#[test]
fn settings_editor_limits_and_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Preferences::default();
    assert_eq!(p.editor.height(), 28.);
    p.editor = EditorOptions {
        font: Typeface::Serif,
        size: 80,
        spacing: 90,
        source: true,
    };
    p.editor.normalize();
    assert_eq!(p.editor.size, 24);
    assert_eq!(p.editor.spacing, 135);
    assert!((p.editor.height() - 32.4).abs() < 0.01);
    p.save(dir.path()).unwrap();
    let loaded = Preferences::load(dir.path()).unwrap();
    assert_eq!(loaded.editor, p.editor);
    p.editor.size = 5;
    p.editor.spacing = 300;
    p.editor.normalize();
    assert_eq!((p.editor.size, p.editor.spacing), (13, 220));
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Playback {
    pub speed_index: usize,
    pub seek: u64,
    pub resume: bool,
}
pub const SPEEDS: [f32; 6] = [0.5, 0.75, 1., 1.25, 1.5, 2.];
pub const STEPS: [u64; 5] = [1, 3, 5, 10, 15];
impl Default for Playback {
    fn default() -> Self {
        Self {
            speed_index: 2,
            seek: 3,
            resume: true,
        }
    }
}
impl Playback {
    pub fn normalize(&mut self) {
        if !STEPS.contains(&self.seek) {
            self.seek = 3
        }
        if self.speed_index >= SPEEDS.len() {
            self.speed_index = 2
        }
    }
    pub fn speed(self) -> f32 {
        SPEEDS.get(self.speed_index).copied().unwrap_or(1.)
    }
    pub fn step(self) -> u64 {
        self.seek.saturating_mul(1000)
    }
}
impl Preferences {
    pub fn base_ai(&self) -> crate::profiles::Provider {
        if self.codex_default {
            crate::profiles::Provider::Codex
        } else {
            crate::profiles::Provider::initial()
        }
    }
}
#[test]
fn settings_playback_and_ai_defaults() {
    let mut p = Preferences::default();
    assert_eq!(p.playback.speed(), 1.);
    assert_eq!(p.playback.step(), 3000);
    assert!(p.playback.resume);
    p.playback = Playback {
        speed_index: 4,
        seek: 10,
        resume: false,
    };
    p.codex_default = true;
    let t = tempfile::tempdir().unwrap();
    p.save(t.path()).unwrap();
    let mut saved = Preferences::load(t.path()).unwrap();
    assert_eq!(saved.playback.speed(), 1.5);
    assert_eq!(saved.playback.step(), 10000);
    assert!(!saved.playback.resume);
    assert_eq!(saved.base_ai(), crate::profiles::Provider::Codex);
    saved.playback.speed_index = 99;
    saved.playback.seek = u64::MAX;
    saved.playback.normalize();
    assert_eq!((saved.playback.speed(), saved.playback.step()), (1., 3000));
}
