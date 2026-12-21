use super::*;
use crate::assistant::{Panel, Picker};
use crate::bots::{Change, DEFAULT_BOT};

fn hint(label: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(13.))
        .text_color(tone(MUTED))
        .line_height(px(20.))
        .child(label.into())
}
fn section(title: &'static str) -> Div {
    bold().text_size(px(14.)).child(title)
}

impl Studio {
    pub(super) fn writer_panel(&self, p: &Panel, cx: &mut Context<Self>) -> Div {
        if let Some(view) = self.work_panel(p, cx) {
            return view;
        }
        if !matches!(p.picker, Picker::Closed) {
            return self.bot_picker(p, cx);
        }
        let header = row()
            .h(px(54.))
            .flex_shrink_0()
            .border_b_1()
            .border_color(tone(BORDER))
            .px_5()
            .gap_2()
            .child(bold().text_size(px(17.)).child(if p.mcp_reply {
                "MCP 대사 추천"
            } else {
                "AI 대사 추천"
            }))
            .child(
                time(p.ms)
                    .text_color(tone(ACCENT))
                    .bg(tone(PALE))
                    .px_2()
                    .py_1()
                    .rounded_md(),
            )
            .child(div().flex_1())
            .when(!p.mcp_reply, |d| {
                d.child(
                    button("engine-settings", self.engine_name(p), false)
                        .child(icon(IconName::ChevronDown))
                        .on_click(cx.listener(|s, _, w, cx| s.setup_engine(w, cx))),
                )
            })
            .child(
                tool("writer-close", "닫기", icon(IconName::Close))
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
            .p_4()
            .gap_2();
        let preview = row()
            .flex_shrink_0()
            .w_full()
            .h(px(100.))
            .bg(tone(PLAYER))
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
        if !p.responses.is_empty() {
            view = view
                .when(p.mcp_reply, |d| d.child(preview))
                .child(section("대사를 선택하면 편집창에 추가돼요"))
                .child(hint("원래 적어 둔 대사는 그대로 유지됩니다."))
                .children(p.responses.iter().enumerate().map(|(i, text)| {
                    row()
                        .id(("pick", i))
                        .flex_shrink_0()
                        .gap_3()
                        .rounded_lg()
                        .border_1()
                        .border_color(tone(BORDER))
                        .p_3()
                        .cursor_pointer()
                        .hover(|d| d.bg(tone(PALE)).border_color(tone(ACCENT)))
                        .child(bold().text_color(tone(ACCENT)).child((i + 1).to_string()))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .line_height(px(22.))
                                .child(text.clone()),
                        )
                        .child(div().text_color(tone(ACCENT)).child("＋"))
                        .on_click(cx.listener(move |s, _, w, cx| s.use_response(i, w, cx)))
                }))
                .child(
                    button("writer-back", "요청으로 돌아가기", false)
                        .flex_shrink_0()
                        .on_click(cx.listener(|s, _, _, cx| {
                            if let Some(p) = &mut s.assistant {
                                p.responses.clear();
                                p.mcp_reply = false;
                                p.status.clear();
                            }
                            cx.notify();
                        })),
                );
        } else {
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
                    .bg(tone(SURFACE))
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
                    button("copy-prompt", "요청문 복사", false)
                        .bg(tone(SURFACE))
                        .on_click(cx.listener(|s, _, _, cx| {
                            if let Some(p) = &mut s.assistant {
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    p.request(&s.cues, cx),
                                ));
                                p.status = "요청문을 복사했어요.".into();
                                cx.notify();
                            }
                        })),
                )
                .when(p.image.is_some(), |d| {
                    d.child(
                        button("copy-scene", "장면 복사", false)
                            .bg(tone(SURFACE))
                            .on_click(cx.listener(|s, _, _, cx| s.copy_scene(false, cx))),
                    )
                });
            if p.preview {
                let prompt = p.request(&self.cues, cx);
                view=view.child(hint("아래는 복사용 요청문이에요. AI 프로필과 검토 지시는 자동 추천과 전체 초안에만 적용돼요.").flex_shrink_0());
                view = view
                    .child(copy_actions)
                    .child(
                        row()
                            .justify_between()
                            .flex_shrink_0()
                            .child(
                                bold()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .child(format!("수동 전송  ·  {}", p.bots.label())),
                            )
                            .child(hint(format!("{} / 1,000", prompt.encode_utf16().count()))),
                    )
                    .child(
                        div()
                            .line_height(px(23.))
                            .p_3()
                            .rounded_lg()
                            .bg(tone(SUBTLE))
                            .flex_shrink_0()
                            .child(prompt),
                    );
            } else {
                let refresh = div()
                    .id("refresh-scene")
                    .cursor_pointer()
                    .text_color(tone(ACCENT))
                    .text_size(px(13.))
                    .child(format!("{} 다시 캡처", stamp(self.position)))
                    .on_click(cx.listener(|s, _, w, cx| s.start_assistant(w, cx)));
                let bot = column()
                    .flex_shrink_0()
                    .gap_1()
                    .child(section("요청할 Bot"))
                    .child(
                        row()
                            .gap_2()
                            .child(
                                button("choose-bot", "", false)
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .child(p.bots.label().to_owned()),
                                    )
                                    .child(icon(IconName::ChevronDown))
                                    .on_click(cx.listener(|s, _, w, cx| {
                                        s.show_picker(Picker::List, w, cx)
                                    })),
                            )
                            .child(
                                button("new-bot", "＋ 추가", false)
                                    .on_click(cx.listener(|s, _, w, cx| s.edit_bot(None, w, cx))),
                            ),
                    )
                    .child(hint(if p.bots.entries.is_empty() {
                        "공유 링크로 원하는 Bot을 추가하세요."
                    } else {
                        "목록에서 다른 Bot을 선택하거나 수정할 수 있어요."
                    }));
                let notes = column()
                    .flex_shrink_0()
                    .gap_1()
                    .child(
                        row().justify_between().child(section("요청 사항")).child(
                            hint(format!("{count} / 360"))
                                .when(count > 360, |d| d.text_color(tone(DANGER))),
                        ),
                    )
                    .child(Input::new(&p.notes).h(px(65.)).w_full());
                let guide = hint("Grok Bot에서는 장면을 붙여넣고 직접 전송하세요.");
                let nav = row()
                    .flex_shrink_0()
                    .gap_2()
                    .child(
                        button("ai-profiles", "AI 프로필", false)
                            .on_click(cx.listener(|s, _, w, cx| s.profile_editor(w, cx))),
                    )
                    .child(
                        button("references", "", false)
                            .flex_1()
                            .child(format!(
                                "참고 유튜브  ·  {}",
                                p.refs.iter().filter(|r| r.enabled).count()
                            ))
                            .on_click(cx.listener(|s, _, w, cx| s.references(w, cx))),
                    )
                    .child(
                        button("whole", "전체 초안", false)
                            .flex_1()
                            .on_click(cx.listener(|s, _, w, cx| s.open_draft(w, cx))),
                    );
                view = view
                    .child(nav)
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
            .border_color(tone(BORDER))
            .gap_2()
            .p_4()
            .when(p.responses.is_empty() && !p.mcp_reply, |d| {
                d.child(hint(self.team_summary(p, 1)).text_color(tone(ACCENT)))
            })
            .when(!p.status.is_empty(), |d| {
                d.child(hint(p.status.clone()).text_color(tone(ACCENT)))
            })
            .child(
                row()
                    .gap_2()
                    .when(p.responses.is_empty() && p.image.is_some(), |d| {
                        d.child(
                            button(
                                "auto-scene",
                                match self.engine(p) {
                                    ai::Engine::Mac => "Mac AI 추천",
                                    ai::Engine::Bot(_) => "루틴 요청",
                                    ai::Engine::Codex => "Codex 추천",
                                },
                                true,
                            )
                            .h(px(42.))
                            .flex_1()
                            .on_click(cx.listener(|s, _, _, cx| s.recommend(cx))),
                        )
                        .child(
                            button("open-bot", "Grok Bot 열기", false)
                                .h(px(42.))
                                .flex_1()
                                .on_click(cx.listener(|s, _, _, cx| s.copy_scene(true, cx))),
                        )
                    })
                    .when(!p.mcp_reply, |d| {
                        d.child(
                            button("writer-paste", "답변 붙여넣기", !p.responses.is_empty())
                                .h(px(42.))
                                .flex_1()
                                .on_click(cx.listener(|s, _, _, cx| s.paste_response(cx))),
                        )
                    }),
            );
        column()
            .w(relative(0.405))
            .min_w(px(375.))
            .h_full()
            .bg(tone(SURFACE))
            .child(header)
            .child(view)
            .child(footer)
    }
}

impl Studio {
    fn bot_picker(&self, p: &Panel, cx: &mut Context<Self>) -> Div {
        let mut body = column()
            .id("bot-settings")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .gap_3()
            .p_5();
        let mut footer = row()
            .gap_2()
            .justify_end()
            .flex_shrink_0()
            .p_4()
            .border_t_1()
            .border_color(tone(BORDER));
        let title;
        match &p.picker {
            Picker::Closed => unreachable!(),
            Picker::List => {
                title = "Bot 선택";
                let items = std::iter::once((None, DEFAULT_BOT)).chain(
                    p.bots
                        .entries
                        .iter()
                        .enumerate()
                        .map(|(i, b)| (Some(i), b.name.as_str())),
                );
                body =
                    body.child(hint("이 기기에서 마지막으로 선택한 Bot을 기억해요."))
                        .children(items.enumerate().map(|(key, (index, name))| {
                            let active = p.bots.selected == index;
                            let pick = row()
                                .id(("select-bot", key))
                                .flex_1()
                                .min_w_0()
                                .p_3()
                                .gap_2()
                                .rounded_lg()
                                .cursor_pointer()
                                .hover(|d| d.bg(tone(PALE)))
                                .when(active, |d| d.bg(tone(PALE)).text_color(tone(ACCENT)))
                                .child(bold().flex_1().min_w_0().truncate().child(name.to_owned()))
                                .when(active, |d| d.child("✓"))
                                .on_click(cx.listener(move |s, _, w, cx| {
                                    s.change_bot(Change::Select(index), w, cx)
                                }));
                            row()
                                .flex_shrink_0()
                                .gap_2()
                                .child(pick)
                                .when(index.is_some(), |d| {
                                    d.child(
                                        div()
                                            .id(("edit-bot", key))
                                            .p_2()
                                            .cursor_pointer()
                                            .text_size(px(13.))
                                            .text_color(tone(ACCENT))
                                            .rounded_md()
                                            .hover(|d| d.bg(tone(PALE)))
                                            .child("수정")
                                            .on_click(cx.listener(move |s, _, w, cx| {
                                                s.edit_bot(index, w, cx)
                                            })),
                                    )
                                })
                        }));
                footer =
                    footer
                        .child(button("list-back", "돌아가기", false).on_click(
                            cx.listener(|s, _, w, cx| s.show_picker(Picker::Closed, w, cx)),
                        ))
                        .child(
                            button("list-new", "＋ Bot 추가", true)
                                .on_click(cx.listener(|s, _, w, cx| s.edit_bot(None, w, cx))),
                        );
            }
            Picker::Form {
                index,
                name,
                target,
                instruction,
                confirming,
            } => {
                title = if index.is_some() {
                    "Bot 수정"
                } else {
                    "Bot 추가"
                };
                body = body
                    .child(section("표시 이름"))
                    .child(Input::new(name).w_full())
                    .child(section("공유 링크 또는 Bot ID"))
                    .child(Input::new(target).w_full())
                    .child(hint("그록봇에서 원하는 Bot 이름 → 공유 → 링크 복사"))
                    .child(section("이 Bot에만 보낼 추가 지시 · 선택"))
                    .child(Input::new(instruction).w_full().h(px(88.)))
                    .child(hint(
                        "120자 이내로 적으세요. 비워 두면 공통 요청문만 사용해요.",
                    ));
                if let Some(i) = *index {
                    if *confirming {
                        return column().w(relative(0.405)).h_full().min_w(px(375.)).bg(tone(SURFACE)).justify_center().p_5().gap_4()
                            .child(bold().child("이 Bot을 목록에서 삭제할까요?"))
                            .child(hint("이어록에 저장한 연결 정보와 추가 지시가 삭제돼요. 그록봇 계정의 Bot은 유지돼요."))
                            .child(row().gap_2().justify_end()
                                .child(button("stop-removal","취소",false).on_click(cx.listener(|s,_,_,cx|s.confirm_bot_removal(false,cx))))
                                .child(button("remove-now","목록에서 삭제",false).text_color(tone(DANGER))
                                    .on_click(cx.listener(move|s,_,w,cx|s.change_bot(Change::Remove(i),w,cx)))))
                            .child(hint(p.status.clone()));
                    }
                    footer = footer
                        .child(
                            button("remove-bot", "삭제", false)
                                .text_color(tone(DANGER))
                                .on_click(
                                    cx.listener(|s, _, _, cx| s.confirm_bot_removal(true, cx)),
                                ),
                        )
                        .child(div().flex_1());
                }
                footer =
                    footer
                        .child(button("cancel-bot", "취소", false).on_click(
                            cx.listener(|s, _, w, cx| s.show_picker(Picker::List, w, cx)),
                        ))
                        .child(
                            button("save-bot", "저장 후 선택", true)
                                .on_click(cx.listener(|s, _, w, cx| s.save_bot(w, cx))),
                        );
            }
        }
        column()
            .w(relative(0.405))
            .min_w(px(375.))
            .h_full()
            .bg(tone(SURFACE))
            .child(
                row()
                    .h(px(54.))
                    .px_5()
                    .flex_shrink_0()
                    .border_b_1()
                    .border_color(tone(BORDER))
                    .child(bold().text_size(px(17.)).child(title)),
            )
            .child(body)
            .when(!p.status.is_empty(), |d| {
                d.child(
                    hint(p.status.clone())
                        .px_5()
                        .pb_3()
                        .text_color(tone(DANGER)),
                )
            })
            .child(footer)
    }

    fn confirm_bot_removal(&mut self, confirm: bool, cx: &mut Context<Self>) {
        if let Some(Panel {
            picker: Picker::Form { confirming, .. },
            ..
        }) = &mut self.assistant
        {
            *confirming = confirm;
            cx.notify();
        }
    }
}
