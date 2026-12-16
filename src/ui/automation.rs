use super::*;
use crate::{
    ai::{self, Engine},
    assistant::Panel,
    automation::Page,
};

pub(super) fn help(s: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(13.))
        .text_color(rgb(MUTED))
        .line_height(px(20.))
        .flex_shrink_0()
        .child(s.into())
}

impl Studio {
    pub(super) fn engine_name(&self, p: &Panel) -> &'static str {
        match self.engine(p) {
            Engine::Mac => "Mac AI",
            Engine::Bot(_) => "Grok 루틴",
        }
    }

    pub(super) fn work_panel(&self, p: &Panel, cx: &mut Context<Self>) -> Option<Div> {
        let shell = column()
            .w(relative(0.405))
            .min_w(px(375.))
            .h_full()
            .bg(rgb(WHITE));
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
            .border_color(rgb(BORDER))
            .gap_2();
        let title;
        match &p.page {
            Page::Scene => return None,
            Page::Setup { url, key } => {
                title = "자동 추천 설정";
                body=body.child(bold().child(format!("사용 중  ·  {}",self.engine_name(p))))
                    .child(help("Mac AI는 Apple Intelligence로 이 기기에서 처리해요. macOS 27부터 이미지를 직접 분석하고, 26에서는 인식한 글자와 장면 분류를 활용해요."))
                    .child(bold().child(format!("그록봇 루틴  ·  {}",p.bots.label())))
                    .child(help("선택한 Bot에 아래 설정문을 보내 웹훅 루틴을 만드세요. Bot의 Mac 파일 접근 권한이 필요해요."))
                    .child(button("copy-guide","루틴 설정문 복사",false).flex_shrink_0().on_click(cx.listener(|s,_,_,cx|{
                        cx.write_to_clipboard(ClipboardItem::new_string(ai::ROUTINE.to_string()));
                        if let Some(p)=&mut s.assistant {p.status="설정문을 복사했어요.".into();}
                        cx.notify();
                    })))
                    .child(Input::new(url).w_full()).child(Input::new(key).w_full())
                    .child(help("키는 앱을 종료할 때까지 메모리에만 보관해요. 자동 요청 시 해당 루틴이 요청문과 캡처 이미지를 읽을 수 있어요. 실제 수신 Bot은 웹훅 주소로 결정돼요."));
                footer = footer
                    .child(
                        button("mac-ai", "Mac AI 사용", false)
                            .flex_1()
                            .on_click(cx.listener(|s, _, w, cx| s.set_engine(false, w, cx))),
                    )
                    .child(
                        button("bot-ai", "Grok 루틴 사용", true)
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
                        .border_color(rgb(BORDER))
                        .child(bold().text_size(px(17.)).child(title))
                        .child(
                            button("exit-settings", "돌아가기", false)
                                .on_click(cx.listener(|s, _, w, cx| s.ai_page(Page::Scene, w, cx))),
                        ),
                )
                .child(body)
                .when(!p.status.is_empty(), |d| {
                    d.child(help(p.status.clone()).px_4().pb_2().text_color(rgb(BLUE)))
                })
                .child(footer),
        )
    }
}
