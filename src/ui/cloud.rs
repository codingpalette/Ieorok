use super::desk::label;
use super::*;
impl Studio {
    pub(super) fn cloud_panel(&self, cx: &mut Context<Self>) -> Div {
        let c = &self.cloud;
        let mut panel = column()
            .flex_shrink_0()
            .px_5()
            .py_3()
            .gap_2()
            .bg(rgb(PAPER))
            .border_b_1()
            .border_color(rgb(BORDER))
            .child(
                row()
                    .justify_between()
                    .child(bold().child("보관함 및 동기화"))
                    .child(button("close-cloud", "닫기", false).on_click(cx.listener(
                        |s, _, _, cx| {
                            s.cloud.panel = false;
                            cx.notify()
                        },
                    ))),
            );
        if let Some(v) = &c.vault {
            panel = panel
                .child(label(v.path.display().to_string()).whitespace_normal())
                .child(
                    row()
                        .when(!c.busy, |r| {
                            r.child(
                                button(
                                    "auto-cloud",
                                    if v.auto {
                                        "자동 동기화 끄기"
                                    } else {
                                        "자동 동기화 켜기"
                                    },
                                    !v.auto,
                                )
                                .on_click(cx.listener(|s, _, w, cx| s.enable_cloud(w, cx))),
                            )
                        })
                        .when(!c.busy,|r|r.child(button("cloud-video",if v.video{"영상 대본 끄기"}else{"영상 대본 켜기"},v.video).on_click(cx.listener(|s,_,w,cx|s.toggle_video_sync(w,cx)))))
                        .when(v.auto && !c.busy, |r| {
                            r.child(
                                button("sync-now", "지금 동기화", true)
                                    .on_click(cx.listener(|s, _, w, cx| s.sync_cloud(w, cx))),
                            )
                        })
                        .when(c.busy, |r| r.child(label("동기화 중…")))
                        .flex_wrap()
                        .gap_2()
                        .child(
                            button("check-cloud", "연결 확인", false)
                                .on_click(cx.listener(|s, _, _, cx| s.check_vault(cx))),
                        )
                        .child(
                            button("detach-cloud", "연결 해제", false)
                                .on_click(cx.listener(|s, _, _, cx| s.disconnect_vault(cx))),
                        ),
                ).child(label("영상 대본을 켜면 대사와 AI 초안, 참고 자료, 요청문도 동기화해요. 원본 영상은 기기마다 다시 연결하세요.").whitespace_normal());
        } else {
            panel=panel.child(label(if cfg!(windows){"동기화 서비스의 빈 폴더나 기존 이어록 폴더를 선택하세요."}else{"iCloud Drive 안에 빈 폴더를 만들거나 다른 Mac에서 연결한 이어록 폴더를 선택하세요."}).whitespace_normal())
 .child(row().child(button("choose-cloud","폴더 선택",true).on_click(cx.listener(|s,_,w,cx|s.choose_vault(w,cx)))));
        }
        panel = panel.child(
            label("켜면 휴지통을 포함한 일반 노트, 폴더, 이미지와 변경 기록을 15초마다 동기화합니다. 폴더 접근자는 내용을 읽을 수 있어요.")
                .whitespace_normal(),
        );
        panel.when(!c.status.is_empty(), |p| {
            p.child(
                label(c.status.clone())
                    .whitespace_normal()
                    .text_color(rgb(ACCENT)),
            )
        })
    }
}
