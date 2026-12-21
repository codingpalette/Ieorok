use super::desk::label;
use super::*;
use crate::settings::Tab;

#[cfg(target_os = "macos")]
fn updates(action: i32) -> i32 {
    unsafe extern "C" {
        fn ieorok_update_settings(action: i32) -> i32;
    }
    unsafe { ieorok_update_settings(action) }
}

pub(super) fn card() -> Div {
    column()
        .w_full()
        .flex_shrink_0()
        .rounded(px(12.))
        .bg(tone(PAPER))
        .px_4()
}
pub(super) fn entry(title: impl Into<SharedString>, hint: impl Into<SharedString>) -> Div {
    row().gap_3().py_4().flex_shrink_0().child(
        column()
            .flex_1()
            .min_w_0()
            .gap_1()
            .child(bold().child(title.into()))
            .child(label(hint).whitespace_normal()),
    )
}
pub(super) fn divider() -> Div {
    div().h(px(1.)).flex_shrink_0().bg(tone(BORDER))
}
pub(super) fn switch(id: &'static str, on: bool) -> Stateful<Div> {
    row()
        .id(id)
        .cursor_pointer()
        .w(px(38.))
        .h(px(22.))
        .rounded_full()
        .p(px(3.))
        .flex_shrink_0()
        .bg(tone(if on { FILL } else { 0xa2a8b7 }))
        .when(on, |d| d.justify_end())
        .child(div().size(px(16.)).rounded_full().bg(tone(0xffffff)))
}
impl Tab {
    fn pages() -> Vec<(Tab, &'static str, Icon)> {
        vec![
            (Self::General, "일반", icon(IconName::Settings2)),
            (Self::Editor, "편집기", icon(IconName::ALargeSmall)),
            (Self::Appearance, "외형", icon(IconName::Palette)),
            (Self::Sync, "보관함 및 동기화", icon(IconName::Folder)),
            (Self::Backup, "백업", icon(IconName::ArrowDown)),
            (Self::Video, "영상", glyphs::glyph(glyphs::FILM)),
            (Self::Ai, "AI 연결", icon(IconName::Bot)),
            (Self::Keys, "단축키", icon(IconName::SquareTerminal)),
            (Self::Mcp, "MCP 연결", glyphs::glyph(glyphs::PLUG)),
        ]
    }
}
impl Studio {
    pub fn open_settings(&mut self, tab: Tab, w: &mut Window, cx: &mut Context<Self>) {
        if !tab.available(self.desk.is_some()) {
            return;
        }
        if self.settings.is_none() {
            self.before_settings = w.focused(cx);
            let field = cx.new(|cx| InputState::new(w, cx).placeholder("설정 검색…"));
            let sub = cx.subscribe(&field, |s, field, ev, cx| {
                if !matches!(ev, InputEvent::Change) {
                    return;
                }
                let q = field.read(cx).value();
                let first = Tab::pages()
                    .into_iter()
                    .map(|item| item.0)
                    .find(|page| page.available(s.desk.is_some()) && page.matches(&q));
                if let Some(tab) = first
                    && !s.settings.is_some_and(|t| t.matches(&q))
                {
                    s.settings = Some(tab);
                }
                s.cloud.history = None;
                s.cloud.panel = first.is_some() && s.settings == Some(Tab::Sync);
                s.recording = None;
                s.key_message.clear();
                cx.notify()
            });
            self.settings_search = Some((field, sub));
            self.pause();
        }
        w.focus(&self.focus);
        if tab != Tab::Ai {
            self.hook_fields = None;
        }
        self.recording = None;
        self.key_message.clear();
        self.settings = Some(tab);
        self.cloud.panel = tab == Tab::Sync;
        self.cloud.history = None;
        cx.notify()
    }
    pub fn close_settings(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.hook_fields = None;
        self.settings_search = None;
        self.recording = None;
        self.key_message.clear();
        self.settings = None;
        self.cloud.panel = false;
        self.cloud.history = None;
        w.focus(
            &self
                .before_settings
                .take()
                .unwrap_or_else(|| self.focus.clone()),
        );
        cx.notify()
    }
    pub(super) fn change_preferences(
        &mut self,
        change: impl FnOnce(&mut crate::settings::Preferences),
        cx: &mut Context<Self>,
    ) {
        let mut next = self.prefs.clone();
        change(&mut next);
        next.editor.normalize();
        next.playback.normalize();
        match crate::settings::Preferences::load(&folder()).and_then(|_| next.save(&folder())) {
            Ok(()) => {
                self.prefs = next;
                self.pref_error.clear();
            }
            Err(msg) => self.pref_error = msg,
        }
        cx.notify()
    }
    pub(super) fn settings_button(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        tool(
            "preferences",
            platform::shortcut("설정  ⌘ ,", "설정  Ctrl+,"),
            icon(IconName::Settings).size(px(18.)),
        )
        .on_click(cx.listener(|s, _, w, cx| s.open_settings(Tab::General, w, cx)))
    }
    pub(super) fn settings_modal(&self, tab: Tab, w: &Window, cx: &mut Context<Self>) -> Div {
        let mut rail = column()
            .w(px(206.))
            .h_full()
            .flex_shrink_0()
            .bg(tone(RAIL))
            .rounded_l(px(16.))
            .p_3()
            .gap_1()
            .child(
                row()
                    .gap_2()
                    .px_2()
                    .py_3()
                    .child(logo())
                    .child(bold().text_size(px(17.)).child("설정")),
            );
        let mut query = String::new();
        if let Some((field, _)) = &self.settings_search {
            query = field.read(cx).value().to_string();
            rail = rail.child(div().mb_2().child(Input::new(field).cleanable(true)));
        }
        let mut links = column()
            .id("settings-pages")
            .overflow_y_scroll()
            .gap_1()
            .min_h_0()
            .flex_1();
        let mut heading = "";
        for (i, (page, title, image)) in Tab::pages().into_iter().enumerate() {
            if !page.available(self.desk.is_some()) || !page.matches(&query) {
                continue;
            }
            if page == tab {
                heading = title
            }
            links = links.child(
                row()
                    .flex_shrink_0()
                    .id(("settings-tab", i))
                    .cursor_pointer()
                    .gap_2()
                    .px_3()
                    .h(px(36.))
                    .rounded(px(7.))
                    .when(page == tab, |d| {
                        d.bg(tone(SELECTED))
                            .text_color(tone(ACCENT))
                            .font_weight(FontWeight::SEMIBOLD)
                    })
                    .when(page != tab, |d| {
                        d.text_color(tone(DIM)).hover(|r| r.bg(tone(HOVER)))
                    })
                    .child(image)
                    .child(title)
                    .on_click(cx.listener(move |s, _, w, cx| s.open_settings(page, w, cx))),
            )
        }
        rail = rail
            .child(links)
            .child(label(concat!("이어록  v", env!("CARGO_PKG_VERSION"))).p_2());
        let content = if heading.is_empty() {
            heading = "설정 검색";
            column()
                .pt_5()
                .gap_2()
                .child(bold().child("일치하는 설정이 없어요."))
                .child(label("다른 검색어를 입력하거나 검색을 지워 주세요."))
        } else {
            match tab {
                Tab::General => self.general_page(cx),
                Tab::Keys => self.keys_page(cx),
                Tab::Editor => self.editor_page(cx),
                Tab::Appearance => self.appearance_page(cx),
                Tab::Sync => self.cloud_content(cx),
                Tab::Backup => self.backup_page(cx),
                Tab::Video => self.video_page(cx),
                Tab::Ai => self.ai_settings(cx),
                Tab::Mcp => self.mcp_page(cx),
            }
        };
        let bounds = w.viewport_size();
        let body = column()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(
                row()
                    .justify_between()
                    .px_6()
                    .py_4()
                    .flex_shrink_0()
                    .child(bold().text_size(px(20.)).child(heading))
                    .child(
                        tool("close-settings", "닫기  Esc", icon(IconName::Close))
                            .on_click(cx.listener(|s, _, w, cx| s.close_settings(w, cx))),
                    ),
            )
            .child(
                column()
                    .id(("settings-scroll", tab as usize))
                    .overflow_y_scroll()
                    .flex_1()
                    .min_h_0()
                    .gap_3()
                    .px_6()
                    .pb_6()
                    .when(!self.pref_error.is_empty(), |d| {
                        d.child(label(self.pref_error.clone()).text_color(tone(DANGER)))
                    })
                    .child(content),
            );
        row()
            .absolute()
            .inset_0()
            .justify_center()
            .bg(rgba(0x11182752))
            .occlude()
            .child(
                row()
                    .w((bounds.width - px(48.)).min(px(900.)))
                    .h((bounds.height - px(52.)).min(px(650.)))
                    .bg(tone(SURFACE))
                    .rounded(px(16.))
                    .shadow_lg()
                    .overflow_hidden()
                    .child(rail)
                    .child(body),
            )
    }
    fn general_page(&self, cx: &mut Context<Self>) -> Div {
        let version = entry("이어록", concat!("현재 버전  ", env!("CARGO_PKG_VERSION")));
        #[cfg(target_os = "macos")]
        let general = {
            let flags = updates(0);
            card()
                .child(
                    version.child(button("check-update", "업데이트 확인", false).on_click(
                        cx.listener(move |_, _, _, cx| {
                            if flags < 0 {
                                cx.open_url(
                                    "https://github.com/codingpalette/Ieorok/releases/latest",
                                );
                            } else {
                                updates(1);
                            }
                        }),
                    )),
                )
                .when(flags >= 0, |r| {
                    r.child(divider()).child(
                        entry("자동 업데이트 확인", "하루 한 번 새 버전을 확인합니다.").child(
                            switch("checks", flags & 1 != 0).on_click(cx.listener(
                                |_, _, _, cx| {
                                    updates(2);
                                    cx.notify()
                                },
                            )),
                        ),
                    )
                })
                .when(flags >= 0 && flags & 1 != 0, |r| {
                    r.child(divider()).child(
                        entry(
                            "자동 다운로드",
                            "업데이트를 받아 앱을 종료할 때 설치합니다.",
                        )
                        .child(switch("install", flags & 2 != 0).on_click(
                            cx.listener(|_, _, _, cx| {
                                updates(3);
                                cx.notify()
                            }),
                        )),
                    )
                })
        };
        #[cfg(windows)]
        let general = card()
            .child(
                version.child(
                    button(
                        "check-update",
                        if self.checking {
                            "확인 중…"
                        } else {
                            "업데이트 확인"
                        },
                        false,
                    )
                    .on_click(cx.listener(|s, _, w, cx| s.check_windows(true, w, cx))),
                ),
            )
            .child(divider())
            .child(
                entry("자동 업데이트 확인", "하루 한 번 새 버전을 확인합니다.").child(
                    switch("checks", self.prefs.check_updates).on_click(cx.listener(
                        |s, _, _, cx| {
                            s.change_preferences(|p| p.check_updates = !p.check_updates, cx)
                        },
                    )),
                ),
            );
        column().flex_shrink_0().gap_4().child(general).child(
            card()
                .child(
                    entry("도움말", "기능별 사용법과 설정 방법을 확인하세요.").child(
                        button("open-guide", "사용 설명서", false).on_click(|_, _, cx| {
                            cx.open_url(
                                "https://github.com/codingpalette/Ieorok/blob/main/README.md",
                            )
                        }),
                    ),
                )
                .child(divider())
                .child(
                    entry("변경 이력", "버전별 새 기능과 수정 사항을 확인하세요.").child(
                        button("releases", "릴리스 보기", false).on_click(|_, _, cx| {
                            cx.open_url("https://github.com/codingpalette/Ieorok/releases")
                        }),
                    ),
                ),
        )
    }
    fn mcp_page(&self, cx: &mut Context<Self>) -> Div {
        let Some(d) = &self.desk else { return column() };
        let active = self.sharing.is_some();
        column().gap_3().flex_shrink_0().child(card()
            .child(entry("로컬 MCP 공유","같은 사용자로 실행된 앱이 휴지통을 제외한 모든 노트를 읽을 수 있습니다. 영상으로 전환하면 공유가 끝납니다.")
                .child(switch("share-toggle",active).on_click(cx.listener(|s,_,w,cx|s.toggle_share(w,cx)))))
            .when(active,|r|r.child(divider()).child(entry("생성 및 수정 허용","연결한 앱이 노트를 변경할 수 있습니다.")
                .child(switch("write-toggle",d.writable).on_click(cx.listener(|s,_,_,cx|{if let Some(d)=&mut s.desk{d.writable=!d.writable;cx.notify()}})))))
            .child(divider()).child(entry("Codex","이 기기의 Codex에 이어록을 연결합니다.")
                .child(button("register-notes","자동 등록",false).on_click(cx.listener(|s,_,_,cx|s.codex_setup(true,cx))))
                .child(button("check-notes","등록 확인",false).on_click(cx.listener(|s,_,_,cx|s.codex_setup(false,cx))))))
            .child(label(self.setup_report.clone()).whitespace_normal()).child(label(d.error.clone()).text_color(tone(DANGER)))
    }
}
