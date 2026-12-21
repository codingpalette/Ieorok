use super::*;
use crate::{
    desk::Editor,
    live::{blocks, task},
};
use gpui_component::text::TextView;

impl Studio {
    pub(super) fn live_view(
        &self,
        e: &Editor,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let src = e.body.read(cx).value();
        let readonly = e.preview || e.note.trashed;
        let mut list = column()
            .id("live-editor")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&e.live_scroll)
            .font_family(self.prefs.editor.font.family(cx))
            .text_size(px(self.prefs.editor.size as f32))
            .line_height(px(self.prefs.editor.height()));
        let ranges = blocks(&src);
        for (ix, r) in ranges.iter().enumerate() {
            let start = r.start;
            let end = r.end;
            let text = &src[r.clone()];
            let active = e.line.as_ref().filter(|line| line.range.start == start);
            let mut item = row()
                .id(("line", ix))
                .w_full()
                .flex_shrink_0()
                .min_h(px(self.prefs.editor.height()))
                .gap_2();
            let mut content = text;
            let mut checked = false;
            if let Some((pos, done)) = task(text) {
                checked = done;
                content = text[pos + 2..].trim_start();
                item = item.pl(px((pos - 3) as f32 * 8.)).child(
                    row()
                        .id(("tick", ix))
                        .justify_center()
                        .size(px(17.))
                        .rounded(px(5.))
                        .border_1()
                        .border_color(tone(ACCENT))
                        .when(!readonly, |v| v.cursor_pointer())
                        .hover(|x| x.bg(tone(SELECTED)))
                        .when(done, |x| {
                            x.bg(tone(FILL))
                                .text_color(rgb(WHITE))
                                .child(icon(IconName::Check).size(px(14.)))
                        })
                        .on_click(cx.listener(move |s, _, w, cx| {
                            cx.stop_propagation();
                            if !readonly {
                                s.check_task(start, w, cx)
                            }
                        })),
                );
            }
            if let Some(line) = active {
                item = item.child(
                    div().flex_1().min_w_0().child(
                        Input::new(&line.field)
                            .appearance(false)
                            .p_0()
                            .w_full()
                            .font_family(self.prefs.editor.font.family(cx))
                            .text_size(px(self.prefs.editor.size as f32))
                            .line_height(px(self.prefs.editor.height())),
                    ),
                );
            } else {
                let mut body = div()
                    .flex_1()
                    .min_w_0()
                    .whitespace_normal()
                    .when(checked, |d| d.line_through().text_color(tone(MUTED)));
                if let Some(name) = crate::attachments::reference(content) {
                    if let Some(photo) = e.images.get(name) {
                        body = body.py_2().child(
                            gpui::img(photo.clone())
                                .object_fit(gpui::ObjectFit::Contain)
                                .w_full()
                                .h(px(230.)),
                        );
                    } else {
                        body = body
                            .text_color(tone(MUTED))
                            .child("첨부 이미지를 찾을 수 없어요.")
                    }
                } else if let Some((lang, code)) = crate::attachments::code(content) {
                    let copy = code.to_owned();
                    body = body
                        .my_1()
                        .rounded_lg()
                        .p_3()
                        .bg(tone(SUBTLE))
                        .child(
                            row()
                                .justify_between()
                                .text_size(px(13.))
                                .text_color(tone(MUTED))
                                .child(if lang.is_empty() {
                                    "코드".to_owned()
                                } else {
                                    lang.to_owned()
                                })
                                .child(
                                    div()
                                        .id(("copy-code", ix))
                                        .cursor_pointer()
                                        .text_color(tone(ACCENT))
                                        .child("복사")
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            cx.stop_propagation();
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                copy.clone(),
                                            ));
                                            if let Some(d) = &mut s.desk {
                                                d.error = "코드를 복사했어요.".into();
                                                cx.notify()
                                            }
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .font_family(if cfg!(windows) { "Consolas" } else { "Menlo" })
                                .text_size(px(14.))
                                .child(code.to_owned()),
                        );
                } else if content
                    .lines()
                    .nth(1)
                    .is_some_and(crate::attachments::divider)
                {
                    let mut grid = column()
                        .rounded_md()
                        .border_1()
                        .border_color(tone(BORDER))
                        .my_2();
                    for (i, line) in content.lines().enumerate().filter(|(i, _)| *i != 1) {
                        let mut cells = row()
                            .w_full()
                            .when(i == 0, |v| {
                                v.bg(tone(SUBTLE)).font_weight(FontWeight::SEMIBOLD)
                            })
                            .when(i > 0, |v| v.border_t_1().border_color(tone(BORDER)));
                        for (j, cell) in line.trim().trim_matches('|').split('|').enumerate() {
                            cells = cells.child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .px_2()
                                    .py_1()
                                    .when(j > 0, |v| v.border_l_1().border_color(tone(BORDER)))
                                    .child(cell.trim().to_owned()),
                            );
                        }
                        grid = grid.child(cells);
                    }
                    body = body.child(grid);
                } else if content.is_empty() && src.is_empty() {
                    body = body.text_color(tone(MUTED)).child("여기에 글을 써 보세요…");
                } else if content.trim() == "---" {
                    body = body.h(px(1.)).bg(tone(BORDER));
                } else if let Some(label) = content
                    .strip_prefix("- ")
                    .or_else(|| content.strip_prefix("* "))
                {
                    body = body.child(format!("•  {label}"));
                } else if content.starts_with(['#', '>', '~'])
                    || content.contains(['*', '[', '_', 96 as char])
                    || content.contains("~~")
                {
                    body = body.child(TextView::markdown(
                        ("live-md", ix),
                        content.to_owned(),
                        w,
                        cx,
                    ));
                } else {
                    body = body.child(content.to_owned());
                }
                item = item
                    .cursor_text()
                    .child(body)
                    .on_click(cx.listener(move |s, _, w, cx| s.edit_line(end, w, cx)));
            }
            list = list.child(item);
            if let Some(line) = active.filter(|l| !l.menu.choices.is_empty()) {
                let mut menu = column()
                    .id("slash-menu")
                    .track_scroll(&line.menu.scroll)
                    .overflow_y_scroll()
                    .flex_shrink_0()
                    .w(px(248.))
                    .max_h(px(200.))
                    .p_1()
                    .rounded_lg()
                    .bg(tone(SURFACE))
                    .border_1()
                    .border_color(tone(BORDER))
                    .text_size(px(14.));
                for (i, (name, _)) in line.menu.choices.iter().enumerate() {
                    menu = menu.child(
                        row()
                            .id(("slash-choice", i))
                            .h(px(32.))
                            .flex_shrink_0()
                            .gap_2()
                            .px_2()
                            .rounded_md()
                            .cursor_pointer()
                            .when(i == line.menu.index, |v| {
                                v.bg(tone(PALE)).text_color(tone(ACCENT))
                            })
                            .hover(|v| v.bg(tone(HOVER)))
                            .child(div().flex_1().truncate().child(name.clone()))
                            .when(i == line.menu.index, |v| v.child("↵"))
                            .on_click(cx.listener(move |s, _, w, cx| s.use_command(i, w, cx))),
                    );
                }
                list = list.child(menu);
            }
        }
        let end = src.len();
        list.child(
            div()
                .id("live-end")
                .w_full()
                .flex_1()
                .min_h(px(44.))
                .cursor_text()
                .on_click(cx.listener(move |s, _, w, cx| s.edit_line(end, w, cx))),
        )
    }
}
