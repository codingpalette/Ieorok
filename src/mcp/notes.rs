use crate::notes::{Note, Scope, Store};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Search {
    /// Title, body or video dialogue. Use #tag for an exact tag. Empty lists recent notes.
    pub query: String,
    pub offset: Option<usize>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Read {
    pub id: String,
    /// Character offset for long Markdown notes.
    pub offset: Option<usize>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Create {
    pub title: String,
    pub body: String,
    /// Existing folder name. Omit for an unfiled note.
    pub folder: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Update {
    pub id: String,
    /// Revision returned by get_note. Re-read before updating a changed note.
    pub revision: i64,
    pub title: Option<String>,
    /// Entire replacement Markdown, not a patch. Omit to leave the body unchanged.
    pub body: Option<String>,
}
#[derive(Serialize, Deserialize)]
pub(super) enum Action {
    Search(Search),
    Read(Read),
    Create(Create),
    Update(Update),
}
impl Action {
    pub fn writes(&self) -> bool {
        matches!(self, Self::Create(_) | Self::Update(_))
    }
}

fn summary(n: &Note) -> Value {
    json!({"id":n.id,"link":n.link(),"kind":n.kind,"title":crate::writer::clip(&n.title,200),"folder_id":n.folder,"revision":n.revision})
}
fn available(db: &Store, id: &str) -> Result<Note, String> {
    let n = db.get(id)?;
    if n.trashed {
        return Err("이 노트는 공유되지 않았어요.".into());
    }
    Ok(n)
}
fn valid(title: &str, body: &str) -> Result<(), String> {
    if title.trim().is_empty()
        || title.chars().count() > 200
        || title.contains(['\r', '\n'])
        || body.len() > 160_000
    {
        return Err("제목은 한 줄 1~200자, 본문은 160,000바이트 이하로 제한해 주세요.".into());
    }
    Ok(())
}
pub(super) fn run(db: &Store, action: Action, write: bool) -> Result<Value, String> {
    if action.writes() && !write {
        return Err("읽기 전용이에요. 이어록에서 노트 쓰기를 허용하세요.".into());
    }
    match action {
        Action::Search(a) => {
            let list = db.search(Scope::All, &a.query)?;
            let start = a.offset.unwrap_or(0).min(list.len());
            let end = (start + 30).min(list.len());
            let notes: Vec<_> = list[start..end]
                .iter()
                .map(|n| {
                    let mut item = summary(n);
                    item["preview"] = json!(n.body);
                    item
                })
                .collect();
            Ok(
                json!({"notes":notes,"total":list.len(),"next_offset":(end<list.len()).then_some(end)}),
            )
        }
        Action::Read(a) => {
            let n = available(db, &a.id)?;
            let mut result = summary(&n);
            let start = a.offset.unwrap_or(0).min(n.body.chars().count());
            let body: String = n.body.chars().skip(start).take(32000).collect();
            let end = start + body.chars().count();
            result["body"] = json!(body);
            result["next_offset"] = json!((end < n.body.chars().count()).then_some(end));
            result["tags"] = json!(crate::search::tags(&n.body));
            Ok(result)
        }
        Action::Create(a) => {
            valid(&a.title, &a.body)?;
            let folder = match a.folder {
                None => None,
                Some(name) => Some(
                    db.folders()?
                        .into_iter()
                        .find(|(_, s)| *s == name)
                        .ok_or("기존 폴더 이름을 확인하세요.")?
                        .0,
                ),
            };
            Ok(summary(&db.create(&a.title, &a.body, folder)?))
        }
        Action::Update(a) => {
            let mut n = available(db, &a.id)?;
            if n.revision != a.revision {
                return Err("노트가 변경됐어요. get_note로 다시 읽어 주세요.".into());
            }
            if a.title.is_none() && a.body.is_none() {
                return Err("수정할 제목이나 본문을 입력하세요.".into());
            }
            if let Some(t) = a.title {
                n.title = t
            }
            if let Some(b) = a.body {
                n.body = b
            }
            valid(&n.title, &n.body)?;
            db.update(&mut n)?;
            Ok(summary(&n))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn permissions_round_trip_revision_and_trash() {
        let tmp = tempfile::tempdir().unwrap();
        let db = Store::open(tmp.path()).unwrap();
        let create = || {
            Action::Create(Create {
                title: "대본".into(),
                body: "첫 장면 #게임".into(),
                folder: None,
            })
        };
        assert!(run(&db, create(), false).is_err());
        let saved = run(&db, create(), true).unwrap();
        let id = saved["id"].as_str().unwrap().to_string();
        let search = || {
            Action::Search(Search {
                query: "대본".into(),
                offset: None,
            })
        };
        assert_eq!(
            run(&db, search(), false).unwrap()["notes"][0]["link"],
            saved["link"]
        );
        let read = || {
            Action::Read(Read {
                id: id.clone(),
                offset: None,
            })
        };
        assert_eq!(run(&db, read(), false).unwrap()["body"], "첫 장면 #게임");
        let edit = || {
            Action::Update(Update {
                id: id.clone(),
                revision: 1,
                title: None,
                body: Some("두 번째 장면".into()),
            })
        };
        assert!(run(&db, edit(), false).is_err());
        assert_eq!(run(&db, edit(), true).unwrap()["revision"], 2);
        assert!(run(&db, edit(), true).is_err());
        let mut note = db.get(&id).unwrap();
        note.trashed = true;
        db.update(&mut note).unwrap();
        assert!(run(&db, read(), false).is_err());
        assert_eq!(run(&db, search(), false).unwrap()["total"], 0);
    }
}
