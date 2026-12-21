use super::glyphs::*;
use super::*;
use gpui_component::{
    button::{Button, ButtonVariants},
    menu::{DropdownMenu, PopupMenuItem},
    text::TextView,
};

use crate::{
    desk::{Desk, Editor},
    notes::Scope,
};
pub(super) fn label(s: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(13.))
        .text_color(rgb(MUTED))
        .child(s.into())
}
fn name(title: &str) -> String {
    if title.trim().is_empty() {
        "제목 없음".into()
    } else {
        title.into()
    }
}

impl Studio {
    fn focus_button(&self, d: &Desk, cx: &mut Context<Self>) -> Stateful<Div> {
        tool(
            "focus-mode",
            if d.focused {
                "목록 보기"
            } else {
                platform::shortcut("집중 모드  ⇧ ⌘ F", "집중 모드  Ctrl+Shift+F")
            },
            icon(if d.focused {
                IconName::PanelLeftOpen
            } else {
                IconName::PanelLeftClose
            })
            .size(px(18.)),
        )
        .on_click(cx.listener(|s, _, _, cx| s.toggle_focus_mode(cx)))
    }

    fn note_header(&self, d: &Desk, e: &Editor, cx: &mut Context<Self>) -> Div {
        let folder = d
            .folders
            .iter()
            .find(|(id, _)| Some(*id) == e.note.folder)
            .map_or("폴더 이동", |(_, name)| name.as_str());
        let preview = e.preview;
        let trashed = e.note.trashed;
        let source = e.source;
        let nested = !d.tree.path(&e.note.id).is_empty();
        let current_folder = e.note.folder;
        let studio = cx.weak_entity();
        let menu = Button::new("more")
            .ghost()
            .icon(IconName::Ellipsis)
            .tooltip("더 보기")
            .dropdown_menu_with_anchor(Corner::TopRight, move |mut menu, _, _| {
                let copy = studio.clone();
                let export = studio.clone();
                let trash = studio.clone();
                if !trashed {
                    let owner = studio.clone();
                    menu = menu
                        .item(
                            PopupMenuItem::new(if source {
                                "실시간 편집으로 전환"
                            } else {
                                "Markdown 원문 편집"
                            })
                            .on_click(move |_, w, cx| {
                                _ = owner.update(cx, |s, cx| {
                                    if let Some(e) = s.desk.as_mut().and_then(|d| d.editor.as_mut())
                                    {
                                        e.line = None;
                                        e.preview = false;
                                        e.source = !e.source;
                                        if e.source {
                                            e.body.update(cx, |v, cx| v.focus(w, cx));
                                        }
                                        cx.notify();
                                    }
                                });
                            }),
                        )
                        .separator();
                }
                if !trashed && nested {
                    let root = studio.clone();
                    menu = menu.item(
                        PopupMenuItem::new("최상위로 이동")
                            .icon(IconName::ArrowUp)
                            .on_click(move |_, w, cx| {
                                _ = root.update(cx, |s, cx| {
                                    s.change_note(false, current_folder, w, cx)
                                });
                            }),
                    );
                }
                if !trashed {
                    menu = menu.item(
                        PopupMenuItem::new("노트 링크 복사")
                            .icon(IconName::Copy)
                            .on_click(move |_, _, cx| {
                                _ = copy.update(cx, |s, cx| {
                                    if let Some(d) = s.desk.as_mut()
                                        && let Some(e) = &d.editor
                                    {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            e.note.link(),
                                        ));
                                        d.error = "노트 링크를 복사했어요.".into();
                                        cx.notify();
                                    }
                                });
                            }),
                    );
                }
                menu.item(
                    PopupMenuItem::new("Markdown 내보내기")
                        .icon(IconName::ArrowUp)
                        .on_click(move |_, _, cx| {
                            _ = export.update(cx, |s, cx| s.export_note(cx));
                        }),
                )
                .separator()
                .item(
                    PopupMenuItem::new(if trashed {
                        "복원"
                    } else {
                        "휴지통으로 이동"
                    })
                    .icon(if trashed {
                        IconName::Undo
                    } else {
                        IconName::Delete
                    })
                    .on_click(move |_, w, cx| {
                        _ = trash.update(cx, |s, cx| s.change_note(true, None, w, cx));
                    }),
                )
            });
        row()
            .h(px(60.))
            .px(px(18.))
            .gap_1()
            .flex_shrink_0()
            .child(self.focus_button(d, cx))
            .when(!trashed, |r| {
                let studio = cx.weak_entity();
                let folders = d.folders.clone();
                let current = e.note.folder;
                r.child(
                    Button::new("move")
                        .ghost()
                        .compact()
                        .icon(IconName::Folder)
                        .label(crate::writer::clip(folder, 10))
                        .text_color(rgb(MUTED))
                        .text_size(px(13.))
                        .tooltip("폴더 이동")
                        .dropdown_menu(move |mut menu, _, _| {
                            let create = studio.clone();
                            menu = menu.max_h(px(300.)).scrollable(true).item(
                                PopupMenuItem::new("새 폴더로 이동…")
                                    .icon(IconName::Plus)
                                    .on_click(move |_, w, cx| {
                                        _ = create.update(cx, |s, cx| {
                                            if let Some(d) = &mut s.desk {
                                                d.focused = false;
                                                d.adding_folder = false;
                                            }
                                            s.toggle_folder_input(w, cx);
                                            if let Some(e) =
                                                s.desk.as_mut().and_then(|d| d.editor.as_mut())
                                            {
                                                e.move_to_new = true;
                                            }
                                        });
                                    }),
                            );
                            if !folders.is_empty() {
                                menu = menu.separator();
                            }
                            for (id, name) in &folders {
                                let target = Some(*id);
                                let owner = studio.clone();
                                menu = menu.item(
                                    PopupMenuItem::new(name.clone())
                                        .checked(target == current)
                                        .on_click(move |_, w, cx| {
                                            if target != current {
                                                _ = owner.update(cx, |s, cx| {
                                                    s.change_note(false, target, w, cx)
                                                });
                                            }
                                        }),
                                );
                            }
                            if current.is_some() {
                                let owner = studio.clone();
                                menu = menu.separator().item(
                                    PopupMenuItem::new("폴더에서 빼기").on_click(
                                        move |_, w, cx| {
                                            _ = owner.update(cx, |s, cx| {
                                                s.change_note(false, None, w, cx)
                                            });
                                        },
                                    ),
                                );
                            }
                            menu
                        }),
                )
            })
            .when(trashed, |r| r.child(label("휴지통")))
            .child(div().flex_1())
            .when(!trashed, |r| {
                r.child(
                    Button::new("add-child")
                        .ghost()
                        .compact()
                        .icon(IconName::Plus)
                        .label("하위 노트")
                        .text_size(px(13.))
                        .text_color(rgb(ACCENT))
                        .tooltip(platform::shortcut(
                            "하위 노트 추가  ⇧ ⌘ N",
                            "하위 노트 추가  Ctrl+Shift+N",
                        ))
                        .on_click(cx.listener(|s, _, w, cx| s.new_child(w, cx))),
                )
            })
            .when(!trashed, |r| {
                r.child(
                    tool(
                        "preview",
                        if preview { "편집" } else { "미리보기" },
                        if preview {
                            glyph(COMPOSE)
                        } else {
                            icon(IconName::Eye).size(px(18.))
                        },
                    )
                    .when(preview, |d| d.text_color(rgb(ACCENT)).bg(rgb(PALE)))
                    .on_click(cx.listener(|s, _, _, cx| {
                        if let Some(e) = s.desk.as_mut().and_then(|d| d.editor.as_mut()) {
                            e.line = None;
                            e.preview = !e.preview;
                            cx.notify()
                        }
                    })),
                )
            })
            .when(!trashed && platform::AI, |r| {
                r.child(
                    tool(
                        "ai-open",
                        platform::shortcut("노트 AI  ⌘ J", "노트 AI  Ctrl+J"),
                        glyph(WAND).size(px(19.)),
                    )
                    .on_click(cx.listener(|s, _, w, cx| s.toggle_companion(w, cx))),
                )
            })
            .when(trashed, |r| {
                r.child(
                    button("restore-note", "복원", false)
                        .on_click(cx.listener(|s, _, w, cx| s.change_note(true, None, w, cx))),
                )
            })
            .child(menu)
    }

    fn breadcrumbs(&self, d: &Desk, e: &Editor, cx: &mut Context<Self>) -> impl IntoElement {
        let path = d.tree.path(&e.note.id);
        row()
            .id("note-path")
            .overflow_x_scroll()
            .w_full()
            .h(px(27.))
            .flex_shrink_0()
            .gap_1()
            .children(path.into_iter().enumerate().map(|(i, ancestor)| {
                let id = ancestor.to_owned();
                let title = d.tree.title(ancestor);
                row()
                    .gap_1()
                    .flex_shrink_0()
                    .child(
                        label(crate::writer::clip(title, 18))
                            .id(("ancestor", i))
                            .cursor_pointer()
                            .hover(|r| r.text_color(rgb(ACCENT)).underline())
                            .on_click(cx.listener(move |s, _, w, cx| s.open_related(&id, w, cx))),
                    )
                    .child(
                        div()
                            .text_color(rgb(MUTED))
                            .child(icon(IconName::ChevronRight).size(px(13.))),
                    )
            }))
            .child(
                label(crate::writer::clip(
                    &crate::notes::summary(&e.note.title, &e.note.body).0,
                    18,
                ))
                .text_color(rgb(INK))
                .flex_shrink_0(),
            )
    }

    fn subnotes(&self, d: &Desk, children: &[String], cx: &mut Context<Self>) -> Div {
        column()
            .border_t_1()
            .border_color(rgb(BORDER))
            .pt_2()
            .gap_1()
            .flex_shrink_0()
            .child(
                row()
                    .gap_2()
                    .child(
                        bold()
                            .text_size(px(13.))
                            .text_color(rgb(DIM))
                            .child("하위 노트"),
                    )
                    .child(label(children.len().to_string()).text_color(rgb(ACCENT))),
            )
            .child(
                column()
                    .id("child-list")
                    .overflow_y_scroll()
                    .max_h(px(102.))
                    .children(children.iter().enumerate().map(|(i, id)| {
                        let target = id.clone();
                        let count = d.tree.children(id).len();
                        row()
                            .id(("child", i))
                            .cursor_pointer()
                            .gap_2()
                            .px_1()
                            .h(px(32.))
                            .rounded(px(6.))
                            .flex_shrink_0()
                            .hover(|r| r.bg(rgb(PALE)))
                            .child(div().text_color(rgb(ACCENT)).child(glyph(NOTES)))
                            .child(
                                div()
                                    .min_w_0()
                                    .flex_1()
                                    .truncate()
                                    .text_size(px(14.))
                                    .child(d.tree.title(id).to_owned()),
                            )
                            .when(count > 0, |r| r.child(label(format!("하위 {count}"))))
                            .child(
                                div()
                                    .text_color(rgb(MUTED))
                                    .child(icon(IconName::ChevronRight).size(px(14.))),
                            )
                            .on_click(
                                cx.listener(move |s, _, w, cx| s.open_related(&target, w, cx)),
                            )
                    })),
            )
    }

    pub(super) fn desk_view(&self, d: &Desk, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let compact = w.viewport_size().width < px(1080.);
        let ai = d.editor.as_ref().is_some_and(|e| e.ai.is_some());
        let frame = row()
            .size_full()
            .when(!d.focused && !ai, |r| {
                r.child(self.navigation(d, if compact { 166. } else { 188. }, cx))
            })
            .when(!d.focused && d.board.is_none(), |r| {
                r.child(self.note_list(d, if compact { 222. } else { 258. }, cx))
            });
        let mut pane = column().flex_1().min_w_0().h_full();
        if self.cloud.panel && !ai && !d.focused {
            pane = pane.child(self.cloud_panel(cx));
        }
        if d.sharing_panel {
            let active = self.sharing.is_some();
            pane=pane.child(column().px_5().py_3().gap_2().bg(rgb(PALE)).flex_shrink_0()
                .child(bold().child("로컬 MCP  ·  노트 보관함"))
                .child(label("공유 중에는 이 기기의 같은 사용자로 실행된 앱에서 휴지통을 제외한 전체 노트를 검색하고 읽을 수 있어요. 영상 화면으로 가면 공유가 끝나요."))
                .child(row().flex_wrap().gap_2()
                    .child(button("share-toggle",if active{"공유 종료"}else{"읽기 공유 시작"},true).on_click(cx.listener(|s,_,w,cx|s.toggle_share(w,cx))))
                    .when(active,|bar|bar.child(button("write-toggle",if d.writable{"쓰기 중지"}else{"생성·수정 허용"},false)
                        .on_click(cx.listener(|s,_,_,cx|{if let Some(d)=&mut s.desk{d.writable = !d.writable;cx.notify()}}))))
                    .child(button("register-notes","Codex 자동 등록",false).on_click(cx.listener(|s,_,_,cx|s.codex_setup(true,cx))))
                    .child(button("check-notes","등록 확인",false).on_click(cx.listener(|s,_,_,cx|s.codex_setup(false,cx)))))
                .when(!self.setup_report.is_empty(),|v|v.child(label(self.setup_report.clone()))));
        }
        if let Some(b) = &d.board {
            return frame.child(pane.child(self.board_view(b, &d.error, cx)));
        }
        if let Some(e) = &d.editor {
            if let Some(a) = &e.ai {
                return frame.child(self.companion_view(d, e, a, w, cx));
            }
            let preview = e.preview || e.note.trashed;
            pane = pane.child(self.note_header(d, e, cx));
            if e.note.kind == "video" {
                let connected = e
                    .note
                    .movie
                    .as_deref()
                    .is_some_and(|p| std::path::Path::new(p).is_file());
                pane =
                    pane.child(
                        row()
                            .flex_shrink_0()
                            .gap_2()
                            .px_5()
                            .py_2()
                            .bg(rgb(PALE))
                            .child(bold().child(format!("영상 노트  ·  대사 {}개", e.cues.len())))
                            .child(
                                label(if connected {
                                    "시간을 눌러 해당 장면으로 이동"
                                } else {
                                    "원본을 찾을 수 없어요. 옮긴 영상을 선택하세요."
                                })
                                .min_w_0()
                                .truncate()
                                .flex_1(),
                            )
                            .when(!e.note.trashed, |bar| {
                                bar.child(
                                    button("relink-video", "영상 다시 연결", !connected).on_click(
                                        cx.listener(|s, _, w, cx| s.reconnect_video(0, w, cx)),
                                    ),
                                )
                            })
                            .when(connected && !e.note.trashed, |bar| {
                                bar.child(button("edit-video", "대사 편집", true).on_click(
                                    cx.listener(|s, _, w, cx| s.open_video_note(0, w, cx)),
                                ))
                            }),
                    );
                if !e.cues.is_empty() {
                    pane = pane.child(
                        column()
                            .id("video-cues")
                            .overflow_y_scroll()
                            .max_h(relative(0.27))
                            .px_5()
                            .py_2()
                            .gap_1()
                            .children(e.cues.iter().enumerate().map(|(i, c)| {
                                let ms = c.ms;
                                row()
                                    .id(("cue-link", i))
                                    .gap_3()
                                    .flex_shrink_0()
                                    .child(time(ms).text_color(rgb(ACCENT)))
                                    .child(div().truncate().min_w_0().child(c.text.clone()))
                                    .when(!e.note.trashed, |r| {
                                        r.cursor_pointer().hover(|r| r.bg(rgb(PALE))).on_click(
                                            cx.listener(move |s, _, w, cx| {
                                                s.open_video_note(ms, w, cx)
                                            }),
                                        )
                                    })
                            })),
                    );
                }
            }
            let show_path = !d.focused && !d.tree.path(&e.note.id).is_empty();
            let mut page = column()
                .w_full()
                .max_w(px(780.))
                .flex_1()
                .min_h_0()
                .px(px(if compact { 32. } else { 52. }))
                .pt(px(
                    if e.note.kind == "video" || d.sharing_panel || show_path {
                        12.
                    } else {
                        32.
                    },
                ))
                .gap(px(14.));
            if show_path {
                page = page.child(self.breadcrumbs(d, e, cx));
            }
            if preview {
                page = page
                    .child(
                        bold()
                            .text_size(px(29.))
                            .line_height(px(40.))
                            .child(name(&e.note.title)),
                    )
                    .child(if e.note.body.contains("![사진](ieorok-") {
                        div()
                            .flex_1()
                            .min_h_0()
                            .child(self.live_view(e, w, cx))
                            .into_any_element()
                    } else {
                        div()
                            .id("read-note")
                            .text_size(px(16.))
                            .line_height(px(28.))
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .child(
                                TextView::markdown("md-preview", e.note.body.clone(), w, cx)
                                    .selectable(true),
                            )
                            .into_any_element()
                    });
            } else {
                page = page
                    .child(
                        Input::new(&e.title)
                            .appearance(false)
                            .w_full()
                            .p_0()
                            .h(px(43.))
                            .flex_shrink_0()
                            .text_size(px(29.))
                            .line_height(px(39.))
                            .font_weight(FontWeight::BOLD),
                    )
                    .child(div().flex_1().min_h_0().child(if e.source {
                        Input::new(&e.body)
                            .appearance(false)
                            .p_0()
                            .text_size(px(16.))
                            .line_height(px(28.))
                            .size_full()
                            .into_any_element()
                    } else {
                        self.live_view(e, w, cx).into_any_element()
                    }));
            }
            let children = d.tree.children(&e.note.id);
            if !d.focused && !children.is_empty() {
                page = page.child(self.subnotes(d, children, cx));
            }
            pane = pane.child(column().flex_1().min_h_0().items_center().child(page));
            let tags = crate::search::tags(&e.note.body);
            if !d.focused && !e.note.trashed && (!tags.is_empty() || !d.links.is_empty()) {
                pane = pane.child(
                    row()
                        .id("links")
                        .overflow_x_scroll()
                        .h(px(44.))
                        .flex_shrink_0()
                        .px_5()
                        .gap_2()
                        .children(tags.into_iter().enumerate().map(|(i, tag)| {
                            div()
                                .id(("tag", i))
                                .px_2()
                                .py_1()
                                .rounded_md()
                                .bg(rgb(PALE))
                                .text_color(rgb(ACCENT))
                                .cursor_pointer()
                                .flex_shrink_0()
                                .hover(|d| d.bg(rgb(SELECTED)))
                                .child(tag.clone())
                                .on_click(cx.listener(move |s, _, w, cx| s.find_tag(&tag, w, cx)))
                        }))
                        .children(d.links.iter().enumerate().map(|(i, (id, title))| {
                            let id = id.clone();
                            div()
                                .id(("linked", i))
                                .flex_shrink_0()
                                .text_color(rgb(ACCENT))
                                .cursor_pointer()
                                .child(title.clone())
                                .on_click(cx.listener(move |s, _, w, cx| s.select_note(&id, w, cx)))
                        })),
                );
            }
        } else {
            pane = pane
                .child(row().h(px(60.)).px_4().child(self.focus_button(d, cx)))
                .child(
                    column()
                        .flex_1()
                        .items_center()
                        .justify_center()
                        .gap_3()
                        .child(
                            div().text_color(rgb(0xb4bbce)).child(
                                if d.scope == Scope::Trash {
                                    icon(IconName::Delete)
                                } else if d.scope == Scope::Videos {
                                    glyph(FILM)
                                } else if d.query.is_empty() {
                                    glyph(COMPOSE)
                                } else {
                                    icon(IconName::Search)
                                }
                                .size(px(38.)),
                            ),
                        )
                        .child(bold().text_size(px(20.)).child(if !d.query.is_empty() {
                            "검색 결과가 없어요"
                        } else if d.scope == Scope::Trash {
                            "휴지통이 비어 있어요"
                        } else {
                            if d.scope == Scope::Videos {
                                "영상을 열어 대사를 기록하세요"
                            } else {
                                "새 노트를 작성해 보세요"
                            }
                        }))
                        .when(d.scope != Scope::Trash, |v| {
                            v.child(
                                row()
                                    .gap_2()
                                    .when(d.scope != Scope::Videos, |r| {
                                        r.child(
                                            button("create-first", "새 노트", true).on_click(
                                                cx.listener(|s, _, w, cx| s.new_note(w, cx)),
                                            ),
                                        )
                                    })
                                    .child(
                                        button("open-first", "영상 열기", d.scope == Scope::Videos)
                                            .on_click(
                                                cx.listener(|s, _, w, cx| s.choose(false, w, cx)),
                                            ),
                                    ),
                            )
                        })
                        .pb(px(60.)),
                );
        }
        let status = if !d.error.is_empty() {
            d.error.clone()
        } else if !d.focused
            && let Some(e) = &d.editor
        {
            let (done, total) = crate::live::progress(&e.note.body);
            let mode = if e.source { "원문  ·  " } else { "" };
            let tasks = if total > 0 {
                format!("할 일 {done}/{total}  ·  ")
            } else {
                String::new()
            };
            format!("{mode}{tasks}{}자", e.note.body.chars().count())
        } else {
            String::new()
        };
        let status = if self.sharing.is_some() {
            format!(
                "MCP {}  ·  {status}",
                if d.writable {
                    "읽기·쓰기"
                } else {
                    "읽기 전용"
                }
            )
        } else {
            status
        };
        if status.is_empty() {
            return frame.child(pane);
        }
        frame.child(
            pane.child(
                label(status)
                    .flex_shrink_0()
                    .text_size(px(12.))
                    .text_right()
                    .px_5()
                    .py_3()
                    .when(self.dirty, |x| x.text_color(rgb(DANGER))),
            ),
        )
    }
}
