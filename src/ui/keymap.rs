use super::{desk::label, preferences::*, *};
use crate::settings::Hotkey;
impl Studio {
    pub fn capture_binding(&mut self, h: Hotkey, key: &Keystroke, cx: &mut Context<Self>) {
        if key.key == "escape" {
            self.recording = None;
            self.key_message.clear();
        } else if let Some(chord) = Hotkey::chord(key) {
            let mut prefs = self.prefs.clone();
            match prefs.assign(h, &chord) {
                Err(reason) => self.key_message = reason,
                Ok(()) => {
                    self.change_preferences(|p| p.bindings = prefs.bindings, cx);
                    self.recording = None;
                    self.key_message.clear();
                }
            }
        } else {
            self.key_message = platform::shortcut(
                "⌘ 키를 누른 채 조합을 입력하세요.",
                "Ctrl을 누른 채 조합을 입력하세요.",
            )
            .into();
        }
        cx.notify()
    }
    pub(super) fn keys_page(&self, cx: &mut Context<Self>) -> Div {
        let mut actions = card();
        for (i, h) in Hotkey::ALL.into_iter().enumerate() {
            let active = self.recording == Some(h);
            if i > 0 {
                actions = actions.child(divider())
            }
            let hint = if active {
                if self.key_message.is_empty() {
                    "키를 누르세요 · Esc로 취소"
                } else {
                    &self.key_message
                }
            } else {
                ""
            };
            actions =
                actions.child(
                    row()
                        .py_2()
                        .gap_2()
                        .child(column().flex_1().min_w_0().child(h.defaults().0).when(
                            active,
                            |r| {
                                r.child(
                                    label(hint.to_owned())
                                        .whitespace_normal()
                                        .text_color(tone(ACCENT)),
                                )
                            },
                        ))
                        .when(self.prefs.bindings.contains_key(&h), |r| {
                            r.child(
                                button("default-key", "복원", false)
                                    .id(("reset-key", i))
                                    .on_click(cx.listener(move |s, _, _, cx| {
                                        s.recording = None;
                                        s.change_preferences(
                                            |p| {
                                                p.bindings.remove(&h);
                                            },
                                            cx,
                                        )
                                    })),
                            )
                        })
                        .child(
                            button("change-key", "", active)
                                .id(("record-key", i))
                                .min_w(px(114.))
                                .child(if active {
                                    "취소".to_owned()
                                } else {
                                    self.prefs.display_key(h)
                                })
                                .on_click(cx.listener(move |s, _, w, cx| {
                                    w.focus(&s.focus);
                                    s.key_message.clear();
                                    s.recording = if active { None } else { Some(h) };
                                    cx.notify()
                                })),
                        ),
                );
        }
        let mut fixed = card().py_2();
        for (name, mac, win) in [
            ("설정", "⌘ ,", "Ctrl+,"),
            ("단축키 보기", "⌘ /", "Ctrl+/"),
            ("새 노트", "⌘ N", "Ctrl+N"),
            ("하위 노트", "⌘ ⇧ N", "Ctrl+Shift+N"),
            ("노트 목록", "⌘ 1", "Ctrl+1"),
            ("영상 열기", "⌘ O", "Ctrl+O"),
            ("저장", "⌘ S", "Ctrl+S"),
            ("Markdown 내보내기", "⌘ E", "Ctrl+E"),
            ("보관함 백업", "⌘ ⇧ B", "Ctrl+Shift+B"),
        ] {
            fixed = fixed.child(
                row()
                    .py_2()
                    .justify_between()
                    .child(name)
                    .child(key(platform::shortcut(mac, win))),
            )
        }
        column().gap_3().flex_shrink_0()
            .child(label(platform::shortcut("버튼을 누른 뒤 ⌘와 영문자·Enter·좌우 방향키를 조합하세요. ⇧와 ⌥도 함께 쓸 수 있어요.","버튼을 누른 뒤 Ctrl과 영문자·Enter·좌우 방향키를 조합하세요. Shift와 Alt도 함께 쓸 수 있어요.")).whitespace_normal())
            .child(actions)
            .when(!self.prefs.bindings.is_empty(),|r|r.child(row().justify_end().child(button("reset-all-keys","모든 단축키 복원",false)
                .on_click(cx.listener(|s,_,_,cx|{s.recording=None;s.change_preferences(|p|p.bindings.clear(),cx)})))))
            .child(label("고정 단축키")).child(fixed)
    }
}
