use super::desk::label;
use super::*;
impl Studio {
    pub(super) fn cloud_panel(&self, cx: &mut Context<Self>) -> Div {
        column().flex_shrink_0().max_h(px(324.)).child(
            column()
                .id("cloud-panel-scroll")
                .max_h(px(324.))
                .overflow_y_scroll()
                .child(self.cloud_content(cx)),
        )
    }
    fn cloud_content(&self, cx: &mut Context<Self>) -> Div {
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
                            s.cloud.history = None;
                            s.cloud.panel = false;
                            cx.notify()
                        },
                    ))),
            );
        if let Some(items) = &c.history {
            let mut list = column()
                .id("cloud-versions")
                .overflow_y_scroll()
                .max_h(px(225.))
                .gap_2();
            for (i, item) in items.iter().enumerate() {
                let state = if item.conflict {
                    "충돌"
                } else if item.current {
                    "현재"
                } else {
                    "이전"
                };
                let mut line = row().flex_shrink_0().justify_between().gap_2().child(
                    column()
                        .flex_1()
                        .min_w_0()
                        .child(
                            label(format!("{} · {}", state, item.title))
                                .whitespace_normal()
                                .text_color(rgb(INK)),
                        )
                        .child(label(item.preview.clone()).whitespace_normal()),
                );
                if !item.current && !c.busy {
                    line = line.child(
                        button(
                            "version-choice",
                            if item.conflict { "선택" } else { "복구" },
                            item.conflict,
                        )
                        .id(("choice", i))
                        .on_click(cx.listener(move |s, _, w, cx| s.restore_version(i, w, cx))),
                    )
                }
                list = list.child(line);
            }
            return panel
                .child(
                    row()
                        .gap_2()
                        .child(button("back-sync", "돌아가기", false).on_click(cx.listener(
                            |s, _, _, cx| {
                                s.cloud.history = None;
                                cx.notify()
                            },
                        )))
                        .child(
                            label(if items.is_empty() {
                                "동기화한 기록이 없어요."
                            } else {
                                "전체 충돌과 선택한 노트의 기록 · 보는 동안 자동 동기화 일시 정지"
                            })
                            .whitespace_normal(),
                        ),
                )
                .child(list);
        }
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
                        .when(!c.busy,|r|r.child(button("cloud-video",if v.video{"영상 대본 끄기"}else{"영상 대본 켜기"},false).on_click(cx.listener(|s,_,w,cx|s.toggle_video_sync(w,cx)))))
                        .when(v.auto && !c.busy, |r| {
                            r.child(
                                button("sync-now", "지금 동기화", true)
                                    .on_click(cx.listener(|s, _, w, cx| s.sync_cloud(w, cx))),
                            )
                        })
                        .when(!c.busy && v.auto,|r|r.child(button("sync-history","충돌 및 이전 버전",false).on_click(cx.listener(|s,_,w,cx|s.show_history(w,cx)))))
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
        let enabled = c.automatic_backup();
        panel = panel.child(
            row()
                .flex_wrap()
                .gap_2()
                .when(!c.busy, |r| {
                    r.child(
                        button(
                            "auto-backup",
                            if enabled {
                                "자동 백업 끄기"
                            } else {
                                "자동 백업 켜기"
                            },
                            false,
                        )
                        .on_click(cx.listener(|s, _, w, cx| s.toggle_backup(w, cx))),
                    )
                })
                .when_some(c.snapshot.as_ref(), |r, (day, path)| {
                    let path = path.clone();
                    r.child(
                        button("reveal-backup", "백업 보기", false)
                            .on_click(move |_, _, cx| cx.reveal_path(&path)),
                    )
                    .child(label(format!("최근 백업 {day}")))
                })
                .child(label("기기 안에 하루 한 번 · 최근 7개 보관").whitespace_normal()),
        );
        panel = panel.child(
            label("15초마다 노트, 휴지통, 폴더, 이미지와 기록을 동기화해요. 폴더 접근자는 내용을 볼 수 있어요.")
                .whitespace_normal(),
        );
        if c.vault.as_ref().is_some_and(|v| v.auto) {
            panel = panel.child(
                label(if c.waiting > 0 {
                    "편집을 마치고 다른 노트를 선택하거나 폴더 다운로드를 확인하세요."
                } else {
                    "다른 기기에 도착하는 시간은 클라우드 서비스에 따라 달라요."
                })
                .whitespace_normal(),
            )
        }
        panel.when(!c.status.is_empty(), |p| {
            p.child(
                label(c.status.clone())
                    .whitespace_normal()
                    .text_color(rgb(ACCENT)),
            )
        })
    }
}
