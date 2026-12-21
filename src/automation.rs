use super::*;
use crate::{
    ai::{self, Engine},
    assistant::Panel,
    profiles::{Profile, Provider},
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

pub enum Page {
    Profile {
        id: Provider,
        name: Entity<InputState>,
        prompt: Entity<InputState>,
        handoff: Entity<InputState>,
        reviewer: Option<Provider>,
    },
    Mcp,
    Scene,
    Draft(crate::draft::Draft),
    References {
        link: Entity<InputState>,
        text: Entity<InputState>,
    },
    Setup {
        url: Entity<InputState>,
        key: Entity<InputState>,
    },
}

pub struct Running {
    pub progress: String,
    pub stop: Arc<AtomicBool>,
    _task: Task<()>,
}
impl Drop for Running {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

impl Panel {
    pub(crate) fn route(&self) -> (String, String) {
        self.bots
            .active()
            .map(|b| (b.name.clone(), b.target.clone()))
            .unwrap_or_default()
    }
}

impl Studio {
    pub fn references(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let link = cx.new(|cx| InputState::new(w, cx).placeholder("YouTube 링크"));
        let text = cx.new(|cx| {
            InputState::new(w, cx)
                .multi_line(true)
                .rows(3)
                .placeholder("선택 사항 · 자막이나 스크립트 붙여넣기")
        });
        self.ai_page(Page::References { link, text }, w, cx);
    }

    pub fn edit_ref(&mut self, index: usize, remove: bool, cx: &mut Context<Self>) {
        let (Some(p), Some(movie)) = (&mut self.assistant, &self.movie) else {
            return;
        };
        if p.ref_error || p.job.is_some() {
            return;
        }
        let mut updated = p.refs.clone();
        if index >= updated.len() {
            return;
        }
        if remove {
            updated.remove(index);
        } else {
            updated[index].enabled = !updated[index].enabled;
        }
        match crate::references::save(&movie.script, &updated) {
            Ok(()) => {
                p.refs = updated;
                p.status.clear();
            }
            Err(e) => p.status = e,
        }
        cx.notify();
    }

    pub fn analyze_ref(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let (Some(p), Some(movie)) = (&self.assistant, self.movie.clone()) else {
            return;
        };
        let Page::References { link, text } = &p.page else {
            return;
        };
        if p.job.is_some() || p.ref_error {
            return;
        }
        let url = link.read(cx).value().to_string();
        let transcript = text.read(cx).value().to_string();
        let engine = self.engine(p);
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let task = cx.spawn_in(w, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { crate::references::analyze(&engine, &url, &transcript, &flag) })
                .await;
            let _ = this.update_in(cx, |s, w, cx| {
                let Some(p) = &mut s.assistant else { return };
                p.job = None;
                match result {
                    Ok(reference) => {
                        let mut items = p.refs.clone();
                        items.retain(|r| r.url != reference.url);
                        items.insert(0, reference);
                        match crate::references::save(&movie.script, &items) {
                            Ok(()) => {
                                p.refs = items;
                                p.status = "분석 결과를 저장하고 추천에 반영했어요.".into();
                                if let Page::References { link, text } = &p.page {
                                    link.update(cx, |v, cx| v.set_value("", w, cx));
                                    text.update(cx, |v, cx| v.set_value("", w, cx));
                                }
                            }
                            Err(e) => p.status = e,
                        }
                    }
                    Err(e) => p.status = e,
                }
                cx.notify();
            });
        });
        let p = self.assistant.as_mut().unwrap();
        p.job = Some(Running {
            progress: "참고 영상의 말투와 대사 호흡을 분석하고 있어요.".into(),
            stop,
            _task: task,
        });
        cx.notify();
    }

    pub fn default_provider(&self) -> Provider {
        if let Some((name, target)) = self
            .default_bot
            .as_ref()
            .filter(|route| self.hooks.contains_key(*route))
        {
            Provider::Grok(name.clone(), target.clone())
        } else {
            self.prefs.base_ai()
        }
    }
    pub fn engine(&self, p: &Panel) -> Engine {
        if let Some(engine) = self.engines.get(&p.route()) {
            return engine.clone();
        }
        if let Some(hook) = self
            .default_bot
            .as_ref()
            .and_then(|route| self.hooks.get(route))
        {
            return Engine::Bot(hook.clone());
        }
        if self.prefs.base_ai() == Provider::Mac {
            Engine::Mac
        } else {
            Engine::Codex
        }
    }
    pub fn ai_page(&mut self, page: Page, w: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = &mut self.assistant else { return };
        if p.job.is_some() {
            return;
        }
        p.status.clear();
        p.preview = false;
        p.page = page;
        w.focus(&self.focus);
        cx.notify();
    }

    pub fn provider(&self, p: &Panel) -> Provider {
        if !self.engines.contains_key(&p.route()) {
            return self.default_provider();
        }
        match self.engine(p) {
            Engine::Mac => Provider::Mac,
            Engine::Codex => Provider::Codex,
            Engine::Bot(_) => {
                let (name, target) = p.route();
                Provider::Grok(name, target)
            }
        }
    }
    pub fn resolve_reviewer(&self, id: &Provider) -> Result<Engine, String> {
        match id {
            Provider::Mac => Ok(Engine::Mac),
            Provider::Codex if codex::binary().is_some() => Ok(Engine::Codex),
            Provider::Codex => Err("검토용 Codex CLI를 설치하고 로그인하세요.".into()),
            Provider::Grok(name, target) => self
                .hooks
                .get(&(name.clone(), target.clone()))
                .cloned()
                .map(Engine::Bot)
                .ok_or_else(|| {
                    format!(
                        "{}의 루틴 연결을 설정하거나 검토자를 바꿔 주세요.",
                        id.label()
                    )
                }),
        }
    }
    pub fn team_summary(&self, p: &Panel, count: usize) -> String {
        let Ok(db) = &self.profiles else {
            return "profiles.json을 읽을 수 없어요. 파일을 확인하세요.".into();
        };
        let id = self.provider(p);
        let profile = db.get(&id);
        match &profile.reviewer {
            Some(key) => format!(
                "{} → {}  ·  장면과 요청 공유  ·  최대 {}회",
                profile.label(&id),
                db.get(key).label(key),
                count * 2
            ),
            None => format!("{}  ·  단독 작성", profile.label(&id)),
        }
    }
    fn team(&self, p: &Panel) -> Result<crate::profiles::Team, String> {
        self.profiles
            .as_ref()
            .map_err(|_| "profiles.json을 읽을 수 없어요. 파일을 확인하세요.")?
            .team(&self.provider(p), self.engine(p), |id| {
                self.resolve_reviewer(id)
            })
    }
    pub fn profile_editor(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let (Some(p), Ok(db)) = (&self.assistant, &self.profiles) else {
            return;
        };
        let id = self.provider(p);
        let profile = db.get(&id);
        let name = cx.new(|cx| {
            InputState::new(w, cx)
                .default_value(profile.name)
                .placeholder("표시 이름 · 최대 24자")
        });
        let prompt = cx.new(|cx| {
            InputState::new(w, cx)
                .default_value(profile.prompt)
                .multi_line(true)
                .rows(3)
                .placeholder("이 AI의 역할과 말투 · 최대 500자")
        });
        let handoff = cx.new(|cx| {
            InputState::new(w, cx)
                .default_value(profile.handoff)
                .multi_line(true)
                .rows(3)
                .placeholder("검토할 내용과 수정 기준 · 최대 300자")
        });
        self.ai_page(
            Page::Profile {
                id,
                name,
                prompt,
                handoff,
                reviewer: profile.reviewer,
            },
            w,
            cx,
        );
    }
    pub fn save_profile(&mut self, reset: bool, w: &mut Window, cx: &mut Context<Self>) {
        let (Some(p), Ok(db)) = (&mut self.assistant, &mut self.profiles) else {
            return;
        };
        let Page::Profile {
            id,
            name,
            prompt,
            handoff,
            reviewer,
        } = &p.page
        else {
            return;
        };
        let profile = if reset {
            Profile::default()
        } else {
            Profile {
                name: name.read(cx).value().trim().to_string(),
                prompt: prompt.read(cx).value().trim().to_string(),
                handoff: handoff.read(cx).value().trim().to_string(),
                reviewer: reviewer.clone(),
            }
        };
        match db.save(&folder().join("profiles.json"), id, profile) {
            Ok(()) => self.ai_page(Page::Scene, w, cx),
            Err(e) => {
                p.status = e.into();
                cx.notify();
            }
        }
    }
    pub fn setup_engine(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let url = cx.new(|cx| InputState::new(w, cx).placeholder("루틴의 POST 주소 (https://…)"));
        let key = cx.new(|cx| {
            InputState::new(w, cx)
                .masked(true)
                .placeholder("웹훅 키 또는 Bearer 헤더")
        });
        self.ai_page(Page::Setup { url, key }, w, cx);
    }

    pub fn codex_setup(&mut self, install: bool, cx: &mut Context<Self>) {
        if self.setup_busy {
            return;
        }
        self.setup_busy = true;
        self.setup_report = "Codex CLI와 MCP 설정을 확인하고 있어요.".into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let report = cx
                .background_executor()
                .spawn(async move { crate::setup::connect(install).unwrap_or_else(str::to_owned) })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.setup_report = report;
                s.setup_busy = false;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn toggle_tunnel(&mut self, cx: &mut Context<Self>) {
        let (Some(gateway), Some(p)) = (&mut self.gateway, &mut self.assistant) else {
            return;
        };
        if gateway.tunnel.take().is_some() {
            gateway.clear_connection();
            p.status = "임시 HTTPS를 종료했어요. 인증 키를 만료하려면 서버도 종료하세요.".into();
        } else {
            match crate::tunnel::Tunnel::start(gateway.port) {
                Ok(tunnel) => {
                    gateway.clear_connection();
                    gateway.tunnel = Some(tunnel);
                    p.status.clear();
                }
                Err(e) => p.status = e.into(),
            }
        }
        cx.notify();
    }
    pub fn choose_codex(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = &mut self.assistant else { return };
        if codex::binary().is_none() {
            p.status =
                "이 기기에서 Codex CLI를 찾지 못했어요. 설치 후 codex login을 실행하세요.".into();
            cx.notify();
            return;
        }
        self.engines.insert(p.route(), Engine::Codex);
        self.ai_page(Page::Scene, w, cx);
    }
    pub fn toggle_gateway(&mut self, cx: &mut Context<Self>) {
        let message = if self.gateway.take().is_some() {
            self.hooks.retain(|_, h| h.remote.is_none());
            self.engines
                .retain(|_, e| !matches!(e,Engine::Bot(h) if h.remote.is_some()));
            if let Some(a) = self.session() {
                a.lead = Provider::initial();
                a.reviewer = None;
            }
            "원격 MCP 서버를 종료했어요. 연결 키가 만료됐어요.".to_string()
        } else {
            let token = format!(
                "{}{}",
                uuid::Uuid::new_v4().simple(),
                uuid::Uuid::new_v4().simple()
            );
            match crate::remote::Gateway::start(crate::remote::PORT, token) {
                Ok(gateway) => {
                    self.gateway = Some(gateway);
                    "로컬 서버를 시작했어요. HTTPS 연결을 설정하세요.".to_string()
                }
                Err(msg) => msg,
            }
        };
        if let Some(p) = &mut self.assistant {
            p.status = message
        } else if let Some(a) = self.session() {
            a.status = message
        }
        cx.notify();
    }
    pub fn set_engine(&mut self, bot: bool, w: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = &mut self.assistant else { return };
        let Page::Setup { url, key } = &p.page else {
            return;
        };
        if bot {
            match ai::Hook::new(&url.read(cx).value(), &key.read(cx).value()) {
                Ok(mut hook) => {
                    hook.remote = self.gateway.as_ref().map(|g| g.inbox.clone());
                    self.hooks.insert(p.route(), hook.clone());
                    self.engines.insert(p.route(), Engine::Bot(hook));
                }
                Err(e) => {
                    p.status = e;
                    cx.notify();
                    return;
                }
            }
        } else {
            self.engines.insert(
                p.route(),
                if cfg!(windows) {
                    Engine::Codex
                } else {
                    Engine::Mac
                },
            );
        }
        self.ai_page(Page::Scene, w, cx);
    }

    pub fn cancel_ai(&mut self, cx: &mut Context<Self>) {
        if let Some(p) = &mut self.assistant {
            p.job = None;
            p.status = if matches!(p.page, Page::Draft(_)) {
                "완료된 구간은 저장했어요. 이미 전달한 외부 요청은 계속될 수 있어요."
            } else {
                "중지했어요. 이미 전달한 외부 요청은 계속될 수 있어요."
            }
            .into();
            cx.notify();
        }
    }

    pub fn recommend(&mut self, cx: &mut Context<Self>) {
        let Some(p) = &self.assistant else { return };
        let Some(image) = p.image.clone() else { return };
        if p.job.is_some() {
            return;
        }
        if p.notes.read(cx).value().encode_utf16().count() > 360 {
            self.assistant.as_mut().unwrap().status =
                "요청 사항을 360자 이내로 줄여 주세요.".into();
            cx.notify();
            return;
        }
        let engine = match self.team(p) {
            Ok(engine) => engine,
            Err(e) => {
                self.assistant.as_mut().unwrap().status = e;
                cx.notify();
                return;
            }
        };
        let text = p.request(&self.cues, cx);
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let progress = format!("{}\n대사 5개를 준비하고 있어요.", self.team_summary(p, 1));
        let task = cx.spawn(async move |this, cx| {
            let answer = cx
                .background_executor()
                .spawn(async move {
                    engine.run(
                        &folder().join("Exchange"),
                        &text,
                        Some(&image.bytes),
                        ai::Mode::Scene,
                        &flag,
                    )
                })
                .await;
            let _ = this.update(cx, |studio, cx| {
                if let Some(p) = studio.assistant.as_mut() {
                    p.job = None;
                    match answer {
                        Ok(lines) => {
                            p.responses = lines;
                            p.status.clear();
                            p.preview = false;
                        }
                        Err(e) => p.status = e,
                    }
                    cx.notify();
                }
            });
        });
        let p = self.assistant.as_mut().unwrap();
        p.status.clear();
        p.job = Some(Running {
            progress,
            stop,
            _task: task,
        });
        cx.notify();
    }
}

impl Studio {
    pub fn open_draft(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(movie) = &self.movie else { return };
        match crate::draft::Draft::load(&movie.script.with_extension("draft.json")) {
            Ok(d) => self.ai_page(Page::Draft(d), w, cx),
            Err(_) => {
                if let Some(p) = &mut self.assistant {
                    p.status = "기존 초안 파일을 읽지 못했어요. 파일을 확인하세요.".into();
                    cx.notify();
                }
            }
        }
    }

    pub fn discard_draft(&mut self, cx: &mut Context<Self>) {
        let (Some(movie), Some(p)) = (&self.movie, &mut self.assistant) else {
            return;
        };
        let Page::Draft(d) = &mut p.page else { return };
        if !d.confirming {
            d.confirming = true;
            p.status = "초안을 모두 지우려면 한 번 더 누르세요. 기존 대사는 유지돼요.".into();
        } else {
            let blank = crate::draft::Draft::default();
            match blank.save(&movie.script.with_extension("draft.json")) {
                Ok(()) => {
                    *d = blank;
                    p.status.clear();
                }
                Err(e) => p.status = e,
            }
        }
        cx.notify();
    }

    pub fn apply_draft(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let (Some(movie), Some(p)) = (&self.movie, &mut self.assistant) else {
            return;
        };
        let Page::Draft(d) = &p.page else { return };
        let (merged, left) = d.merge(self.duration, &self.cues);
        let count = merged.len() - self.cues.len();
        if count == 0 {
            p.status = "추가할 수 있는 빈 구간을 선택하세요.".into();
            cx.notify();
            return;
        }
        let saved = library::apply(&movie.script, &merged, &left);
        if saved.is_err() {
            p.status = "대사를 저장하지 못해 초안을 유지했어요.".into();
            cx.notify();
            return;
        }
        self.cues = merged;
        self.dirty = false;
        self.close_assistant(w, cx);
        self.message = format!("초안에서 대사 {count}개 추가됨");
        cx.notify();
    }

    pub fn run_draft(&mut self, cx: &mut Context<Self>) {
        let (Some(movie), Some(p)) = (self.movie.clone(), &self.assistant) else {
            return;
        };
        let Page::Draft(d) = &p.page else { return };
        let duration = self.duration;
        let times = d.plan(duration, &self.cues);
        let total = times.len();
        if p.job.is_some() || total == 0 {
            return;
        }
        let engine = match self.team(p) {
            Ok(engine) => engine,
            Err(e) => {
                self.assistant.as_mut().unwrap().status = e;
                cx.notify();
                return;
            }
        };
        let profile = p
            .bots
            .active()
            .map(|b| b.instruction.clone())
            .unwrap_or_default();
        let notes = p.notes.read(cx).value();
        if notes.encode_utf16().count() > 360 {
            self.assistant.as_mut().unwrap().status =
                "돌아가서 요청 사항을 360자 이내로 줄여 주세요.".into();
            cx.notify();
            return;
        }
        let notes = crate::references::with_styles(&notes, &p.refs);
        let path = movie.script.with_extension("draft.json");
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let task = cx.spawn(async move |this, cx| {
            let mut missed = 0;
            let local = engine.local_only();
            let mut consecutive_errors = 0;
            for (i, ms) in times.into_iter().enumerate() {
                if flag.load(Ordering::Acquire) {
                    return;
                }
                let Ok(Some(prompt)) = this.update(cx, |s, cx| {
                    let p = s.assistant.as_mut()?;
                    let Page::Draft(d) = &p.page else { return None };
                    p.job.as_mut()?.progress = format!(
                        "전체 초안  ·  {} / {}  ·  {}\n완료된 구간은 자동으로 저장돼요.",
                        i + 1,
                        total,
                        script::stamp(ms)
                    );
                    cx.notify();
                    Some(d.prompt(ms, duration, &s.cues, &notes, &profile))
                }) else {
                    return;
                };
                let (engine, movie, stop) = (engine.clone(), movie.clone(), flag.clone());
                let cue = cx
                    .background_executor()
                    .spawn(async move {
                        crate::draft::generate(&engine, &movie.path, ms, duration, &prompt, &stop)
                    })
                    .await;
                if flag.load(Ordering::Acquire) {
                    return;
                }
                let keep_going = this.update(cx, |s, cx| {
                    let Some(p) = &mut s.assistant else {
                        return false;
                    };
                    let Page::Draft(d) = &mut p.page else {
                        return false;
                    };
                    if cue.is_err() {
                        consecutive_errors += 1;
                        missed += 1;
                        // Never automatically send more external jobs after a webhook error.
                        if local && consecutive_errors < 3 && i + 1 < total {
                            return true;
                        }
                    } else {
                        consecutive_errors = 0;
                    }
                    let result = cue.and_then(|cue| d.record(&path, cue));
                    match result {
                        Ok(()) if i + 1 < total => return true,
                        Ok(()) if missed > 0 => {
                            p.status = format!(
                                "{}개 생성 · {missed}개 건너뜀. 빈 구간을 다시 시도할 수 있어요.",
                                total - missed
                            )
                        }
                        Ok(()) => {
                            p.status =
                                format!("{total}개를 만들었어요. 시간을 눌러 장면을 확인하세요.")
                        }
                        Err(e) => p.status = format!("{}에서 중지했어요. {e}", script::stamp(ms)),
                    }
                    p.job = None;
                    cx.notify();
                    false
                });
                if !matches!(keep_going, Ok(true)) {
                    return;
                }
            }
        });
        let p = self.assistant.as_mut().unwrap();
        if let Page::Draft(d) = &mut p.page {
            d.confirming = false
        }
        p.status.clear();
        p.job = Some(Running {
            progress: "전체 초안을 준비하고 있어요.".into(),
            stop,
            _task: task,
        });
        cx.notify();
    }
}
