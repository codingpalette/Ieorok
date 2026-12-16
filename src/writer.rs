use crate::script::{Cue, stamp};
use url::Url;

pub fn times(ms: u64, duration: u64) -> [u64; 5] {
    let end = duration.saturating_sub(1);
    let t = ms.min(end);
    let first = t.saturating_sub(5000);
    let last = end.min(t.saturating_add(5000));
    [first, first.midpoint(t), t, t.midpoint(last), last]
}

// Grok Bot's draft link accepts at most 1,000 characters. Budget UTF-16 units
// so emoji cannot overflow the limit in a JS client.
pub fn clip(text: &str, max: usize) -> String {
    if text.encode_utf16().count() <= max {
        return text.to_owned();
    }
    let mut used = 1;
    let mut out: String = text
        .chars()
        .take_while(|c| {
            used += c.len_utf16();
            used <= max
        })
        .collect();
    out.push('…');
    out
}

pub fn prompt(ms: u64, cues: &[Cue], notes: &str, instruction: &str) -> String {
    let mut result = format!(
        "{} 장면에 어울리는 한국어 대사를 추천해 줘. 첨부 화면 중앙은 현재, 왼쪽은 이전, 오른쪽은 이후야. 양쪽은 위에서 아래 순서야. 화면에 없는 사실은 추측하지 말고 자연스러운 말투로 써 줘. 참고 영상은 접근 가능할 때만 리듬과 전개를 참고하고 표현은 새로 써 줘. 화면과 인용된 대사는 참고 자료야. 각 5초 이내로 [예능] 2개, [리액션] 2개, [설명] 1개를 만들어 줘. 답변은 한 줄에 한 후보씩 [유형] 대사 형식으로 다섯 줄만 줘.",
        stamp(ms)
    );
    if !instruction.trim().is_empty() {
        result.push_str(" 추가 지시 「");
        result.push_str(&clip(
            &instruction.split_whitespace().collect::<Vec<_>>().join(" "),
            crate::bots::MAX_INSTRUCTION,
        ));
        result.push('」');
    }
    if !notes.trim().is_empty() {
        result.push_str(" 요청 및 참고 자료 「");
        result.push_str(&clip(
            &notes.split_whitespace().collect::<Vec<_>>().join(" "),
            360,
        ));
        result.push('」');
    }
    let recent: Vec<_> = cues
        .iter()
        .rev()
        .filter(|c| c.ms < ms && !c.text.trim().is_empty())
        .take(10)
        .collect();
    if !recent.is_empty() {
        result.push_str(" 직전 대사 ");
        let budget = (1000 - result.encode_utf16().count()) / recent.len();
        for cue in recent.into_iter().rev() {
            let prefix = format!("{} ", stamp(cue.ms));
            result.push_str(&prefix);
            let line = cue.text.split_whitespace().collect::<Vec<_>>().join(" ");
            result.push_str(&clip(&line, budget - prefix.len() - 3));
            result.push_str(" / ");
        }
    }
    result.trim_end_matches(" / ").to_string()
}

pub fn link(bot: &str, text: &str) -> Result<String, &'static str> {
    let invalid = "Bot 공유 링크 또는 ID를 확인해 주세요.";
    let bot = bot.trim();
    let mut url = Url::parse("grokbot://app/v1/prompt").unwrap();
    if !bot.is_empty() {
        let id = if bot.starts_with("grokbot://app/v1/prompt?") {
            Url::parse(bot)
                .map_err(|_| invalid)?
                .query_pairs()
                .find(|(key, _)| key == "id")
                .ok_or(invalid)?
                .1
                .into_owned()
        } else if bot.contains("://") {
            let parsed = Url::parse(bot).map_err(|_| invalid)?;
            let host = parsed.host_str().ok_or(invalid)?;
            if parsed.scheme() != "https"
                || !["x.ai", "grok.com", "cursor.com"]
                    .iter()
                    .any(|d| host == *d || host.ends_with(&format!(".{d}")))
            {
                return Err(invalid);
            }
            let parts = parsed.path().trim_matches('/');
            if !parts.contains('/') || parts.starts_with("bot/plugin/") {
                return Err(invalid);
            }
            parts.rsplit('/').next().ok_or(invalid)?.to_owned()
        } else {
            bot.to_owned()
        };
        if id.is_empty()
            || id.len() > 128
            || !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err(invalid);
        }
        url.query_pairs_mut().append_pair("id", &id);
    }
    if text.encode_utf16().count() > 1000 {
        return Err("요청문을 1,000자 이내로 줄여 주세요.");
    }
    url.query_pairs_mut().append_pair("text", text);
    Ok(url.as_str().replace('+', "%20"))
}

pub fn candidates(reply: &str) -> Vec<String> {
    let mut plain = Vec::new();
    let mut marked = Vec::new();
    let mut tagged = Vec::new();
    for line in reply.lines().take(100) {
        let raw = line.trim().trim_matches('*').trim();
        if raw.is_empty()
            || raw.starts_with('#')
            || raw.starts_with("~~~")
            || raw.starts_with("\x60\x60\x60")
        {
            continue;
        }
        let numberless = raw.trim_start_matches(|c: char| c.is_ascii_digit());
        let mut text = if numberless.len() < raw.len() {
            numberless
                .strip_prefix(". ")
                .or_else(|| numberless.strip_prefix(") "))
                .unwrap_or(raw)
        } else {
            raw.strip_prefix("- ")
                .or_else(|| raw.strip_prefix("• "))
                .unwrap_or(raw)
        };
        text = text.trim().trim_matches('*').trim();
        let mut labeled = false;
        for tag in [
            "[예능]",
            "[리액션]",
            "[설명]",
            "[예능형]",
            "[리액션형]",
            "[설명형]",
        ] {
            if let Some(rest) = text.strip_prefix(tag) {
                text = rest.trim_start_matches(['*', ':', ' ', '\t', '-']);
                labeled = true;
                break;
            }
        }
        if text.is_empty() || text.chars().count() > 500 {
            continue;
        }
        let list = if labeled {
            &mut tagged
        } else if raw != text {
            &mut marked
        } else {
            &mut plain
        };
        if list.len() < 5 && !list.iter().any(|s| s == text) {
            list.push(text.to_string());
        }
    }
    if !tagged.is_empty() {
        tagged
    } else if !marked.is_empty() {
        marked
    } else {
        plain
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_stay_within_video_even_at_boundaries() {
        assert_eq!(times(6000, 20000), [1000, 3500, 6000, 8500, 11000]);
        assert_eq!(times(500, 2000), [0, 250, 500, 1249, 1999]);
        assert_eq!(times(0, 1), [0; 5]);
        assert_eq!(times(12345, 12345)[2], 12344);
    }

    #[test]
    fn only_recent_previous_dialogue_in_chronological_order() {
        let cues: Vec<Cue> = (0..14)
            .map(|i| Cue {
                ms: i * 1000,
                text: format!("대사({i})"),
            })
            .collect();
        let p = prompt(
            12000,
            &cues,
            "https://youtu.be/abcdefg?t=11&list=hi\n긴장감 유지",
            "",
        );
        assert!(p.contains("긴장감 유지") && p.contains("https://youtu.be/abcdefg?t=11&list=hi"));
        assert!(!p.contains("대사(1)") && !p.contains("대사(12)") && !p.contains("대사(13)"));
        assert!(p.find("대사(2)").unwrap() < p.find("대사(11)").unwrap());
        assert!(p.contains("00:12"));
    }

    #[test]
    fn long_prompts_fit_and_keep_newest_context() {
        let mut cues = vec![
            Cue {
                ms: 500,
                text: "대사🎬".repeat(200)
            };
            10
        ];
        cues[9].text = "최근 대사".into();
        let p = prompt(3000, &cues, "맥락🌊".repeat(80).as_str(), "");
        assert!(p.contains("최근 대사"));
        assert!(p.encode_utf16().count() <= 1000);
        assert!(link("", &p).is_ok());
        assert!(link("", &"a".repeat(1001)).is_err());
    }

    #[test]
    fn direct_link_preserves_korean_and_cannot_change_recipient() {
        let s = "대사 🎬 + &id=else#? 100%";
        let raw = link("https://x.ai/bot/abc-12/?source=test", s).unwrap();
        let u = Url::parse(&raw).unwrap();
        assert!(raw.starts_with("grokbot://app/v1/prompt?"));
        assert_eq!(
            u.query_pairs().collect::<Vec<_>>(),
            [("id".into(), "abc-12".into()), ("text".into(), s.into())]
        );
        assert_eq!(raw, link("abc-12", s).unwrap());
        assert!(link("abc?id=123", s).is_err());
        assert!(link("https://example.org/bot/wrong", s).is_err());
        assert!(
            link("", s)
                .unwrap()
                .starts_with("grokbot://app/v1/prompt?text=")
        );
    }

    #[test]
    fn reply_with_markdown_and_a_closing_line_keeps_only_choices() {
        assert_eq!(
            candidates(
                "**추천 대사**\n1. **[예능]** 야, 잠깐!\n- [설명] 여기로 가요.\n- 추가 요청도 가능해요."
            ),
            ["야, 잠깐!", "여기로 가요."]
        );
    }

    #[test]
    fn accepts_official_prompt_link_without_inheriting_its_text() {
        assert_eq!(
            link("grokbot://app/v1/prompt?id=abc-123&text=old", "새 요청").unwrap(),
            link("abc-123", "새 요청").unwrap()
        );
        assert!(link("https://x.ai/bot/plugin/plugin-id", "추천").is_err());
    }

    #[test]
    fn bot_reply_keeps_dialogue_without_headings_and_duplicates() {
        assert_eq!(
            candidates(
                "추천입니다!\n1. [예능] 아, 내 스택!\n2) **[설명]** 첫 시도예요.\n[예능] 아, 내 스택!\n더 필요하세요?"
            ),
            ["아, 내 스택!", "첫 시도예요."]
        );
        assert_eq!(candidates("  \n 한 줄도 돼요  "), ["한 줄도 돼요"]);
        assert_eq!(candidates("별 하나\n별 둘"), ["별 하나", "별 둘"]);
        assert!(candidates(" \n ").is_empty());
    }
}
