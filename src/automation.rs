use super::*;
use crate::{
    ai::{self, Engine},
    assistant::Panel,
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

pub enum Page {
    Scene,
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
    fn route(&self) -> String {
        self.bots
            .active()
            .map(|b| format!("{}:{}", b.name, b.target))
            .unwrap_or_default()
    }
}

impl Studio {
    pub fn engine(&self, p: &Panel) -> Engine {
        self.hooks
            .get(&p.route())
            .cloned()
            .map(Engine::Bot)
            .unwrap_or(Engine::Mac)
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

    pub fn setup_engine(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let url = cx.new(|cx| InputState::new(w, cx).placeholder("루틴의 POST 주소 (https://…)"));
        let key = cx.new(|cx| {
            InputState::new(w, cx)
                .masked(true)
                .placeholder("웹훅 키 또는 Bearer 헤더")
        });
        self.ai_page(Page::Setup { url, key }, w, cx);
    }

    pub fn set_engine(&mut self, bot: bool, w: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = &mut self.assistant else { return };
        let Page::Setup { url, key } = &p.page else {
            return;
        };
        if bot {
            match ai::Hook::new(&url.read(cx).value(), &key.read(cx).value()) {
                Ok(hook) => {
                    self.hooks.insert(p.route(), hook);
                }
                Err(e) => {
                    p.status = e;
                    cx.notify();
                    return;
                }
            }
        } else {
            self.hooks.remove(&p.route());
        }
        self.ai_page(Page::Scene, w, cx);
    }

    pub fn cancel_ai(&mut self, cx: &mut Context<Self>) {
        if let Some(p) = &mut self.assistant {
            p.job = None;
            p.status = "이어록에서 중지했어요. 이미 접수된 외부 루틴은 계속될 수 있어요.".into();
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
        let engine = self.engine(p);
        let text = p.request(&self.cues, cx);
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let progress = match &engine {
            Engine::Mac => "Mac에서 다섯 장면을 분석하고 있어요.",
            Engine::Bot(_) => "그록봇에 요청 중입니다. 필요한 경우 로컬 파일 접근을 승인하세요.",
        }
        .to_string();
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
