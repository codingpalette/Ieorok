#![cfg_attr(windows, windows_subsystem = "windows")]

mod ai;
mod assistant;
mod attachments;
mod automation;
mod bots;
mod cloud;
mod codex;
mod companion;
mod desk;
mod draft;
mod library;
mod live;
mod mcp;
mod menu;
mod notes;
mod platform;
mod player;
mod profiles;
mod references;
mod remote;
mod script;
mod search;
mod selection;
mod settings;
mod setup;
mod slash;
mod tasks;
mod tree;
mod tunnel;
mod ui;
#[cfg(any(test, windows))]
#[path = "windows/update.rs"]
mod update;
mod writer;

use gpui::*;
use gpui_component::{
    Root, Theme, ThemeMode,
    input::{InputEvent, InputState},
};
use player::Player;
use script::{Cue, folder, load, markdown, parse_markdown, write_atomic};
use std::{cell::Cell, fs, io, path::PathBuf, rc::Rc, time::Duration};

actions!(ieorok, [Quit]);

struct Editing {
    index: usize,
    input: Entity<InputState>,
    _changes: Subscription,
}

#[derive(Clone)]
struct Movie {
    path: PathBuf,
    script: PathBuf,
}

struct Studio {
    settings: Option<settings::Tab>,
    settings_search: Option<(Entity<InputState>, Subscription)>,
    recording: Option<settings::Hotkey>,
    key_message: String,
    before_settings: Option<FocusHandle>,
    prefs: settings::Preferences,
    pref_error: String,
    default_bot: Option<(String, String)>,
    hook_fields: Option<ui::media::HookFields>,
    cloud: cloud::Cloud,
    #[cfg(any(test, windows))]
    checking: bool,
    desk: Option<desk::Desk>,
    focus: FocusHandle,
    movie: Option<Movie>,
    player: Option<Rc<Player>>,
    duration: u64,
    position: u64,
    pending_seek: Option<u64>,
    speed: f32,
    playing: bool,
    track: Rc<Cell<Bounds<Pixels>>>,
    scrubbing: bool,
    cues: Vec<Cue>,
    edit: Option<Editing>,
    scroll: ScrollHandle,
    message: String,
    dirty: bool,
    undo_delete: Option<Cue>,
    assistant: Option<assistant::Panel>,
    sharing: Option<mcp::Sharing>,
    gateway: Option<remote::Gateway>,
    setup_report: String,
    setup_busy: bool,
    profiles: io::Result<profiles::Profiles>,
    hooks: std::collections::HashMap<(String, String), ai::Hook>,
    engines: std::collections::HashMap<(String, String), ai::Engine>,
}

impl Studio {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus);
        let prefs = settings::Preferences::load(&folder());
        let mut studio = Self {
            settings: None,
            settings_search: None,
            recording: None,
            key_message: String::new(),
            default_bot: None,
            hook_fields: None,
            before_settings: None,
            pref_error: prefs.as_ref().err().cloned().unwrap_or_default(),
            prefs: prefs.unwrap_or_default(),
            cloud: cloud::Cloud::new(),
            #[cfg(any(test, windows))]
            checking: false,
            desk: None,
            focus,
            movie: None,
            player: None,
            duration: 0,
            position: 0,
            pending_seek: None,
            speed: 1.,
            playing: false,
            track: Rc::default(),
            scrubbing: false,
            cues: vec![],
            edit: None,
            scroll: ScrollHandle::new(),
            message: String::new(),
            dirty: false,
            undo_delete: None,
            assistant: None,
            sharing: None,
            gateway: None,
            setup_report: String::new(),
            setup_busy: false,
            profiles: profiles::Profiles::load(&folder().join("profiles.json")),
            hooks: Default::default(),
            engines: Default::default(),
        };
        studio.apply_appearance(window, cx);
        cx.observe_window_appearance(window, |s, w, cx| s.apply_appearance(w, cx))
            .detach();
        if library::open(&folder()).is_err() {
            studio.message = "SQLite 보관함을 열 수 없어요. 기존 파일을 보존했어요.".into();
            return studio;
        }
        let path = std::env::args_os()
            .nth(1)
            .map(PathBuf::from)
            .filter(|p| p.is_file());
        if let Some(path) = path.filter(|_| platform::VIDEO) {
            studio.open(path, window, cx);
        } else {
            studio.notebook(window, cx);
        }
        cx.spawn(async move |this, cx| {
            loop {
                Timer::after(Duration::from_millis(80)).await;
                if this.update(cx, |s, cx| s.tick(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        cx.spawn_in(window, async move |this, cx| {
            loop {
                if this.update_in(cx, |s, w, cx| s.sync_cloud(w, cx)).is_err() {
                    break;
                }
                Timer::after(Duration::from_secs(15)).await;
            }
        })
        .detach();
        studio
    }

    fn active(&self) -> Option<usize> {
        self.cues
            .partition_point(|c| c.ms <= self.position)
            .checked_sub(1)
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        if let Some(gateway) = &mut self.gateway
            && let Some(tunnel) = &mut gateway.tunnel
        {
            match tunnel.poll() {
                Ok(true) => cx.notify(),
                Ok(false) => {}
                Err(e) => {
                    gateway.tunnel = None;
                    gateway.clear_connection();
                    if let Some(p) = &mut self.assistant {
                        p.status = e.into();
                    }
                    self.message = e.into();
                    cx.notify();
                }
            }
        }
        if self.gateway.as_mut().is_some_and(remote::Gateway::changed) {
            cx.notify();
        }
        let Some(player) = &self.player else { return };
        let duration = player.duration();
        if duration < 0 {
            self.sharing = None;
            self.player = None;
            self.duration = 0;
            self.playing = false;
            self.message = "재생할 수 없어요. H.264 / AAC 형식의 MP4를 열어 주세요.".into();
            cx.notify();
            return;
        }
        let position = player.position();
        let playing = player.playing();
        if (position, playing, duration as u64) == (self.position, self.playing, self.duration) {
            return;
        }
        let previous = self.active();
        if self.duration == 0
            && duration > 0
            && let Some(path) = &self.movie
        {
            let _ = write_atomic(
                &folder().join("last"),
                path.path.as_os_str().as_encoded_bytes(),
            );
        }
        self.duration = duration as u64;
        self.position = position;
        self.playing = playing;
        if duration > 0
            && let Some(ms) = self.pending_seek.take()
        {
            self.seek(ms, cx);
            return;
        }
        if self.edit.is_none()
            && previous != self.active()
            && let Some(index) = self.active()
        {
            self.scroll.scroll_to_item(index);
        }
        cx.notify();
    }

    fn open(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if !platform::VIDEO {
            return;
        }
        // Preserve the normal drive-letter path for Windows media APIs.
        #[cfg(unix)]
        let path = path.canonicalize().unwrap_or(path);
        if !self.finish(window, cx) {
            return;
        }
        let Some(player) = Player::open(window, &path) else {
            self.message = "영상 파일을 열 수 없어요.".into();
            cx.notify();
            return;
        };
        let Ok(script) = library::attach(&folder(), &path) else {
            self.message = "영상 노트를 저장할 수 없어요.".into();
            cx.notify();
            return;
        };
        let Ok(cues) = load(&script) else {
            self.message = "저장된 대사를 읽지 못했어요. 파일을 확인해 주세요.".into();
            cx.notify();
            return;
        };
        self.start_video(Movie { path, script }, player, cues, window, cx);
    }

    fn start_video(
        &mut self,
        movie: Movie,
        player: Player,
        mut cues: Vec<Cue>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cues.retain(|cue| !cue.text.trim().is_empty());
        self.close_assistant(window, cx);
        self.sharing = None;
        self.desk = None;
        self.player = Some(Rc::new(player));
        self.speed = self.prefs.playback.speed();
        self.position = 0;
        self.pending_seek = None;
        self.playing = false;
        self.duration = 0;
        self.cues = cues;
        self.undo_delete = None;
        self.scroll = ScrollHandle::new();
        self.message.clear();
        self.movie = Some(movie);
        cx.notify();
    }

    fn choose(&mut self, import: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !platform::VIDEO {
            return;
        }
        self.pause();
        let selection = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(
                if import {
                    "대사 불러오기"
                } else {
                    "영상 열기"
                }
                .into(),
            ),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = selection.await
                && let Some(path) = paths.into_iter().next()
            {
                _ = this.update_in(cx, |s, w, cx| {
                    if import {
                        s.import(path, w, cx)
                    } else {
                        s.open(path, w, cx)
                    }
                });
            }
        })
        .detach();
    }

    fn import(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.close_assistant(window, cx);
        if !self.finish(window, cx) {
            return;
        }
        let text = fs::metadata(&path)
            .ok()
            .filter(|m| m.len() <= 16_000_000)
            .and_then(|_| fs::read_to_string(path).ok());
        let lines = text.as_deref().map(parse_markdown).unwrap_or_default();
        if lines.is_empty() {
            self.message = "‘00:14 - 대사’ 형식의 Markdown 또는 TXT 파일을 선택하세요.".into();
        } else {
            let added = script::merge(&mut self.cues, lines);
            if added > 0 {
                self.dirty = true;
                self.save();
            }
            self.message = format!("대사 {added}개 추가됨");
        }
        cx.notify();
    }

    fn export(&mut self, cx: &mut Context<Self>) {
        self.sync_input(cx);
        let output = markdown(&self.cues);
        if output.is_empty() {
            self.message = "내보낼 대사를 먼저 작성하세요.".into();
            cx.notify();
            return;
        }
        self.pause();
        let Some(movie) = self.movie.as_ref().map(|m| m.path.clone()) else {
            return;
        };
        let name = format!(
            "{} - 대사.md",
            movie.file_stem().unwrap_or_default().to_string_lossy()
        );
        let answer = cx.prompt_for_new_path(movie.parent().unwrap(), Some(&name));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(path))) = answer.await {
                let message = if path == movie
                    || !matches!(
                        path.extension().and_then(|s| s.to_str()),
                        Some("md" | "txt" | "markdown")
                    ) {
                    "확장자를 .md 또는 .txt로 지정해 주세요."
                } else if write_atomic(&path, output.as_bytes()).is_ok() {
                    "대사 내보내기 완료"
                } else {
                    "파일을 저장할 수 없어요. 저장 위치를 확인하세요."
                };
                _ = this.update(cx, |s, cx| {
                    s.message = message.into();
                    cx.notify()
                });
            }
        })
        .detach();
    }

    fn save(&mut self) -> bool {
        if self.dirty
            && let Some(path) = &self.movie
        {
            let result = serde_json::to_vec(&self.cues)
                .map_err(io::Error::other)
                .and_then(|bytes| library::save(&path.script, &bytes));
            self.dirty = result.is_err();
        }
        !self.dirty
    }

    fn sync_input(&mut self, cx: &mut Context<Self>) {
        if self.desk.is_some() {
            self.sync_note(cx);
            return;
        }
        if let Some(edit) = &self.edit {
            let text = edit.input.read(cx).value();
            if self.cues[edit.index].text != text.as_str() {
                self.cues[edit.index].text = text.to_string();
                self.dirty = true;
                self.message.clear();
            }
        }
        self.save();
        cx.notify();
    }

    fn finish(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.sync_input(cx);
        if self.dirty {
            return false;
        }
        if let Some(edit) = self.edit.take()
            && self.cues[edit.index].text.trim().is_empty()
        {
            self.cues.remove(edit.index);
            self.dirty = true;
            self.save();
        }
        window.focus(&self.focus);
        !self.dirty
    }

    fn edit_at(&mut self, mut index: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        if self.duration == 0 {
            return;
        }
        self.pause();
        if let Some(edit) = &self.edit {
            if Some(edit.index) == index {
                window.focus(&edit.input.focus_handle(cx));
                return;
            }
            if self.cues[edit.index].text.trim().is_empty() {
                index = index.map(|i| if i > edit.index { i - 1 } else { i });
            }
        }
        if !self.finish(window, cx) {
            return;
        }
        let index = index.unwrap_or_else(|| {
            let i = self.cues.partition_point(|cue| cue.ms <= self.position);
            self.cues.insert(
                i,
                Cue {
                    ms: self.position,
                    text: String::new(),
                },
            );
            i
        });
        let cue = &self.cues[index];
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .multi_line(true)
                .rows(4)
                .placeholder("이 장면의 대사를 입력하세요…")
                .default_value(cue.text.clone())
        });
        let changes = cx.subscribe(&input, |s, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                s.sync_input(cx);
            }
        });
        window.focus(&input.focus_handle(cx));
        self.edit = Some(Editing {
            index,
            input,
            _changes: changes,
        });
        self.scroll.scroll_to_item(index);
        self.message.clear();
        cx.notify();
    }

    fn commit_or_stamp(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.edit.is_none() {
            self.edit_at(None, window, cx);
        } else if self.finish(window, cx) && self.prefs.playback.resume && !self.playing {
            self.toggle(cx);
        }
    }

    fn remove(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_input(cx);
        if let Some(edit) = self.edit.take() {
            let removed = self.cues.remove(edit.index);
            if !removed.text.trim().is_empty() {
                self.undo_delete = Some(removed);
            }
            self.dirty = true;
            self.save();
            window.focus(&self.focus);
        }
    }

    fn undo_remove(&mut self, cx: &mut Context<Self>) {
        if let Some(cue) = self.undo_delete.take() {
            let i = self.cues.partition_point(|c| c.ms <= cue.ms);
            self.cues.insert(i, cue);
            self.dirty = true;
            self.save();
            self.scroll.scroll_to_item(i);
            cx.notify();
        }
    }

    fn pause(&mut self) {
        if let Some(p) = &self.player {
            p.rate(0.);
            self.position = p.position();
            self.playing = false;
        }
    }

    fn toggle(&mut self, cx: &mut Context<Self>) {
        if let Some(p) = &self.player
            && self.duration > 0
        {
            if p.playing() {
                self.pause()
            } else {
                if p.position() >= self.duration.saturating_sub(1) {
                    p.seek(0);
                }
                p.rate(self.speed);
                self.playing = true;
            }
            cx.notify();
        }
    }

    fn seek(&mut self, ms: u64, cx: &mut Context<Self>) {
        if let Some(p) = &self.player
            && self.duration > 0
        {
            self.position = ms.min(self.duration);
            p.seek(self.position);
            if self.edit.is_none()
                && let Some(i) = self.active()
            {
                self.scroll.scroll_to_item(i);
            }
            cx.notify();
        }
    }

    fn scrub(&mut self, x: Pixels, cx: &mut Context<Self>) {
        let bounds = self.track.get();
        if bounds.size.width > px(0.) {
            let fraction = ((x - bounds.origin.x) / bounds.size.width).clamp(0., 1.);
            self.seek((fraction as f64 * self.duration as f64) as u64, cx);
        }
    }

    fn shortcut(&mut self, event: &KeystrokeEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        let cmd = if cfg!(windows) {
            key.modifiers.control
        } else {
            key.modifiers.platform
        };
        use settings::Hotkey::*;
        if self.settings.is_some() {
            if let Some(binding) = self.recording {
                self.capture_binding(binding, key, cx);
                cx.stop_propagation();
                window.prevent_default();
                return;
            }
            if key.key == "escape" || (cmd && key.key == ",") {
                self.close_settings(window, cx);
                cx.stop_propagation();
                window.prevent_default();
            }
            return;
        }
        if cmd && key.key == "," {
            self.open_settings(settings::Tab::General, window, cx);
            cx.stop_propagation();
            window.prevent_default();
            return;
        }
        let action = settings::Hotkey::chord(key).and_then(|key| self.prefs.action(&key));
        if self.desk.is_some() {
            if (key.key == "v" && cmd && !key.modifiers.shift && self.paste_image(window, cx))
                || self.live_key(key, window, cx)
            {
                cx.stop_propagation();
                window.prevent_default();
                return;
            }
            match key.key.as_str() {
                _ if action == Some(Assistant) && platform::AI => self.toggle_companion(window, cx),
                _ if action == Some(Focus) => self.toggle_focus_mode(cx),
                "enter"
                    if self
                        .desk
                        .as_ref()
                        .and_then(|d| d.board.as_ref())
                        .and_then(|b| b.editing.as_ref())
                        .is_some_and(|(_, field)| field.focus_handle(cx).is_focused(window)) =>
                {
                    self.apply_date(window, cx)
                }
                "escape"
                    if self
                        .desk
                        .as_ref()
                        .is_some_and(|d| d.board.is_some() && !d.adding_folder) =>
                {
                    if let Some(b) = self.desk.as_mut().and_then(|d| d.board.as_mut())
                        && b.editing.take().is_some()
                    {
                        cx.notify()
                    } else {
                        self.browse(notes::Scope::All, window, cx)
                    }
                }
                "escape" if self.desk.as_ref().is_some_and(|d| d.adding_folder) => {
                    self.toggle_folder_input(window, cx)
                }
                "escape" if self.desk.as_ref().is_some_and(|d| d.focused) => {
                    self.toggle_focus_mode(cx)
                }
                _ if action == Some(Search) => {
                    if self.desk.as_ref().is_some_and(|d| d.board.is_some()) {
                        self.browse(notes::Scope::All, window, cx);
                    }
                    if let Some(d) = &mut self.desk {
                        d.focused = false;
                        cx.notify();
                        d.search.update(cx, |v, cx| v.focus(window, cx))
                    }
                }
                "n" if cmd && key.modifiers.shift => self.new_child(window, cx),
                "n" if cmd => self.new_note(window, cx),
                "o" if cmd => self.choose(false, window, cx),
                "s" if cmd => {
                    self.sync_note(cx);
                }
                "e" if cmd => self.export_note(cx),
                _ => return,
            }
            cx.stop_propagation();
            window.prevent_default();
            return;
        }
        let plain = !key.modifiers.modified() && self.edit.is_none();
        match key.key.as_str() {
            "escape" if self.assistant.as_ref().is_some_and(|p| p.job.is_some()) => {
                self.cancel_ai(cx)
            }
            "escape"
                if self
                    .assistant
                    .as_ref()
                    .is_some_and(|p| !matches!(p.page, automation::Page::Scene)) =>
            {
                self.ai_page(automation::Page::Scene, window, cx)
            }
            "n" if cmd => self.new_note(window, cx),
            _ if action == Some(Assistant) && platform::AI && self.duration > 0 => {
                self.toggle_assistant(window, cx)
            }
            "escape" if self.assistant.is_some() => {
                use assistant::Picker;
                match self.assistant.as_ref().map(|p| &p.picker) {
                    Some(Picker::Form { .. }) => self.show_picker(Picker::List, window, cx),
                    Some(Picker::List) => self.show_picker(Picker::Closed, window, cx),
                    _ => self.close_assistant(window, cx),
                }
            }
            "o" if cmd => self.choose(false, window, cx),
            "e" if cmd => self.export(cx),
            _ if action == Some(Play) => self.toggle(cx),
            _ if self.assistant.is_some() && !matches!(action, Some(Back | Forward)) => {
                return;
            }
            "space" if plain => self.toggle(cx),
            _ if action == Some(Stamp) => self.commit_or_stamp(window, cx),
            "escape" if self.edit.is_some() => {
                self.finish(window, cx);
            }
            _ if action == Some(Back) || (plain && key.key == "left") => {
                self.seek(self.position.saturating_sub(self.prefs.playback.step()), cx)
            }
            _ if action == Some(Forward) || (plain && key.key == "right") => {
                self.seek(self.position + self.prefs.playback.step(), cx)
            }
            "z" if cmd && self.edit.is_none() => self.undo_remove(cx),
            "s" if cmd => self.sync_input(cx),
            _ => return,
        }
        cx.stop_propagation();
        window.prevent_default();
    }
}

fn main() {
    if platform::AI
        && std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--connect-codex"))
    {
        match setup::connect(true) {
            Ok(status) => println!("{status}"),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1)
            }
        }
        return;
    }
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--mcp")) {
        if let Err(e) = mcp::serve() {
            eprintln!("Ieorok MCP: {e}");
            std::process::exit(1);
        }
        return;
    }
    Application::new()
        .with_assets(ui::glyphs::Assets)
        .run(|cx| {
            gpui_component::init(cx);
            menu::install(cx);
            cx.on_window_closed(|cx| cx.quit()).detach();
            let bounds = Bounds::centered(None, size(px(1180.), px(730.)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(920.), px(550.))),
                    titlebar: Some(TitlebarOptions {
                        title: Some(
                            concat!("이어록  ·  노트와 영상  v", env!("CARGO_PKG_VERSION")).into(),
                        ),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                |window, cx| {
                    let view = cx.new(|cx| Studio::new(window, cx));
                    menu::connect(&view, window, cx);
                    #[cfg(any(test, windows))]
                    {
                        let updates = view.downgrade();
                        window
                            .spawn(cx, async move |cx| {
                                Timer::after(Duration::from_secs(8)).await;
                                loop {
                                    if updates
                                        .update_in(cx, |s, w, cx| s.check_windows(false, w, cx))
                                        .is_err()
                                    {
                                        break;
                                    }
                                    Timer::after(Duration::from_secs(3600)).await;
                                }
                            })
                            .detach();
                    }
                    // Dispatch transport controls before the text editor handles Cmd+Enter.
                    let shortcuts = view.downgrade();
                    cx.intercept_keystrokes(move |event, window, cx| {
                        _ = shortcuts.update(cx, |s, cx| s.shortcut(event, window, cx));
                    })
                    .detach();
                    let weak = view.downgrade();
                    window.on_window_should_close(cx, move |_, cx| {
                        weak.update(cx, |s, cx| {
                            s.sync_input(cx);
                            !s.dirty
                        })
                        .unwrap_or(true)
                    });
                    let weak = view.downgrade();
                    cx.on_action(move |_: &Quit, cx| {
                        if weak
                            .update(cx, |s, cx| {
                                s.sync_input(cx);
                                !s.dirty
                            })
                            .unwrap_or(true)
                        {
                            cx.quit();
                        }
                    });
                    cx.new(|cx| Root::new(view, window, cx))
                },
            )
            .unwrap();
            cx.activate(true);
        });
}
