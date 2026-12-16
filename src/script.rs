use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, schemars::JsonSchema)]
pub struct Cue {
    pub ms: u64,
    pub text: String,
}

pub fn stamp(ms: u64) -> String {
    let seconds = ms / 1000;
    let minutes = seconds / 60;
    if minutes >= 60 {
        format!(
            "{:02}:{:02}:{:02}",
            minutes / 60,
            minutes % 60,
            seconds % 60
        )
    } else {
        format!("{:02}:{:02}", minutes, seconds % 60)
    }
}

fn parse_time(value: &str) -> Option<u64> {
    let parts = value
        .trim()
        .split(':')
        .map(str::parse::<u64>)
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    let seconds = match parts.as_slice() {
        [m, s] if *s < 60 => m.checked_mul(60)?.checked_add(*s)?,
        [h, m, s] if *m < 60 && *s < 60 => h.checked_mul(3600)?.checked_add(m * 60 + s)?,
        _ => return None,
    };
    seconds.checked_mul(1000)
}

pub fn parse_markdown(source: &str) -> Vec<Cue> {
    let mut lines: Vec<Cue> = Vec::new();
    for row in source.trim_start_matches('\u{feff}').lines() {
        if let Some(rest) = row.strip_prefix("    ") {
            if let Some(last) = lines.last_mut() {
                last.text.push('\n');
                last.text.push_str(rest);
            }
            continue;
        }
        let row = row.trim().trim_start_matches("- ");
        if let Some((time, text)) = row.split_once(" - ")
            && let Some(ms) = parse_time(time)
            && !text.trim().is_empty()
        {
            lines.push(Cue {
                ms,
                text: text.to_string(),
            });
        }
    }
    lines.sort_by_key(|cue| cue.ms);
    lines
}

pub fn markdown(lines: &[Cue]) -> String {
    let mut output = String::new();
    for cue in lines.iter().filter(|c| !c.text.trim().is_empty()) {
        output.push_str(&stamp(cue.ms));
        output.push_str(" - ");
        output.push_str(&cue.text.trim().replace('\n', "\n    "));
        output.push('\n');
    }
    output
}

// Exported timestamps only carry seconds. Keep the original subsecond position
// and preserve intentional repetitions in the imported script.
pub fn merge(cues: &mut Vec<Cue>, incoming: Vec<Cue>) -> usize {
    let mut existing = std::collections::HashMap::new();
    for cue in cues.iter() {
        *existing
            .entry((cue.ms / 1000, cue.text.trim().to_owned()))
            .or_insert(0usize) += 1;
    }
    let mut added = Vec::new();
    for cue in incoming {
        if let Some(count) = existing.get_mut(&(cue.ms / 1000, cue.text.trim().to_owned()))
            && *count > 0
        {
            *count -= 1;
        } else {
            added.push(cue);
        }
    }
    let count = added.len();
    if count > 0 {
        cues.extend(added);
        cues.sort_by_key(|cue| cue.ms);
    }
    count
}

pub fn folder() -> PathBuf {
    std::env::home_dir()
        .expect("Home directory")
        .join("Library/Application Support/Ieorok")
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let dir = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    fs::create_dir_all(dir)?;
    let mut file = NamedTempFile::new_in(dir)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}

pub fn script_path(movie: &Path) -> PathBuf {
    let hash = Sha256::digest(movie.as_os_str().as_encoded_bytes());
    folder().join(format!("{hash:x}.json"))
}

pub fn load(path: &Path) -> io::Result<Vec<Cue>> {
    match crate::library::read(path) {
        Ok(data) => {
            let mut cues: Vec<Cue> = serde_json::from_slice(&data)?;
            cues.sort_by_key(|c| c.ms);
            Ok(cues)
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_video_and_korean_roundtrip() {
        let input = "# 대사1\n태그:\n01:01:08 - 마지막 장면\n00:14 - 첫 영상\n    두 번째 줄\n00:79 - 오류\n";
        let cues = parse_markdown(input);
        assert_eq!(cues.len(), 2);
        assert_eq!(cues[1].ms, 3_668_000);
        assert_eq!(cues[0].text, "첫 영상\n두 번째 줄");
        assert_eq!(
            markdown(&cues),
            "00:14 - 첫 영상\n    두 번째 줄\n01:01:08 - 마지막 장면\n"
        );
        assert_eq!(parse_markdown(&markdown(&cues)), cues);
    }

    #[test]
    fn reimport_keeps_exact_times_and_repetitions() {
        let mut cues = vec![Cue {
            ms: 14999,
            text: "안녕!".into(),
        }];
        let imported = parse_markdown("00:14 - 안녕!\n00:14 - 안녕!\n00:03 - 시작");
        assert_eq!(merge(&mut cues, imported), 2);
        let exported = parse_markdown(&markdown(&cues));
        assert_eq!(merge(&mut cues, exported), 0);
        assert_eq!(cues.len(), 3);
        assert_eq!(cues[2].ms, 14999);
    }

    #[test]
    fn autosave_preserves_exact_position_and_lyrics() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("notes.json");
        let cues = vec![Cue {
            ms: 4600999,
            text: "장면 🎬".into(),
        }];
        write_atomic(&path, b"[]").unwrap();
        write_atomic(&path, &serde_json::to_vec(&cues).unwrap()).unwrap();
        assert_eq!(load(&path).unwrap(), cues);
        assert_ne!(
            script_path(Path::new("/a/1.mov")),
            script_path(Path::new("/b/1.mov"))
        );
    }
}
