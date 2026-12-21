use super::desk::label;
use super::glyphs::*;
use super::*;
use crate::notes::summary;
use crate::tree::Destination;
use crate::{desk::Desk, notes::Scope};
use gpui_component::tooltip::Tooltip;

#[derive(Clone)]
struct NoteDrag {
    id: String,
    revision: i64,
    title: String,
}

impl Render for NoteDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        row()
            .gap_2()
            .rounded(px(7.))
            .bg(rgb(ACCENT))
            .text_color(rgb(WHITE))
            .text_size(px(13.))
            .px_3()
            .py_2()
            .shadow_md()
            .child(glyph(NOTES))
            .child(self.title.clone())
    }
}

fn drop_target(row: Stateful<Div>, dest: Destination, cx: &mut Context<Studio>) -> Stateful<Div> {
    row.drag_over::<NoteDrag>(|style, _, _, _| style.bg(rgb(SELECTED)).text_color(rgb(ACCENT)))
        .on_drop(cx.listener(move |s, n: &NoteDrag, w, cx| {
            if matches!(&dest, Destination::Under(id) if *id == n.id) {
                return;
            }
            s.move_note(&n.id, n.revision, dest.clone(), w, cx)
        }))
}

fn nav_row(id: impl Into<ElementId>, symbol: Icon, text: String, active: bool) -> Stateful<Div> {
    row()
        .id(id)
        .h(px(34.))
        .px(px(10.))
        .gap(px(10.))
        .flex_shrink_0()
        .rounded(px(7.))
        .cursor_pointer()
        .text_size(px(14.))
        .text_color(rgb(DIM))
        .when(active, |d| {
            d.bg(rgb(SELECTED))
                .text_color(rgb(ACCENT))
                .font_weight(FontWeight::SEMIBOLD)
        })
        .when(!active, |d| {
            d.hover(|d| d.bg(rgb(HOVER)).text_color(rgb(INK)))
        })
        .child(symbol)
        .child(div().min_w_0().flex_1().truncate().child(text))
}

fn caption(text: &'static str) -> Div {
    bold().text_size(px(12.)).text_color(rgb(MUTED)).child(text)
}

impl Studio {
    pub(super) fn navigation(&self, d: &Desk, width: f32, cx: &mut Context<Self>) -> Div {
        let mut nav = column()
            .id("folders")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .gap(px(2.));
        let tag_active = d.query.starts_with('#');
        for (key, scope, title, symbol) in [
            ("all", Scope::All, "모든 노트", glyph(NOTES)),
            ("videos", Scope::Videos, "영상 노트", glyph(FILM)),
            (
                "trash-scope",
                Scope::Trash,
                "휴지통",
                icon(IconName::Delete),
            ),
        ] {
            if scope == Scope::Trash {
                nav = nav.child(
                    nav_row(
                        "tasks",
                        icon(IconName::Check),
                        "모든 할 일".into(),
                        d.board.is_some(),
                    )
                    .on_click(cx.listener(|s, _, w, cx| s.show_tasks(w, cx))),
                );
            }
            if scope == Scope::Videos && !platform::VIDEO {
                continue;
            }
            nav = nav.child(
                nav_row(
                    key,
                    symbol,
                    title.into(),
                    scope == d.scope && !tag_active && d.board.is_none(),
                )
                .when(scope == Scope::All, |r| {
                    drop_target(r, Destination::Root(None), cx)
                })
                .on_click(cx.listener(move |s, _, w, cx| s.browse(scope, w, cx))),
            );
        }
        nav = nav.child(
            row()
                .mt(px(19.))
                .pl(px(11.))
                .pr_1()
                .justify_between()
                .flex_shrink_0()
                .child(caption("폴더"))
                .child(
                    tool(
                        "folder-add",
                        if d.adding_folder {
                            "취소"
                        } else {
                            "새 폴더"
                        },
                        icon(if d.adding_folder {
                            IconName::Close
                        } else {
                            IconName::Plus
                        }),
                    )
                    .on_click(cx.listener(|s, _, w, cx| s.toggle_folder_input(w, cx))),
                ),
        );
        if d.adding_folder {
            nav = nav.child(
                row()
                    .bg(rgb(WHITE))
                    .rounded(px(6.))
                    .pl_2()
                    .flex_shrink_0()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&d.new_folder).appearance(false).p_0().w_full()),
                    )
                    .child(
                        tool("save-folder", "폴더 만들기", icon(IconName::Check))
                            .text_color(rgb(ACCENT))
                            .on_click(cx.listener(|s, _, w, cx| s.create_folder(w, cx))),
                    ),
            );
        } else if d.folders.is_empty() {
            nav = nav.child(
                nav_row(
                    "first-folder",
                    icon(IconName::Folder),
                    "새 폴더 만들기".into(),
                    false,
                )
                .text_color(rgb(MUTED))
                .text_size(px(13.))
                .on_click(cx.listener(|s, _, w, cx| s.toggle_folder_input(w, cx))),
            );
        }
        for (idx, (id, title)) in d.folders.iter().enumerate() {
            let scope = Scope::Folder(*id);
            nav = nav.child(
                nav_row(
                    ("folder", idx),
                    icon(IconName::Folder),
                    title.clone(),
                    d.scope == scope && d.board.is_none(),
                )
                .map(|r| drop_target(r, Destination::Root(Some(*id)), cx))
                .on_click(cx.listener(move |s, _, w, cx| s.browse(scope, w, cx))),
            );
        }
        if !d.tags.is_empty() {
            nav = nav.child(
                caption("태그")
                    .pl(px(11.))
                    .mt(px(24.))
                    .mb_1()
                    .flex_shrink_0(),
            );
            for (idx, (tag, count)) in d.tags.iter().enumerate() {
                let tag = tag.clone();
                nav = nav.child(
                    nav_row(
                        ("filter-tag", idx),
                        glyph(HASH),
                        tag.trim_start_matches('#').to_string(),
                        d.query.to_lowercase() == tag.to_lowercase(),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(MUTED))
                            .child(count.to_string()),
                    )
                    .on_click(cx.listener(move |s, _, w, cx| {
                        s.find_tag(&tag, w, cx);
                        s.filter(Scope::All, w, cx);
                    })),
                );
            }
        }
        let rail = column()
            .h_full()
            .w(px(width))
            .flex_shrink_0()
            .bg(rgb(RAIL))
            .px(px(10.))
            .pb(px(12.))
            .child(
                row()
                    .pl(px(10.))
                    .h(px(62.))
                    .gap_2()
                    .flex_shrink_0()
                    .child(logo())
                    .child(bold().text_size(px(18.)).child("이어록")),
            )
            .child(nav)
            .child(
                div()
                    .h(px(1.))
                    .mx_2()
                    .bg(rgb(BORDER))
                    .my_2()
                    .flex_shrink_0(),
            )
            .when(platform::VIDEO, |r| {
                r.child(
                    nav_row(
                        "video",
                        icon(IconName::FolderOpen),
                        "영상 열기".into(),
                        false,
                    )
                    .tooltip(|w, cx| {
                        Tooltip::new(platform::shortcut("영상 열기  ⌘ O", "영상 열기  Ctrl+O"))
                            .build(w, cx)
                    })
                    .on_click(cx.listener(|s, _, w, cx| s.choose(false, w, cx))),
                )
            })
            .child(
                nav_row(
                    "vault",
                    icon(IconName::Folder),
                    if self.cloud.busy {
                        "동기화 중…"
                    } else {
                        "보관함 및 동기화"
                    }
                    .into(),
                    self.cloud.panel,
                )
                .on_click(cx.listener(|s, _, _, cx| {
                    s.cloud.history = None;
                    s.cloud.panel = !s.cloud.panel;
                    if let Some(d) = &mut s.desk {
                        d.sharing_panel = false
                    }
                    cx.notify()
                })),
            )
            .when(platform::AI, |r| {
                r.child(
                    nav_row(
                        "share-notes",
                        glyph(PLUG),
                        if self.sharing.is_some() {
                            "MCP 공유 중"
                        } else {
                            "MCP 연결"
                        }
                        .into(),
                        d.sharing_panel,
                    )
                    .when(self.sharing.is_some(), |r| {
                        r.child(div().size(px(7.)).rounded_full().bg(rgb(0x379471)))
                    })
                    .on_click(cx.listener(|s, _, _, cx| {
                        if let Some(d) = &mut s.desk {
                            if let Some(e) = &mut d.editor {
                                e.ai = None;
                            }
                            s.cloud.panel = false;
                            d.sharing_panel = !d.sharing_panel;
                            cx.notify();
                        }
                    })),
                )
            });
        #[cfg(windows)]
        let rail = rail.child(
            nav_row(
                "check-updates",
                icon(IconName::ArrowDown),
                if self.checking {
                    "확인 중…"
                } else {
                    "업데이트 확인"
                }
                .into(),
                false,
            )
            .on_click(cx.listener(|s, _, w, cx| s.check_windows(true, w, cx))),
        );
        rail
    }

    pub(super) fn note_list(&self, d: &Desk, width: f32, cx: &mut Context<Self>) -> Div {
        let title = match d.scope {
            Scope::All if d.query.starts_with('#') => d.query.as_str(),
            Scope::All => "모든 노트",
            Scope::Trash => "휴지통",
            Scope::Videos => "영상 노트",
            Scope::Folder(id) => d
                .folders
                .iter()
                .find(|(i, _)| *i == id)
                .map_or("폴더", |(_, title)| title.as_str()),
        };
        let list = column()
            .id("note-list")
            .track_scroll(&d.list_scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(9.))
            .pb_3()
            .gap(px(3.))
            .when(d.items.is_empty(), |l| {
                l.child(
                    label(if d.query.is_empty() {
                        "노트가 없어요"
                    } else {
                        "검색 결과가 없어요"
                    })
                    .text_center()
                    .mt_6(),
                )
            })
            .children(d.rows().into_iter().map(|(i, depth)| {
                let n = &d.items[i];
                let branch = d.is_tree() && !d.tree.children(&n.id).is_empty();
                let folded = d.folded.contains(&n.id);
                let indent = depth.min(5) as f32 * 16.;
                let id = n.id.clone();
                let active = d.editor.as_ref().is_some_and(|e| e.note.id == id);
                let (title, body) = summary(&n.title, &n.body);
                let drag = NoteDrag {
                    id: id.clone(),
                    revision: n.revision,
                    title: crate::writer::clip(&title, 22),
                };
                column()
                    .id(("note", i))
                    .rounded(px(8.))
                    .pl(px(indent
                        + if branch {
                            5.
                        } else if depth > 0 {
                            23.
                        } else {
                            13.
                        }))
                    .pr(px(10.))
                    .py(px(if depth > 0 { 9. } else { 12. }))
                    .gap(px(6.))
                    .flex_shrink_0()
                    .cursor_pointer()
                    .when(active, |c| c.bg(rgb(0xe9edfc)))
                    .when(!active, |c| c.hover(|c| c.bg(rgb(SUBTLE))))
                    .child(
                        row()
                            .gap(px(6.))
                            .when(branch, |r| {
                                let target = id.clone();
                                r.child(
                                    row()
                                        .id(("fold", i))
                                        .size(px(20.))
                                        .justify_center()
                                        .rounded(px(5.))
                                        .text_color(rgb(DIM))
                                        .hover(|v| v.bg(rgb(SELECTED)).text_color(rgb(ACCENT)))
                                        .child(icon(if folded {
                                            IconName::ChevronRight
                                        } else {
                                            IconName::ChevronDown
                                        }))
                                        .tooltip(move |w, cx| {
                                            Tooltip::new(if folded {
                                                "하위 노트 펼치기"
                                            } else {
                                                "하위 노트 접기"
                                            })
                                            .build(w, cx)
                                        })
                                        .on_click(cx.listener(move |s, _, w, cx| {
                                            cx.stop_propagation();
                                            s.toggle_branch(&target, w, cx)
                                        })),
                                )
                            })
                            .when(depth > 0 && !branch, |r| {
                                r.child(
                                    div()
                                        .w(px(2.))
                                        .h(px(13.))
                                        .rounded_full()
                                        .bg(rgb(ACCENT_BORDER)),
                                )
                            })
                            .when(n.kind == "video", |r| {
                                r.child(
                                    div()
                                        .text_color(rgb(if active { ACCENT } else { MUTED }))
                                        .child(glyph(FILM)),
                                )
                            })
                            .child(
                                bold()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(15.))
                                    .truncate()
                                    .child(title),
                            )
                            .when(branch, |r| {
                                r.child(
                                    label(d.tree.children(&id).len().to_string())
                                        .text_size(px(12.)),
                                )
                            }),
                    )
                    .child(
                        row()
                            .gap_2()
                            .when(branch, |r| r.pl(px(26.)))
                            .when(depth > 0 && !branch, |r| r.pl(px(8.)))
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(rgb(if active { ACCENT } else { MUTED }))
                                    .flex_shrink_0()
                                    .child(n.modified.clone()),
                            )
                            .when(!body.is_empty(), |r| {
                                r.child(label(body).flex_1().min_w_0().truncate())
                            }),
                    )
                    .when(!n.trashed, |r| {
                        drop_target(r, Destination::Under(id.clone()), cx)
                            .on_drag(drag, |n, _, _, cx| cx.new(|_| n.clone()))
                    })
                    .on_click(cx.listener(move |s, _, w, cx| s.select_note(&id, w, cx)))
            }));
        column()
            .h_full()
            .w(px(width))
            .flex_shrink_0()
            .bg(rgb(PAPER))
            .border_r_1()
            .border_color(rgb(BORDER))
            .child(
                row()
                    .pl_5()
                    .pr_3()
                    .h(px(60.))
                    .flex_shrink_0()
                    .gap_1()
                    .child(
                        bold()
                            .min_w_0()
                            .truncate()
                            .text_size(px(17.))
                            .child(title.to_owned()),
                    )
                    .child(label(d.items.len().to_string()).ml_1())
                    .child(div().flex_1())
                    .child(
                        tool("refresh", "새로고침", glyph(REFRESH).size(px(15.)))
                            .text_color(rgb(MUTED))
                            .on_click(cx.listener(|s, _, w, cx| {
                                if let Some(d) = &s.desk {
                                    s.filter(d.scope, w, cx)
                                }
                            })),
                    )
                    .child(
                        tool(
                            "new",
                            platform::shortcut("새 노트  ⌘ N", "새 노트  Ctrl+N"),
                            glyph(COMPOSE).size(px(20.)),
                        )
                        .text_color(rgb(ACCENT))
                        .on_click(cx.listener(|s, _, w, cx| s.new_note(w, cx))),
                    ),
            )
            .child(
                row()
                    .mx(px(14.))
                    .mb(px(14.))
                    .bg(rgb(0xedeff5))
                    .rounded(px(7.))
                    .h(px(33.))
                    .flex_shrink_0()
                    .pl(px(9.))
                    .gap_1()
                    .child(div().text_color(rgb(MUTED)).child(icon(IconName::Search)))
                    .child(
                        div().flex_1().min_w_0().child(
                            Input::new(&d.search)
                                .cleanable(true)
                                .appearance(false)
                                .p_0()
                                .w_full()
                                .text_size(px(13.)),
                        ),
                    ),
            )
            .child(list)
    }
}
#[cfg(test)]
mod tests {
    use super::summary;
    #[test]
    fn empty_title_uses_first_line_once() {
        assert_eq!(
            summary("  ", "\n## 첫 장면\n\n다음 장면"),
            ("첫 장면".into(), "다음 장면".into())
        );
        assert_eq!(summary("", ""), ("제목 없음".into(), String::new()));
        assert_eq!(
            summary("게임", "#게임 #기획\n도입"),
            ("게임".into(), "도입".into())
        );
    }
}
