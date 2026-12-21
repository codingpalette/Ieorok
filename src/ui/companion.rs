use super::desk::label;
use super::*;
use crate::{
    companion::Session,
    desk::{Desk, Editor},
    profiles::Provider,
};
use gpui_component::text::TextView;

impl Studio {
    pub(super) fn companion_view(
        &self,
        d: &Desk,
        e: &Editor,
        a: &Session,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut providers = vec![Provider::Codex];
        if cfg!(target_os = "macos") {
            providers.insert(0, Provider::Mac);
        }
        let mut routes: Vec<_> = self.hooks.keys().cloned().collect();
        routes.sort();
        providers.extend(routes.into_iter().map(|(n, t)| Provider::Grok(n, t)));
        let article = column()
            .flex_1()
            .min_w_0()
            .h_full()
            .px(px(38.))
            .pt(px(54.))
            .pb_5()
            .gap_3()
            .child(bold().text_size(px(26.)).child(if e.note.title.is_empty() {
                "제목 없음".into()
            } else {
                e.note.title.clone()
            }))
            .child(label(if a.cut.is_some() {
                "선택한 원문"
            } else if self.sharing.is_some() {
                "노트 MCP 공유 중"
            } else {
                "현재 노트"
            }))
            .child(
                div()
                    .id("reference-view")
                    .text_size(px(16.))
                    .line_height(px(28.))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(if let Some(cut) = &a.cut {
                        div()
                            .bg(tone(PALE))
                            .rounded_md()
                            .p_4()
                            .child(cut.original.clone())
                            .into_any_element()
                    } else {
                        TextView::markdown("ai-source", e.note.body.clone(), w, cx)
                            .selectable(true)
                            .into_any_element()
                    }),
            )
            .when(!d.error.is_empty(), |x| x.child(label(d.error.clone())));
        let mut controls = column()
            .id("ai-tools")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_4()
            .gap_3();
        if a.job.is_some() {
            controls = controls
                .child(bold().child("노트를 바탕으로 작성 중…"))
                .child(
                    button("cancel-request", "중지", false).on_click(cx.listener(|s, _, _, cx| {
                        if let Some(a) = s.session() {
                            a.job = None;
                            a.status =
                                "중지했어요. 이미 전달한 외부 요청은 계속될 수 있어요.".into();
                            cx.notify();
                        }
                    })),
                );
        } else if a.config {
            controls=controls.child(bold().child("그록봇 웹훅 루틴"))
            .child(label(if self.gateway.is_some(){"원격 MCP가 켜져 있어요. 연결한 루틴에서 note 모드를 사용하세요."}else{"이 기기의 Exchange 폴더를 읽을 수 있는 루틴을 연결하세요. 또는 원격 MCP를 켜고 HTTPS 프록시를 연결하세요."}))
            .child(button("note-server",if self.gateway.is_some(){"원격 MCP 서버 종료"}else{"원격 MCP 서버 시작"},false).flex_shrink_0().on_click(cx.listener(|s,_,_,cx|s.toggle_gateway(cx))))
            .when_some(self.gateway.as_ref(),|bar,g|bar
                .child(label(if g.connected(){"연결 테스트 성공".into()}else{format!("127.0.0.1:{}/mcp · HTTPS 연결 대기",g.port)}))
                .child(button("note-key","Authorization 값 복사",false).flex_shrink_0().on_click(cx.listener(|s,_,_,cx|{
                    if let Some(g)=&s.gateway{cx.write_to_clipboard(ClipboardItem::new_string(g.header()));}
                    if let Some(a)=s.session(){a.status="인증 키를 복사했어요. 채팅에 붙여넣지 마세요.".into();}
                    cx.notify();
                }))))
            .child(button("copy-routine","루틴 설정문 복사",false).on_click(cx.listener(|s,_,_,cx|{
                let guide=if s.gateway.is_some(){crate::remote::GUIDE}else{crate::ai::ROUTINE};
                cx.write_to_clipboard(ClipboardItem::new_string(guide.into()));
            })))
            .child(Input::new(&a.name)).child(Input::new(&a.url)).child(Input::new(&a.key))
            .child(label("앱을 종료하면 연결이 해제돼요. 실제 수신자는 웹훅 주소가 결정합니다."))
            .child(button("add-hook","연결",true).on_click(cx.listener(|s,_,w,cx|s.connect_writer(w,cx))))
            .child(button("back-ai","돌아가기",false).on_click(cx.listener(|s,_,_,cx|{if let Some(a)=s.session(){a.config=false;cx.notify()}})));
        } else if !a.answer.is_empty() {
            controls = controls
                .child(bold().child("검토할 결과"))
                .child(
                    div()
                        .line_height(px(23.))
                        .flex_shrink_0()
                        .child(a.answer.clone()),
                )
                .when(a.cut.is_some(), |v| {
                    v.child(
                        button("replace-cut", "선택한 부분 교체", true)
                            .flex_shrink_0()
                            .on_click(cx.listener(|s, _, w, cx| s.apply_cut(w, cx))),
                    )
                })
                .child(
                    button("append-note", "본문 끝에 추가", a.cut.is_none())
                        .flex_shrink_0()
                        .on_click(cx.listener(|s, _, w, cx| s.use_answer(false, w, cx))),
                )
                .child(
                    button("save-new", "새 노트로 저장", false)
                        .flex_shrink_0()
                        .on_click(cx.listener(|s, _, w, cx| s.use_answer(true, w, cx))),
                )
                .child(
                    button("copy-answer", "결과 복사", false)
                        .flex_shrink_0()
                        .on_click(cx.listener(|s, _, _, cx| {
                            if let Some(a) = s.session() {
                                cx.write_to_clipboard(ClipboardItem::new_string(a.answer.clone()));
                                a.status = "복사했어요.".into();
                                cx.notify()
                            }
                        })),
                )
                .child(
                    button("redo", "결과 버리고 돌아가기", false)
                        .flex_shrink_0()
                        .on_click(cx.listener(|s, _, _, cx| {
                            if let Some(a) = s.session() {
                                a.answer.clear();
                                a.status.clear();
                                cx.notify()
                            }
                        })),
                );
        } else {
            controls = controls.child(bold().child("작성자와 검토자")).child(label(
                "검토자를 선택하면 같은 자료와 초안을 보내 한 번 더 다듬어요.",
            ));
            for (i, id) in providers.into_iter().enumerate() {
                let lead = a.lead == id;
                let review = a.reviewer.as_ref() == Some(&id);
                let key = id.clone();
                controls = controls.child(
                    row()
                        .gap_1()
                        .flex_shrink_0()
                        .child(label(id.label()).truncate().min_w_0().flex_1())
                        .children(
                            [("작성", lead), ("검토", review)]
                                .into_iter()
                                .enumerate()
                                .map(|(j, (text, selected))| {
                                    let id = key.clone();
                                    row()
                                        .id(("role", 2 * i + j))
                                        .h(px(29.))
                                        .rounded_md()
                                        .px_2()
                                        .cursor_pointer()
                                        .text_size(px(13.))
                                        .text_color(tone(if selected { WHITE } else { DIM }))
                                        .bg(tone(if selected { FILL } else { HOVER }))
                                        .child(text)
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            if let Some(a) = s.session() {
                                                if j == 0 {
                                                    a.lead = id.clone();
                                                    if a.reviewer.as_ref() == Some(&id) {
                                                        a.reviewer = None
                                                    }
                                                } else if a.lead != id {
                                                    a.reviewer = if selected {
                                                        None
                                                    } else {
                                                        Some(id.clone())
                                                    }
                                                }
                                                cx.notify();
                                            }
                                        }))
                                }),
                        ),
                );
            }
            controls = controls.child(
                button("add-bot", "＋ 그록봇 루틴", false)
                    .flex_shrink_0()
                    .on_click(cx.listener(|s, _, _, cx| {
                        if let Some(a) = s.session() {
                            a.config = true;
                            cx.notify()
                        }
                    })),
            );
            if a.cut.is_none() {
                if !a.selected.is_empty() {
                    let labels = a
                        .selected
                        .iter()
                        .filter_map(|id| d.db.get(id).ok())
                        .map(|n| {
                            if n.title.is_empty() {
                                "제목 없음".into()
                            } else {
                                n.title
                            }
                        })
                        .collect::<Vec<String>>();
                    controls = controls
                        .child(label(format!("함께 보낼 노트  ·  {}", labels.join(", "))))
                        .child(
                            button("clear-refs", "참고 선택 해제", false)
                                .flex_shrink_0()
                                .on_click(cx.listener(|s, _, _, cx| {
                                    if let Some(a) = s.session() {
                                        a.selected.clear();
                                        cx.notify()
                                    }
                                })),
                        );
                }
                let candidates = d
                    .items
                    .iter()
                    .filter(|n| n.id != e.note.id && !n.trashed)
                    .collect::<Vec<_>>();
                if !candidates.is_empty() {
                    controls = controls
                        .child(bold().child(format!("참고 노트  ·  {} / 3", a.selected.len())))
                        .child(
                            column()
                                .id("choose-refs")
                                .max_h(px(105.))
                                .overflow_y_scroll()
                                .flex_shrink_0()
                                .gap_1()
                                .children(candidates.into_iter().enumerate().map(|(i, n)| {
                                    let id = n.id.clone();
                                    let selected = a.selected.contains(&id);
                                    div()
                                        .id(("ref", i))
                                        .cursor_pointer()
                                        .flex_shrink_0()
                                        .py_1()
                                        .px_2()
                                        .rounded_md()
                                        .truncate()
                                        .bg(tone(if selected { PALE } else { SUBTLE }))
                                        .child(format!(
                                            "{}  {}",
                                            if selected { "✓" } else { "＋" },
                                            if n.title.is_empty() {
                                                "제목 없음"
                                            } else {
                                                &n.title
                                            }
                                        ))
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            if let Some(a) = s.session() {
                                                if selected {
                                                    a.selected.retain(|i| i != &id)
                                                } else if a.selected.len() < 3 {
                                                    a.selected.push(id.clone())
                                                }
                                                cx.notify()
                                            }
                                        }))
                                })),
                        );
                }
                if !e.cues.is_empty() {
                    controls = controls.child(
                        button("toggle-cues", "영상 대사 포함 · 앞 800자", a.transcript)
                            .flex_shrink_0()
                            .on_click(cx.listener(|s, _, _, cx| {
                                if let Some(a) = s.session() {
                                    a.transcript = !a.transcript;
                                    cx.notify()
                                }
                            })),
                    );
                }
            }
            controls = controls
                .child(bold().child(if a.cut.is_some(){"선택한 글 편집"}else{"요청 사항"}))
                .child(
                    row().gap_1().flex_shrink_0().children(
                        [
                            ("요약", "핵심 내용을 간결하게 요약해 줘."),
                            ("다듬기", "뜻을 유지하면서 자연스러운 한국어로 다듬어 줘."),
                            if a.cut.is_some(){("확장","사실을 지어내지 말고 원래 말투를 살려 더 구체적으로 풀어 줘.")}else{("대사", "도입 장면에 넣을 생생한 한국어 대사를 제안해 줘.")},
                        ]
                        .into_iter()
                        .enumerate()
                        .map(|(i, (name, text))| {
                            div()
                                .id(("task", i))
                                .flex_1()
                                .cursor_pointer()
                                .text_center()
                                .text_color(tone(ACCENT))
                                .bg(tone(PALE))
                                .py_1()
                                .rounded_md()
                                .child(name)
                                .on_click(cx.listener(move |s, _, w, cx| {
                                    if let Some(a) = s.session() {
                                        a.ask.update(cx, |v, cx| v.set_value(text, w, cx));
                                    }
                                }))
                        }),
                    ),
                )
                .child(Input::new(&a.ask).w_full().h(px(82.)))
                .child(label(
                    if a.cut.is_some(){"노트에서는 왼쪽에 표시된 선택 부분만 보내요. 요청한 뒤 결과를 확인하고 교체하세요."}else{"제목과 함께 현재 노트 앞 2,000자, 참고 노트 앞 500자씩을 보내요."},
                ));
        }
        let mut panel = column()
            .w(px(334.))
            .bg(tone(PAPER))
            .flex_shrink_0()
            .h_full()
            .border_l_1()
            .border_color(tone(BORDER))
            .child(
                row()
                    .p_4()
                    .justify_between()
                    .child(
                        row()
                            .gap_2()
                            .child(
                                div()
                                    .text_color(tone(ACCENT))
                                    .child(glyphs::glyph(glyphs::WAND)),
                            )
                            .child(bold().text_size(px(17.)).child("노트 AI")),
                    )
                    .child(
                        tool("close-ai", "닫기", icon(IconName::Close))
                            .on_click(cx.listener(|s, _, w, cx| s.toggle_companion(w, cx))),
                    ),
            )
            .child(controls)
            .when(!a.status.is_empty(), |x| {
                x.child(
                    label(a.status.clone())
                        .px_4()
                        .py_2()
                        .text_color(tone(ACCENT)),
                )
            });
        if a.job.is_none() && !a.config && a.answer.is_empty() {
            let route = match &a.reviewer {
                Some(r) => format!("{} → {}", a.lead.label(), r.label()),
                None => a.lead.label(),
            };
            panel = panel.child(
                column()
                    .p_4()
                    .gap_2()
                    .flex_shrink_0()
                    .child(label(route))
                    .child(
                        button("ask-note", "작성 요청", true)
                            .on_click(cx.listener(|s, _, _, cx| s.ask_note(cx))),
                    ),
            );
        }
        row()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(article)
            .child(panel)
    }
}
