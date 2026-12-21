use super::{desk::label, preferences::*, *};
impl Studio {
    pub(super) fn backup_page(&self, cx: &mut Context<Self>) -> Div {
        let c = &self.cloud;
        column()
            .flex_shrink_0()
            .gap_4()
            .child(
                card()
                    .child(
                        entry(
                            "자동 백업",
                            "하루 한 번 이 기기에 저장하고 최근 7개를 보관합니다.",
                        )
                        .child(
                            switch("auto-backup", c.automatic_backup())
                                .on_click(cx.listener(|s, _, w, cx| s.toggle_backup(w, cx))),
                        ),
                    )
                    .when_some(c.snapshot.as_ref(), |r, (day, path)| {
                        let path = path.clone();
                        r.child(divider()).child(
                            entry("최근 자동 백업", day.to_string()).child(
                                button("show-backup", "백업 보기", false)
                                    .on_click(move |_, _, cx| cx.reveal_path(&path)),
                            ),
                        )
                    })
                    .child(divider())
                    .child(
                        entry(
                            "수동 백업",
                            "저장 위치를 직접 선택해 보관함 사본을 만듭니다.",
                        )
                        .child(
                            button("backup-now", "지금 백업", false)
                                .on_click(cx.listener(|s, _, w, cx| s.backup(w, cx))),
                        ),
                    ),
            )
            .child(
                label("백업은 암호화되지 않습니다. 원본 영상은 별도로 보관하세요.")
                    .whitespace_normal(),
            )
            .when(c.failed, |r| {
                r.child(
                    label(c.status.clone())
                        .whitespace_normal()
                        .text_color(tone(DANGER)),
                )
            })
    }
    pub(super) fn cloud_content(&self, cx: &mut Context<Self>) -> Div {
        let c = &self.cloud;
        let mut panel = column().gap_3().flex_shrink_0();
        if let Some(items) = &c.history {
            let mut list = column()
                .id("cloud-versions")
                .overflow_y_scroll()
                .max_h(px(400.))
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
                                .text_color(tone(INK)),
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
            panel=panel.child(card()
                .child(entry("연결된 폴더",v.path.display().to_string())
                    .child(button("check-cloud","연결 확인",false).on_click(cx.listener(|s,_,_,cx|s.check_vault(cx))))
                    .child(button("detach-cloud","연결 해제",false).on_click(cx.listener(|s,_,_,cx|s.disconnect_vault(cx)))))
                .child(divider()).child(entry("자동 동기화","15초마다 노트, 폴더, 첨부 이미지, 휴지통과 변경 기록을 확인합니다.")
                    .child(switch("auto-cloud",v.auto).on_click(cx.listener(|s,_,w,cx|s.enable_cloud(w,cx)))))
                .child(divider()).child(entry("영상 대본 포함","대사, AI 초안, 참고 자료와 요청문을 동기화합니다. 원본 영상은 기기마다 다시 연결하세요.")
                    .child(switch("cloud-video",v.video).on_click(cx.listener(|s,_,w,cx|s.toggle_video_sync(w,cx))))));
            if v.auto && !c.busy {
                panel = panel.child(
                    row()
                        .gap_2()
                        .child(
                            button("sync-now", "지금 동기화", true)
                                .on_click(cx.listener(|s, _, w, cx| s.sync_cloud(w, cx))),
                        )
                        .child(
                            button("sync-history", "충돌 및 이전 버전", false)
                                .on_click(cx.listener(|s, _, w, cx| s.show_history(w, cx))),
                        ),
                )
            }
        } else {
            panel=panel.child(card().child(entry("동기화 폴더",if cfg!(windows){"동기화 서비스의 빈 폴더나 기존 이어록 보관함을 선택하세요."}else{"iCloud Drive 안에 빈 폴더를 만들거나 다른 Mac에서 연결한 이어록 폴더를 선택하세요."})
                .child(button("choose-cloud","폴더 선택",true).on_click(cx.listener(|s,_,w,cx|s.choose_vault(w,cx))))));
        }
        panel = panel
            .child(
                label("폴더에 접근할 수 있는 사람은 노트와 변경 기록을 읽을 수 있어요.")
                    .whitespace_normal(),
            )
            .when(c.busy, |r| r.child(label("동기화 중…")));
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
                    .text_color(tone(ACCENT)),
            )
        })
    }
}
