use crate::{
    script::{Cue, write_atomic},
    writer,
};
use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};

#[derive(Clone, Default, Deserialize, Serialize)]
pub struct Profile {
    pub name: String,
    pub target: String,
    pub instruction: String,
}

#[derive(Clone, Default, Deserialize, Serialize)]
pub struct Book {
    pub entries: Vec<Profile>,
    pub selected: Option<usize>,
}

pub enum Change {
    Select(Option<usize>),
    Save(Option<usize>, Profile),
    Remove(usize),
}

pub const DEFAULT_BOT: &str = "그록봇 기본 Bot";
pub const MAX_INSTRUCTION: usize = 120;

impl Book {
    pub fn load(root: &Path) -> io::Result<Self> {
        match fs::read(root.join("bots.json")) {
            Ok(bytes) => {
                let book: Self = serde_json::from_slice(&bytes)?;
                if book.selected.is_some_and(|i| i >= book.entries.len())
                    || book.entries.iter().any(|b| {
                        b.target.trim().is_empty()
                            || b.instruction.encode_utf16().count() > MAX_INSTRUCTION
                    })
                {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                Ok(book)
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                let mut book = Self::default();
                // Only consult v0.2.0 settings until the first explicit change.
                match fs::read_to_string(root.join("writer-bot.txt")) {
                    Ok(target) if !target.trim().is_empty() => {
                        book.entries.push(Profile {
                            name: "이전에 사용한 Bot".into(),
                            target: target.trim().into(),
                            instruction: String::new(),
                        });
                        book.selected = Some(0);
                    }
                    Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
                    _ => {}
                }
                Ok(book)
            }
            Err(e) => Err(e),
        }
    }

    pub fn apply(&mut self, root: &Path, change: Change) -> Result<(), &'static str> {
        let mut next = self.clone();
        let invalid = "Bot 목록을 다시 열어 주세요.";
        match change {
            Change::Select(index) => {
                if index.is_some_and(|i| i >= next.entries.len()) {
                    return Err(invalid);
                }
                next.selected = index;
            }
            Change::Save(index, mut profile) => {
                profile.name = profile.name.trim().to_string();
                profile.target = profile.target.trim().to_string();
                profile.instruction = profile.instruction.trim().to_string();
                if profile.name.is_empty() || profile.name.chars().count() > 24 {
                    return Err("이름을 1~24자로 입력하세요.");
                }
                if profile.name == DEFAULT_BOT
                    || self
                        .entries
                        .iter()
                        .enumerate()
                        .any(|(i, b)| Some(i) != index && b.name == profile.name)
                {
                    return Err("이미 사용 중인 이름이에요.");
                }
                if profile.target.is_empty() {
                    return Err("공유 링크 또는 Bot ID를 입력하세요.");
                }
                writer::link(&profile.target, "")?;
                if profile.instruction.encode_utf16().count() > MAX_INSTRUCTION {
                    return Err("추가 지시를 120자 이내로 줄여 주세요.");
                }
                let i = if let Some(i) = index {
                    *next.entries.get_mut(i).ok_or(invalid)? = profile;
                    i
                } else {
                    next.entries.push(profile);
                    next.entries.len() - 1
                };
                next.selected = Some(i);
            }
            Change::Remove(i) => {
                if i >= next.entries.len() {
                    return Err(invalid);
                }
                next.entries.remove(i);
                next.selected = match self.selected {
                    Some(j) if j == i => None,
                    Some(j) if j > i => Some(j - 1),
                    other => other,
                };
            }
        }
        let bytes = serde_json::to_vec(&next).map_err(|_| "Bot 설정을 기록할 수 없어요.")?;
        write_atomic(&root.join("bots.json"), &bytes)
            .map_err(|_| "Bot 목록을 저장하지 못했어요. 저장 권한을 확인하세요.")?;
        *self = next;
        Ok(())
    }
    pub fn active(&self) -> Option<&Profile> {
        self.selected.and_then(|i| self.entries.get(i))
    }
    pub fn label(&self) -> &str {
        self.active().map_or(DEFAULT_BOT, |p| p.name.as_str())
    }
    pub fn request(&self, ms: u64, cues: &[Cue], notes: &str) -> String {
        writer::prompt(
            ms,
            cues,
            notes,
            self.active().map_or("", |p| p.instruction.as_str()),
        )
    }
    pub fn url(&self, text: &str) -> Result<String, &'static str> {
        writer::link(self.active().map_or("", |p| p.target.as_str()), text)
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    fn sample(name: &str, target: &str, instruction: &str) -> Profile {
        Profile {
            name: name.into(),
            target: target.into(),
            instruction: instruction.into(),
        }
    }

    #[test]
    fn switching_remembers_recipient_and_only_its_instruction() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let mut b = Book::load(root).unwrap();
        assert!(!b.request(4000, &[], "").contains("작가 Bot"));
        assert!(!b.request(4000, &[], "").contains("버추얼 Bot"));
        b.apply(
            root,
            Change::Save(None, sample("게임", "first", "동료와 협업해 줘")),
        )
        .unwrap();
        b.apply(root, Change::Save(None, sample("솔로", "second", "")))
            .unwrap();
        assert!(!b.request(4000, &[], "").contains("협업"));
        b.apply(root, Change::Select(Some(0))).unwrap();
        let mut b = Book::load(root).unwrap();
        let text = b.request(4000, &[], "영상 메모");
        assert!(text.contains("동료와 협업해 줘") && text.contains("영상 메모"));
        assert!(b.url(&text).unwrap().contains("?id=first&"));
        assert!(!text.contains("first"));
        b.apply(root, Change::Select(None)).unwrap();
        assert!(!b.url("확인").unwrap().contains("id="));
        assert!(!b.request(4000, &[], "").contains("협업"));
    }

    #[test]
    fn previous_link_survives_upgrade_but_not_intentional_removal() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::write(root.join("writer-bot.txt"), "https://x.ai/bot/old\n").unwrap();
        let mut b = Book::load(root).unwrap();
        assert!(b.url("hi").unwrap().contains("id=old&"));
        b.apply(root, Change::Save(None, sample("두 번째", "next", "")))
            .unwrap();
        b.apply(root, Change::Remove(0)).unwrap();
        assert!(b.url("hi").unwrap().contains("id=next&"));
        b.apply(root, Change::Remove(0)).unwrap();
        assert!(Book::load(root).unwrap().entries.is_empty());
    }

    #[test]
    fn rejects_invalid_changes_and_preserves_existing_selection() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let mut b = Book::default();
        b.apply(root, Change::Save(None, sample("첫째", "original", "")))
            .unwrap();
        for profile in [
            sample("첫째", "other", ""),
            sample(" ", "abc", ""),
            sample("둘째", "", ""),
            sample("새 Bot", "bad&id=yes", ""),
        ] {
            assert!(b.apply(root, Change::Save(None, profile)).is_err());
        }
        b.apply(root, Change::Save(Some(0), sample("수정", "new-id", "")))
            .unwrap();
        assert!(
            Book::load(root)
                .unwrap()
                .url("hi")
                .unwrap()
                .contains("id=new-id&")
        );
        assert!(b.apply(&root.join("bots.json"), Change::Remove(0)).is_err());
        assert_eq!(b.label(), "수정");
        fs::write(root.join("bots.json"), b"not json").unwrap();
        assert!(Book::load(root).is_err());
    }

    #[test]
    fn instructions_leave_room_for_reference_and_ten_cues() {
        let dir = tempfile::tempdir().unwrap();
        let mut b = Book::default();
        b.apply(
            dir.path(),
            Change::Save(None, sample("test", "abc", &"나".repeat(120))),
        )
        .unwrap();
        let cues = vec![
            Cue {
                ms: 5000,
                text: "한글".repeat(80)
            };
            10
        ];
        let p = b.request(6000, &cues, &"참".repeat(360));
        assert!(p.contains(&"참".repeat(360)));
        assert!(p.encode_utf16().count() <= 1000);
        assert_eq!(p.matches("00:05").count(), 10);
    }
}
