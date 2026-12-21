use super::{desk::label, preferences::*, *};
use crate::{
    profiles::Provider,
    settings::{SPEEDS, STEPS},
};

pub(crate) struct HookFields {
    name: Entity<InputState>,
    url: Entity<InputState>,
    key: Entity<InputState>,
    error: String,
}
impl Studio {
    pub(super) fn video_page(&self, cx: &mut Context<Self>) -> Div {
        let playback = self.prefs.playback;
        let mut speeds = row().gap_1().flex_wrap();
        for (i, speed) in SPEEDS.into_iter().enumerate() {
            speeds = speeds.child(
                button("speed", "", playback.speed_index == i)
                    .id(("speed", i))
                    .px_2()
                    .child(format!("{speed}×"))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.change_preferences(|p| p.playback.speed_index = i, cx);
                        s.speed = s.prefs.playback.speed();
                    })),
            )
        }
        let mut steps = row().gap_1().flex_wrap();
        for (i, sec) in STEPS.into_iter().enumerate() {
            steps = steps.child(
                button("seek", "", playback.seek == sec)
                    .id(("seek", i))
                    .child(format!("{sec}초"))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.change_preferences(|p| p.playback.seek = sec, cx)
                    })),
            )
        }
        column()
            .flex_shrink_0()
            .gap_3()
            .child(
                card()
                    .child(
                        entry("기본 재생 속도", "현재 영상과 새 영상에 적용합니다.").child(speeds),
                    )
                    .child(divider())
                    .child(entry("앞뒤 이동 시간", "이동 버튼과 단축키에 적용합니다.").child(steps))
                    .child(divider())
                    .child(
                        entry(
                            "대사 입력 후 재생",
                            platform::shortcut(
                                "⌘ Enter로 대사를 확정하면 영상을 재생합니다.",
                                "Ctrl+Enter로 대사를 확정하면 영상을 재생합니다.",
                            ),
                        )
                        .child(switch("resume", playback.resume).on_click(
                            cx.listener(|s, _, _, cx| {
                                s.change_preferences(|p| p.playback.resume = !p.playback.resume, cx)
                            }),
                        )),
                    ),
            )
            .child(label(
                "재생 화면에서 직접 바꾼 속도는 해당 영상에만 적용됩니다.",
            ))
    }
    fn add_hook(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.hook_fields = Some(HookFields {
            name: cx.new(|cx| InputState::new(w, cx).placeholder("Bot 표시 이름")),
            url: cx.new(|cx| {
                InputState::new(w, cx)
                    .placeholder("Grok Bot 루틴 HTTPS 웹훅 주소")
                    .masked(true)
            }),
            key: cx.new(|cx| InputState::new(w, cx).placeholder("웹훅 키").masked(true)),
            error: String::new(),
        });
        if let Some(f) = &self.hook_fields {
            w.focus(&f.name.focus_handle(cx))
        }
        cx.notify()
    }
    fn save_hook(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(f) = &mut self.hook_fields else {
            return;
        };
        let name = f.name.read(cx).value().trim().to_string();
        if name.is_empty() || name.chars().count() > 24 || self.hooks.keys().any(|k| k.0 == name) {
            f.error = "겹치지 않는 이름을 1~24자로 입력하세요.".into();
        } else {
            match crate::ai::Hook::new(&f.url.read(cx).value(), &f.key.read(cx).value()) {
                Ok(mut hook) => {
                    hook.remote = self.gateway.as_ref().map(|g| g.inbox.clone());
                    let route = (name, format!("settings:{}", uuid::Uuid::new_v4()));
                    self.hooks.insert(route.clone(), hook);
                    self.default_bot = Some(route);
                    self.hook_fields = None;
                    w.focus(&self.focus);
                }
                Err(e) => f.error = e,
            }
        }
        cx.notify()
    }
    pub(super) fn ai_settings(&self, cx: &mut Context<Self>) -> Div {
        let chosen = self.default_provider();
        let mut options = row().gap_2().flex_wrap();
        for (i, id) in [Provider::Mac, Provider::Codex].into_iter().enumerate() {
            if cfg!(windows) && id == Provider::Mac {
                continue;
            }
            options = options.child(
                button("base", "", chosen == id)
                    .id(("base", i))
                    .child(id.label())
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.change_preferences(|p| p.codex_default = id == Provider::Codex, cx);
                        if s.pref_error.is_empty() {
                            s.default_bot = None;
                        }
                    })),
            )
        }
        let mut page=column().flex_shrink_0().gap_3().child(card()
            .child(entry("기본 AI",format!("선택한 AI · {}",chosen.label())).child(options))
            .child(divider()).child(entry("Codex CLI","설치 및 MCP 등록 상태를 확인합니다. 로그인은 별도로 필요합니다.")
                .child(button("cli-status","등록 확인",false).on_click(cx.listener(|s,_,_,cx|s.codex_setup(false,cx)))))
            .when(!self.setup_report.is_empty(),|r|r.child(label(self.setup_report.clone()).whitespace_normal().pb_3())))
            .child(label("새로 여는 노트 AI와 영상 요청에 적용됩니다. 영상에서 따로 지정한 Bot별 설정이 우선합니다.").whitespace_normal())
            .child(row().justify_between().child(bold().child("Grok Bot"))
                .when(self.hook_fields.is_none(),|r|r.child(button("add-bot","Bot 연결",false).on_click(cx.listener(|s,_,w,cx|s.add_hook(w,cx))))));
        if let Some(f) = &self.hook_fields {
            page = page.child(
                card()
                    .py_3()
                    .gap_2()
                    .child(Input::new(&f.name))
                    .child(Input::new(&f.url))
                    .child(Input::new(&f.key))
                    .child(
                        label(
                            "연결 정보를 확인해 저장합니다. 실제 요청 시 선택한 자료가 전달됩니다.",
                        )
                        .whitespace_normal(),
                    )
                    .when(!f.error.is_empty(), |r| {
                        r.child(label(f.error.clone()).text_color(tone(DANGER)))
                    })
                    .child(
                        row()
                            .gap_2()
                            .child(
                                button("commit-hook", "이번 실행의 기본 AI로 사용", true)
                                    .on_click(cx.listener(|s, _, w, cx| s.save_hook(w, cx))),
                            )
                            .child(button("cancel-hook", "취소", false).on_click(cx.listener(
                                |s, _, w, cx| {
                                    s.hook_fields = None;
                                    w.focus(&s.focus);
                                    cx.notify()
                                },
                            ))),
                    ),
            )
        }
        let mut routes = self.hooks.keys().cloned().collect::<Vec<_>>();
        routes.sort();
        for (i, route) in routes.into_iter().enumerate() {
            let active = self.default_bot.as_ref() == Some(&route);
            let name = Provider::Grok(route.0.clone(), route.1.clone()).label();
            let key = route.clone();
            page = page.child(
                card().child(
                    entry(name, "이번 실행에서만 사용")
                        .child(
                            button(
                                "hook",
                                if active {
                                    "선택됨"
                                } else {
                                    "기본으로 사용"
                                },
                                active,
                            )
                            .id(("hook", i))
                            .on_click(cx.listener(
                                move |s, _, _, cx| {
                                    s.default_bot = Some(key.clone());
                                    cx.notify()
                                },
                            )),
                        )
                        .when(route.1.starts_with("settings:"), |r| {
                            r.child(
                                button("remove-hook", "연결 해제", false)
                                    .id(("remove-hook", i))
                                    .on_click(cx.listener(move |s, _, _, cx| {
                                        s.hooks.remove(&route);
                                        if s.default_bot.as_ref() == Some(&route) {
                                            s.default_bot = None
                                        }
                                        cx.notify()
                                    })),
                            )
                        }),
                ),
            )
        }
        page.child(label("웹훅 주소와 키는 앱을 종료하면 사라집니다. 다시 시작하면 저장된 기본 AI로 돌아갑니다.").whitespace_normal())
    }
}
