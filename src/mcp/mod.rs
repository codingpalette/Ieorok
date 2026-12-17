//! One local stdio process per MCP client. The GUI owns the video and review state.
#[cfg(unix)]
mod bridge;
mod notes;
#[cfg(unix)]
mod server;
#[cfg(unix)]
pub use bridge::Sharing;
#[cfg(unix)]
pub use server::serve;
#[cfg(windows)]
pub struct Sharing {
    pub last: Option<&'static str>,
}
#[cfg(windows)]
pub fn serve() -> Result<(), Box<dyn std::error::Error>> {
    Err("이 Windows 버전은 MCP를 지원하지 않습니다.".into())
}
#[cfg(windows)]
impl crate::Studio {
    pub fn toggle_share(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) {
        self.sharing = None;
    }
    pub fn mcp_settings(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) {
        self.sharing = None;
    }
}

use crate::{
    draft::{Draft, INTERVALS},
    script::Cue,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};
use uuid::Uuid;

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Video {
    video_id: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Scene {
    video_id: String,
    /// Milliseconds from the start, or omit for the current playhead.
    ms: Option<u64>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Seek {
    video_id: String,
    ms: u64,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Dialogues {
    video_id: String,
    /// Zero-based row to start at. Returns up to 100 rows.
    offset: Option<usize>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Suggestions {
    /// Returned by get_scene_context or capture_scene.
    scene_id: String,
    /// One to five original spoken lines, up to 500 characters each.
    lines: Vec<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Batch {
    video_id: String,
    /// 15, 30, 60 or 120. Must match the open draft.
    step_seconds: u64,
    /// One line per unoccupied interval, up to 100 per call. Times in milliseconds.
    rows: Vec<Cue>,
}

#[derive(Serialize, Deserialize)]
enum Request {
    Notes(notes::Action),
    Info,
    Capture(Scene),
    Context(Scene),
    Dialogues(Dialogues),
    References(Video),
    Suggest(Suggestions),
    Draft(Batch),
    Seek(Seek),
}

#[derive(Default)]
struct Scenes(VecDeque<(String, u64)>);
impl Scenes {
    fn issue(&mut self, ms: u64) -> String {
        let id = Uuid::new_v4().to_string();
        self.0.push_front((id.clone(), ms));
        self.0.truncate(64);
        id
    }
    fn lookup(&self, id: &str) -> Result<u64, String> {
        self.0
            .iter()
            .find(|(key, _)| key == id)
            .map(|(_, ms)| *ms)
            .ok_or_else(|| {
                "장면이 만료됐거나 이미 제출한 요청이에요. get_scene_context로 다시 확인하세요."
                    .into()
            })
    }
    fn consume(&mut self, id: &str) {
        self.0.retain(|(key, _)| key != id);
    }
}

fn line(text: &str) -> Result<String, String> {
    let s = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.is_empty() || s.chars().count() > 500 {
        return Err("대사는 1~500자로 작성하세요.".into());
    }
    Ok(s)
}
pub(crate) fn clean_lines(lines: Vec<String>) -> Result<Vec<String>, String> {
    if !(1..=5).contains(&lines.len()) {
        return Err("대사 후보는 1~5개까지 받을 수 있어요.".into());
    }
    let mut result = vec![];
    for s in lines {
        let s = line(&s)?;
        if !result.contains(&s) {
            result.push(s)
        }
    }
    Ok(result)
}

// Validate the entire submission before changing the review file.
fn stage(
    current: &Draft,
    step: u64,
    rows: Vec<Cue>,
    existing: &[Cue],
    duration: u64,
) -> Result<Draft, String> {
    if !INTERVALS.contains(&step) || (!current.rows.is_empty() && step != current.step) {
        return Err("15·30·60·120초 중 기존 초안과 같은 간격을 선택하세요.".into());
    }
    if !(1..=100).contains(&rows.len()) {
        return Err("초안은 한 번에 1~100개씩 제출하세요.".into());
    }
    let width = step * 1000;
    let mut taken: HashSet<_> = existing
        .iter()
        .chain(&current.rows)
        .map(|c| c.ms / width)
        .collect();
    let mut next = current.clone();
    next.step = step;
    next.confirming = false;
    for mut cue in rows {
        if cue.ms >= duration || !taken.insert(cue.ms / width) {
            return Err(format!(
                "{}ms는 영상 범위를 벗어났거나 이미 대사가 있는 구간이에요. 이번 제출은 저장하지 않았어요.",
                cue.ms
            ));
        }
        cue.text = line(&cue.text)?;
        next.rows.push(cue);
    }
    next.rows.sort_by_key(|c| c.ms);
    Ok(next)
}
#[cfg(test)]
mod tests;
