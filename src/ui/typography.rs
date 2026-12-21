use super::{desk::label, preferences::*, *};
use crate::settings::{EditorOptions, Typeface};

impl Typeface {
    pub(super) fn family(self, cx: &App) -> SharedString {
        match self {
            Self::System => Theme::global(cx).font_family.clone(),
            Self::Gothic => platform::shortcut("Apple SD Gothic Neo", "Malgun Gothic").into(),
            Self::Serif => platform::shortcut("AppleMyungjo", "Batang").into(),
            Self::Mono => platform::shortcut("Menlo", "Consolas").into(),
        }
    }
}
impl Studio {
    pub(super) fn editor_page(&self, cx: &mut Context<Self>) -> Div {
        let opt = self.prefs.editor;
        let mut fonts = row().gap_1().flex_wrap();
        for (i, (face, name)) in [
            (Typeface::System, "기본"),
            (Typeface::Gothic, "고딕"),
            (Typeface::Serif, "명조"),
            (Typeface::Mono, "고정폭"),
        ]
        .into_iter()
        .enumerate()
        {
            fonts = fonts.child(
                button("typeface", name, opt.font == face)
                    .id(("typeface", i))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.change_preferences(|p| p.editor.font = face, cx)
                    })),
            )
        }
        let size = row()
            .gap_2()
            .child(button("size-down", "−", false).on_click(
                cx.listener(|s, _, _, cx| s.change_preferences(|p| p.editor.size -= 1, cx)),
            ))
            .child(
                div()
                    .w(px(52.))
                    .text_center()
                    .child(format!("{} px", opt.size)),
            )
            .child(button("size-up", "+", false).on_click(
                cx.listener(|s, _, _, cx| s.change_preferences(|p| p.editor.size += 1, cx)),
            ));
        let spacing = row()
            .gap_2()
            .child(button("spacing-down", "−", false).on_click(
                cx.listener(|s, _, _, cx| s.change_preferences(|p| p.editor.spacing -= 5, cx)),
            ))
            .child(
                div()
                    .w(px(52.))
                    .text_center()
                    .child(format!("{}%", opt.spacing)),
            )
            .child(button("spacing-up", "+", false).on_click(
                cx.listener(|s, _, _, cx| s.change_preferences(|p| p.editor.spacing += 5, cx)),
            ));
        column().gap_3().flex_shrink_0().child(card()
            .child(entry("본문 글꼴","노트 편집과 미리보기에 적용합니다.").child(fonts)).child(divider())
            .child(entry("글자 크기","13–24 px").child(size)).child(divider())
            .child(entry("줄 간격","135–220%").child(spacing)).child(divider())
            .child(entry("Markdown 원문으로 열기","다음에 여는 노트부터 적용합니다. 현재 노트는 더보기 메뉴에서 전환하세요.")
                .child(switch("source-default",opt.source).on_click(cx.listener(|s,_,_,cx|s.change_preferences(|p|p.editor.source=!p.editor.source,cx))))))
            .child(row().justify_between().child(label("미리보기")).child(button("reset-editor","편집기 기본값 복원",false)
                .on_click(cx.listener(|s,_,_,cx|s.change_preferences(|p|p.editor=EditorOptions::default(),cx)))))
            .child(div().border_1().border_color(tone(BORDER)).rounded(px(10.)).p_4()
                .font_family(opt.font.family(cx)).text_size(px(opt.size as f32)).line_height(px(opt.height()))
                .child("처음 찍은 영상을 다시 틀어 봤다.\n00:14  여기서 잠깐, 방금 보셨나요?"))
    }
}
