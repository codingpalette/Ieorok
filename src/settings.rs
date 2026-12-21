use serde::{Deserialize, Serialize};
use std::path::Path;
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub check_updates: bool,
    pub bindings: BTreeMap<Hotkey, String>,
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
            bindings: BTreeMap::new(),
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
                    for (h, key) in std::mem::take(&mut p.bindings) {
                        let _ = p.assign(h, &key);
                    }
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
    Keys,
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
use std::collections::BTreeMap;
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Hotkey {
    Search,
    Focus,
    Assistant,
    Play,
    Stamp,
    Back,
    Forward,
}
impl Hotkey {
    pub const ALL: [Self; 7] = [
        Self::Search,
        Self::Focus,
        Self::Assistant,
        Self::Play,
        Self::Stamp,
        Self::Back,
        Self::Forward,
    ];
    pub fn defaults(self) -> (&'static str, &'static str) {
        match self {
            Self::Search => ("노트 검색", "f"),
            Self::Focus => ("집중 모드", "shift-f"),
            Self::Assistant => ("AI 열기", "j"),
            Self::Play => ("재생 / 일시 정지", "k"),
            Self::Stamp => ("대사 쓰기 / 완료", "enter"),
            Self::Back => ("뒤로 이동", "alt-left"),
            Self::Forward => ("앞으로 이동", "alt-right"),
        }
    }
    pub fn chord(key: &gpui::Keystroke) -> Option<String> {
        let m = key.modifiers;
        if (m.control, m.platform) != (cfg!(windows), !cfg!(windows)) {
            return None;
        }
        Some(format!(
            "{}{}{}",
            if m.alt { "alt-" } else { "" },
            if m.shift { "shift-" } else { "" },
            key.key.to_ascii_lowercase()
        ))
    }
}
impl Preferences {
    pub fn binding(&self, h: Hotkey) -> &str {
        self.bindings
            .get(&h)
            .map(String::as_str)
            .unwrap_or(h.defaults().1)
    }
    pub fn display_key(&self, h: Hotkey) -> String {
        let mut text = crate::platform::shortcut("⌘ ", "Ctrl+").to_string();
        for part in self.binding(h).split('-') {
            match part {
                "alt" => text.push_str(crate::platform::shortcut("⌥ ", "Alt+")),
                "shift" => text.push_str(crate::platform::shortcut("⇧ ", "Shift+")),
                "enter" => text.push_str("Enter"),
                "left" => text.push('←'),
                "right" => text.push('→'),
                c => text.push_str(&c.to_ascii_uppercase()),
            }
        }
        text
    }
    pub fn assign(&mut self, h: Hotkey, key: &str) -> Result<(), String> {
        if key == h.defaults().1 {
            self.bindings.remove(&h);
            return Ok(());
        }
        let part = key.strip_prefix("alt-").unwrap_or(key);
        let base = part.strip_prefix("shift-").unwrap_or(part);
        if !matches!(base, "enter" | "left" | "right")
            && !(base.len() == 1 && base.as_bytes()[0].is_ascii_lowercase())
        {
            return Err("영문자, Enter, 좌우 방향키 중 하나를 사용하세요.".into());
        }
        if matches!(
            base,
            "n" | "o" | "s" | "e" | "v" | "z" | "q" | "x" | "c" | "a" | "w" | "m" | "h" | "y"
        ) || matches!(key, "shift-b" | "alt-f" | "b" | "i" | "u")
        {
            return Err("앱 메뉴나 편집에 쓰는 조합이에요. 다른 키를 선택하세요.".into());
        }
        if let Some(other) = Hotkey::ALL
            .into_iter()
            .find(|&other| other != h && (self.binding(other) == key || other.defaults().1 == key))
        {
            return Err(format!("‘{}’에 지정된 조합이에요.", other.defaults().0));
        }
        self.bindings.insert(h, key.into());
        Ok(())
    }
    pub fn action(&self, key: &str) -> Option<Hotkey> {
        Hotkey::ALL.into_iter().find(|&h| self.binding(h) == key)
    }
}
impl Tab {
    pub fn matches(self, query: &str) -> bool {
        let terms = match self {
            Self::General => "일반 업데이트 자동 버전 다운로드 변경 이력 도움말 설치 update",
            Self::Editor => {
                "편집기 글꼴 폰트 본문 글자 크기 줄 간격 마크다운 원문 markdown 고딕 명조 고정폭"
            }
            Self::Appearance => {
                "외형 테마 화면 모드 다크 라이트 시스템 색상 강조 색깔 인디고 블루 퍼플 제이드"
            }
            Self::Sync => {
                "보관함 동기화 폴더 연결 iCloud Drive 아이클라우드 영상 대본 충돌 복구 이전 버전"
            }
            Self::Backup => "자동 수동 백업 사본 저장 파일 위치 backup",
            Self::Mcp => "MCP 연결 공유 권한 읽기 쓰기 생성 수정 Codex 등록",
            Self::Video => "영상 재생 속도 배속 이동 시간 대사 입력 재생 플레이어",
            Self::Ai => "AI 연결 인공지능 Grok Bot 그록봇 웹훅 루틴 Codex 코덱스 Mac 기본 작성자",
            Self::Keys => "단축키 키보드 바로가기 키 변경 재설정 검색 집중 모드 대사 재생 이동 AI",
        }
        .to_lowercase()
        .replace(' ', "");
        query
            .split_whitespace()
            .all(|q| terms.contains(&q.to_lowercase()))
    }
}
#[test]
fn settings_search_korean_and_latin_keywords() {
    assert!(Tab::Sync.matches("  iCLOUD  "));
    assert!(Tab::Ai.matches("그록봇"));
    assert!(Tab::Editor.matches("줄 간격"));
    assert!(!Tab::Backup.matches("줄 간격"));
    assert!(!Tab::General.matches("없는항목"));
}
#[test]
fn settings_shortcuts_conflicts_restore_and_roundtrip() {
    use Hotkey::*;
    let mut p = Preferences::default();
    assert_eq!(p.action("j"), Some(Assistant));
    assert!(p.assign(Assistant, "k").is_err());
    assert!(p.assign(Assistant, "s").is_err());
    assert!(p.assign(Assistant, "shift-b").is_err());
    assert!(p.assign(Assistant, "escape").is_err());
    assert!(p.assign(Assistant, "shift-r").is_ok());
    assert!(p.assign(Focus, "shift-r").is_err());
    assert_eq!(p.action("j"), None);
    let dir = tempfile::tempdir().unwrap();
    p.save(dir.path()).unwrap();
    let mut loaded = Preferences::load(dir.path()).unwrap();
    assert_eq!(loaded.action("shift-r"), Some(Assistant));
    loaded.assign(Assistant, "j").unwrap();
    assert_eq!(loaded.action("j"), Some(Assistant));
    assert_eq!(loaded.action("shift-r"), None);
}
