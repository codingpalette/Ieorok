#[cfg(test)]
mod tests {
    use super::matches;
    #[test]
    fn commands_are_at_line_start_and_search_both_languages() {
        for name in ["/투두", "/할일", "/TODO", "/할 일"] {
            assert_eq!(matches(name), vec!["할 일"]);
        }
        for name in [
            "https://host/",
            "경로/",
            "/tmp/",
            "/todo\ntext",
            "/zzz",
            "//",
        ] {
            assert!(matches(name).is_empty());
        }
        assert!(matches("/").len() >= 13);
        assert_eq!(matches("/h2"), vec!["제목 2"]);
    }
}

use crate::{
    Studio,
    live::replace,
    notes::{Scope, Store, summary},
};
use gpui::{Context, Window};
const MENU: &[(&str, &str, &str)] = &[
    ("할 일", "할일 투두 todo task", "- [ ] "),
    ("제목 1", "제목1 h1 heading", "# "),
    ("제목 2", "제목2 h2 sub", "## "),
    ("글머리 목록", "글머리목록 목록 bullet", "- "),
    ("번호 목록", "번호목록 number", "1. "),
    ("인용문", "인용문 quote", "> "),
    ("구분선", "구분선 divider", "---\n"),
    (
        "표",
        "표 table",
        "| 항목 | 내용 |\n| --- | --- |\n| 예시 | 값 |\n",
    ),
    ("코드 블록", "코드블록 code", "~~~\n\n~~~\n"),
    ("하위 노트", "하위노트 child", ""),
    ("노트 연결", "노트연결 링크 연결 link", "/연결 "),
    ("영상 열기", "영상열기 video", ""),
    ("AI 글쓰기", "ai글쓰기 ai", ""),
    ("일반 텍스트", "일반텍스트 text", ""),
];
fn matches(s: &str) -> Vec<&'static str> {
    let Some(q) = s.strip_prefix('/') else {
        return vec![];
    };
    if q.contains(['\n', '/', '\t']) || q.ends_with(' ') {
        return vec![];
    }
    let query = q.replace(' ', "").to_lowercase();
    MENU.iter()
        .filter(|(_, keys, _)| keys.split_whitespace().any(|k| k.starts_with(&query)))
        .map(|m| m.0)
        .collect()
}
#[derive(Default)]
pub struct Menu {
    pub choices: Vec<(String, String)>,
    pub index: usize,
    pub scroll: gpui::ScrollHandle,
}
impl Menu {
    pub fn new(text: &str, db: &Store, id: &str) -> Self {
        let choices = if let Some(q) = text.strip_prefix("/연결 ").filter(|q| !q.contains('\n')) {
            db.search(Scope::All, q)
                .unwrap_or_default()
                .into_iter()
                .filter(|n| n.id != id)
                .map(|n| (summary(&n.title, &n.body).0, n.link()))
                .collect()
        } else {
            matches(text)
                .into_iter()
                .map(|name| {
                    (
                        name.into(),
                        MENU.iter().find(|m| m.0 == name).unwrap().2.to_string(),
                    )
                })
                .collect()
        };
        Self {
            choices,
            ..Self::default()
        }
    }
}
impl Studio {
    pub fn use_command(&mut self, i: usize, w: &mut Window, cx: &mut Context<Self>) {
        let Some(e) = self.desk.as_mut().and_then(|d| d.editor.as_mut()) else {
            return;
        };
        let Some(l) = &e.line else { return };
        let Some((name, insert)) = l.menu.choices.get(i).cloned() else {
            return;
        };
        let r = l.range.clone();
        if e.note.trashed
            || e.body.read(cx).value().get(r.clone()) != Some(l.field.read(cx).value().as_str())
        {
            return;
        }
        let start = r.start;
        e.line = None;
        replace(&e.body, r, &insert, w, cx);
        if insert.starts_with("[[id:") {
            self.edit_line(start + insert.len(), w, cx);
            return;
        }
        match name.as_str() {
            "하위 노트" => self.new_child(w, cx),
            "영상 열기" => self.choose(false, w, cx),
            "AI 글쓰기" => self.toggle_companion(w, cx),
            "표" => self.edit_line(start + 2, w, cx),
            "코드 블록" => self.edit_line(start + 4, w, cx),
            _ => self.edit_line(start + insert.len(), w, cx),
        }
    }
}
