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
        let mut list = column()
            .id("live-editor")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&e.live_scroll)
            .text_size(px(16.))
            .line_height(px(28.));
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
                .min_h(px(28.))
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
                        .border_color(rgb(ACCENT))
                        .cursor_pointer()
                        .hover(|x| x.bg(rgb(SELECTED)))
                        .when(done, |x| {
                            x.bg(rgb(ACCENT))
                                .text_color(rgb(WHITE))
                                .child(icon(IconName::Check).size(px(14.)))
                        })
                        .on_click(cx.listener(move |s, _, w, cx| {
                            cx.stop_propagation();
                            s.check_task(start, w, cx)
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
                            .text_size(px(16.))
                            .line_height(px(28.)),
                    ),
                );
            } else {
                let mut body = div()
                    .flex_1()
                    .min_w_0()
                    .whitespace_normal()
                    .when(checked, |d| d.line_through().text_color(rgb(MUTED)));
                if content.is_empty() && src.is_empty() {
                    body = body.text_color(rgb(MUTED)).child("여기에 글을 써 보세요…");
                } else if content.trim() == "---" {
                    body = body.h(px(1.)).bg(rgb(BORDER));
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
                    .bg(rgb(WHITE))
                    .border_1()
                    .border_color(rgb(BORDER))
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
                                v.bg(rgb(PALE)).text_color(rgb(ACCENT))
                            })
                            .hover(|v| v.bg(rgb(HOVER)))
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
