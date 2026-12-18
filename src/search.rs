use crate::notes::{Note, Scope, Store};
use rusqlite::params;
use std::collections::BTreeSet;

pub fn tags(body: &str) -> BTreeSet<String> {
    body.split_whitespace()
        .filter_map(|s| {
            let name: String = s
                .strip_prefix('#')?
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '-' || *c == '_')
                .collect();
            (!name.is_empty()).then(|| format!("#{name}"))
        })
        .collect()
}
fn targets(body: &str) -> impl Iterator<Item = &str> {
    body.split("[[")
        .skip(1)
        .filter_map(|s| s.split_once("]]").map(|p| p.0.trim()))
        .filter(|s| !s.is_empty() && !s.contains('\n'))
}
impl Note {
    pub fn link(&self) -> String {
        format!("[[id:{}]]", self.id)
    }
}
impl Store {
    pub fn tag_counts(&self) -> Result<Vec<(String, usize)>, String> {
        let mut counts = std::collections::BTreeMap::new();
        let mut stmt = self
            .0
            .prepare("SELECT body FROM notes WHERE trashed=0 AND instr(body,'#')>0")
            .map_err(|e| e.to_string())?;
        let bodies = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        for body in bodies {
            let mut seen = BTreeSet::new();
            for tag in tags(&body.map_err(|e| e.to_string())?) {
                let key = tag.to_lowercase();
                if seen.insert(key.clone()) {
                    let (_, count) = counts.entry(key).or_insert((tag, 0));
                    *count += 1;
                }
            }
        }
        Ok(counts.into_values().collect())
    }
    fn matches(&self, query: &str) -> rusqlite::Result<BTreeSet<String>> {
        let tx = self.0.unchecked_transaction()?;
        tx.execute_batch("CREATE VIRTUAL TABLE IF NOT EXISTS note_fts USING fts5(note_id UNINDEXED,rev UNINDEXED,content,tokenize='trigram');
            DELETE FROM note_fts WHERE rowid NOT IN (SELECT rowid FROM notes WHERE trashed=0);")?;
        let stale = tx
            .prepare(
                "SELECT n.rowid,n.id,n.revision,n.title,n.body,n.kind
            FROM notes n LEFT JOIN note_fts f ON f.rowid=n.rowid
            WHERE n.trashed=0 AND (f.note_id IS NOT n.id OR f.rev IS NOT n.revision)",
            )?
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        for (rid, id, rev, title, body, kind) in stale {
            let mut text = format!("{title}\n{body}");
            if kind == "video" {
                for c in self.cues(&id).unwrap_or_default() {
                    text.push('\n');
                    text.push_str(&c.text);
                }
            }
            tx.execute(
                "INSERT OR REPLACE INTO note_fts(rowid,note_id,rev,content) VALUES(?,?,?,?)",
                params![rid, id, rev, text],
            )?;
        }
        let (sql, needle) = if query.chars().count() >= 3 {
            (
                "SELECT note_id FROM note_fts WHERE content MATCH ?",
                format!("\"{}\"", query.replace('"', "\"\"")),
            )
        } else {
            (
                "SELECT note_id FROM note_fts WHERE instr(lower(content),lower(?))>0",
                query.to_owned(),
            )
        };
        let ids = tx
            .prepare(sql)?
            .query_map([needle], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        tx.commit()?;
        Ok(ids)
    }
    pub fn search(&self, scope: Scope, query: &str) -> Result<Vec<Note>, String> {
        let query = query.trim();
        let mut rows = self.list(scope)?;
        if query.is_empty() {
            return Ok(rows);
        }
        if query.starts_with('#') || scope == Scope::Trash {
            let needle = query.to_lowercase();
            let mut filtered = vec![];
            for item in rows {
                let n = self.get(&item.id)?;
                if if query.starts_with('#') {
                    tags(&n.body).iter().any(|t| t.to_lowercase() == needle)
                } else {
                    n.title.to_lowercase().contains(&needle)
                        || n.body.to_lowercase().contains(&needle)
                } {
                    filtered.push(item);
                }
            }
            return Ok(filtered);
        }
        let ids = self
            .matches(query)
            .map_err(|_| "검색 색인을 열 수 없어요.")?;
        rows.retain(|n| ids.contains(&n.id));
        Ok(rows)
    }
    pub fn links(&self, note: &Note) -> Result<Vec<(String, String)>, String> {
        let mut links = Vec::new();
        let direct = targets(&note.body).collect::<Vec<_>>();
        let my_id = format!("id:{}", note.id);
        let mut stmt = self
            .0
            .prepare("SELECT id,title,body FROM notes WHERE trashed=0 AND id!=?")
            .map_err(|e| e.to_string())?;
        let mut rows = stmt.query([&note.id]).map_err(|e| e.to_string())?;
        while let Some(row) = rows.next().map_err(|e| e.to_string())? {
            let id: String = row.get(0).map_err(|e| e.to_string())?;
            let title: String = row.get(1).map_err(|e| e.to_string())?;
            let body: String = row.get(2).map_err(|e| e.to_string())?;
            let to =
                direct.contains(&title.as_str()) || direct.contains(&format!("id:{id}").as_str());
            let from = targets(&body).any(|t| t == note.title || t == my_id);
            if to || from {
                let arrow = match (to, from) {
                    (true, true) => "↔",
                    (true, _) => "→",
                    _ => "←",
                };
                links.push((
                    id,
                    format!(
                        "{arrow} {}",
                        if title.is_empty() {
                            "제목 없음"
                        } else {
                            &title
                        }
                    ),
                ));
            }
        }
        Ok(links)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sidebar_counts_notes_not_occurrences_and_ignores_trash() {
        let tmp = tempfile::tempdir().unwrap();
        let db = Store::open(tmp.path()).unwrap();
        db.create("A", "#게임 #게임 #AI #ai", None).unwrap();
        let mut b = db.create("B", "#게임 #공략", None).unwrap();
        assert_eq!(
            db.tag_counts().unwrap(),
            [("#AI".into(), 1), ("#게임".into(), 2), ("#공략".into(), 1)]
        );
        b.trashed = true;
        db.update(&mut b).unwrap();
        let counts = db.tag_counts().unwrap();
        assert_eq!(counts.len(), 2);
        for (tag, count) in counts {
            assert_eq!(count, db.search(Scope::All, &tag).unwrap().len());
        }
    }
    #[test]
    fn korean_trigrams_short_queries_tags_and_backlinks() {
        let tmp = tempfile::tempdir().unwrap();
        let db = Store::open(tmp.path()).unwrap();
        let mut a = db
            .create("기획안", "## 도입\n#게임 #게임방송 [[녹화]]", None)
            .unwrap();
        let mut b = db
            .create("녹화", &format!("시작합니다 {}", a.link()), None)
            .unwrap();
        assert_eq!(db.search(Scope::All, "시작합").unwrap().len(), 1);
        assert_eq!(db.search(Scope::All, "녹화").unwrap().len(), 2);
        assert_eq!(db.search(Scope::All, "#게임").unwrap().len(), 1);
        assert!(db.search(Scope::All, "#게").unwrap().is_empty());
        assert_eq!(db.links(&a).unwrap()[0].1, "↔ 녹화");
        a.title = "변경".into();
        db.update(&mut a).unwrap();
        assert!(db.search(Scope::All, "기획안").unwrap().is_empty());
        assert_eq!(db.links(&b).unwrap()[0].0, a.id);
        b.trashed = true;
        db.update(&mut b).unwrap();
        assert!(db.links(&a).unwrap().is_empty());
        assert!(db.search(Scope::All, "시작합").unwrap().is_empty());
    }
}
