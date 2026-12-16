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
    fn route(&self) -> String {
        self.bots
            .active()
            .map(|b| format!("{}:{}", b.name, b.target))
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
        let mut updated = p.refs.clone();
        if index >= updated.len() {
            return;
        }
        if remove {
            updated.remove(index);
        } else {
            updated[index].enabled = !updated[index].enabled;
        }
        match crate::references::save(movie, &updated) {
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
                        match crate::references::save(&movie, &items) {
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
