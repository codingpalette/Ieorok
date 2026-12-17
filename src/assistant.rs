use super::*;
use crate::bots::{Book, Change, Profile};
use std::sync::Arc;

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn grok_bot_available() -> bool;
}

pub enum Picker {
    Closed,
    List,
    Form {
        index: Option<usize>,
        name: Entity<InputState>,
        target: Entity<InputState>,
        instruction: Entity<InputState>,
        confirming: bool,
    },
}

pub struct Panel {
    pub refs: Vec<crate::references::Reference>,
    pub ref_error: bool,
    pub page: crate::automation::Page,
    pub job: Option<crate::automation::Running>,
    pub ms: u64,
    pub image: Option<Arc<Image>>,
    pub loading: bool,
    pub bots: Book,
    pub picker: Picker,
    pub notes: Entity<InputState>,
    pub preview: bool,
    pub responses: Vec<String>,
    pub mcp_reply: bool,
    pub status: String,
    _watcher: Subscription,
    _capture: Task<()>,
}

impl Panel {
    pub fn request(&self, cues: &[Cue], cx: &App) -> String {
        let notes = self.notes.read(cx).value();
        self.bots.request(
            self.ms,
            cues,
            &crate::references::with_styles(&notes, &self.refs),
        )
    }
}

impl Studio {
    pub fn copy_current_frames(&mut self, cx: &mut Context<Self>) {
        let Some(movie) = self.movie.clone() else {
            return;
        };
        let times = writer::times(self.position, self.duration);
        self.message = "장면을 캡처하고 있어요.".into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let (path, png) = cx
                .background_executor()
                .spawn(async move {
                    let png = player::capture(&movie, times);
                    (movie, png)
                })
                .await;
            _ = this.update(cx, |s, cx| {
                if s.movie.as_ref() != Some(&path) {
                    return;
                }
                s.message = if let Some(bytes) = png {
                    let image = Arc::new(Image::from_bytes(ImageFormat::Png, bytes));
                    cx.write_to_clipboard(ClipboardItem::new_image(&image));
                    "장면 5컷을 복사했어요.".into()
                } else {
                    "장면 캡처에 실패했어요.".into()
                };
                cx.notify();
            });
        })
        .detach();
    }

    pub fn close_assistant(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(panel) = self.assistant.take() {
            if let Some(image) = panel.image {
                image.remove_asset(cx);
            }
            w.focus(&self.focus);
            self.message.clear();
            cx.notify();
        }
    }

    pub fn toggle_assistant(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.assistant.is_some() {
            self.close_assistant(w, cx);
        } else {
            self.start_assistant(w, cx);
        }
    }

    pub fn start_assistant(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.start_assistant_at(None, w, cx);
    }
    pub fn start_assistant_at(
        &mut self,
        at: Option<u64>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(movie) = self.movie.clone() else {
            return false;
        };
        if self.duration == 0 {
            return false;
        }
        let Ok(bots) = Book::load(&folder()) else {
            self.message = "Bot 설정을 읽지 못했어요. bots.json 파일을 확인하세요.".into();
            cx.notify();
            return false;
        };
        self.pause();
        if !self.finish(w, cx) {
            return false;
        }
        self.close_assistant(w, cx);
        let ms = at.unwrap_or(self.position);
        let times = writer::times(ms, self.duration);
        let notes_path = script_path(&movie).with_extension("writer.txt");
        let notes = cx.new(|cx| {
            InputState::new(w, cx)
                .multi_line(true)
                .rows(2)
                .placeholder("유튜브 링크나 말투, 장면 설명을 적어 주세요")
                .default_value(library::text(&notes_path).unwrap_or_default())
        });
        let watcher = cx.subscribe(&notes, move |s, field, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                let value = field.read(cx).value();
                if library::save(&notes_path, value.as_bytes()).is_err() {
                    s.message = "요청 설정을 저장하지 못했어요.".into();
                }
                if let Some(panel) = s.assistant.as_mut() {
                    panel.status.clear();
                }
                cx.notify();
            }
        });
        // Dropping the panel cancels this task. A slow capture can't populate a new scene.
        let refs = crate::references::load(&movie);
        let task = cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    player::capture(&movie, times)
                        .map(|bytes| Arc::new(Image::from_bytes(ImageFormat::Png, bytes)))
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                if let Some(panel) = &mut s.assistant {
                    panel.loading = false;
                    panel.image = result;
                    cx.notify();
                }
            });
        });
        self.assistant = Some(Panel {
            ref_error: refs.is_err(),
            refs: refs.unwrap_or_default(),
            page: crate::automation::Page::Scene,
            job: None,
            ms,
            image: None,
            loading: true,
            bots,
            picker: Picker::Closed,
            notes,
            preview: false,
            responses: vec![],
            mcp_reply: false,
            status: String::new(),
            _watcher: watcher,
            _capture: task,
        });
        self.message = "이전 대사 최대 10개 포함  ·  설정은 이 Mac에 저장".into();
        cx.notify();
        true
    }

    pub fn show_picker(&mut self, picker: Picker, w: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = &mut self.assistant else { return };
        p.picker = picker;
        p.status.clear();
        w.focus(&self.focus);
        cx.notify();
    }

    pub fn edit_bot(&mut self, index: Option<usize>, w: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = &self.assistant else { return };
        let profile = index
            .and_then(|i| p.bots.entries.get(i))
            .cloned()
            .unwrap_or_default();
        let name = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder("목록에 표시할 이름")
                .default_value(profile.name)
        });
        let target = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder("Bot 공유 링크 또는 ID")
                .default_value(profile.target)
        });
        let instruction = cx.new(|cx| {
            InputState::new(w, cx)
                .multi_line(true)
                .rows(3)
                .placeholder("역할, 말투나 다른 Bot과의 협업 방식을 적어 주세요")
                .default_value(profile.instruction)
        });
        let focus = name.focus_handle(cx);
        self.show_picker(
            Picker::Form {
                index,
                name,
                target,
                instruction,
                confirming: false,
            },
            w,
            cx,
        );
        w.focus(&focus);
    }

    pub fn save_bot(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(Panel {
            picker:
                Picker::Form {
                    index,
                    name,
                    target,
                    instruction,
                    ..
                },
            ..
        }) = &self.assistant
        else {
            return;
        };
        let profile = Profile {
            name: name.read(cx).value().to_string(),
            target: target.read(cx).value().to_string(),
            instruction: instruction.read(cx).value().to_string(),
        };
        self.change_bot(Change::Save(*index, profile), w, cx);
    }

    pub fn change_bot(&mut self, change: Change, w: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = &mut self.assistant else { return };
        let removing = matches!(change, Change::Remove(_));
        let previous = match &change {
            Change::Remove(index) | Change::Save(Some(index), _) => p
                .bots
                .entries
                .get(*index)
                .map(|b| (b.name.clone(), b.target.clone())),
            _ => None,
        };
        match p.bots.apply(&folder(), change) {
            Ok(()) => {
                if let Some(key) = previous
                    && key != p.route()
                {
                    self.engines.remove(&key);
                    self.hooks.remove(&key);
                }
                self.show_picker(
                    if removing {
                        Picker::List
                    } else {
                        Picker::Closed
                    },
                    w,
                    cx,
                )
            }
            Err(e) => {
                p.status = e.into();
                cx.notify();
            }
        }
    }

    pub fn copy_scene(&mut self, open: bool, cx: &mut Context<Self>) {
        let Some(p) = &mut self.assistant else { return };
        let Some(img) = &p.image else { return };
        if open {
            let notes = p.notes.read(cx).value();
            let target = if notes.encode_utf16().count() > 360 {
                Err("참고 자료를 360자 이내로 줄여 주세요.")
            } else {
                p.bots.url(&p.request(&self.cues, cx))
            };
            match target {
                #[cfg(target_os = "macos")]
                Ok(_) if !unsafe { grok_bot_available() } => {
                    p.status =
                        "Grok Bot 설치를 확인하거나 요청문과 장면을 따로 복사해 주세요.".into();
                }
                Ok(url) => {
                    cx.write_to_clipboard(ClipboardItem::new_image(img));
                    cx.open_url(&url);
                    p.status = "장면을 복사했어요. 선택한 Bot에 ⌘ V로 붙여넣어 주세요.".into();
                }
                Err(e) => p.status = e.into(),
            }
        } else {
            cx.write_to_clipboard(ClipboardItem::new_image(img));
            p.status = "장면 5컷을 이미지 한 장으로 복사했어요.".into();
        }
        cx.notify();
    }

    pub fn paste_response(&mut self, cx: &mut Context<Self>) {
        let Some(p) = &mut self.assistant else { return };
        let text = cx
            .read_from_clipboard()
            .and_then(|item| item.text())
            .unwrap_or_default();
        let rows = writer::candidates(&text);
        if rows.is_empty() || text == p.request(&self.cues, cx) {
            p.status = "그록봇에서 답변 텍스트를 복사한 뒤 다시 눌러 주세요.".into();
        } else {
            p.responses = rows;
            p.preview = false;
            p.status.clear();
        }
        cx.notify();
    }

    pub fn use_response(&mut self, i: usize, w: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = &self.assistant else { return };
        let Some(text) = p.responses.get(i).cloned() else {
            return;
        };
        if self.duration == 0 {
            return;
        }
        let ms = p.ms;
        self.close_assistant(w, cx);
        self.pause();
        self.seek(ms, cx);
        // AVPlayer can still report the previous position while a seek is pending.
        let i = self.cues.partition_point(|c| c.ms <= ms);
        self.cues.insert(i, Cue { ms, text });
        self.dirty = true;
        self.edit_at(Some(i), w, cx);
    }
}
