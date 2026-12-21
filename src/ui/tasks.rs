use super::desk::label;
use super::*;
use crate::tasks::{Action, Board};
use chrono::Local;
impl Studio {
    pub(super) fn board_view(&self, b: &Board, err: &str, cx: &mut Context<Self>) -> Div {
        let today = Local::now().date_naive();
        let total = b.items.len();
        let done = b.items.iter().filter(|e| e.done).count();
        let rate = (100 * done).checked_div(total).unwrap_or(0);
        let mut filters = row().gap_2();
        for (i, name) in ["전체", "미완료", "오늘", "기한 지남", "완료"]
            .iter()
            .enumerate()
        {
            filters = filters.child(
                div()
                    .id(("task-filter", i))
                    .rounded_md()
                    .py_1()
                    .px_3()
                    .text_size(px(14.))
                    .cursor_pointer()
                    .text_color(tone(MUTED))
                    .hover(|v| v.bg(tone(HOVER)))
                    .when(b.filter == i, |v| v.bg(tone(PALE)).text_color(tone(ACCENT)))
                    .child(*name)
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if let Some(b) = s.desk.as_mut().and_then(|d| d.board.as_mut()) {
                            b.editing = None;
                            b.filter = i;
                            cx.notify()
                        }
                    })),
            );
        }
        let mut list = column()
            .id(("tasks", b.filter))
            .overflow_y_scroll()
            .flex_1()
            .min_h_0();
        let mut count = 0;
        for (i, item) in b.items.iter().enumerate() {
            let late = !item.done && item.due.is_some_and(|d| d < today);
            let visible = match b.filter {
                1 => !item.done,
                2 => !item.done && item.due == Some(today),
                3 => late,
                4 => item.done,
                _ => true,
            };
            if !visible {
                continue;
            }
            count += 1;
            let id = item.id.clone();
            let start = item.start;
            let due = match item.due {
                None => "마감일 추가".to_owned(),
                Some(d) if d == today => "오늘".into(),
                Some(d) => d.to_string(),
            };
            list = list.child(
                row()
                    .py_3()
                    .gap_3()
                    .flex_shrink_0()
                    .border_b_1()
                    .border_color(tone(BORDER))
                    .child(
                        row()
                            .id(("check", i))
                            .size(px(19.))
                            .justify_center()
                            .rounded(px(5.))
                            .cursor_pointer()
                            .border_1()
                            .border_color(tone(ACCENT))
                            .when(item.done, |v| {
                                v.bg(tone(FILL))
                                    .text_color(rgb(WHITE))
                                    .child(icon(IconName::Check).size(px(15.)))
                            })
                            .on_click(cx.listener(move |s, _, w, cx| {
                                s.update_task(i, Action::Toggle, w, cx)
                            })),
                    )
                    .child(
                        column()
                            .id(("open-task", i))
                            .flex_1()
                            .min_w_0()
                            .cursor_pointer()
                            .gap_1()
                            .hover(|v| v.text_color(tone(ACCENT)))
                            .child(
                                div()
                                    .truncate()
                                    .when(item.done, |v| v.text_color(tone(MUTED)).line_through())
                                    .child(item.title.clone()),
                            )
                            .child(label(item.note.clone()).truncate())
                            .on_click(cx.listener(move |s, _, w, cx| {
                                s.open_related(&id, w, cx);
                                if let Some(e) = s
                                    .desk
                                    .as_ref()
                                    .and_then(|d| d.editor.as_ref())
                                    .filter(|e| e.note.id == id)
                                    && let Some(i) = crate::live::blocks(&e.note.body)
                                        .iter()
                                        .position(|r| r.start == start)
                                {
                                    e.live_scroll.scroll_to_item(i)
                                }
                            })),
                    )
                    .child(
                        div()
                            .id(("due", i))
                            .rounded_md()
                            .px_2()
                            .py_1()
                            .text_size(px(13.))
                            .text_color(tone(if late {
                                DANGER
                            } else if item.due.is_some() {
                                ACCENT
                            } else {
                                MUTED
                            }))
                            .cursor_pointer()
                            .hover(|v| v.bg(tone(PALE)))
                            .child(due)
                            .on_click(cx.listener(move |s, _, w, cx| s.pick_date(i, w, cx))),
                    ),
            );
            if let Some((_, field)) = b.editing.as_ref().filter(|(j, _)| *j == i) {
                list = list.child(
                    row()
                        .flex_shrink_0()
                        .justify_end()
                        .gap_2()
                        .py_2()
                        .child(label("마감일"))
                        .child(div().w(px(144.)).child(Input::new(field)))
                        .child(
                            button("apply-day", "저장", true)
                                .on_click(cx.listener(|s, _, w, cx| s.apply_date(w, cx))),
                        )
                        .child(
                            button("remove-day", "날짜 삭제", false).on_click(cx.listener(
                                move |s, _, w, cx| s.update_task(i, Action::Deadline(None), w, cx),
                            )),
                        )
                        .child(
                            button("cancel-day", "취소", false)
                                .on_click(cx.listener(move |s, _, w, cx| s.pick_date(i, w, cx))),
                        ),
                );
            }
        }
        if count == 0 {
            list = list.child(
                label(if total == 0 {
                    "노트에서 /할일 로 첫 항목을 추가해 보세요."
                } else {
                    "해당하는 할 일이 없어요."
                })
                .mt_5(),
            )
        }
        column()
            .flex_1()
            .min_w_0()
            .h_full()
            .p_8()
            .gap_4()
            .child(
                row()
                    .justify_between()
                    .child(bold().text_size(px(26.)).child("모든 할 일"))
                    .child(
                        button("refresh-tasks", "새로고침", false)
                            .on_click(cx.listener(|s, _, w, cx| s.show_tasks(w, cx))),
                    ),
            )
            .child(
                row()
                    .gap_3()
                    .child(
                        div()
                            .rounded_full()
                            .h(px(6.))
                            .flex_1()
                            .bg(tone(BORDER))
                            .child(
                                div()
                                    .rounded_full()
                                    .h_full()
                                    .w(relative(rate as f32 / 100.))
                                    .bg(tone(FILL)),
                            ),
                    )
                    .child(label(format!("완료 {done} / {total}   ·   {rate}%"))),
            )
            .child(filters)
            .when(!err.is_empty(), |v| {
                v.child(label(err.to_owned()).text_color(tone(DANGER)))
            })
            .child(list)
    }
}
