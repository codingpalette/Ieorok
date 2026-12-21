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
                        .flex_wrap()
                        .gap_2()
                        .child(
                            button("check-cloud", "연결 확인", true)
                                .on_click(cx.listener(|s, _, _, cx| s.check_vault(cx))),
                        )
                        .child(
                            button("detach-cloud", "연결 해제", false)
                                .on_click(cx.listener(|s, _, _, cx| s.disconnect_vault(cx))),
                        ),
                );
        } else {
            panel=panel.child(label(if cfg!(windows){"동기화 서비스의 빈 폴더나 기존 이어록 폴더를 선택하세요."}else{"iCloud Drive 안에 빈 폴더를 만들거나 다른 Mac에서 연결한 이어록 폴더를 선택하세요."}).whitespace_normal())
 .child(row().child(button("choose-cloud","폴더 선택",true).on_click(cx.listener(|s,_,w,cx|s.choose_vault(w,cx)))));
        }
        panel = panel.child(
            label("이 버전은 폴더 연결만 지원합니다. 노트는 이 기기에 보관됩니다.")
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
