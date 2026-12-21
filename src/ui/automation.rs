use super::*;
use crate::{
    ai::{self, Engine},
    assistant::Panel,
    automation::Page,
};

pub(super) fn help(s: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(13.))
        .text_color(tone(MUTED))
        .line_height(px(20.))
        .flex_shrink_0()
        .child(s.into())
}

impl Studio {
    pub(super) fn engine_name(&self, p: &Panel) -> &'static str {
        match self.engine(p) {
            Engine::Mac => "Mac AI",
            Engine::Codex => "Codex",
            Engine::Bot(h) if h.remote.is_some() => "Grok MCP",
            Engine::Bot(_) => "Grok 루틴",
        }
    }

    pub(super) fn work_panel(&self, p: &Panel, cx: &mut Context<Self>) -> Option<Div> {
        let shell = column()
            .w(relative(0.405))
            .min_w(px(375.))
            .h_full()
            .bg(tone(SURFACE));
        if let Some(job) = &p.job {
            return Some(
                shell
                    .justify_center()
                    .px_6()
                    .gap_4()
                    .child(bold().text_size(px(18.)).child("작업 진행 중"))
                    .child(help(job.progress.clone()))
                    .child(
                        button("stop-work", "중지", false)
                            .on_click(cx.listener(|s, _, _, cx| s.cancel_ai(cx))),
                    ),
            );
        }
        let mut body = column()
            .id("ai-options")
            .p_5()
            .gap_3()
            .flex_1()
            .overflow_y_scroll()
            .min_h_0();
        let mut footer = row()
            .flex_shrink_0()
            .p_4()
            .border_t_1()
            .border_color(tone(BORDER))
            .gap_2();
        let title;
        match &p.page {
            Page::Scene => return None,
            Page::Mcp => {
                title = "MCP 연결";
                let active = self.sharing.is_some();
                let command = std::env::current_exe()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .replace('\'', if cfg!(windows) { "''" } else { r"'\''" });
                let title_line = if active {
                    "이 영상 공유 중"
                } else {
                    "공유 꺼짐"
                };
                let detail = self
                    .sharing
                    .as_ref()
                    .map_or("현재 영상만 공유할 수 있어요.", |s| {
                        s.last.unwrap_or("Codex의 첫 요청을 기다리고 있어요.")
                    });
                let card = column()
                    .flex_shrink_0()
                    .p_4()
                    .gap_1()
                    .rounded_lg()
                    .bg(tone(if active { 0xe5f8f0 } else { PALE }))
                    .child(
                        bold()
                            .text_color(tone(if active { 0x137454 } else { ACCENT }))
                            .child(title_line),
                    )
                    .child(help(detail));
                body=body.child(card)
                    .child(help("공유를 켜면 이 기기의 같은 사용자로 실행한 프로그램이 영상 장면, 대사, 요청 사항과 적용한 참고 자료를 읽고 재생 위치를 옮길 수 있어요."))
                    .child(help("추천과 초안은 검토 후 선택한 문장만 추가돼요. 영상을 바꾸거나 상단의 ‘MCP 공유 중’을 누르면 공유가 끝나요."))
                    .child(bold().child("Codex에서 사용하기"));
                if active {
                    body=body.child(help("원하는 장면에서 요청문을 복사한 뒤 Codex 대화에 붙여넣으세요. 캡처 이미지와 답변은 MCP로 전달돼요."))
                        .child(button("copy-scene-request","현재 장면 요청문 복사",true).flex_shrink_0()
                            .on_click(cx.listener(|s,_,_,cx|{
                                let ms=s.position.min(s.duration.saturating_sub(1));
                                let prompt=format!("이어록 MCP의 get_video_info와 get_scene_context(video_id=방금 받은 ID, ms={ms})로 이미지를 직접 확인해 줘. 화면과 이전 대사, 요청 사항, 참고 말투를 바탕으로 5초 안에 말할 한국어 대사 5개를 만들어 같은 scene_id로 submit_suggestions를 호출해 줘. 이미지를 못 받았다면 추측하지 말고 알려 줘.");
                                cx.write_to_clipboard(ClipboardItem::new_string(prompt));
                                if let Some(p)=&mut s.assistant{p.status=format!("{} 장면 요청문을 복사했어요.",stamp(ms));}
                                cx.notify();
                            })));
                }
                let copy = button("copy-command", "Codex 등록 명령 복사", false)
                    .flex_shrink_0()
                    .on_click(cx.listener(move |s, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(format!(
                            "codex mcp add ieorok -- '{command}' --mcp"
                        )));
                        if let Some(p) = &mut s.assistant {
                            p.status = "터미널에 붙여넣을 등록 명령을 복사했어요.".into();
                        }
                        cx.notify();
                    }));
                body=body.child(help("자동 등록은 현재 실행 중인 앱을 Codex의 ieorok 서버로 등록하고, 이전 이어록 경로가 있으면 변경해요. 영상 공유는 따로 켜야 해요."))
                    .child(row().flex_shrink_0().gap_2()
                        .child(button("check-codex","등록 확인",false).flex_1().on_click(cx.listener(|s,_,_,cx|s.codex_setup(false,cx))))
                        .child(button("register-codex","Codex 자동 등록",true).flex_1().on_click(cx.listener(|s,_,_,cx|s.codex_setup(true,cx)))))
                    .when(!self.setup_report.is_empty(),|d|d.child(help(self.setup_report.clone()).text_color(tone(ACCENT))))
                    .child(copy);
                footer = footer.child(
                    button(
                        "toggle-mcp",
                        if active {
                            "공유 종료"
                        } else {
                            "이 영상 공유 시작"
                        },
                        !active,
                    )
                    .flex_1()
                    .h(px(42.))
                    .on_click(cx.listener(|s, _, w, cx| s.toggle_share(w, cx))),
                );
            }
            Page::Draft(d) => {
                title = "전체 영상 초안";
                let count = d.plan(self.duration, &self.cues).len();
                let selected = d.rows.iter().filter(|c| d.selected(c.ms)).count();
                body=body.child(bold().child(format!("{}  ·  초안 {}개  ·  참고 {}개",stamp(self.duration),d.rows.len(),p.refs.iter().filter(|r|r.enabled).count())))
                  .child(help("구간마다 전후 5초의 화면 5컷으로 한 문장을 만들어요. 기존 대사나 초안이 있는 구간은 건너뛰어요."));
                if d.rows.is_empty() {
                    body = body.child(row().gap_2().flex_shrink_0().children(
                        crate::draft::INTERVALS.into_iter().map(|step| {
                            let active = step == d.step;
                            row()
                                .id(("interval", step as usize))
                                .flex_1()
                                .rounded_md()
                                .justify_center()
                                .h(px(34.))
                                .cursor_pointer()
                                .bg(tone(if active { FILL } else { PALE }))
                                .text_color(tone(if active { WHITE } else { ACCENT }))
                                .child(format!("{step}초"))
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    if let Some(Panel {
                                        page: Page::Draft(d),
                                        ..
                                    }) = &mut s.assistant
                                    {
                                        d.step = step;
                                        cx.notify();
                                    }
                                }))
                        }),
                    ));
                }
                if count > 0 {
                    body = body.child(help(self.team_summary(p, count)).text_color(tone(ACCENT)));
                    let start = if d.rows.is_empty() {
                        "생성"
                    } else {
                        "이어서 생성"
                    };
                    if matches!(self.engine(p), Engine::Codex) {
                        body = body.child(help(format!(
                            "Codex에 최대 {count}회 요청해요. 각 장면 이미지와 요청문이 전송돼요."
                        )));
                    }
                    if matches!(self.engine(p), Engine::Bot(_)) {
                        body=body.child(help(format!("선택한 루틴에 장면과 요청문을 최대 {count}회 전달해요. 그록봇 사용량이 차감될 수 있어요.")));
                    }
                    body = body.child(
                        button("run-draft", "", true)
                            .flex_shrink_0()
                            .h(px(40.))
                            .child(format!(
                                "{}  ·  {}초 간격  ·  {count}개 {start}",
                                self.engine_name(p),
                                d.step
                            ))
                            .on_click(cx.listener(|s, _, _, cx| s.run_draft(cx))),
                    );
                } else if d.rows.is_empty() {
                    body = body.child(help("빈 구간이 없어요. 더 짧은 간격을 선택해 보세요."));
                }
                if !d.rows.is_empty() {
                    body = body
                        .child(help(format!(
                            "{}초 간격  ·  시간으로 이동하고 문장을 눌러 선택하세요.",
                            d.step
                        )))
                        .children(d.rows.iter().enumerate().map(|(i, c)| {
                            let ms = c.ms;
                            let on = d.selected(ms);
                            row()
                                .flex_shrink_0()
                                .gap_2()
                                .rounded_md()
                                .p_3()
                                .bg(tone(if on { PALE } else { SUBTLE }))
                                .child(
                                    time(ms)
                                        .id(("jump", i))
                                        .cursor_pointer()
                                        .text_color(tone(ACCENT))
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            s.pause();
                                            s.seek(ms, cx);
                                        })),
                                )
                                .child(
                                    row()
                                        .id(("pick", i))
                                        .flex_1()
                                        .gap_2()
                                        .cursor_pointer()
                                        .child(
                                            div()
                                                .min_w_0()
                                                .flex_1()
                                                .text_color(tone(if on { INK } else { MUTED }))
                                                .child(c.text.clone()),
                                        )
                                        .child(
                                            bold()
                                                .text_color(tone(if on { ACCENT } else { MUTED }))
                                                .child(if on { "✓" } else { "○" }),
                                        )
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            if let Some(p) = &mut s.assistant
                                                && let Page::Draft(d) = &mut p.page
                                            {
                                                d.toggle(ms);
                                                p.status.clear();
                                                cx.notify();
                                            }
                                        })),
                                )
                        }));
                    footer = footer
                        .child(
                            button(
                                "discard",
                                if d.confirming {
                                    "삭제 확인"
                                } else {
                                    "초안 지우기"
                                },
                                false,
                            )
                            .on_click(cx.listener(|s, _, _, cx| s.discard_draft(cx))),
                        )
                        .child(
                            button("accept-draft", "", true)
                                .flex_1()
                                .h(px(40.))
                                .child(format!("선택한 {selected}개 추가"))
                                .on_click(cx.listener(|s, _, w, cx| s.apply_draft(w, cx))),
                        );
                } else {
                    footer = footer.child(help("검토 후 선택한 대사만 목록에 추가돼요."));
                }
            }
            Page::References { link, text } => {
                title = "참고 유튜브";
                let guide = if p.ref_error {
                    "참고 영상 목록을 읽지 못했어요. 저장 파일을 확인하세요."
                } else if !matches!(self.engine(p), Engine::Bot(_)) {
                    "URL만 입력하면 yt-dlp로 공개 자막을 찾아요. 자막을 붙여넣으면 선택한 AI가 분석해요."
                } else {
                    "선택한 루틴이 링크 또는 입력한 자막 표본을 읽고 분석해요."
                };
                body = body
                    .child(help(guide))
                    .child(Input::new(link).w_full())
                    .child(Input::new(text).h(px(78.)).w_full())
                    .child(bold().child(format!("이 영상의 참고 자료  ·  {}", p.refs.len())))
                    .when(p.refs.is_empty(), |d| {
                        d.child(help(
                            "분석한 말투와 전개 방식을 장면 추천과 전체 초안에 활용해요.",
                        ))
                    })
                    .children(p.refs.iter().enumerate().map(|(i, r)| {
                        let url = r.url.clone();
                        column()
                            .flex_shrink_0()
                            .rounded_lg()
                            .gap_2()
                            .p_3()
                            .bg(tone(if r.enabled { PALE } else { SUBTLE }))
                            .child(
                                row()
                                    .gap_2()
                                    .child(
                                        bold()
                                            .id(("open-ref", i))
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .cursor_pointer()
                                            .child(r.title.clone())
                                            .on_click(move |_, _, cx| {
                                                if let Ok(u) = crate::references::canonical(&url) {
                                                    cx.open_url(&u);
                                                }
                                            }),
                                    )
                                    .child(
                                        div()
                                            .id(("ref-enable", i))
                                            .cursor_pointer()
                                            .text_color(tone(ACCENT))
                                            .child(if r.enabled {
                                                "✓ 적용 중"
                                            } else {
                                                "적용하기"
                                            })
                                            .on_click(cx.listener(move |s, _, _, cx| {
                                                s.edit_ref(i, false, cx)
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id(("ref-delete", i))
                                            .cursor_pointer()
                                            .text_color(tone(MUTED))
                                            .child("삭제")
                                            .on_click(cx.listener(move |s, _, _, cx| {
                                                s.edit_ref(i, true, cx)
                                            })),
                                    ),
                            )
                            .child(help(r.style.clone()).text_color(tone(INK)))
                    }));
                if !p.ref_error {
                    footer = footer.child(
                        button("analyze-ref", "", true)
                            .flex_1()
                            .h(px(42.))
                            .child(format!("{}로 분석하고 저장", self.engine_name(p)))
                            .on_click(cx.listener(|s, _, w, cx| s.analyze_ref(w, cx))),
                    );
                }
            }
            Page::Profile {
                id,
                name,
                prompt,
                handoff,
                reviewer,
            } => {
                use crate::profiles::Provider;
                title = "AI 프로필과 협업";
                body=body.child(bold().child(format!("작성 AI  ·  {}",id.label())))
                    .child(Input::new(name).w_full())
                    .child(Input::new(prompt).h(px(84.)).w_full())
                    .child(bold().child("검토자"))
                    .child(help("검토자를 선택하면 같은 장면과 요청, 1차 초안을 함께 보내요. 추천과 전체 초안에만 적용되며 구간마다 두 번 요청해요."));
                let mut options = vec![
                    None,
                    Some(Provider::Mac),
                    Some(Provider::Codex),
                    Some(Provider::Grok(String::new(), String::new())),
                ];
                options.extend(
                    p.bots
                        .entries
                        .iter()
                        .map(|b| Some(Provider::Grok(b.name.clone(), b.target.clone()))),
                );
                if !options.contains(reviewer) {
                    options.push(reviewer.clone());
                }
                for (i, option) in options.into_iter().enumerate() {
                    if (cfg!(windows) && option == Some(Provider::Mac))
                        || option.as_ref() == Some(id)
                    {
                        continue;
                    }
                    let active = &option == reviewer;
                    let mut label = option
                        .as_ref()
                        .map(Provider::label)
                        .unwrap_or("단독 작성".into());
                    if let Some(key) = &option
                        && self.resolve_reviewer(key).is_err()
                    {
                        label.push_str("  ·  연결 필요");
                    }
                    body = body.child(
                        row()
                            .id(("select-reviewer", i))
                            .h(px(34.))
                            .flex_shrink_0()
                            .cursor_pointer()
                            .rounded_md()
                            .px_3()
                            .bg(tone(if active { FILL } else { PALE }))
                            .text_color(tone(if active { WHITE } else { ACCENT }))
                            .child(if active {
                                format!("✓  {label}")
                            } else {
                                label
                            })
                            .on_click(cx.listener(move |s, _, _, cx| {
                                if let Some(Panel {
                                    page: Page::Profile { reviewer, .. },
                                    ..
                                }) = &mut s.assistant
                                {
                                    *reviewer = option.clone();
                                    cx.notify();
                                }
                            })),
                    );
                }
                if reviewer.is_some() {
                    body = body
                        .child(bold().child("검토 지시"))
                        .child(Input::new(handoff).h(px(78.)).w_full());
                }
                body=body.child(help("프로필은 이 기기에 저장돼요. 그록봇은 Bot별로 루틴 연결이 필요하고, Codex는 모든 영상에서 각자 같은 프로필을 사용해요."));
                footer = footer
                    .child(
                        button("reset-profile", "기본값 복원", false)
                            .flex_1()
                            .on_click(cx.listener(|s, _, w, cx| s.save_profile(true, w, cx))),
                    )
                    .child(
                        button("save-profile", "저장", true)
                            .flex_1()
                            .on_click(cx.listener(|s, _, w, cx| s.save_profile(false, w, cx))),
                    );
            }
            Page::Setup { url, key } => {
                title = "자동 추천 설정";
                body=body.child(bold().child(format!("사용 중  ·  {}",self.engine_name(p))))
                    .when(cfg!(target_os="macos"), |d| d.child(help("Mac AI는 Apple Intelligence로 이 기기에서 처리해요. macOS 27부터 이미지를 직접 분석하고, 26에서는 인식한 글자와 장면 분류를 활용해요.")))
                    .child(bold().child("Codex CLI"))
                    .child(help("이 기기에 로그인한 Codex로 캡처와 요청문 또는 자막 표본을 보내요. Codex 사용량이 차감될 수 있어요."))
                    .child(button("select-codex","Codex 사용",false).flex_shrink_0().on_click(cx.listener(|s,_,w,cx|s.choose_codex(w,cx))))
                    .child(bold().child(format!("그록봇 루틴  ·  {}",p.bots.label())))
                    .child(button("remote-start",if self.gateway.is_some(){"원격 MCP 서버 종료"}else{"원격 MCP 서버 시작"},false)
                        .flex_shrink_0().on_click(cx.listener(|s,_,_,cx|s.toggle_gateway(cx))));
                if let Some(gateway) = &self.gateway {
                    let state = if !gateway.active() {
                        "서버가 종료됐어요. 다시 시작하세요."
                    } else if gateway.connected() {
                        "연결 테스트 성공"
                    } else {
                        "HTTPS 연결 대기"
                    };
                    body=body.child(bold().text_color(tone(ACCENT)).child(state))
                        .child(help(format!("127.0.0.1:{}/mcp 앞에 HTTPS 프록시를 연결하세요. Grok Bot의 Remote HTTPS에서 Authorization 헤더에 아래 값을 붙여넣으세요.",gateway.port)))
                        .child(button("remote-key","Authorization 값 복사",false).flex_shrink_0().on_click(cx.listener(|s,_,_,cx|{
                            if let Some(g)=&s.gateway{cx.write_to_clipboard(ClipboardItem::new_string(g.header()));}
                            if let Some(p)=&mut s.assistant{p.status="키를 복사했어요. 채팅에 올리지 마세요.".into();}
                            cx.notify();
                        })))
                        .child(help("Bot에서 ieorok_connection_test를 호출한 뒤 설정문으로 루틴을 만드세요. 서버를 끄면 연결 키가 만료돼요."));
                    if let Some(tunnel) = &gateway.tunnel {
                        if let Some(address) = &tunnel.address {
                            let url = address.clone();
                            body = body.child(help(address.clone())).child(
                                button("copy-url", "Remote HTTPS 주소 복사", false)
                                    .flex_shrink_0()
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            url.clone(),
                                        ))
                                    })),
                            );
                        } else {
                            body = body.child(help("임시 HTTPS 주소를 받고 있어요…"));
                        }
                        body = body.child(
                            button("close-tunnel", "임시 HTTPS 종료", false)
                                .flex_shrink_0()
                                .on_click(cx.listener(|s, _, _, cx| s.toggle_tunnel(cx))),
                        );
                    } else {
                        body=body.child(help("테스트용 선택 사항 · 시작하면 Cloudflare가 이 서버를 공개 HTTPS 주소로 연결하고 인증 헤더와 전송 자료를 중계해요. cloudflared 설치가 필요해요."))
                            .child(button("start-tunnel","Cloudflare 임시 HTTPS 시작",false).flex_shrink_0().on_click(cx.listener(|s,_,_,cx|s.toggle_tunnel(cx))));
                    }
                } else {
                    body=body.child(help("기본 루틴은 Bot의 로컬 파일 접근 권한이 필요해요. 원격 방식은 위 서버를 켜고 HTTPS로 연결하세요."));
                }
                body=body
                    .child(button("copy-guide","루틴 설정문 복사",false).flex_shrink_0().on_click(cx.listener(|s,_,_,cx|{
                        cx.write_to_clipboard(ClipboardItem::new_string(if s.gateway.is_some(){crate::remote::GUIDE}else{ai::ROUTINE}.to_string()));
                        if let Some(p)=&mut s.assistant {p.status="설정문을 복사했어요.".into();}
                        cx.notify();
                    })))
                    .child(Input::new(url).w_full()).child(Input::new(key).w_full())
                    .child(help("키는 앱을 종료할 때까지 메모리에만 보관해요. 자동 요청 시 해당 루틴이 요청문과 캡처 이미지를 읽을 수 있어요. 실제 수신 Bot은 웹훅 주소로 결정돼요."));
                footer = footer
                    .when(cfg!(target_os = "macos"), |d| {
                        d.child(
                            button("mac-ai", "Mac AI 사용", false)
                                .flex_1()
                                .on_click(cx.listener(|s, _, w, cx| s.set_engine(false, w, cx))),
                        )
                    })
                    .child(
                        button(
                            "bot-ai",
                            if self.gateway.is_some() {
                                "Grok MCP 사용"
                            } else {
                                "Grok 루틴 사용"
                            },
                            true,
                        )
                        .flex_1()
                        .on_click(cx.listener(|s, _, w, cx| s.set_engine(true, w, cx))),
                    );
            }
        }
        Some(
            shell
                .child(
                    row()
                        .flex_shrink_0()
                        .justify_between()
                        .h(px(58.))
                        .px_5()
                        .border_b_1()
                        .border_color(tone(BORDER))
                        .child(bold().text_size(px(17.)).child(title))
                        .child(
                            button("exit-settings", "돌아가기", false)
                                .on_click(cx.listener(|s, _, w, cx| s.ai_page(Page::Scene, w, cx))),
                        ),
                )
                .child(body)
                .when(!p.status.is_empty(), |d| {
                    d.child(
                        help(p.status.clone())
                            .px_4()
                            .pb_2()
                            .text_color(tone(ACCENT)),
                    )
                })
                .child(footer),
        )
    }
}
