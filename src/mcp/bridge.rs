use super::*;
use crate::{
    Studio, assistant::Picker, automation::Page, player, references, script::script_path, writer,
};
use async_io::Async;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use futures_lite::{AsyncReadExt, AsyncWriteExt, future};
use gpui::{Context, Task, Timer, Window};
use rmcp::model::{CallToolResult, ContentBlock};
use serde_json::{Value, json};
use std::{fs, io, path::PathBuf, time::Duration};

#[cfg(windows)]
use std::net::TcpStream as Stream;
#[cfg(unix)]
use std::os::unix::{
    fs::{DirBuilderExt, FileTypeExt, PermissionsExt},
    net::{UnixListener, UnixStream as Stream},
};
#[cfg(windows)]
pub(super) fn directory() -> PathBuf {
    crate::platform::data_dir().join("IPC")
}
#[cfg(unix)]
pub(super) fn directory() -> PathBuf {
    std::env::home_dir()
        .expect("Home directory")
        .join(".ieorok")
}

pub struct Sharing {
    id: String,
    scenes: Scenes,
    pub last: Option<&'static str>,
    _task: Task<()>,
    _lock: SocketLock,
}

impl Drop for Sharing {
    fn drop(&mut self) {
        #[cfg(unix)]
        let _ = fs::remove_file(directory().join("editor.sock"));
        #[cfg(windows)]
        let _ = fs::remove_file(directory().join("session"));
    }
}

// Only one GUI owns the per-user endpoint.
// A leftover socket after a crash may be replaced only while holding the lock.
struct SocketLock(fs::File);
impl Drop for SocketLock {
    fn drop(&mut self) {
        // A concurrently forked child can briefly keep the file description alive.
        let _ = self.0.unlock();
    }
}
#[cfg(windows)]
fn bind(dir: PathBuf) -> io::Result<(SocketLock, Async<std::net::TcpListener>, [u8; 32])> {
    fs::create_dir_all(&dir)?;
    let file = fs::File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("lock"))?;
    file.try_lock()?;
    let (listener, key) = local::listen(&dir)?;
    Ok((SocketLock(file), listener, key))
}
#[cfg(unix)]
fn bind(dir: PathBuf) -> io::Result<(SocketLock, Async<UnixListener>)> {
    fs::DirBuilder::new()
        .mode(0o700)
        .recursive(true)
        .create(&dir)?;
    let meta = dir.symlink_metadata()?;
    if !meta.is_dir() || meta.permissions().mode() & 0o077 != 0 {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let lock = fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("lock"))?;
    lock.try_lock()?;
    let lock = SocketLock(lock);
    let path = dir.join("editor.sock");
    if let Ok(meta) = path.symlink_metadata() {
        if !meta.file_type().is_socket() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        fs::remove_file(&path)?;
    }
    let listener = Async::<UnixListener>::bind(path)?;
    Ok((lock, listener))
}

struct Reply {
    data: Value,
    capture: Option<(PathBuf, [u64; 5])>,
}
impl Reply {
    fn info(data: Value) -> Self {
        Self {
            data,
            capture: None,
        }
    }
    fn render(self) -> Result<CallToolResult, String> {
        let mut content = vec![ContentBlock::text(self.data.to_string())];
        if let Some((movie, times)) = self.capture {
            let png = player::capture(&movie, times).ok_or("장면을 불러오지 못했어요.")?;
            content.push(ContentBlock::image(STANDARD.encode(png), "image/png"));
        }
        Ok(CallToolResult::success(content))
    }
}

async fn read_request(socket: &mut Async<Stream>) -> Result<Request, String> {
    let mut buf = Vec::new();
    socket
        .take(server::REQUEST_LIMIT + 1)
        .read_to_end(&mut buf)
        .await
        .map_err(|_| "요청 수신 실패")?;
    if buf.len() as u64 > server::REQUEST_LIMIT {
        return Err("요청 크기를 줄여 주세요.".into());
    }
    serde_json::from_slice(&buf).map_err(|_| "지원하지 않는 이어록 요청이에요.".into())
}

impl Studio {
    pub fn mcp_settings(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.assistant.is_none() {
            self.start_assistant(w, cx)
        }
        if let Some(p) = &mut self.assistant {
            if matches!(p.page, Page::Mcp) {
                self.ai_page(Page::Scene, w, cx);
                return;
            }
            if p.job.is_some() {
                self.message = "진행 중인 작업을 마친 뒤 연결할 수 있어요.".into();
                cx.notify();
                return;
            }
            if !matches!(p.picker, Picker::Closed) || !matches!(p.page, Page::Scene) {
                self.message = "현재 작업을 마친 뒤 MCP 연결을 열어 주세요.".into();
                cx.notify();
                return;
            }
        }
        self.ai_page(Page::Mcp, w, cx);
    }

    pub fn toggle_share(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.sharing.take().is_some() {
            if let Some(d) = &mut self.desk {
                d.writable = false;
                d.error.clear();
            }
            self.message = "MCP 공유를 종료했어요.".into();
            cx.notify();
            return;
        }
        if self.desk.is_none()
            && (self.duration == 0
                || !matches!(self.assistant.as_ref().map(|p| &p.page), Some(Page::Mcp)))
        {
            return;
        }
        let bound = match bind(directory()) {
            Ok(pair) => pair,
            Err(_) => {
                if let Some(d) = &mut self.desk {
                    d.error = "다른 이어록의 공유 상태와 로컬 공유 폴더 권한을 확인하세요.".into();
                }
                if let Some(p) = &mut self.assistant {
                    p.status = "다른 이어록의 공유 상태와 로컬 공유 폴더 권한을 확인하세요.".into();
                }
                cx.notify();
                return;
            }
        };
        #[cfg(unix)]
        let (lock, listener) = bound;
        #[cfg(windows)]
        let (lock, listener, key) = bound;
        let id = Uuid::new_v4().to_string();
        let expected = id.clone();
        let task = cx.spawn_in(w, async move |this, cx| {
            while let Ok((mut stream, _)) = listener.accept().await {
                let req = future::race(
                    async {
                        #[cfg(windows)]
                        local::authenticate(&mut stream, &key)
                            .await
                            .map_err(|_| "인증 실패".to_owned())?;
                        read_request(&mut stream).await
                    },
                    async {
                        Timer::after(Duration::from_secs(3)).await;
                        Err("요청 시간 초과".into())
                    },
                )
                .await;
                let answer = match req {
                    Ok(req) => match this.update_in(cx, |s, w, cx| {
                        if s.sharing
                            .as_ref()
                            .is_none_or(|active| active.id != expected)
                        {
                            return Err("공유가 종료됐어요.".into());
                        }
                        s.handle_mcp(req, w, cx)
                    }) {
                        Ok(Ok(reply)) => {
                            cx.background_executor()
                                .spawn(async move { reply.render() })
                                .await
                        }
                        Ok(Err(e)) => Err(e),
                        Err(_) => return,
                    },
                    Err(e) => Err(e),
                };
                let reply =
                    answer.unwrap_or_else(|e| CallToolResult::error(vec![ContentBlock::text(e)]));
                let Ok(bytes) = serde_json::to_vec(&reply) else {
                    continue;
                };
                future::race(
                    async {
                        let _ = stream.write_all(&bytes).await;
                    },
                    async {
                        Timer::after(Duration::from_secs(4)).await;
                    },
                )
                .await;
            }
        });
        self.sharing = Some(Sharing {
            id,
            scenes: Scenes::default(),
            last: None,
            _task: task,
            _lock: lock,
        });
        self.message = "MCP 공유 중 · 이 영상에서만 허용".into();
        if let Some(p) = &mut self.assistant {
            p.status.clear()
        }
        cx.notify();
    }

    fn handle_mcp(
        &mut self,
        req: Request,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<Reply, String> {
        if let Request::Notes(action) = req {
            if self.sharing.is_none() || self.desk.is_none() {
                return Err("노트 보관함에서 MCP 공유를 켜세요.".into());
            }
            if !self.sync_note(cx) {
                return Err("저장 중인 편집 내용이 있어요.".into());
            }
            let d = self.desk.as_mut().unwrap();
            let writes = action.writes();
            if writes && d.editor.as_ref().is_some_and(|e| e.ai.is_some()) {
                return Err("노트 AI 검토 중입니다. 검토를 마친 뒤 다시 시도하세요.".into());
            }
            let reply = notes::run(&d.db, action, d.writable)?;
            if writes {
                let active = d.editor.as_ref().is_some_and(|e| e.note.id == reply["id"]);
                if active {
                    let id = reply["id"].as_str().unwrap().to_owned();
                    self.select_note(&id, w, cx);
                } else {
                    d.refresh()?;
                }
            }
            if let Some(d) = &mut self.desk {
                d.error = if writes {
                    "MCP로 노트를 저장했어요."
                } else {
                    "MCP에서 노트를 조회했어요."
                }
                .into();
            }
            cx.notify();
            return Ok(Reply::info(reply));
        }
        let movie = self
            .movie
            .clone()
            .ok_or("영상 편집 화면에서 해당 영상을 공유하세요.")?;
        let duration = self.duration;
        if duration == 0 {
            return Err("영상 준비 중입니다.".into());
        }
        let sharing = self.sharing.as_mut().ok_or("공유가 꺼져 있어요.")?;
        let video_id = sharing.id.clone();
        let path = script_path(&movie).with_extension("draft.json");
        let (key, label) = match &req {
            Request::Notes(_) => unreachable!(),
            Request::Info => (None, "영상 정보 조회"),
            Request::Capture(a) => (Some(&a.video_id), "장면 캡처 요청"),
            Request::Context(a) => (Some(&a.video_id), "장면과 이전 대사 요청"),
            Request::Dialogues(a) => (Some(&a.video_id), "대사 조회"),
            Request::References(a) => (Some(&a.video_id), "참고 자료 조회"),
            Request::Suggest(_) => (None, "추천 대사 제출 요청"),
            Request::Draft(a) => (Some(&a.video_id), "초안 제출 요청"),
            Request::Seek(a) => (Some(&a.video_id), "재생 위치 이동 요청"),
        };
        if key.is_some_and(|k| *k != video_id) {
            return Err(
                "다른 영상이거나 만료된 공유예요. get_video_info로 다시 확인하세요.".into(),
            );
        }
        sharing.last = Some(label);
        cx.notify();
        let context = matches!(req, Request::Context(_));
        match req {
            Request::Notes(_) => unreachable!(),
            Request::Info => {
                let draft = Draft::load(&path).ok();
                Ok(Reply::info(json!({
                    "video_id":video_id,"title":movie.file_name().unwrap_or_default().to_string_lossy(),
                    "duration_ms":duration,"position_ms":self.position,"playing":self.playing,
                    "dialogue_count":self.cues.len(),"step_options_seconds":INTERVALS,
                    "draft_step_seconds":draft.as_ref().filter(|d|!d.rows.is_empty()).map(|d|d.step),
                    "draft_ms":draft.map(|d|d.rows.into_iter().map(|r|r.ms).collect::<Vec<_>>()),
                })))
            }
            Request::Capture(a) | Request::Context(a) => {
                let ms = a.ms.unwrap_or(self.position).min(duration);
                if a.ms.is_some_and(|t| t > duration) {
                    return Err("영상 범위를 벗어났어요.".into());
                }
                let ms = ms.min(duration - 1);
                let times = writer::times(ms, duration);
                let mut data = json!({"video_id":video_id,"scene_id":sharing.scenes.issue(ms),"ms":ms,
                    "frames_ms":times,"layout":"left top/bottom = before, center = requested, right top/bottom = after"});
                if context {
                    let end = self.cues.partition_point(|c| c.ms < ms);
                    let notes =
                        crate::library::text(&script_path(&movie).with_extension("writer.txt"))
                            .unwrap_or_default();
                    data["previous"] = json!(&self.cues[end.saturating_sub(10)..end]);
                    data["notes"] = json!(writer::clip(&notes, 360));
                    data["styles"] = json!(
                        references::load(&movie)?
                            .into_iter()
                            .filter(|r| r.enabled)
                            .map(|r| r.style)
                            .collect::<Vec<_>>()
                    );
                }
                Ok(Reply {
                    data,
                    capture: Some((movie, times)),
                })
            }
            Request::Dialogues(a) => {
                let total = self.cues.len();
                let start = a.offset.unwrap_or(0).min(total);
                let end = (start + 100).min(total);
                Ok(Reply::info(
                    json!({"rows":&self.cues[start..end],"total":total,"next_offset":(end<total).then_some(end)}),
                ))
            }
            Request::References(_) => Ok(Reply::info(
                json!({"references":references::load(&movie)?.into_iter().filter(|r|r.enabled).collect::<Vec<_>>()}),
            )),
            Request::Seek(a) => {
                if a.ms > duration {
                    return Err("영상 범위를 벗어났어요.".into());
                }
                if self.scrubbing || self.edit.is_some() {
                    return Err("영상 이동이나 편집 중이에요.".into());
                }
                self.pause();
                self.seek(a.ms, cx);
                Ok(Reply::info(json!({"position_ms":self.position})))
            }
            Request::Suggest(a) => {
                let ms = sharing.scenes.lookup(&a.scene_id)?;
                let lines = clean_lines(a.lines)?;
                let count = lines.len();
                self.allow_review(false)?;
                if !self.start_assistant_at(Some(ms), w, cx) {
                    return Err(
                        "추천 창을 열지 못했어요. Bot 설정과 저장 상태를 확인하세요.".into(),
                    );
                }
                let p = self.assistant.as_mut().ok_or("추천 창을 열지 못했어요.")?;
                p.responses = lines;
                p.mcp_reply = true;
                p.status = "MCP로 받은 후보예요. 선택한 대사만 저장돼요.".into();
                self.sharing.as_mut().unwrap().scenes.consume(&a.scene_id);
                Ok(Reply::info(
                    json!({"review":"pending","ms":ms,"count":count}),
                ))
            }
            Request::Draft(a) => {
                self.allow_review(true)?;
                let saved;
                let draft = if let Some(Page::Draft(d)) = self.assistant.as_ref().map(|p| &p.page) {
                    d
                } else {
                    saved = Draft::load(&path).map_err(|_| "초안 파일을 확인하세요.")?;
                    &saved
                };
                let count = a.rows.len();
                let next = stage(draft, a.step_seconds, a.rows, &self.cues, duration)?;
                if self.assistant.is_none() && !self.start_assistant_at(None, w, cx) {
                    return Err("초안 창을 열지 못했어요.".into());
                }
                next.save(&path)?;
                self.ai_page(Page::Draft(next), w, cx);
                let p = self.assistant.as_mut().unwrap();
                p.status = format!("MCP 초안 {count}개를 받았어요. 추가할 문장을 선택하세요.");
                Ok(Reply::info(json!({"review":"pending","count":count})))
            }
        }
    }
    fn allow_review(&self, draft: bool) -> Result<(), String> {
        if self.edit.is_some()
            || self.dirty
            || self.scrubbing
            || self.assistant.as_ref().is_some_and(|p| {
                p.job.is_some()
                    || !p.responses.is_empty()
                    || !matches!(p.picker, Picker::Closed)
                    || !(matches!(p.page, Page::Mcp | Page::Scene)
                        || draft && matches!(p.page, Page::Draft(_)))
            })
        {
            return Err("편집 또는 검토 중이에요. 현재 작업을 마친 뒤 다시 제출하세요.".into());
        }
        Ok(())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    #[test]
    fn second_editor_cannot_take_the_socket_and_stale_socket_can_be_reused() {
        let home = tempfile::tempdir_in("/tmp").unwrap();
        let dir = home.path().join(".ieorok");
        let binding = bind(dir.clone()).unwrap();
        assert_eq!(fs::metadata(&dir).unwrap().permissions().mode() & 0o077, 0);
        assert!(bind(dir.clone()).is_err());
        drop(binding);
        drop(bind(dir.clone()).unwrap());
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(bind(dir).is_err());
    }

    #[test]
    fn existing_regular_file_is_never_removed_to_bind_socket() {
        let home = tempfile::tempdir_in("/tmp").unwrap();
        let path = home.path().join("editor.sock");
        fs::write(&path, b"existing").unwrap();
        assert!(bind(home.path().to_owned()).is_err());
        assert_eq!(fs::read(path).unwrap(), b"existing");
    }
}
