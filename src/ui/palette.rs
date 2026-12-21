use super::*;
use super::{desk::label, preferences::*};
use crate::settings::{Accent, Mode};

// GPUI renders the single editor and its deferred children on the main thread.
thread_local! {static PALETTE: Cell<(bool,Accent)> = const {Cell::new((false,Accent::Indigo))};}
pub(super) const SURFACE: u32 = 0x1000000;
pub(super) const FILL: u32 = 0x1000001;
impl Accent {
    fn colors(self) -> (u32, u32, u32, u32, u32, u32) {
        match self {
            Self::Indigo => (0x414fc5, 0xb0baff, 0xeef1ff, 0xe1e6ff, 0x272d4a, 0x343e68),
            Self::Ocean => (0x12659b, 0x83caff, 0xe9f6ff, 0xd7edff, 0x1a3346, 0x204661),
            Self::Jade => (0x08725e, 0x72dec3, 0xe6f8f4, 0xccf0e7, 0x163832, 0x224a41),
            Self::Plum => (0x8050ac, 0xd9b0ff, 0xf7edff, 0xefdeff, 0x382844, 0x49315e),
        }
    }
}
pub(super) fn tone(role: u32) -> Rgba {
    let (dark, accent) = PALETTE.get();
    let (fill, bright, pale, selected, deep, current) = accent.colors();
    rgb(match role {
        SURFACE => {
            if dark {
                0x1c1e25
            } else {
                WHITE
            }
        }
        FILL => fill,
        ACCENT | ACCENT_BORDER | 0x6475e0 => {
            if dark {
                bright
            } else {
                fill
            }
        }
        ACCENT_HOVER => fill - 0x070707,
        ACCENT_ON_DARK => bright,
        PALE | 0xe9edfc => {
            if dark {
                deep
            } else {
                pale
            }
        }
        SELECTED => {
            if dark {
                current
            } else {
                selected
            }
        }
        _ if !dark => role,
        INK => 0xf1f2f7,
        DIM => 0xc8cbd7,
        MUTED => 0xa9afc2,
        PAPER => 0x23262f,
        RAIL => 0x16181e,
        BORDER | 0xedeff5 => 0x383d4b,
        HOVER => 0x343844,
        SUBTLE => 0x2e323d,
        DANGER => 0xff919c,
        0xe5f8f0 => 0x1d3b34,
        0x137454 => 0x82dabc,
        _ => role,
    })
}

impl Studio {
    pub fn apply_appearance(&self, w: &mut Window, cx: &mut Context<Self>) {
        let dark = self
            .prefs
            .mode
            .dark(ThemeMode::from(w.appearance()).is_dark());
        PALETTE.set((dark, self.prefs.accent));
        Theme::change(
            if dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            },
            Some(w),
            cx,
        );
        super::apply_theme(cx);
        cx.notify()
    }
    pub(super) fn appearance_page(&self, cx: &mut Context<Self>) -> Div {
        let mut modes = row().gap_2();
        for (i, (mode, name, glyph)) in [
            (Mode::Light, "라이트", IconName::Sun),
            (Mode::Dark, "다크", IconName::Moon),
            (Mode::System, "시스템", IconName::Frame),
        ]
        .into_iter()
        .enumerate()
        {
            modes = modes.child(
                button("mode", "", self.prefs.mode == mode)
                    .id(("mode", i))
                    .child(icon(glyph))
                    .child(name)
                    .on_click(cx.listener(move |s, _, w, cx| {
                        s.change_preferences(|p| p.mode = mode, cx);
                        s.apply_appearance(w, cx)
                    })),
            )
        }
        let mut accents = row().gap_2();
        for (i, (accent, name)) in [
            (Accent::Indigo, "인디고"),
            (Accent::Ocean, "블루"),
            (Accent::Jade, "제이드"),
            (Accent::Plum, "퍼플"),
        ]
        .into_iter()
        .enumerate()
        {
            accents = accents.child(
                row()
                    .id(("accent", i))
                    .justify_center()
                    .size(px(32.))
                    .rounded_full()
                    .cursor_pointer()
                    .border_2()
                    .border_color(if self.prefs.accent == accent {
                        tone(ACCENT)
                    } else {
                        tone(PAPER)
                    })
                    .tooltip(move |w, cx| gpui_component::tooltip::Tooltip::new(name).build(w, cx))
                    .child(
                        row()
                            .size(px(24.))
                            .justify_center()
                            .rounded_full()
                            .bg(rgb(accent.colors().0))
                            .when(self.prefs.accent == accent, |r| {
                                r.child(icon(IconName::Check).text_color(rgb(WHITE)))
                            }),
                    )
                    .on_click(cx.listener(move |s, _, w, cx| {
                        s.change_preferences(|p| p.accent = accent, cx);
                        s.apply_appearance(w, cx)
                    })),
            )
        }
        column()
            .gap_4()
            .flex_shrink_0()
            .child(
                card()
                    .child(
                        entry("화면 모드", "시스템을 선택하면 기기 설정에 맞춰 바뀝니다.")
                            .child(modes),
                    )
                    .child(divider())
                    .child(entry("강조 색상", "버튼과 선택한 항목에 적용합니다.").child(accents)),
            )
            .child(label("미리보기"))
            .child(
                row()
                    .h(px(128.))
                    .rounded(px(10.))
                    .overflow_hidden()
                    .border_1()
                    .border_color(tone(BORDER))
                    .child(
                        column()
                            .w(relative(0.35))
                            .h_full()
                            .bg(tone(RAIL))
                            .p_3()
                            .gap_2()
                            .child(
                                row()
                                    .gap_2()
                                    .rounded_md()
                                    .p_2()
                                    .bg(tone(SELECTED))
                                    .text_color(tone(ACCENT))
                                    .child(icon(IconName::Folder))
                                    .child("모든 노트"),
                            )
                            .child(label("영상 노트").px_2()),
                    )
                    .child(
                        column()
                            .p_4()
                            .gap_2()
                            .child(bold().text_size(px(19.)).child("오늘의 기록"))
                            .child(label("장면과 대사를 함께 정리해요."))
                            .child(div().text_color(tone(ACCENT)).child("#영상")),
                    ),
            )
    }
}
