use crate::{
    ai::Mode,
    player,
    profiles::Team,
    script::{Cue, folder, stamp},
    writer,
};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, io, path::Path, sync::atomic::AtomicBool};

pub const INTERVALS: [u64; 4] = [15, 30, 60, 120];
#[derive(Clone, Serialize, Deserialize)]
pub struct Draft {
    pub step: u64,
    pub rows: Vec<Cue>,
    #[serde(skip)]
    omitted: HashSet<u64>,
    #[serde(skip)]
    pub confirming: bool,
}

impl Default for Draft {
    fn default() -> Self {
        Self {
            step: 30,
            rows: vec![],
            omitted: HashSet::new(),
            confirming: false,
        }
    }
}

impl Draft {
    pub fn load(path: &Path) -> io::Result<Self> {
        let data = match crate::library::read(path) {
            Ok(data) => data,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e),
        };
        let d: Self = serde_json::from_slice(&data)?;
        if !INTERVALS.contains(&d.step) || !d.rows.windows(2).all(|w| w[0].ms < w[1].ms) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(d)
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let bytes = serde_json::to_vec(self).map_err(|e| e.to_string())?;
        crate::library::save(path, &bytes)
            .map_err(|_| "초안을 저장하지 못했어요. 저장 공간과 권한을 확인하세요.".into())
    }

    pub fn record(&mut self, path: &Path, cue: Cue) -> Result<(), String> {
        let i = self.rows.partition_point(|c| c.ms < cue.ms);
        self.rows.insert(i, cue);
        if let Err(e) = self.save(path) {
            self.rows.remove(i);
            return Err(e);
        }
        Ok(())
    }

    pub fn selected(&self, ms: u64) -> bool {
        !self.omitted.contains(&ms)
    }
    pub fn toggle(&mut self, ms: u64) {
        self.confirming = false;
        if !self.omitted.remove(&ms) {
            self.omitted.insert(ms);
        }
    }

    pub fn plan(&self, duration: u64, existing: &[Cue]) -> Vec<u64> {
        let width = self.step * 1000;
        let busy: HashSet<_> = existing
            .iter()
            .chain(&self.rows)
            .map(|c| c.ms / width)
            .collect();
        (0..duration.div_ceil(width))
            .filter(|i| !busy.contains(i))
            .map(|i| {
                let start = i * width;
                start + 5000.min((duration - start) / 2)
            })
            .collect()
    }

    pub fn merge(&self, duration: u64, existing: &[Cue]) -> (Vec<Cue>, Self) {
        let mut merged = existing.to_vec();
        let mut left = self.clone();
        let mut busy: HashSet<_> = existing.iter().map(|c| c.ms / (self.step * 1000)).collect();
        left.rows.retain(|c| {
            if c.ms < duration && self.selected(c.ms) && busy.insert(c.ms / (self.step * 1000)) {
                merged.push(c.clone());
                false
            } else {
                true
            }
        });
        merged.sort_by_key(|c| c.ms);
        (merged, left)
    }

    pub fn prompt(
        &self,
        ms: u64,
        duration: u64,
        existing: &[Cue],
        notes: &str,
        profile: &str,
    ) -> String {
        let mut context: Vec<_> = existing
            .iter()
            .chain(&self.rows)
            .filter(|c| c.ms < ms)
            .collect();
        context.sort_by_key(|c| c.ms);
        let previous = context[context.len().saturating_sub(3)..]
            .iter()
            .map(|c| writer::clip(&c.text, 90))
            .collect::<Vec<_>>()
            .join(" / ");
        let role = if ms < self.step * 1000 {
            "도입 장면을 소개해 줘."
        } else if ms / (self.step * 1000) + 1 == duration.div_ceil(self.step * 1000) {
            "마지막 구간이야. 짧은 감상으로 마무리해 줘."
        } else {
            match (ms / (self.step * 1000)) % 3 {
                0 => "시청자에게 짧은 질문을 던져 줘.",
                1 => "화면 변화에 자연스럽게 반응해 줘.",
                _ => "눈에 띄는 세부 사항 하나를 짚어 줘.",
            }
        };
        format!(
            "전체 {} 중 {} 장면에 맞는 한국어 내레이션 한 문장만 작성해 줘. 왼쪽은 직전, 중앙은 현재, 오른쪽은 직후야. 화면에 보이는 상황에 맞춰 이전 대사와 중복 없이 5초 안에 말할 수 있게 써 줘. 시간 표시는 빼 줘. {role}\n추가 지시 「{}」\n요청과 말투 「{}」\n이전 대사 「{}」",
            stamp(duration),
            stamp(ms),
            profile,
            notes,
            previous
        )
    }
}

pub fn generate(
    engine: &Team,
    movie: &Path,
    ms: u64,
    duration: u64,
    prompt: &str,
    stop: &AtomicBool,
) -> Result<Cue, String> {
    let frame =
        player::capture(movie, writer::times(ms, duration)).ok_or("장면을 캡처하지 못했어요.")?;
    let lines = engine.run(
        &folder().join("Exchange"),
        prompt,
        Some(&frame),
        Mode::Draft,
        stop,
    )?;
    Ok(Cue {
        ms,
        text: lines.into_iter().next().ok_or("빈 응답이에요.")?,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    fn cue(ms: u64, t: &str) -> Cue {
        Cue { ms, text: t.into() }
    }

    #[test]
    fn covers_tail_and_resumes_after_reopening() {
        let mut d = Draft::default();
        assert!(d.plan(0, &[]).is_empty());
        assert_eq!(d.plan(65_000, &[]), [5000, 35000, 62500]);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("draft.json");
        d.record(&path, cue(5000, "도입")).unwrap();
        let d = Draft::load(&path).unwrap();
        assert_eq!(d.plan(65_000, &[cue(31000, "기존")]), [62500]);
        assert!(d.plan(30_000, &[]).is_empty());
        std::fs::write(&path, br#"{"step":0,"rows":[]}"#).unwrap();
        assert!(Draft::load(&path).is_err());
    }

    #[test]
    fn only_selected_unoccupied_intervals_are_added() {
        let mut d = Draft {
            rows: vec![cue(5000, "겹침"), cue(35000, "미선택"), cue(65000, "추가")],
            ..Default::default()
        };
        d.toggle(35000);
        let existing = vec![cue(4700, "기존")];
        let (merged, left) = d.merge(88_000, &existing);
        assert_eq!(merged, [cue(4700, "기존"), cue(65000, "추가")]);
        assert_eq!(left.rows, [cue(5000, "겹침"), cue(35000, "미선택")]);
        assert_eq!(left.merge(88_000, &merged).0, merged);
    }

    #[test]
    fn prompt_uses_previous_dialogue_and_profile() {
        let d = Draft {
            rows: vec![cue(5000, "도입")],
            ..Default::default()
        };
        let p = d.prompt(
            35000,
            64000,
            &[cue(9000, "이전"), cue(50000, "미래")],
            "톤",
            "방송체",
        );
        for word in ["00:35", "도입", "이전", "톤", "방송체"] {
            assert!(p.contains(word));
        }
        assert!(!p.contains("미래"));
    }

    #[test]
    #[ignore = "requires real movie and local model"]
    fn generate_two_real_intervals() {
        let path = std::path::PathBuf::from(std::env::var_os("IEOROK_TEST_MOVIE").unwrap());
        let dir = tempfile::tempdir().unwrap();
        let mut d = Draft::default();
        for ms in d.plan(45000, &[]) {
            let text = d.prompt(ms, 45000, &[], "친근한 말투", "짧게");
            let cue = generate(
                &crate::profiles::Profiles::default()
                    .team(
                        &crate::profiles::Provider::Mac,
                        crate::ai::Engine::Mac,
                        |_| unreachable!(),
                    )
                    .unwrap(),
                &path,
                ms,
                45000,
                &text,
                &AtomicBool::new(false),
            )
            .unwrap();
            println!("{} {}", ms, cue.text);
            d.record(&dir.path().join("draft.json"), cue).unwrap();
        }
        assert_eq!(d.rows.len(), 2);
        assert!(d.plan(45000, &[]).is_empty());
    }
}
