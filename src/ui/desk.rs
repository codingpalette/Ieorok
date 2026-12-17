use super::*;
use crate::{desk::Desk, notes::Scope};
use gpui_component::text::TextView;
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
    pub(super) fn desk_view(&self, d: &Desk, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let mut scopes = vec![
            (Scope::All, "모든 노트".to_string()),
            (Scope::Videos, "영상 노트".into()),
            (Scope::Trash, "휴지통".into()),
        ];
        if !platform::VIDEO {
            scopes.retain(|(s, _)| *s != Scope::Videos);
        }
        scopes.extend(
            d.folders
                .iter()
                .map(|(id, name)| (Scope::Folder(*id), name.clone())),
        );
        let folders = column()
            .id("folders")
            .min_h_0()
            .max_h(relative(0.33))
            .overflow_y_scroll()
            .gap_1()
            .children(scopes.iter().enumerate().map(|(i, (scope, title))| {
                let scope = *scope;
                let active = scope == d.scope;
                row()
                    .id(("folder", i))
                    .flex_shrink_0()
                    .h(px(32.))
                    .gap_2()
                    .px_2()
                    .rounded_md()
                    .cursor_pointer()
                    .when(active, |x| x.bg(rgb(0xe5e9ff)).text_color(rgb(BLUE)))
                    .when(!active, |x| x.hover(|x| x.bg(rgb(PALE))))
                    .child(icon(if scope == Scope::Trash {
                        IconName::Delete
                    } else {
                        IconName::FolderOpen
                    }))
                    .child(div().truncate().child(title.clone()))
                    .on_click(cx.listener(move |s, _, w, cx| s.filter(scope, w, cx)))
            }));
        let list = column()
            .flex_1()
            .min_h_0()
            .id("note-list")
            .overflow_y_scroll()
            .gap_1()
            .children(d.items.iter().enumerate().map(|(i, n)| {
                let id = n.id.clone();
                let active = d.editor.as_ref().is_some_and(|e| e.note.id == id);
                column()
                    .id(("note", i))
                    .p_3()
                    .flex_shrink_0()
                    .rounded_md()
                    .gap_1()
                    .cursor_pointer()
                    .when(active, |x| {
                        x.bg(rgb(WHITE)).border_1().border_color(rgb(0xd4dbfc))
                    })
                    .when(!active, |x| x.hover(|x| x.bg(rgb(0xeef0f6))))
                    .child(bold().truncate().child(if n.kind == "video" {
                        format!("▶  {}", name(&n.title))
                    } else {
                        name(&n.title)
                    }))
                    .child(
                        label(if n.body.is_empty() {
                            "내용 없음".to_string()
                        } else {
                            n.body.split_whitespace().collect::<Vec<_>>().join(" ")
                        })
                        .truncate(),
                    )
                    .on_click(cx.listener(move |s, _, w, cx| s.select_note(&id, w, cx)))
            }));
        let sidebar = column()
            .w(px(252.))
            .flex_shrink_0()
            .py_4()
            .px_3()
            .gap_3()
            .border_r_1()
            .border_color(rgb(BORDER))
            .bg(rgb(0xf6f7fb))
            .child(
                row()
                    .gap_2()
                    .px_2()
                    .child(logo())
                    .child(bold().text_size(px(19.)).child("이어록"))
                    .child(div().flex_1())
                    .when(platform::AI, |bar| {
                        bar.child(
                            button(
                                "share-notes",
                                if self.sharing.is_some() {
                                    "공유 중"
                                } else {
                                    "MCP"
                                },
                                self.sharing.is_some(),
                            )
                            .on_click(cx.listener(|s, _, _, cx| {
                                if let Some(d) = &mut s.desk {
                                    if let Some(e) = &mut d.editor {
                                        e.ai = None;
                                    }
                                    d.sharing_panel = !d.sharing_panel;
                                    cx.notify();
                                }
                            })),
                        )
                    }),
            )
            .child(
                row()
                    .gap_2()
                    .child(
                        button("new", "＋ 새 노트", true)
                            .flex_1()
                            .on_click(cx.listener(|s, _, w, cx| s.new_note(w, cx))),
                    )
                    .when(platform::VIDEO, |bar| {
                        bar.child(
                            button("video", "영상 열기", false)
                                .flex_1()
                                .on_click(cx.listener(|s, _, w, cx| s.choose(false, w, cx))),
                        )
                    }),
            )
            .child(Input::new(&d.search).w_full())
            .child(folders)
            .child(
                row()
                    .gap_1()
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .child(Input::new(&d.new_folder).w_full()),
                    )
                    .child(
                        button("new-folder", "추가", false)
                            .on_click(cx.listener(|s, _, w, cx| s.create_folder(w, cx))),
                    ),
            )
            .child(
                row()
                    .justify_between()
                    .px_2()
                    .child(label(format!("노트 {}개", d.items.len())))
                    .child(
                        div()
                            .id("refresh")
                            .cursor_pointer()
                            .child(label("새로고침"))
                            .on_click(cx.listener(|s, _, w, cx| {
                                if let Some(d) = &s.desk {
                                    s.filter(d.scope, w, cx)
                                }
                            })),
                    ),
            )
            .child(list);
        #[cfg(windows)]
        let sidebar = sidebar.child(
            button(
                "check-updates",
                if self.checking {
                    "업데이트 확인 중…"
                } else {
                    "업데이트 확인"
                },
                false,
            )
            .on_click(cx.listener(|s, _, w, cx| s.check_windows(true, w, cx))),
        );
        let mut pane = column().flex_1().min_w_0().h_full();
        if d.sharing_panel {
            let active = self.sharing.is_some();
            pane=pane.child(column().px_5().py_3().gap_2().bg(rgb(PALE)).flex_shrink_0()
                .child(bold().child("로컬 MCP  ·  노트 보관함"))
                .child(label("공유 중에는 이 기기의 같은 사용자로 실행된 앱에서 휴지통을 제외한 전체 노트를 검색하고 읽을 수 있어요. 영상 화면으로 가면 공유가 끝나요."))
                .child(row().gap_2()
                    .child(button("share-toggle",if active{"공유 종료"}else{"읽기 공유 시작"},true).on_click(cx.listener(|s,_,w,cx|s.toggle_share(w,cx))))
                    .when(active,|bar|bar.child(button("write-toggle",if d.writable{"쓰기 중지"}else{"생성·수정 허용"},false)
                        .on_click(cx.listener(|s,_,_,cx|{if let Some(d)=&mut s.desk{d.writable = !d.writable;cx.notify()}}))))
                    .child(button("register-notes","Codex 자동 등록",false).on_click(cx.listener(|s,_,_,cx|s.codex_setup(true,cx))))
                    .child(button("check-notes","등록 확인",false).on_click(cx.listener(|s,_,_,cx|s.codex_setup(false,cx)))))
                .when(!self.setup_report.is_empty(),|v|v.child(label(self.setup_report.clone()))));
        }
        if let Some(e) = &d.editor {
            if let Some(a) = &e.ai {
                return row()
                    .size_full()
                    .child(sidebar.h_full())
                    .child(self.companion_view(d, e, a, w, cx));
            }
            let preview = e.preview || e.note.trashed;
            let folder = d
                .folders
                .iter()
                .find(|(id, _)| Some(*id) == e.note.folder)
                .map_or("미분류", |(_, n)| n.as_str());
            let header = row()
                .px_5()
                .h(px(62.))
                .gap_2()
                .flex_shrink_0()
                .border_b_1()
                .border_color(rgb(BORDER))
                .child(label(folder.to_owned()).truncate().flex_1().min_w_0())
                .when(platform::AI && !e.note.trashed, |bar| {
                    bar.child(
                        button("ai-open", "✦ AI", true)
                            .on_click(cx.listener(|s, _, w, cx| s.toggle_companion(w, cx))),
                    )
                })
                .when(!e.note.trashed, |bar| {
                    bar.child(
                        button("copy-link", "링크 복사", false).on_click(cx.listener(
                            |s, _, _, cx| {
                                if let Some(d) = &mut s.desk
                                    && let Some(e) = &d.editor
                                {
                                    cx.write_to_clipboard(ClipboardItem::new_string(e.note.link()));
                                    d.error =
                                        "노트 링크를 복사했어요. 다른 노트 본문에 붙여넣으세요."
                                            .into();
                                    cx.notify();
                                }
                            },
                        )),
                    )
                    .child(button("move", "폴더 이동", false).on_click(cx.listener(
                        |s, _, _, cx| {
                            if let Some(e) = s.desk.as_mut().and_then(|d| d.editor.as_mut()) {
                                e.moving = !e.moving;
                                cx.notify()
                            }
                        },
                    )))
                    .child(
                        button("preview", if preview { "편집" } else { "미리보기" }, false)
                            .on_click(cx.listener(|s, _, _, cx| {
                                if let Some(e) = s.desk.as_mut().and_then(|d| d.editor.as_mut()) {
                                    e.preview = !e.preview;
                                    cx.notify()
                                }
                            })),
                    )
                })
                .child(
                    button("md-export", "내보내기", false)
                        .on_click(cx.listener(|s, _, _, cx| s.export_note(cx))),
                )
                .child(
                    button(
                        "trash",
                        if e.note.trashed {
                            "복원"
                        } else {
                            "휴지통으로"
                        },
                        false,
                    )
                    .on_click(cx.listener(|s, _, w, cx| s.change_note(true, None, w, cx))),
                );
            pane = pane.child(header);
            if e.moving {
                pane = pane.child(
                    column()
                        .id("moves")
                        .overflow_y_scroll()
                        .max_h(px(165.))
                        .px_5()
                        .py_2()
                        .bg(rgb(PALE))
                        .children(
                            std::iter::once((None, "미분류".into()))
                                .chain(d.folders.iter().map(|(i, t)| (Some(*i), t.clone())))
                                .enumerate()
                                .map(|(i, (id, t))| {
                                    div()
                                        .id(("move-to", i))
                                        .py_1()
                                        .cursor_pointer()
                                        .flex_shrink_0()
                                        .child(t)
                                        .on_click(cx.listener(move |s, _, w, cx| {
                                            s.change_note(false, id, w, cx)
                                        }))
                                }),
                        ),
                );
            }
            if e.note.kind == "video" {
                let connected = e.note.movie.is_some();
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
                                    "원래 위치의 영상을 열어 연결하세요"
                                })
                                .min_w_0()
                                .truncate()
                                .flex_1(),
                            )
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
                                    .child(time(ms).text_color(rgb(BLUE)))
                                    .child(div().truncate().min_w_0().child(c.text.clone()))
                                    .when(connected && !e.note.trashed, |r| {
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
            let mut page = column().flex_1().min_h_0().p_6().gap_4();
            if preview {
                page = page
                    .child(bold().text_size(px(25.)).child(name(&e.note.title)))
                    .child(
                        div()
                            .id("read-note")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .child(
                                TextView::markdown("md-preview", e.note.body.clone(), w, cx)
                                    .selectable(true),
                            ),
                    );
            } else {
                page = page
                    .child(
                        div()
                            .text_size(px(25.))
                            .child(Input::new(&e.title).w_full().appearance(false)),
                    )
                    .child(div().h(px(1.)).bg(rgb(BORDER)))
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .child(Input::new(&e.body).appearance(false).size_full()),
                    );
            }
            pane = pane.child(page);
            let tags = crate::search::tags(&e.note.body);
            if !e.note.trashed && (!tags.is_empty() || !d.links.is_empty()) {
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
                                .text_color(rgb(BLUE))
                                .cursor_pointer()
                                .flex_shrink_0()
                                .child(tag.clone())
                                .on_click(cx.listener(move |s, _, w, cx| s.find_tag(&tag, w, cx)))
                        }))
                        .children(d.links.iter().enumerate().map(|(i, (id, title))| {
                            let id = id.clone();
                            div()
                                .id(("linked", i))
                                .flex_shrink_0()
                                .text_color(rgb(BLUE))
                                .cursor_pointer()
                                .child(title.clone())
                                .on_click(cx.listener(move |s, _, w, cx| s.select_note(&id, w, cx)))
                        })),
                );
            }
        } else {
            pane = pane.child(
                column()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .gap_3()
                    .child(bold().text_size(px(22.)).child(if !d.query.is_empty() {
                        "검색 결과가 없어요"
                    } else if d.scope == Scope::Trash {
                        "휴지통이 비어 있어요"
                    } else {
                        "첫 노트를 작성해 보세요"
                    }))
                    .child(label(platform::shortcut(
                        "⌘ N   새 노트       ⌘ O   영상 열기",
                        "Ctrl+N   새 노트     Ctrl+O   영상 열기     Ctrl+/   단축키",
                    ))),
            );
        }
        let status = if !d.error.is_empty() {
            d.error.clone()
        } else if let Some(e) = &d.editor {
            format!(
                "이 기기에 자동 저장   ·   {}자   ·   {}  Markdown 내보내기",
                e.note.body.chars().count(),
                platform::shortcut("⌘ E", "Ctrl+E")
            )
        } else {
            "로컬 보관함".into()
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
        row().size_full().child(sidebar.h_full()).child(
            pane.child(
                label(status)
                    .flex_shrink_0()
                    .border_t_1()
                    .border_color(rgb(BORDER))
                    .px_5()
                    .py_3()
                    .when(self.dirty, |x| x.text_color(rgb(0xbd3e48))),
            ),
        )
    }
}
