use super::*;
use gpui_component::input;

actions!(
    ieorok,
    [
        Preferences,
        NewNote,
        NewChild,
        OpenVideo,
        SaveNow,
        ExportText,
        Backup,
        RevealLibrary,
        HelpKeys,
        Guide,
        Changes,
        ShowNotes
    ]
);

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn ieorok_start_updates();
    fn ieorok_update_blocked(blocked: bool);
}

pub fn install(cx: &mut App) {
    use crate::platform::shortcut;
    cx.bind_keys([
        KeyBinding::new(shortcut("cmd-q", "ctrl-q"), Quit, None),
        KeyBinding::new(shortcut("cmd-shift-n", "ctrl-shift-n"), NewChild, None),
        KeyBinding::new(shortcut("cmd-n", "ctrl-n"), NewNote, None),
        KeyBinding::new(shortcut("cmd-o", "ctrl-o"), OpenVideo, None),
        KeyBinding::new(shortcut("cmd-s", "ctrl-s"), SaveNow, None),
        KeyBinding::new(shortcut("cmd-e", "ctrl-e"), ExportText, None),
        KeyBinding::new(shortcut("cmd-shift-b", "ctrl-shift-b"), Backup, None),
        KeyBinding::new(shortcut("cmd-1", "ctrl-1"), ShowNotes, None),
        KeyBinding::new(shortcut("cmd-/", "ctrl-/"), HelpKeys, None),
    ]);
    cx.set_menus(vec![
        Menu {
            name: "이어록".into(),
            items: vec![
                MenuItem::action("설정…", Preferences),
                MenuItem::Separator,
                MenuItem::action("이어록 종료", Quit),
            ],
        },
        Menu {
            name: "파일".into(),
            items: vec![
                MenuItem::action("새 노트", NewNote),
                MenuItem::action("하위 노트 추가", NewChild),
                MenuItem::action("영상 열기…", OpenVideo),
                MenuItem::action("노트 목록 보기", ShowNotes),
                MenuItem::Separator,
                MenuItem::action("저장", SaveNow),
                MenuItem::action("Markdown 내보내기…", ExportText),
                MenuItem::Separator,
                MenuItem::action("보관함 백업…", Backup),
                MenuItem::action("보관함 위치 보기", RevealLibrary),
            ],
        },
        Menu {
            name: "편집".into(),
            items: vec![
                MenuItem::os_action("실행 취소", input::Undo, OsAction::Undo),
                MenuItem::os_action("다시 실행", input::Redo, OsAction::Redo),
                MenuItem::Separator,
                MenuItem::os_action("잘라내기", input::Cut, OsAction::Cut),
                MenuItem::os_action("복사", input::Copy, OsAction::Copy),
                MenuItem::os_action("붙여넣기", input::Paste, OsAction::Paste),
                MenuItem::os_action("모두 선택", input::SelectAll, OsAction::SelectAll),
            ],
        },
        Menu {
            name: "도움말".into(),
            items: vec![
                MenuItem::action("키보드 단축키", HelpKeys),
                MenuItem::action("이어록 사용 설명서", Guide),
                MenuItem::action("버전별 변경 사항", Changes),
            ],
        },
    ]);
    cx.on_action(|_: &Guide, cx| {
        cx.open_url("https://github.com/codingpalette/Ieorok/blob/main/README.md")
    });
    cx.on_action(|_: &Changes, cx| cx.open_url("https://github.com/codingpalette/Ieorok/releases"));
    cx.on_action(|_: &RevealLibrary, cx| cx.reveal_path(&folder().join(library::DB)));
    // GPUI owns the application menu. Insert native items only after it has been set.
    #[cfg(target_os = "macos")]
    unsafe {
        ieorok_start_updates()
    };
}

// Native menu selection can arrive while GPUI has no active window (e.g. Stage Manager).
// Route to the single editor window after the current dispatch has finished.
fn bind<A: Action>(
    cx: &mut App,
    target: &Entity<Studio>,
    window: &Window,
    run: fn(&mut Studio, &mut Window, &mut Context<Studio>),
) {
    let handle = window.window_handle();
    let weak = target.downgrade();
    cx.on_action(move |_: &A, cx| {
        let weak = weak.clone();
        cx.defer(move |cx| {
            _ = handle.update(cx, |_, w, cx| {
                _ = weak.update(cx, |s, cx| {
                    if s.settings.is_none() {
                        run(s, w, cx)
                    }
                });
            });
        });
    });
}

pub fn connect(view: &Entity<Studio>, w: &Window, cx: &mut App) {
    bind::<Preferences>(cx, view, w, |s, w, cx| {
        s.open_settings(settings::Tab::General, w, cx)
    });
    bind::<NewChild>(cx, view, w, Studio::new_child);
    bind::<NewNote>(cx, view, w, Studio::new_note);
    bind::<OpenVideo>(cx, view, w, |s, w, cx| s.choose(false, w, cx));
    bind::<ShowNotes>(cx, view, w, Studio::notebook);
    bind::<SaveNow>(cx, view, w, |s, _, cx| s.sync_input(cx));
    bind::<ExportText>(cx, view, w, |s, _, cx| {
        if s.desk.is_some() {
            s.export_note(cx)
        } else {
            s.export(cx)
        }
    });
    bind::<Backup>(cx, view, w, Studio::backup);
    bind::<HelpKeys>(cx, view, w, |_, w, cx| {
        let keys = concat!(
            "⇧ ⌘ N   하위 노트 추가     ⇧ ⌘ F   집중 모드\n⌘ N   새 노트     ⌘ 1   노트 목록     ⌘ F   노트 검색\n",
            "⌘ O   영상 열기     ⌘ K   재생 및 정지\n",
            "⌘ Return   대사 입력 및 확정\n",
            "⌘ ⌥ ← / →   3초 이동     ⌘ J   AI 열기\n",
            "⌘ S   저장     ⌘ E   Markdown 내보내기\n",
            "⇧ ⌘ B   보관함 백업     ⌘ /   단축키 보기",
        );
        _ = w.prompt(
            PromptLevel::Info,
            "이어록 단축키",
           Some(crate::platform::shortcut(keys,"Ctrl+Shift+N   하위 노트 추가     Ctrl+Shift+F   집중 모드\nCtrl+N   새 노트     Ctrl+F   검색\nCtrl+O   영상 열기     Ctrl+1   노트 목록\nCtrl+K   재생 및 정지     Ctrl+Enter   대사 입력 및 확정\nCtrl+Alt+← / →   3초 이동\nCtrl+J   AI 열기\nCtrl+S   저장     Ctrl+E   Markdown 내보내기\nCtrl+Shift+B   보관함 백업     Ctrl+/   단축키 보기")),
            &["확인"],
            cx,
        );
    });
    #[cfg(target_os = "macos")]
    cx.observe(view, |studio, cx| studio.read(cx).update_relaunch_guard())
        .detach();
}

impl Studio {
    #[cfg(target_os = "macos")]
    fn update_relaunch_guard(&self) {
        unsafe { ieorok_update_blocked(self.update_busy()) }
    }
    pub(crate) fn update_busy(&self) -> bool {
        self.dirty
            || self.assistant.as_ref().is_some_and(|a| a.job.is_some())
            || self
                .desk
                .as_ref()
                .and_then(|d| d.editor.as_ref())
                .and_then(|e| e.ai.as_ref())
                .is_some_and(|a| a.job.is_some())
    }

    pub fn backup(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.sync_input(cx);
        if self.dirty {
            _ = w.prompt(
                PromptLevel::Warning,
                "저장하지 못한 내용이 있어요",
                Some("저장 문제를 해결한 뒤 다시 백업하세요."),
                &["확인"],
                cx,
            );
            return;
        }
        let Some(home) = std::env::home_dir() else {
            return;
        };
        let answer = cx.prompt_for_new_path(&home, Some("이어록 보관함.sqlite3"));
        cx.spawn_in(w, async move |this, cx| {
            let Ok(Ok(Some(path))) = answer.await else { return };
            let result = cx.background_executor()
                .spawn(async move { library::backup(&folder(), &path) })
                .await;
            _ = this.update_in(cx, |_, w, cx| {
                let (level, title, detail) = match result {
                    Ok(()) => (
                        PromptLevel::Info,
                        "보관함을 백업했어요",
                        "노트와 대사, 초안, 참고 목록을 저장했어요. 원본 영상과 AI 설정은 따로 보관하세요.",
                    ),
                    Err(e) => (PromptLevel::Warning, "백업을 완료하지 못했어요", e),
                };
                _ = w.prompt(level, title, Some(detail), &["확인"], cx);
            });
        }).detach()
    }
}
