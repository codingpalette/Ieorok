use super::*;
use crate::settings::Hotkey;
use gpui::prelude::FluentBuilder;
use gpui_component::{Icon, IconName, input::Input};
use script::stamp;
mod automation;
mod cloud;
mod companion;
mod desk;
pub mod glyphs;
mod keymap;
mod live;
pub(crate) mod media;
mod navigation;
mod palette;
mod preferences;
mod typography;
use palette::{FILL, SURFACE, tone};
mod tasks;
mod writer_panel;

const INK: u32 = 0x242632;
const DIM: u32 = 0x555966;
const MUTED: u32 = 0x626777;
const WHITE: u32 = 0xffffff;
const PAPER: u32 = 0xfafbfd;
const RAIL: u32 = 0xf2f4f8;
const BORDER: u32 = 0xe4e7ef;
const SUBTLE: u32 = 0xf4f5f9;
const HOVER: u32 = 0xe9ecf3;
const ACCENT: u32 = 0x414fc5;
const ACCENT_HOVER: u32 = 0x3240ac;
const ACCENT_BORDER: u32 = 0xa8b3f6;
const ACCENT_ON_DARK: u32 = 0x95a4ff;
const PALE: u32 = 0xeef1ff;
const SELECTED: u32 = 0xe1e6ff;
const DANGER: u32 = 0xb63445;
const PLAYER: u32 = 0x22242d;

pub fn apply_theme(cx: &mut App) {
    let theme = Theme::global_mut(cx);
    theme.primary = tone(FILL).into();
    theme.primary_foreground = rgb(WHITE).into();
    theme.primary_hover = tone(ACCENT_HOVER).into();
    theme.primary_active = tone(ACCENT_HOVER).into();
    theme.link = tone(ACCENT).into();
    theme.link_hover = tone(ACCENT_HOVER).into();
    theme.link_active = tone(ACCENT_HOVER).into();
    theme.accent = tone(PALE).into();
    theme.accent_foreground = tone(ACCENT).into();
    theme.list_active = tone(SELECTED).into();
    theme.list_hover = tone(PALE).into();
    theme.list_active_border = tone(ACCENT_BORDER).into();
    theme.caret = tone(ACCENT).into();
    theme.ring = tone(ACCENT).into();
    theme.foreground = tone(INK).into();
    theme.muted_foreground = tone(MUTED).into();
    theme.input = tone(BORDER).into();
    theme.selection = Hsla::from(tone(ACCENT)).opacity(0.25);
    theme.background = tone(SURFACE).into();
    theme.shadow = false;
}

fn tool(id: &'static str, label: impl Into<SharedString>, glyph: Icon) -> Stateful<Div> {
    let label = label.into();
    row()
        .id(id)
        .size(px(30.))
        .flex_shrink_0()
        .justify_center()
        .rounded(px(6.))
        .text_color(tone(DIM))
        .cursor_pointer()
        .hover(|d| d.bg(tone(HOVER)).text_color(tone(INK)))
        .tooltip(move |w, cx| gpui_component::tooltip::Tooltip::new(label.clone()).build(w, cx))
        .child(glyph)
}

fn row() -> Div {
    div().flex().items_center()
}
fn column() -> Div {
    div().flex().flex_col()
}
fn bold() -> Div {
    div().font_weight(FontWeight::SEMIBOLD)
}
fn time(ms: u64) -> Div {
    div()
        .font_family("Menlo")
        .text_size(px(13.))
        .child(stamp(ms))
}
fn icon(name: IconName) -> Icon {
    Icon::new(name).size(px(16.))
}
fn key(name: impl Into<SharedString>) -> Div {
    let name = name.into();
    row()
        .justify_center()
        .h(px(24.))
        .min_w(px(25.))
        .px_2()
        .bg(tone(SUBTLE))
        .border_1()
        .border_color(tone(BORDER))
        .rounded(px(5.))
        .text_size(px(12.))
        .text_color(tone(DIM))
        .child(name)
}

fn button(id: &'static str, label: &'static str, primary: bool) -> Stateful<Div> {
    row()
        .id(id)
        .justify_center()
        .gap_2()
        .h(px(32.))
        .px(px(11.))
        .rounded(px(7.))
        .cursor_pointer()
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .when(primary, |d| {
            d.bg(tone(FILL))
                .text_color(rgb(WHITE))
                .hover(|d| d.bg(tone(ACCENT_HOVER)))
        })
        .when(!primary, |d| {
            d.bg(tone(SUBTLE))
                .text_color(tone(DIM))
                .hover(|d| d.bg(tone(HOVER)).text_color(tone(INK)))
        })
        .when(!label.is_empty(), |d| d.child(label))
}

fn logo() -> Div {
    // Match the three bars and gradient of the launcher icon in src/icon.swift.
    row()
        .size(px(26.))
        .rounded(px(6.))
        .bg(linear_gradient(
            162.,
            linear_color_stop(tone(0x637dff), 0.),
            linear_color_stop(tone(0x3040cc), 1.),
        ))
        .justify_center()
        .gap(px(2.))
        .children(
            [8., 16., 11.]
                .into_iter()
                .map(|h| div().w(px(3.)).h(px(h)).rounded_full().bg(rgb(WHITE))),
        )
}

impl Studio {
    fn header(&self, cx: &mut Context<Self>) -> Div {
        let movie = self
            .movie
            .as_ref()
            .and_then(|p| p.path.file_name())
            .map(|s| s.to_string_lossy().into_owned());
        row()
            .h(px(54.))
            .flex_shrink_0()
            .border_b_1()
            .border_color(tone(BORDER))
            .px_4()
            .gap_2()
            .child(
                button("library", "", false)
                    .bg(tone(SURFACE))
                    .px_2()
                    .child(icon(IconName::ChevronLeft))
                    .child("노트")
                    .on_click(cx.listener(|s, _, w, cx| s.notebook(w, cx))),
            )
            .child(div().h(px(18.)).w(px(1.)).bg(tone(BORDER)).mx_1())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(tone(MUTED))
                    .child(movie.unwrap_or_else(|| "롱폼 대사 편집기".into())),
            )
            .child(self.settings_button(cx))
            .when(self.duration > 0 && platform::AI, |d| {
                d.child(
                    tool(
                        "mcp-status",
                        if self.sharing.is_some() {
                            "영상 공유 종료"
                        } else {
                            "MCP 연결"
                        },
                        glyphs::glyph(glyphs::PLUG),
                    )
                    .when(self.sharing.is_some(), |d| {
                        d.w_auto().px_2().gap_1().child("공유 중")
                    })
                    .when(self.sharing.is_some(), |d| {
                        d.text_color(tone(0x137454)).bg(tone(0xe5f8f0))
                    })
                    .on_click(cx.listener(|s, _, w, cx| {
                        if s.sharing.is_some() {
                            s.toggle_share(w, cx)
                        } else {
                            s.mcp_settings(w, cx)
                        }
                    })),
                )
            })
            .child(
                tool(
                    "open",
                    "영상 열기",
                    icon(IconName::FolderOpen).size(px(18.)),
                )
                .on_click(cx.listener(|s, _, w, cx| s.choose(false, w, cx))),
            )
            .when(self.duration > 0, |d| {
                d.child(
                    tool(
                        "import",
                        "대사 불러오기",
                        icon(IconName::ArrowDown).size(px(18.)),
                    )
                    .on_click(cx.listener(|s, _, w, cx| s.choose(true, w, cx))),
                )
            })
            .when(!self.cues.is_empty(), |d| {
                d.child(
                    tool(
                        "export",
                        "대사 내보내기",
                        icon(IconName::ArrowUp).size(px(18.)),
                    )
                    .on_click(cx.listener(|s, _, _, cx| s.export(cx))),
                )
            })
            .when(self.duration > 0 && platform::AI, |d| {
                d.child(
                    button("writer", "", false)
                        .bg(tone(PALE))
                        .text_color(tone(ACCENT))
                        .hover(|d| d.bg(tone(SELECTED)))
                        .child(if self.assistant.is_some() {
                            glyphs::glyph(glyphs::NOTES)
                        } else {
                            glyphs::glyph(glyphs::WAND)
                        })
                        .child(if self.assistant.is_some() {
                            "대사 목록"
                        } else {
                            "AI 대사 추천"
                        })
                        .on_click(cx.listener(|s, _, w, cx| s.toggle_assistant(w, cx))),
                )
            })
    }

    fn track_bar(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let ratio = self.position as f32 / self.duration.max(1) as f32;
        let track = self.track.clone();
        let marks = self
            .cues
            .iter()
            .map(|c| c.ms as f32 / self.duration.max(1) as f32)
            .filter(|fraction| *fraction <= 1.)
            .collect::<Vec<_>>();
        div()
            .id("track")
            .relative()
            .w_full()
            .h(px(28.))
            .flex_shrink_0()
            .child(
                canvas(
                    move |b, _, _| track.set(b),
                    move |b, _, w, _| {
                        let center = b.center().y;
                        let width = b.size.width;
                        let left = b.origin.x;
                        let progress = width * ratio.clamp(0., 1.);
                        let bar =
                            |width| Bounds::new(point(left, center - px(2.)), size(width, px(4.)));
                        w.paint_quad(fill(bar(width), tone(0x505463)).corner_radii(px(2.)));
                        w.paint_quad(
                            fill(bar(progress), tone(ACCENT_ON_DARK)).corner_radii(px(2.)),
                        );
                        for mark in marks {
                            w.paint_quad(fill(
                                Bounds::new(
                                    point(left + width * mark, center - px(5.)),
                                    size(px(2.), px(10.)),
                                ),
                                tone(PALE),
                            ));
                        }
                        w.paint_quad(
                            fill(
                                Bounds::new(
                                    point(left + progress - px(6.), center - px(6.)),
                                    size(px(12.), px(12.)),
                                ),
                                rgb(WHITE),
                            )
                            .corner_radii(px(6.)),
                        );
                    },
                )
                .size_full(),
            )
            .when(self.duration > 0, |d| {
                d.cursor_pointer().on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|s, event: &MouseDownEvent, _, cx| {
                        s.scrubbing = true;
                        s.scrub(event.position.x, cx);
                    }),
                )
            })
    }

    fn controls(&self, cx: &mut Context<Self>) -> Div {
        let enabled = self.duration > 0;
        let control = |id, label: String| {
            row()
                .id(id)
                .justify_center()
                .w(px(46.))
                .h(px(34.))
                .rounded_lg()
                .text_size(px(14.))
                .font_weight(FontWeight::MEDIUM)
                .child(label)
                .when(enabled, |d| {
                    d.cursor_pointer().hover(|d| d.bg(tone(0x3b3f4c)))
                })
        };
        let mut play = row()
            .id("play")
            .justify_center()
            .rounded_full()
            .size(px(38.))
            .text_color(tone(INK))
            .bg(tone(SURFACE))
            .text_size(px(17.))
            .child(if self.playing { "❚❚" } else { "▶" });
        if enabled {
            play = play
                .cursor_pointer()
                .hover(|d| d.bg(tone(SELECTED)))
                .on_click(cx.listener(|s, _, _, cx| s.toggle(cx)));
        }
        column()
            .flex_shrink_0()
            .px_6()
            .pb_3()
            .pt_1()
            .gap_1()
            .bg(tone(PLAYER))
            .text_color(rgb(WHITE))
            .when(!enabled, |d| d.opacity(0.45))
            .child(self.track_bar(cx))
            .child(
                row()
                    .justify_between()
                    .child(
                        row()
                            .gap_2()
                            .flex_1()
                            .child(time(self.position))
                            .child(div().text_color(tone(0x9499ab)).child("/"))
                            .child(time(self.duration).text_color(tone(0xbfc3d0))),
                    )
                    .child(
                        row()
                            .gap_2()
                            .child(
                                control("rewind", format!("−{}s", self.prefs.playback.seek))
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.seek(
                                            s.position.saturating_sub(s.prefs.playback.step()),
                                            cx,
                                        )
                                    })),
                            )
                            .child(play)
                            .child(
                                control("forward", format!("+{}s", self.prefs.playback.seek))
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.seek(s.position + s.prefs.playback.step(), cx)
                                    })),
                            ),
                    )
                    .child(
                        row().flex_1().justify_end().child(
                            row()
                                .id("rate")
                                .justify_center()
                                .rounded_md()
                                .px_3()
                                .h(px(29.))
                                .bg(tone(0x333643))
                                .child(format!("{}×", self.speed))
                                .when(enabled, |d| {
                                    d.cursor_pointer().hover(|d| d.bg(tone(0x494e5f))).on_click(
                                        cx.listener(|s, _, _, cx| {
                                            let speeds = crate::settings::SPEEDS;
                                            let i = speeds
                                                .iter()
                                                .position(|v| *v == s.speed)
                                                .unwrap_or(2);
                                            s.speed = speeds[(i + 1) % speeds.len()];
                                            if s.playing
                                                && let Some(p) = &s.player
                                            {
                                                p.rate(s.speed);
                                            }
                                            cx.notify();
                                        }),
                                    )
                                }),
                        ),
                    ),
            )
    }

    fn viewer(&self, cx: &mut Context<Self>) -> Div {
        let mut stage = column()
            .id("screen")
            .w_full()
            .flex_1()
            .min_h_0()
            .items_center()
            .justify_center()
            .gap_4()
            .bg(tone(0x191b23));
        if let Some(player) = self.player.clone() {
            let hidden = self.settings.is_some();
            stage = stage
                .child(
                    canvas(
                        move |b, _, _| player.layout(if hidden { Bounds::default() } else { b }),
                        |_, _, _, _| {},
                    )
                    .size_full(),
                )
                .cursor_pointer()
                .on_click(cx.listener(|s, _, _, cx| s.toggle(cx)));
        } else {
            stage = stage
                .bg(linear_gradient(
                    155.,
                    linear_color_stop(tone(0x343848), 0.),
                    linear_color_stop(tone(0x191b23), 1.),
                ))
                .child(
                    row().gap(px(5.)).mb_3().children(
                        [
                            10., 23., 39., 20., 52., 32., 68., 43., 24., 47., 18., 31., 13.,
                        ]
                        .into_iter()
                        .enumerate()
                        .map(|(i, h)| {
                            div()
                                .w(px(5.))
                                .h(px(h))
                                .rounded_full()
                                .bg(tone(ACCENT_ON_DARK))
                                .opacity(1. - (i as f32 - 6.).abs() * 0.115)
                        }),
                    ),
                )
                .child(
                    bold()
                        .text_size(px(22.))
                        .text_color(rgb(WHITE))
                        .child("영상을 여기에 놓으세요"),
                )
                .child(div().text_color(tone(0xc3c7d5)).text_size(px(14.)).child(
                    platform::shortcut(
                        "MP4, MOV 등 Mac에서 재생 가능한 영상",
                        "H.264 / AAC 형식의 MP4 권장",
                    ),
                ))
                .child(
                    button("first-open", "", true)
                        .mt_2()
                        .h(px(41.))
                        .px_5()
                        .child(icon(IconName::FolderOpen))
                        .child("영상 선택")
                        .child(
                            div()
                                .text_color(tone(PALE))
                                .child(platform::shortcut("⌘ O", "Ctrl+O")),
                        )
                        .on_click(cx.listener(|s, _, w, cx| s.choose(false, w, cx))),
                );
        }
        column()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(stage)
            .child(self.controls(cx))
    }

    fn guide(&self) -> Div {
        column()
            .flex_1()
            .justify_center()
            .px(px(38.))
            .gap_3()
            .child(
                bold()
                    .text_size(px(19.))
                    .mb_1()
                    .child(if self.duration > 0 {
                        "첫 대사를 기록해 보세요"
                    } else {
                        "장면을 보며 대사 쓰기"
                    }),
            )
            .child(
                div()
                    .text_color(tone(MUTED))
                    .text_size(px(14.))
                    .line_height(px(23.))
                    .mb_4()
                    .child(format!(
                        "원하는 장면에서 {}를 누르면 영상이 멈추고 재생 시간이 기록돼요.",
                        self.prefs.display_key(Hotkey::Stamp)
                    )),
            )
            .children(
                [Hotkey::Stamp, Hotkey::Play, Hotkey::Back, Hotkey::Forward]
                    .into_iter()
                    .map(|h| {
                        row()
                            .justify_between()
                            .h(px(37.))
                            .child(h.defaults().0)
                            .child(key(self.prefs.display_key(h)))
                    }),
            )
            .child(
                row()
                    .justify_between()
                    .h(px(37.))
                    .child("영상 열기")
                    .child(key(platform::shortcut("⌘ O", "Ctrl+O"))),
            )
    }

    fn list(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let active = self.active();
        div()
            .id("lines")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px_3()
            .py_3()
            .children(self.cues.iter().enumerate().map(|(i, cue)| {
                let editing = self.edit.as_ref().is_some_and(|e| e.index == i);
                let current = active == Some(i);
                let ms = cue.ms;
                row()
                    .id(("line", i))
                    .items_start()
                    .rounded_lg()
                    .p_3()
                    .gap_3()
                    .mb_1()
                    .when(current, |d| d.bg(tone(PALE)))
                    .when(!current, |d| d.hover(|d| d.bg(tone(SUBTLE))))
                    .child(
                        time(ms)
                            .id(("stamp", i))
                            .mt(px(1.))
                            .cursor_pointer()
                            .text_color(tone(ACCENT))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.pause();
                                s.seek(ms, cx)
                            })),
                    )
                    .child(
                        div()
                            .id(("text", i))
                            .flex_1()
                            .min_w_0()
                            .cursor_text()
                            .text_size(px(15.))
                            .line_height(px(24.))
                            .when(editing, |d| d.text_color(tone(ACCENT)))
                            .child(if cue.text.is_empty() {
                                "작성 중…".to_string()
                            } else {
                                cue.text.clone()
                            })
                            .on_click(cx.listener(move |s, _, w, cx| {
                                s.pause();
                                s.seek(ms, cx);
                                s.edit_at(Some(i), w, cx);
                            })),
                    )
            }))
    }

    fn editor(&self, cx: &mut Context<Self>) -> Div {
        let mut panel = column()
            .flex_shrink_0()
            .border_t_1()
            .border_color(tone(BORDER))
            .p_4()
            .gap_3();
        if let Some(edit) = &self.edit {
            let ms = self.cues[edit.index].ms;
            panel = panel
                .child(
                    row()
                        .gap_3()
                        .child(time(ms).text_color(tone(ACCENT)))
                        .child(bold().child("대사 편집"))
                        .child(div().flex_1())
                        .child(
                            button("retime", "현재 시각으로", false).on_click(cx.listener(
                                |s, _, w, cx| {
                                    s.pause();
                                    let Some(index) = s.edit.as_ref().map(|e| e.index) else {
                                        return;
                                    };
                                    let mut cue = s.cues.remove(index);
                                    cue.ms = s.position;
                                    let next = s.cues.partition_point(|c| c.ms <= cue.ms);
                                    s.cues.insert(next, cue);
                                    let edit = s.edit.as_mut().unwrap();
                                    edit.index = next;
                                    w.focus(&edit.input.focus_handle(cx));
                                    s.scroll.scroll_to_item(next);
                                    s.dirty = true;
                                    s.save();
                                    cx.notify();
                                },
                            )),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .border_1()
                        .border_color(tone(ACCENT_BORDER))
                        .rounded_lg()
                        .p_2()
                        .child(Input::new(&edit.input).appearance(false).h(px(92.))),
                )
                .child(
                    row()
                        .gap_2()
                        .child(
                            button("delete", "삭제", false)
                                .text_color(tone(DANGER))
                                .on_click(cx.listener(|s, _, w, cx| s.remove(w, cx))),
                        )
                        .child(div().flex_1())
                        .child(button("done", "완료", false).on_click(cx.listener(
                            |s, _, w, cx| {
                                s.finish(w, cx);
                            },
                        )))
                        .child(
                            button("continue", "", true)
                                .child(if self.prefs.playback.resume {
                                    "완료 후 재생"
                                } else {
                                    "대사 확정"
                                })
                                .child(self.prefs.display_key(Hotkey::Stamp))
                                .on_click(cx.listener(|s, _, w, cx| s.commit_or_stamp(w, cx))),
                        ),
                );
        } else {
            panel = panel.child(
                button("new", "", true)
                    .h(px(38.))
                    .bg(tone(PALE))
                    .text_color(tone(ACCENT))
                    .hover(|d| d.bg(tone(SELECTED)))
                    .child(icon(IconName::Plus))
                    .child("현재 시각에 대사 추가")
                    .child(
                        div()
                            .text_color(tone(ACCENT))
                            .child(self.prefs.display_key(Hotkey::Stamp)),
                    )
                    .on_click(cx.listener(|s, _, w, cx| s.edit_at(None, w, cx))),
            );
        }
        panel
    }

    fn script_panel(&self, cx: &mut Context<Self>) -> Div {
        if let Some(panel) = &self.assistant {
            return self.writer_panel(panel, cx);
        }
        let mut panel = column()
            .w(relative(0.405))
            .h_full()
            .min_w(px(375.))
            .bg(tone(SURFACE))
            .child(
                row()
                    .h(px(54.))
                    .flex_shrink_0()
                    .px_5()
                    .gap_2()
                    .border_b_1()
                    .border_color(tone(BORDER))
                    .child(bold().text_size(px(17.)).child("대사"))
                    .child(
                        div()
                            .text_color(tone(MUTED))
                            .text_size(px(13.))
                            .child(self.cues.len().to_string()),
                    )
                    .child(div().flex_1())
                    .when(!self.cues.is_empty(), |d| {
                        d.child(
                            div()
                                .text_color(tone(MUTED))
                                .text_size(px(12.))
                                .child("시간 클릭으로 장면 이동"),
                        )
                    }),
            );
        if self.cues.is_empty() {
            panel = panel.child(self.guide());
        } else {
            panel = panel.child(self.list(cx));
        }
        if self.duration > 0 {
            panel = panel.child(self.editor(cx));
        }
        panel
    }
}

impl Render for Studio {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(d) = &self.desk {
            return column()
                .id("notebook")
                .track_focus(&self.focus)
                .size_full()
                .bg(tone(SURFACE))
                .text_color(tone(INK))
                .text_size(px(14.))
                .relative()
                .child(self.desk_view(d, w, cx))
                .when_some(self.settings, |r, tab| {
                    r.child(self.settings_modal(tab, w, cx))
                });
        }
        let status = if self.dirty {
            "저장 실패 · 내보내기로 대사를 보관하세요"
        } else if !self.message.is_empty() {
            &self.message
        } else if self.player.is_some() && self.duration == 0 {
            "영상 여는 중…"
        } else if self.duration > 0 {
            "자동 저장됨"
        } else {
            "영상을 열면 작업을 시작할 수 있어요"
        };
        column()
            .id("studio")
            .relative()
            .size_full()
            .bg(tone(SURFACE))
            .text_color(tone(INK))
            .text_size(px(14.))
            .track_focus(&self.focus)
            .on_drop(cx.listener(|s, files: &ExternalPaths, w, cx| {
                if s.settings.is_some() {
                    return;
                }
                if let Some(file) = files.paths().first() {
                    if matches!(
                        file.extension().and_then(|ext| ext.to_str()),
                        Some("md" | "markdown" | "txt")
                    ) {
                        if s.duration > 0 {
                            s.pause();
                            s.import(file.clone(), w, cx);
                        } else {
                            s.message = "대사를 연결할 영상을 먼저 열어 주세요.".into();
                            cx.notify();
                        }
                    } else {
                        s.open(file.clone(), w, cx);
                    }
                }
            }))
            .on_mouse_move(cx.listener(|s, event: &MouseMoveEvent, _, cx| {
                if s.scrubbing && event.pressed_button == Some(MouseButton::Left) {
                    s.scrub(event.position.x, cx);
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|s, _, _, _| s.scrubbing = false),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|s, _, _, _| s.scrubbing = false),
            )
            .child(self.header(cx))
            .child(
                row()
                    .flex_1()
                    .min_h_0()
                    .child(self.viewer(cx))
                    .child(self.script_panel(cx)),
            )
            .child(
                row()
                    .h(px(31.))
                    .flex_shrink_0()
                    .px_5()
                    .gap_2()
                    .border_t_1()
                    .border_color(tone(BORDER))
                    .text_size(px(12.))
                    .bg(tone(PAPER))
                    .text_color(tone(MUTED))
                    .child(div().rounded_full().size(px(7.)).bg(tone(if self.dirty {
                        DANGER
                    } else if self.duration > 0 {
                        0x31a77e
                    } else {
                        0x959aad
                    })))
                    .child(div().flex_1().truncate().child(status.to_string()))
                    .when(
                        self.assistant.is_none()
                            && self.edit.is_none()
                            && self
                                .undo_delete
                                .as_ref()
                                .is_some_and(|c| !c.text.is_empty()),
                        |d| {
                            d.child(
                                div()
                                    .id("restore")
                                    .cursor_pointer()
                                    .text_color(tone(ACCENT))
                                    .child(platform::shortcut("삭제 취소  ⌘Z", "삭제 취소  Ctrl+Z"))
                                    .on_click(cx.listener(|s, _, _, cx| s.undo_remove(cx))),
                            )
                        },
                    )
                    .when(self.assistant.is_some(), |d| {
                        d.child("Esc   대사 목록으로 돌아가기")
                    })
                    .when(self.duration > 0 && self.assistant.is_none(), |d| {
                        d.child(format!(
                            "{}   재생 / 정지       {}  ·  {}   앞뒤 이동",
                            self.prefs.display_key(Hotkey::Play),
                            self.prefs.display_key(Hotkey::Back),
                            self.prefs.display_key(Hotkey::Forward)
                        ))
                    }),
            )
            .when_some(self.settings, |r, tab| {
                r.child(self.settings_modal(tab, w, cx))
            })
    }
}
