use gpui::{
    Application, Bounds, Context, TitlebarOptions, Window, WindowBounds, WindowOptions, div,
    prelude::*, px, rgb, size,
};
use rusqlite::Connection;

fn check(root: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(root)?;
    let tmp = tempfile::tempdir_in(root)?;
    let db = Connection::open(tmp.path().join("확인.sqlite3"))?;
    db.execute_batch(
        "CREATE VIRTUAL TABLE f USING fts5(body, tokenize='trigram');
                      INSERT INTO f VALUES('한글 검색 확인');",
    )?;
    let count: i32 = db.query_row(
        "SELECT count(*) FROM f WHERE body MATCH '\"한글 검색\"'",
        [],
        |row| row.get(0),
    )?;
    if count != 1 {
        return Err("한글 검색 실패".into());
    }
    Ok(())
}

struct Preview {
    ready: bool,
}

impl Render for Preview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(rgb(0xf5f7fc))
            .flex()
            .flex_col()
            .justify_center()
            .p_10()
            .gap_4()
            .text_color(rgb(0x222941))
            .child(
                div()
                    .text_color(rgb(0x4757db))
                    .child("이어록   /   Windows x64   ·   v1.8.0"),
            )
            .child(div().text_2xl().child(if self.ready {
                "이 PC에서 이어록을 사용할 준비가 됐어요"
            } else {
                "저장소를 열 수 없어요"
            }))
            .child(if self.ready {
                "로컬 저장 및 한글 검색 테스트를 통과했습니다."
            } else {
                "사용자 폴더의 쓰기 권한과 저장 공간을 확인하세요."
            })
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(0x52607e))
                    .child("실행 환경 확인용 버전입니다. 노트 편집은 v1.9.0에서 지원합니다."),
            )
    }
}

pub fn run() {
    let ready = check(&crate::platform::data_dir()).is_ok();
    Application::new().run(move |cx| {
        cx.on_window_closed(|cx| cx.quit()).detach();
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(650.), px(318.)),
                    cx,
                ))),
                titlebar: Some(TitlebarOptions {
                    title: Some("이어록 v1.8.0".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            move |_, cx| cx.new(|_| Preview { ready }),
        )
        .unwrap();
        cx.activate(true);
    });
}

#[test]
fn smoke_does_not_change_existing_data() {
    let t = tempfile::tempdir().unwrap();
    let old = t.path().join("Ieorok.sqlite3");
    std::fs::write(&old, "유지").unwrap();
    check(t.path()).unwrap();
    assert_eq!(std::fs::read_to_string(old).unwrap(), "유지");
}
