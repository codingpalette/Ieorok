use super::*;
use crate::notes::{Note, Scope, Store};

pub struct Editor {
    pub ai: Option<crate::companion::Session>,
    pub note: Note,
    pub cues: Vec<Cue>,
    pub title: Entity<InputState>,
    pub body: Entity<InputState>,
    pub preview: bool,
    pub moving: bool,
    _watch: Vec<Subscription>,
}
pub struct Desk {
    pub db: Store,
    pub sharing_panel: bool,
    pub writable: bool,
    pub scope: Scope,
    pub folders: Vec<(i64, String)>,
    pub items: Vec<Note>,
    pub editor: Option<Editor>,
    pub search: Entity<InputState>,
    pub query: String,
    pub links: Vec<(String, String)>,
    _watch_search: Subscription,
    pub new_folder: Entity<InputState>,
    pub error: String,
}
impl Desk {
    pub fn refresh(&mut self) -> Result<(), String> {
        self.folders = self.db.folders()?;
        self.items = self.db.search(self.scope, &self.query)?;
        self.links = if let Some(e) = &self.editor {
            self.db.links(&e.note)?
        } else {
            vec![]
        };
        Ok(())
    }
    fn sync(&mut self, cx: &App) -> Result<(), String> {
        let Some(e) = &mut self.editor else {
            return Ok(());
        };
        let title = e.title.read(cx).value();
        let body = e.body.read(cx).value();
        if title.as_str() == e.note.title && body.as_str() == e.note.body {
            return Ok(());
        }
        let mut next = e.note.clone();
        next.title = title.to_string();
        next.body = body.to_string();
        self.db.update(&mut next)?;
        e.note = next;
        self.refresh()
    }
}
impl Studio {
    pub fn notebook(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.desk.is_some() || !self.finish(w, cx) {
            return;
        }
        let db = match Store::open(&folder()) {
            Ok(db) => db,
            Err(msg) => {
                self.message = msg;
                cx.notify();
                return;
            }
        };
        let previous = self.movie.as_ref().map(|m| {
            script_path(m)
                .file_stem()
                .unwrap()
                .to_string_lossy()
                .to_string()
        });
        self.pause();
        self.close_assistant(w, cx);
        self.sharing = None;
        self.player = None;
        self.movie = None;
        self.duration = 0;
        self.cues.clear();
        self.edit = None;
        let new_folder = cx.new(|cx| InputState::new(w, cx).placeholder("새 폴더 이름"));
        let search =
            cx.new(|cx| InputState::new(w, cx).placeholder("검색 · 제목, 본문, 대사, #태그"));
        let watch = cx.subscribe(&search, |s, field, ev, cx| {
            if matches!(ev, InputEvent::Change)
                && let Some(d) = &mut s.desk
            {
                d.query = field.read(cx).value().to_string();
                if let Err(e) = d.refresh() {
                    d.error = e;
                }
                cx.notify();
            }
        });
        self.desk = Some(Desk {
            sharing_panel: false,
            writable: false,
            search,
            query: String::new(),
            links: vec![],
            _watch_search: watch,
            db,
            new_folder,
            scope: Scope::All,
            folders: vec![],
            items: vec![],
            editor: None,
            error: String::new(),
        });
        if let Some(id) = previous {
            self.select_note(&id, w, cx)
        } else {
            self.filter(Scope::All, w, cx);
        }
    }
    pub fn sync_note(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(d) = &mut self.desk else { return true };
        let result = d.sync(cx);
        self.dirty = result.is_err();
        if let Err(e) = result {
            d.error = e;
        }
        cx.notify();
        !self.dirty
    }
    pub fn filter(&mut self, scope: Scope, w: &mut Window, cx: &mut Context<Self>) {
        if !self.sync_note(cx) {
            return;
        }
        let Some(d) = &mut self.desk else { return };
        d.scope = scope;
        d.editor = None;
        d.error.clear();
        if let Err(e) = d.refresh() {
            d.error = e;
            return;
        }
        if let Some(id) = d.items.first().map(|n| n.id.clone()) {
            self.select_note(&id, w, cx)
        } else {
            w.focus(&self.focus);
        }
        cx.notify();
    }
    pub fn create_folder(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.sync_note(cx) {
            return;
        }
        let Some(d) = &mut self.desk else { return };
        match d.db.add_folder(&d.new_folder.read(cx).value()) {
            Ok(id) => {
                d.new_folder.update(cx, |v, cx| v.set_value("", w, cx));
                self.filter(Scope::Folder(id), w, cx);
            }
            Err(e) => d.error = e,
        }
        cx.notify();
    }
    pub fn new_note(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.desk.is_none() {
            self.notebook(w, cx)
        }
        if !self.sync_note(cx) {
            return;
        }
        let Some(d) = &mut self.desk else { return };
        d.query.clear();
        d.search.update(cx, |v, cx| v.set_value("", w, cx));
        let f = match d.scope {
            Scope::Folder(id) => Some(id),
            _ => {
                d.scope = Scope::All;
                None
            }
        };
        match d.db.create("", "", f) {
            Ok(n) => {
                self.select_note(&n.id, w, cx);
                if let Some(e) = self.desk.as_ref().and_then(|d| d.editor.as_ref()) {
                    e.title.update(cx, |v, cx| v.focus(w, cx));
                }
            }
            Err(e) => d.error = e,
        }
        cx.notify();
    }
    pub fn select_note(&mut self, id: &str, w: &mut Window, cx: &mut Context<Self>) {
        if !self.sync_note(cx) {
            return;
        }
        let Some(d) = &mut self.desk else { return };
        d.error.clear();
        let note = match d.refresh().and_then(|_| d.db.get(id)) {
            Ok(n) => n,
            Err(e) => {
                d.error = e;
                return;
            }
        };
        d.links = d.db.links(&note).unwrap_or_default();
        let title = cx.new(|cx| {
            InputState::new(w, cx)
                .default_value(note.title.clone())
                .placeholder("제목 없음")
        });
        let body = cx.new(|cx| {
            InputState::new(w, cx)
                .default_value(note.body.clone())
                .multi_line(true)
                .soft_wrap(true)
                .placeholder(
                    "Markdown으로 작성하세요. #태그 또는 [[노트 제목]]으로 연결할 수 있어요.",
                )
        });
        let watch = [&title, &body]
            .into_iter()
            .map(|field| {
                cx.subscribe(field, |s, _, ev, cx| {
                    if matches!(ev, InputEvent::Change) {
                        s.sync_note(cx);
                    }
                })
            })
            .collect();
        let cues = if note.kind == "video" {
            d.db.cues(id).unwrap_or_else(|err| {
                d.error = err;
                Vec::new()
            })
        } else {
            vec![]
        };
        d.editor = Some(Editor {
            ai: None,
            cues,
            note,
            title,
            body,
            preview: false,
            moving: false,
            _watch: watch,
        });
        w.focus(&self.focus);
        cx.notify();
    }
    pub fn change_note(
        &mut self,
        trash: bool,
        folder: Option<i64>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.sync_note(cx) {
            return;
        }
        let Some(d) = &mut self.desk else { return };
        let Some(e) = &d.editor else { return };
        let mut note = e.note.clone();
        if trash {
            note.trashed = !note.trashed
        } else {
            note.folder = folder
        }
        if let Err(msg) = d.db.update(&mut note) {
            d.error = msg;
            return;
        }
        let scope = d.scope;
        if trash {
            d.editor = None;
            self.filter(scope, w, cx)
        } else {
            d.scope = folder.map_or(Scope::All, Scope::Folder);
            d.editor = None;
            self.select_note(&note.id, w, cx)
        }
    }
    pub fn find_tag(&mut self, tag: &str, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(d) = &mut self.desk {
            d.scope = Scope::All;
            d.search
                .update(cx, |v, cx| v.set_value(tag.to_owned(), w, cx));
            d.query = tag.to_owned();
            if let Err(e) = d.refresh() {
                d.error = e;
            }
            cx.notify();
        }
    }
    pub fn open_video_note(&mut self, ms: u64, w: &mut Window, cx: &mut Context<Self>) {
        if !self.sync_note(cx) {
            return;
        }
        let Some(d) = &mut self.desk else { return };
        let Some(e) = &d.editor else { return };
        let Some(path) = e
            .note
            .movie
            .as_ref()
            .map(PathBuf::from)
            .filter(|p| p.is_file())
        else {
            d.error = "연결된 원본이 없어요. 원래 위치의 영상을 열어 주세요.".into();
            cx.notify();
            return;
        };
        if script_path(&path.canonicalize().unwrap_or_else(|_| path.clone()))
            .file_stem()
            .unwrap()
            .to_string_lossy()
            != e.note.id
        {
            d.error = "원본 경로가 달라졌어요.".into();
            cx.notify();
            return;
        }
        self.open(path, w, cx);
        if self.desk.is_none() {
            self.pending_seek = Some(ms)
        }
    }
    pub fn export_note(&mut self, cx: &mut Context<Self>) {
        let Some(e) = self.desk.as_ref().and_then(|d| d.editor.as_ref()) else {
            return;
        };
        let text = e.body.read(cx).value().to_string();
        let answer = cx.prompt_for_new_path(&std::env::home_dir().unwrap(), Some("노트.md"));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(path))) = answer.await {
                let ok = path
                    .extension()
                    .is_some_and(|s| s == "md" || s == "markdown")
                    && write_atomic(&path, text.as_bytes()).is_ok();
                let _ = this.update(cx, |s, cx| {
                    if let Some(d) = &mut s.desk {
                        d.error = if ok {
                            "Markdown 파일을 저장했어요."
                        } else {
                            "저장하지 못했어요. .md 확장자와 권한을 확인하세요."
                        }
                        .into();
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }
}
