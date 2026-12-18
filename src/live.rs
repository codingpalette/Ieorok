use crate::slash::Menu;
use crate::*;
use gpui_component::input::RopeExt;
use std::ops::Range;

// All internal offsets are UTF-8 bytes. Convert only at the platform input boundary.
pub fn blocks(s: &str) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = vec![];
    let mut start = 0;
    let mut fence = None;
    for line in s.split('\n') {
        let end = start + line.len();
        let plain = line.trim_start_matches(' ');
        let marker = plain.as_bytes().first().copied().unwrap_or(0);
        let width = plain.bytes().take_while(|&c| c == marker).count();
        if let Some((ch, len)) = fence {
            if ch == marker && width >= len && plain[width..].trim().is_empty() {
                fence = None;
            }
            if let Some(last) = out.last_mut() {
                *last = last.start..end;
            }
        } else {
            if line.len() - plain.len() < 4 && (marker == 96 || marker == b'~') && width >= 3 {
                fence = Some((marker, width));
            }
            out.push(start..end);
        }
        start = end + 1;
    }
    let mut grouped = Vec::new();
    let mut it = out.into_iter().peekable();
    while let Some(mut r) = it.next() {
        let n = crate::attachments::table_count(&s[r.clone()]);
        if n > 1
            && !s[r.clone()].contains('\n')
            && task(&s[r.clone()]).is_none()
            && it.peek().is_some_and(|next| {
                crate::attachments::divider(&s[next.clone()])
                    && crate::attachments::table_count(&s[next.clone()]) == n
            })
        {
            r.end = it.next().unwrap().end;
            while let Some(next) = it.next_if(|r| {
                !s[r.clone()].contains('\n')
                    && task(&s[r.clone()]).is_none()
                    && crate::attachments::table_count(&s[r.clone()]) == n
            }) {
                r.end = next.end
            }
        }
        grouped.push(r);
    }
    grouped
}

pub fn task(line: &str) -> Option<(usize, bool)> {
    let s = line.trim_start_matches(' ');
    let pad = line.len() - s.len();
    if pad > 3 || line.contains('\n') {
        return None;
    }
    match s.as_bytes() {
        [
            b'-' | b'*' | b'+',
            b' ',
            b'[',
            mark @ (b'x' | b'X' | b' '),
            b']',
            rest @ ..,
        ] if rest.first().is_none_or(u8::is_ascii_whitespace) => Some((pad + 3, *mark != b' ')),
        _ => None,
    }
}
pub fn progress(s: &str) -> (usize, usize) {
    blocks(s)
        .into_iter()
        .filter_map(|r| task(&s[r]))
        .fold((0, 0), |(a, b), (_, done)| (a + usize::from(done), b + 1))
}
fn shortcut(s: &str) -> Option<String> {
    let t = s.trim_start_matches(' ');
    let pad = s.len() - t.len();
    if pad > 3 {
        return None;
    }
    let m = match t {
        "[] " | "[ ] " => " ",
        "[x] " | "[X] " => "x",
        _ => return None,
    };
    Some(format!("{}- [{m}] ", &s[..pad]))
}
fn newline(s: &str) -> String {
    let t = s.trim_start_matches(' ');
    let pad = &s[..s.len() - t.len()];
    let (prefix, empty) = if let Some((i, _)) = task(s) {
        (format!("{}[ ] ", &t[..2]), s[i + 2..].trim().is_empty())
    } else if t.starts_with("- ") || t.starts_with("* ") || t.starts_with("+ ") {
        (t[..2].to_string(), t[2..].trim().is_empty())
    } else if let Some((n, rest)) = t.split_once(". ")
        && let Ok(i) = n.parse::<u32>()
    {
        (format!("{}. ", i.saturating_add(1)), rest.trim().is_empty())
    } else {
        return format!("{s}\n");
    };
    if empty {
        String::new()
    } else {
        format!("{s}\n{pad}{prefix}")
    }
}

pub struct Line {
    pub menu: Menu,
    pub range: Range<usize>,
    pub field: Entity<InputState>,
    _watch: Subscription,
}

pub fn replace(
    field: &Entity<InputState>,
    r: Range<usize>,
    text: &str,
    w: &mut Window,
    cx: &mut Context<Studio>,
) {
    field.update(cx, |v, cx| {
        let src = v.value();
        let start = src[..r.start].encode_utf16().count();
        let end = start + src[r].encode_utf16().count();
        v.replace_text_in_range(Some(start..end), text, w, cx);
    });
}

impl Studio {
    pub fn edit_line(&mut self, at: usize, w: &mut Window, cx: &mut Context<Self>) {
        let Some(d) = self.desk.as_mut() else { return };
        let Some(e) = d.editor.as_mut() else {
            return;
        };
        if e.note.trashed || e.preview || e.source {
            return;
        }
        let src = e.body.read(cx).value();
        let parts = blocks(&src);
        let Some(ix) = parts.iter().position(|r| r.start <= at && at <= r.end) else {
            return;
        };
        let range = parts[ix].clone();
        e.live_scroll.scroll_to_item(ix);
        let value = src[range.clone()].to_owned();
        let field = cx.new(|cx| {
            InputState::new(w, cx)
                .auto_grow(1, 15)
                .soft_wrap(true)
                .default_value(value)
        });
        let watch = cx.subscribe_in(&field, w, |s, current, ev, w, cx| {
            if !matches!(ev, InputEvent::Change) {
                return;
            }
            let Some(d) = s.desk.as_mut() else { return };
            let Some(e) = d.editor.as_mut() else {
                return;
            };
            let Some(line) = &mut e.line else { return };
            if line.field != *current {
                return;
            }
            let text = current.read(cx).value();
            line.menu = Menu::new(&text, &d.db, &e.note.id);
            let r = line.range.clone();
            let start = r.start;
            let old = e.body.read(cx).value();
            let expanded = shortcut(&text);
            let edited = expanded.as_deref().unwrap_or(&text);
            if old.get(r.clone()) == Some(edited) {
                return;
            }
            let split = text.contains('\n') && blocks(&text).len() > 1;
            line.range.end = start + edited.len();
            replace(&e.body, r, edited, w, cx);
            let merged = edited.contains('|') || edited.contains("~~~") || edited.contains("```");
            let regroup = merged && !blocks(&e.body.read(cx).value()).contains(&line.range);
            if expanded.is_some() || split || regroup {
                let at = start
                    + if expanded.is_some() {
                        edited.len()
                    } else {
                        current.read(cx).cursor()
                    };
                s.edit_line(at, w, cx);
            }
            cx.notify();
        });
        let pos = at.saturating_sub(range.start);
        field.update(cx, |v, cx| {
            let p = v.text().offset_to_position(pos);
            v.set_cursor_position(p, w, cx);
        });
        e.line = Some(Line {
            menu: Menu::new(&src[range.clone()], &d.db, &e.note.id),
            range,
            field,
            _watch: watch,
        });
        cx.notify();
    }

    pub fn live_key(&mut self, key: &Keystroke, w: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(e) = self.desk.as_mut().and_then(|d| d.editor.as_mut()) else {
            return false;
        };
        if e.source || e.preview || e.ai.is_some() {
            return false;
        }
        let Some(line) = &mut e.line else {
            return false;
        };
        if !line.field.focus_handle(cx).is_focused(w) || key.modifiers.modified() {
            return false;
        }
        let range = line.range.clone();
        let src = e.body.read(cx).value();
        let Some(value) = src.get(range.clone()) else {
            return false;
        };
        let field = line.field.read(cx);
        let cursor = field.cursor();
        let selected = line.field.update(cx, |v, cx| {
            v.marked_text_range(w, cx).is_some()
                || v.selected_text_range(false, w, cx)
                    .is_some_and(|s| !s.range.is_empty())
        });
        if selected {
            return false;
        }
        let menu = &mut line.menu;
        let n = menu.choices.len();
        if n > 0 {
            match key.key.as_str() {
                "escape" => menu.choices.clear(),
                "up" | "down" => {
                    menu.index = (menu.index + if key.key == "up" { n - 1 } else { 1 }) % n;
                    menu.scroll.scroll_to_item(menu.index);
                }
                "enter" | "tab" => {
                    let i = menu.index;
                    self.use_command(i, w, cx);
                }
                _ => return false,
            }
            cx.notify();
            return true;
        }
        let to = match key.key.as_str() {
            "escape" => {
                e.line = None;
                w.focus(&self.focus);
                cx.notify();
                return true;
            }
            "enter"
                if cursor == value.len()
                    && !value.contains('\n')
                    && !value.trim_start().starts_with("```")
                    && !value.trim_start().starts_with("~~~") =>
            {
                let new = newline(value);
                replace(&e.body, range.clone(), &new, w, cx);
                range.start + new.len()
            }
            "backspace" if cursor == 0 && range.start > 0 => {
                replace(&e.body, range.start - 1..range.start, "", w, cx);
                range.start - 1
            }
            "up" if cursor == 0 && range.start > 0 => range.start - 1,
            "down" if cursor == value.len() && range.end < src.len() => range.end + 1,
            _ => return false,
        };
        self.edit_line(to, w, cx);
        true
    }

    pub fn check_task(&mut self, start: usize, w: &mut Window, cx: &mut Context<Self>) {
        let Some(e) = self.desk.as_mut().and_then(|d| d.editor.as_mut()) else {
            return;
        };
        if e.note.trashed {
            return;
        }
        let src = e.body.read(cx).value();
        let Some(r) = blocks(&src).into_iter().find(|r| r.start == start) else {
            return;
        };
        let Some((offset, done)) = task(&src[r]) else {
            return;
        };
        let i = start + offset;
        e.line = None;
        replace(&e.body, i..i + 1, if done { " " } else { "x" }, w, cx);
        w.focus(&self.focus);
        cx.notify();
    }
}
#[cfg(test)]
mod tests {
    use super::{blocks, newline, progress, shortcut, task};
    #[test]
    fn markdown_rows_preserve_utf8_and_skip_examples() {
        let text =
            "제목 🥝\n  - [x] 완료\n* [ ] 작업\n```md\n- [ ] 예시\n```\n~~~\n- [x] 예시\n~~~\n";
        assert_eq!(progress(text), (1, 2));
        let ranges = blocks(text);
        assert_eq!(ranges.len(), 6);
        assert_eq!(
            ranges
                .iter()
                .map(|r| &text[r.clone()])
                .collect::<Vec<_>>()
                .join("\n"),
            text
        );
        assert_eq!(task("  - [X] 처리"), Some((5, true)));
        assert_eq!(task("- [ ](링크)"), None);
        assert_eq!(task("    - [ ] 코드"), None);
    }
    #[test]
    fn shortcuts_only_at_start_continue_tasks_and_exit_empty_items() {
        assert_eq!(shortcut("[] ").as_deref(), Some("- [ ] "));
        assert_eq!(shortcut("  [x] ").as_deref(), Some("  - [x] "));
        assert_eq!(shortcut("코드 [] "), None);
        assert_eq!(newline("  - [x] 정리"), "  - [x] 정리\n  - [ ] ");
        assert_eq!(newline("- [ ] "), "");
        assert_eq!(newline("1. 일정"), "1. 일정\n2. ");
        assert_eq!(newline("그대로"), "그대로\n");
    }
}
