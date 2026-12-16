use super::*;
use crate::assistant::Panel;

fn hint(label: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(13.))
        .text_color(rgb(MUTED))
        .line_height(px(20.))
        .child(label.into())
}
fn section(title: &'static str) -> Div {
    bold().text_size(px(14.)).child(title)
}

impl Studio {
    pub(super) fn writer_panel(&self, p: &Panel, cx: &mut Context<Self>) -> Div {
        let header = row()
            .h(px(58.))
            .flex_shrink_0()
            .border_b_1()
            .border_color(rgb(BORDER))
            .px_5()
            .gap_2()
            .child(bold().text_size(px(17.)).child("AI 대사 추천"))
            .child(
                time(p.ms)
                    .text_color(rgb(BLUE))
                    .bg(rgb(PALE))
                    .px_2()
                    .py_1()
                    .rounded_md(),
            )
            .child(div().flex_1())
            .child(
                button("writer-close", "닫기", false)
                    .on_click(cx.listener(|s, _, w, cx| s.close_assistant(w, cx))),
            );
        let mut view = column()
            .id(if !p.responses.is_empty() {
                "reply-list"
            } else if p.preview {
                "preview-scroll"
            } else {
                "writer-scroll"
            })
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_5()
            .gap_3();
        if !p.responses.is_empty() {
            view = view
                .child(section("대사를 선택하면 편집창에 추가돼요"))
                .child(hint("원래 적어 둔 대사는 그대로 유지됩니다."))
                .children(p.responses.iter().enumerate().map(|(i, text)| {
                    row()
                        .id(("pick", i))
                        .flex_shrink_0()
                        .gap_3()
                        .rounded_lg()
                        .border_1()
                        .border_color(rgb(BORDER))
                        .p_3()
                        .cursor_pointer()
                        .hover(|d| d.bg(rgb(PALE)).border_color(rgb(BLUE)))
                        .child(bold().text_color(rgb(BLUE)).child((i + 1).to_string()))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .line_height(px(22.))
                                .child(text.clone()),
                        )
                        .child(div().text_color(rgb(BLUE)).child("＋"))
                        .on_click(cx.listener(move |s, _, w, cx| s.use_response(i, w, cx)))
                }))
                .child(
                    button("writer-back", "요청으로 돌아가기", false)
                        .flex_shrink_0()
                        .on_click(cx.listener(|s, _, _, cx| {
                            if let Some(p) = &mut s.assistant {
                                p.responses.clear();
                                p.status.clear();
                            }
                            cx.notify();
                        })),
                );
        } else {
            let preview = row()
                .flex_shrink_0()
                .w_full()
                .h(px(119.))
                .bg(rgb(0x151b2c))
                .rounded_lg()
                .overflow_hidden()
                .justify_center();
            let preview = if let Some(image) = &p.image {
                preview.child(img(image.clone()).size_full())
            } else {
                preview.text_color(rgb(WHITE)).child(if p.loading {
                    "영상에서 장면을 가져오는 중…"
                } else {
                    "장면을 가져오지 못했어요. 다시 캡처해 주세요."
                })
            };
            let count = p.notes.read(cx).value().encode_utf16().count();
            let copy_actions = row()
                .flex_shrink_0()
                .gap_2()
                .child(
                    button(
                        "preview-prompt",
                        if p.preview {
                            "설정으로"
                        } else {
                            "요청문 보기"
                        },
                        false,
                    )
                    .on_click(cx.listener(|s, _, w, cx| {
                        if let Some(p) = &mut s.assistant {
                            p.preview = !p.preview;
                            p.status.clear();
                            w.focus(&s.focus);
                        }
                        cx.notify();
                    })),
                )
                .child(
                    button("copy-prompt", "요청문 복사", false).on_click(cx.listener(
                        |s, _, _, cx| {
                            if let Some(p) = &mut s.assistant {
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    p.request(&s.cues, cx),
                                ));
                                p.status = "요청문을 복사했어요.".into();
                                cx.notify();
                            }
                        },
                    )),
                )
                .when(p.image.is_some(), |d| {
                    d.child(
                        button("copy-scene", "장면 복사", false)
                            .on_click(cx.listener(|s, _, _, cx| s.copy_scene(false, cx))),
                    )
                });
            if p.preview {
                let prompt = p.request(&self.cues, cx);
                view = view
                    .child(copy_actions)
                    .child(
                        row()
                            .justify_between()
                            .flex_shrink_0()
                            .child(section("작가 Bot에 보낼 요청문"))
                            .child(hint(format!("{} / 1,000", prompt.encode_utf16().count()))),
                    )
                    .child(
                        div()
                            .line_height(px(23.))
                            .p_3()
                            .rounded_lg()
                            .bg(rgb(0xf4f6fc))
                            .flex_shrink_0()
                            .child(prompt),
                    );
            } else {
                let refresh = div()
                    .id("refresh-scene")
                    .cursor_pointer()
                    .text_color(rgb(BLUE))
                    .text_size(px(13.))
                    .child(format!("{} 다시 캡처", stamp(self.position)))
                    .on_click(cx.listener(|s, _, w, cx| s.start_assistant(w, cx)));
                let bot = column()
                    .flex_shrink_0()
                    .gap_1()
                    .child(section("작가 Bot"))
                    .child(Input::new(&p.bot).w_full())
                    .child(hint("그록봇에서 작가 이름 → 공유 → 링크 복사"));
                let notes = column()
                    .flex_shrink_0()
                    .gap_1()
                    .child(
                        row()
                            .justify_between()
                            .child(section("참고 유튜브 · 요청 사항"))
                            .child(
                                hint(format!("{count} / 360"))
                                    .when(count > 360, |d| d.text_color(rgb(0xb93d3d))),
                            ),
                    )
                    .child(Input::new(&p.notes).h(px(65.)).w_full());
                let guide = hint(
                    "그록봇의 빈 입력창에 요청문이 채워져요. ⌘ V로 장면을 붙여넣고 확인 후 직접 보내세요.",
                );
                view = view
                    .child(
                        row()
                            .flex_shrink_0()
                            .justify_between()
                            .child(section("장면 5컷  ·  전후 5초"))
                            .child(refresh),
                    )
                    .child(preview)
                    .child(bot)
                    .child(notes)
                    .child(copy_actions)
                    .child(guide.flex_shrink_0());
            }
        }
        let footer = column()
            .flex_shrink_0()
            .border_t_1()
            .border_color(rgb(BORDER))
            .gap_2()
            .p_4()
            .when(!p.status.is_empty(), |d| {
                d.child(hint(p.status.clone()).text_color(rgb(BLUE)))
            })
            .child(
                row()
                    .gap_2()
                    .when(p.responses.is_empty() && p.image.is_some(), |d| {
                        d.child(
                            button("open-bot", "Grok Bot 열기", true)
                                .h(px(42.))
                                .flex_1()
                                .on_click(cx.listener(|s, _, _, cx| s.copy_scene(true, cx))),
                        )
                    })
                    .child(
                        button("writer-paste", "답변 붙여넣기", !p.responses.is_empty())
                            .h(px(42.))
                            .flex_1()
                            .on_click(cx.listener(|s, _, _, cx| s.paste_response(cx))),
                    ),
            );
        column()
            .w(relative(0.405))
            .min_w(px(375.))
            .h_full()
            .bg(rgb(WHITE))
            .child(header)
            .child(view)
            .child(footer)
    }
}
