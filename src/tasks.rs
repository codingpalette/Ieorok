use crate::{
    Studio,
    live::{blocks, task},
    notes::{Scope, Store, summary},
};
use chrono::{Local, NaiveDate};
use gpui::AppContext;
use gpui::{Context, Entity, Window};
use gpui_component::input::InputState;
#[derive(Clone)]
pub struct Entry {
    pub id: String,
    pub note: String,
    pub start: usize,
    pub title: String,
    pub done: bool,
    pub due: Option<NaiveDate>,
    pub revision: i64,
}
#[derive(Clone, Copy)]
pub enum Action {
    Toggle,
    Deadline(Option<NaiveDate>),
}
pub fn date(s: &str) -> Option<NaiveDate> {
    let parsed = NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()?;
    (s.len() == 10 && parsed.to_string() == s).then_some(parsed)
}
fn parts(line: &str) -> (&str, Option<NaiveDate>) {
    if let Some((left, d)) = line.trim_end().rsplit_once(" 📅 ")
        && let Some(day) = date(d)
    {
        (left, Some(day))
    } else {
        (line, None)
    }
}
fn stamp(line: &str, day: Option<NaiveDate>) -> String {
    let (left, _) = parts(line);
    match day {
        Some(v) => format!("{left} 📅 {v}"),
        None => left.into(),
    }
}
fn tasks(db: &Store) -> Result<Vec<Entry>, String> {
    let mut all = vec![];
    for item in db.list(Scope::All)? {
        let n = db.get(&item.id)?;
        if n.trashed {
            continue;
        }
        let note = summary(&n.title, &n.body).0;
        for r in blocks(&n.body) {
            let line = &n.body[r.clone()];
            let Some((i, done)) = task(line) else {
                continue;
            };
            let (rest, due) = parts(line);
            let title = rest[i + 2..].trim();
            all.push(Entry {
                id: n.id.clone(),
                note: note.clone(),
                start: r.start,
                title: if title.is_empty() {
                    "내용 없는 할 일".into()
                } else {
                    title.into()
                },
                done,
                due,
                revision: n.revision,
            });
        }
    }
    all.sort_by_key(|e| (e.done, e.due.is_none(), e.due));
    Ok(all)
}
fn change(db: &Store, e: &Entry, action: Action) -> Result<(), String> {
    let mut n = db.get(&e.id)?;
    let stale = "원본이 바뀌었어요. 새로고침 후 다시 시도하세요.";
    if n.trashed || n.revision != e.revision {
        return Err(stale.into());
    }
    let r = blocks(&n.body)
        .into_iter()
        .find(|v| v.start == e.start)
        .ok_or(stale)?;
    let line = &n.body[r.clone()];
    let (i, done) = task(line).ok_or(stale)?;
    match action {
        Action::Toggle => {
            let p = r.start + i;
            n.body.replace_range(p..p + 1, if done { " " } else { "x" })
        }
        Action::Deadline(d) => {
            let new = stamp(line, d);
            n.body.replace_range(r, &new)
        }
    }
    db.update(&mut n)
}

pub struct Board {
    pub items: Vec<Entry>,
    pub filter: usize,
    pub editing: Option<(usize, Entity<InputState>)>,
}
impl Studio {
    pub fn show_tasks(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.sync_note(cx) {
            return;
        }
        let Some(d) = &mut self.desk else { return };
        match tasks(&d.db) {
            Ok(items) => {
                let filter = d.board.as_ref().map_or(0, |b| b.filter);
                d.editor = None;
                d.sharing_panel = false;
                d.focused = false;
                d.adding_folder = false;
                d.error.clear();
                d.board = Some(Board {
                    items,
                    filter,
                    editing: None,
                });
                w.focus(&self.focus);
            }
            Err(e) => d.error = e,
        }
        cx.notify()
    }
    pub fn pick_date(&mut self, i: usize, w: &mut Window, cx: &mut Context<Self>) {
        let Some(b) = self.desk.as_mut().and_then(|d| d.board.as_mut()) else {
            return;
        };
        let Some(item) = b.items.get(i) else { return };
        if b.editing.as_ref().is_some_and(|(j, _)| *j == i) {
            b.editing = None;
            cx.notify();
            return;
        }
        let initial = item
            .due
            .unwrap_or_else(|| Local::now().date_naive())
            .to_string();
        let field = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder("YYYY-MM-DD")
                .default_value(initial)
        });
        field.update(cx, |v, cx| v.focus(w, cx));
        b.editing = Some((i, field));
        cx.notify()
    }
    pub fn apply_date(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(d) = &mut self.desk else { return };
        let Some((i, input)) = d.board.as_ref().and_then(|b| b.editing.as_ref()) else {
            return;
        };
        let Some(day) = date(input.read(cx).value().trim()) else {
            d.error = "날짜를 YYYY-MM-DD 형식으로 확인하세요.".into();
            cx.notify();
            return;
        };
        let i = *i;
        self.update_task(i, Action::Deadline(Some(day)), w, cx)
    }
    pub fn update_task(
        &mut self,
        i: usize,
        action: Action,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(d) = &mut self.desk else { return };
        let Some(item) = d.board.as_ref().and_then(|b| b.items.get(i)) else {
            return;
        };
        match change(&d.db, item, action).and_then(|_| d.refresh()) {
            Ok(()) => self.show_tasks(w, cx),
            Err(err) => {
                d.error = err;
                cx.notify()
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deadlines_are_strict_and_reversible() {
        let d = date("2028-02-29").unwrap();
        assert!(date("2026-02-29").is_none());
        assert!(date("2026-13-01").is_none());
        assert!(date("2026-2-1").is_none());
        let line = "- [ ] 마감 문서";
        let stamped = stamp(line, Some(d));
        assert_eq!(stamped, "- [ ] 마감 문서 📅 2028-02-29");
        assert_eq!(stamp(&stamped, None), line);
        assert_eq!(stamp(&stamped, Some(d)), stamped);
        assert_eq!(stamp("- [ ] 📅 주간 계획", None), "- [ ] 📅 주간 계획");
    }
    #[test]
    fn all_tasks_exclude_trash_and_fences_and_reject_stale_writes() {
        let dir = tempfile::tempdir().unwrap();
        let db = Store::open(dir.path()).unwrap();
        let mut t = db.create("휴지통", "- [ ] 숨김", None).unwrap();
        t.trashed = true;
        db.update(&mut t).unwrap();
        let lead = "오프닝".repeat(60);
        let n=db.create("준비",&format!("{lead}{}","영상 🎬\n- [x] 완료\n~~~\n- [ ] 예시\n~~~\n- [ ] 오늘 📅 2026-12-18\n- [ ] 내일 📅 2026-12-19"),None).unwrap();
        let a = tasks(&db).unwrap();
        assert_eq!(a.len(), 3);
        assert_eq!(a[0].title, "오늘");
        assert!(a[2].done);
        change(&db, &a[0], Action::Toggle).unwrap();
        assert!(change(&db, &a[1], Action::Toggle).is_err());
        let b = tasks(&db).unwrap();
        change(&db, &b[0], Action::Deadline(None)).unwrap();
        assert_eq!(
            db.get(&n.id).unwrap().body.trim_start_matches(&lead),
            "영상 🎬\n- [x] 완료\n~~~\n- [ ] 예시\n~~~\n- [x] 오늘 📅 2026-12-18\n- [ ] 내일"
        );
    }
}
