use crate::notes::{Note, Store, failed};
use rusqlite::{TransactionBehavior, params};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub struct Tree {
    parents: HashMap<String, String>,
    children: HashMap<String, Vec<String>>,
    labels: HashMap<String, String>,
}

#[derive(Clone)]
pub enum Destination {
    Under(String),
    Root(Option<i64>),
}

impl Store {
    pub fn tree(&self) -> Result<Tree, String> {
        let mut tree = Tree::default();
        let mut stmt = self
            .0
            .prepare(
                "SELECT c.id,p.id,c.title,p.title,
                CASE WHEN trim(c.title)='' THEN substr(c.body,1,96) ELSE '' END,
                CASE WHEN trim(p.title)='' THEN substr(p.body,1,96) ELSE '' END
            FROM note_parents t JOIN notes c ON c.id=t.child JOIN notes p ON p.id=t.parent
            WHERE c.trashed=0 AND p.trashed=0 AND c.folder IS p.folder
            ORDER BY c.updated DESC,c.rowid DESC",
            )
            .map_err(failed)?;
        let pairs = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    crate::notes::summary(&r.get::<_, String>(2)?, &r.get::<_, String>(4)?).0,
                    crate::notes::summary(&r.get::<_, String>(3)?, &r.get::<_, String>(5)?).0,
                ))
            })
            .map_err(failed)?;
        for pair in pairs {
            let (child, parent, title, heading) = pair.map_err(failed)?;
            tree.labels.insert(child.clone(), title);
            tree.labels.entry(parent.clone()).or_insert(heading);
            tree.parents.insert(child.clone(), parent.clone());
            tree.children.entry(parent).or_default().push(child);
        }
        Ok(tree)
    }

    pub fn create_child(&mut self, parent: &str) -> Result<Note, String> {
        let id = uuid::Uuid::new_v4().to_string();
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(failed)?;
        let count = tx
            .execute(
                "INSERT INTO notes(id,kind,title,folder)
            SELECT ?1,'markdown','',folder FROM notes WHERE id=?2 AND trashed=0",
                params![id, parent],
            )
            .map_err(failed)?;
        if count != 1 {
            return Err("상위 노트를 찾을 수 없어요.".into());
        }
        tx.execute(
            "INSERT INTO note_parents(child,parent) VALUES(?,?)",
            params![id, parent],
        )
        .map_err(failed)?;
        tx.commit().map_err(failed)?;
        self.get(&id)
    }

    pub fn move_branch(
        &mut self,
        id: &str,
        revision: i64,
        dest: Destination,
    ) -> Result<Option<i64>, String> {
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(failed)?;
        let old: Option<i64> = tx
            .query_row(
                "SELECT folder FROM notes WHERE id=? AND revision=? AND trashed=0",
                params![id, revision],
                |r| r.get(0),
            )
            .map_err(|_| "노트가 변경됐어요. 새로고침 후 다시 시도하세요.")?;
        let (folder, parent) = match dest {
            Destination::Root(folder) => (folder, None),
            Destination::Under(target) => {
                let folder = tx
                    .query_row(
                        "SELECT folder FROM notes WHERE id=? AND trashed=0",
                        [&target],
                        |r| r.get(0),
                    )
                    .map_err(|_| "옮길 위치를 찾을 수 없어요.")?;
                // Include dormant links to trashed notes so restoring one cannot create a cycle.
                let cycle: bool = tx
                    .query_row(
                        "WITH RECURSIVE path(id) AS (
                    SELECT ?1 UNION SELECT t.parent FROM note_parents t JOIN path ON t.child=path.id
                    ) SELECT EXISTS(SELECT 1 FROM path WHERE id=?2)",
                        params![target, id],
                        |r| r.get(0),
                    )
                    .map_err(failed)?;
                if cycle {
                    return Err("자기 자신이나 하위 노트 안으로 옮길 수 없어요.".into());
                }
                (folder, Some(target))
            }
        };
        tx.execute("DELETE FROM note_parents WHERE child=?", [id])
            .map_err(failed)?;
        if let Some(parent) = parent {
            tx.execute(
                "INSERT INTO note_parents(child,parent) VALUES(?,?)",
                params![id, parent],
            )
            .map_err(failed)?;
        }
        if folder != old {
            // Only cross active links. Detach dormant edges at the boundary of this
            // branch so restoring a trashed parent cannot undo an explicit move.
            const BRANCH: &str = "WITH RECURSIVE branch(id) AS (
                SELECT ?1 UNION SELECT t.child FROM branch b JOIN note_parents t ON t.parent=b.id
                JOIN notes n ON t.child=n.id WHERE n.trashed=0 AND n.folder IS ?2
            )";
            tx.execute(
                &format!("{BRANCH} DELETE FROM note_parents
                    WHERE parent IN (SELECT id FROM branch) AND child NOT IN (SELECT id FROM branch)"),
                params![id, old],
            ).map_err(failed)?;
            tx.execute(
                &format!(
                    "{BRANCH} UPDATE notes SET folder=?3, revision=revision+1
                    WHERE id IN (SELECT id FROM branch) AND id<>?1"
                ),
                params![id, old, folder],
            )
            .map_err(failed)?;
        }
        tx.execute(
            "UPDATE notes SET folder=?, revision=revision+1,updated=unixepoch() WHERE id=?",
            params![folder, id],
        )
        .map_err(failed)?;
        tx.commit().map_err(failed)?;
        Ok(folder)
    }
}

impl Tree {
    pub fn path(&self, id: &str) -> Vec<&str> {
        let mut path = Vec::new();
        let mut seen = HashSet::from([id]);
        let mut next = self.parents.get(id);
        while let Some(parent) = next {
            if !seen.insert(parent.as_str()) {
                break;
            }
            path.push(parent.as_str());
            next = self.parents.get(parent);
        }
        path.reverse();
        path
    }
    pub fn children(&self, id: &str) -> &[String] {
        self.children.get(id).map_or(&[], Vec::as_slice)
    }
    pub fn title(&self, id: &str) -> &str {
        self.labels
            .get(id)
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .unwrap_or("제목 없음")
    }

    // Use an explicit stack so even deeply nested notes do not recurse through the UI.
    pub fn rows(&self, items: &[Note], folds: &HashSet<String>) -> Vec<(usize, usize)> {
        let index: HashMap<_, _> = items
            .iter()
            .enumerate()
            .map(|(i, n)| (n.id.as_str(), i))
            .collect();
        let mut stack: Vec<_> = items
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, n)| {
                !self
                    .parents
                    .get(&n.id)
                    .is_some_and(|p| index.contains_key(p.as_str()))
            })
            .map(|(i, _)| (i, 0))
            .collect();
        let mut result = Vec::with_capacity(items.len());
        while let Some((i, depth)) = stack.pop() {
            result.push((i, depth));
            let id = &items[i].id;
            if !folds.contains(id) {
                stack.extend(
                    self.children(id)
                        .iter()
                        .rev()
                        .filter_map(|child| index.get(child.as_str()).map(|&j| (j, depth + 1))),
                );
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library;
    use crate::notes::Scope;

    #[test]
    fn child_inherits_folder_and_survives_legacy_upgrade_and_backup() {
        let home = tempfile::tempdir().unwrap();
        let conn = library::open(home.path()).unwrap();
        conn.execute_batch(
            "INSERT INTO folders VALUES(7,'방송');
             INSERT INTO notes(id,kind,title,body,folder) VALUES('v','video','게임','원본',7);",
        )
        .unwrap();
        drop(conn);
        let mut db = Store::open(home.path()).unwrap();
        let child = db.create_child("v").unwrap();
        assert_eq!(child.folder, Some(7));
        assert_eq!(child.kind, "markdown");
        let leaf = db.create_child(&child.id).unwrap();
        let backup = tempfile::tempdir().unwrap();
        library::backup(home.path(), &backup.path().join(library::DB)).unwrap();
        let copy = Store::open(backup.path()).unwrap();
        let tree = copy.tree().unwrap();
        assert_eq!(tree.path(&leaf.id), vec!["v", child.id.as_str()]);
        assert_eq!(tree.children("v"), [child.id]);
        assert_eq!(copy.get("v").unwrap().body, "원본");
    }
    #[test]
    fn rejects_missing_and_trashed_parents_without_creating_orphans() {
        let tmp = tempfile::tempdir().unwrap();
        let mut db = Store::open(tmp.path()).unwrap();
        let mut a = db.create("a", "", None).unwrap();
        a.trashed = true;
        db.update(&mut a).unwrap();
        assert!(db.create_child(&a.id).is_err());
        assert!(db.create_child("absent").is_err());
        assert!(db.list(Scope::All).unwrap().is_empty());
    }
    #[test]
    fn drag_moves_whole_branch_and_detaches_at_folder_root() {
        let tmp = tempfile::tempdir().unwrap();
        let mut db = Store::open(tmp.path()).unwrap();
        let f = db.add_folder("작업").unwrap();
        let a = db.create("a", "", Some(f)).unwrap();
        let b = db.create("b", "", None).unwrap();
        let mut c = db.create_child(&b.id).unwrap();
        c.body = "오프닝 #방송".into();
        db.update(&mut c).unwrap();
        db.move_branch(&b.id, b.revision, Destination::Under(a.id.clone()))
            .unwrap();
        assert_eq!(db.search(Scope::Folder(f), "#방송").unwrap()[0].id, c.id);
        assert_eq!(
            db.tree().unwrap().path(&c.id),
            vec![a.id.as_str(), b.id.as_str()]
        );
        assert!(db.update(&mut c).is_err());
        let moved = db.get(&b.id).unwrap();
        db.move_branch(&b.id, moved.revision, Destination::Root(None))
            .unwrap();
        assert_eq!(db.tree().unwrap().path(&c.id), vec![b.id.as_str()]);
        assert_eq!(db.get(&c.id).unwrap().folder, None);
    }
    #[test]
    fn refuses_cycles_stale_drags_and_invalid_targets_atomically() {
        let tmp = tempfile::tempdir().unwrap();
        let mut db = Store::open(tmp.path()).unwrap();
        let a = db.create("a", "", None).unwrap();
        let b = db.create_child(&a.id).unwrap();
        let c = db.create_child(&b.id).unwrap();
        for id in [&a.id, &c.id, "bad"] {
            assert!(
                db.move_branch(&a.id, a.revision, Destination::Under(id.into()))
                    .is_err()
            );
        }
        assert!(db.move_branch(&b.id, 0, Destination::Root(None)).is_err());
        assert!(
            db.move_branch(&b.id, b.revision, Destination::Root(Some(999)))
                .is_err()
        );
        assert_eq!(
            db.tree().unwrap().path(&c.id),
            vec![a.id.as_str(), b.id.as_str()]
        );
        assert_eq!(db.get(&b.id).unwrap().revision, b.revision);
    }
    #[test]
    fn trash_keeps_children_accessible_and_restore_respects_explicit_moves() {
        let tmp = tempfile::tempdir().unwrap();
        let mut db = Store::open(tmp.path()).unwrap();
        let mut a = db.create("a", "", None).unwrap();
        let b = db.create_child(&a.id).unwrap();
        let c = db.create_child(&a.id).unwrap();
        a.trashed = true;
        db.update(&mut a).unwrap();
        assert_eq!(db.list(Scope::All).unwrap().len(), 2);
        assert!(db.tree().unwrap().path(&b.id).is_empty());
        assert!(
            db.move_branch(&b.id, b.revision, Destination::Under(a.id.clone()))
                .is_err()
        );
        db.move_branch(&c.id, c.revision, Destination::Root(None))
            .unwrap();
        a.trashed = false;
        db.update(&mut a).unwrap();
        assert_eq!(db.tree().unwrap().children(&a.id), [b.id]);
        assert!(db.tree().unwrap().path(&c.id).is_empty());
    }
    #[test]
    fn folding_hides_only_descendants_and_never_hides_filtered_matches() {
        let tmp = tempfile::tempdir().unwrap();
        let mut db = Store::open(tmp.path()).unwrap();
        let a = db.create("a", "", None).unwrap();
        let b = db.create_child(&a.id).unwrap();
        let c = db.create_child(&b.id).unwrap();
        let d = db.create("d", "", None).unwrap();
        let tree = db.tree().unwrap();
        let folded = HashSet::from([a.id.clone()]);
        let items = [c, b, d, a];
        assert_eq!(
            tree.rows(&items, &Default::default()),
            vec![(2, 0), (3, 0), (1, 1), (0, 2)]
        );
        assert_eq!(tree.rows(&items, &folded), vec![(2, 0), (3, 0)]);
        assert_eq!(tree.rows(&items[..1], &folded), vec![(0, 0)]);
    }
    #[test]
    fn untitled_parent_and_child_use_their_first_body_line() {
        let tmp = tempfile::tempdir().unwrap();
        let mut db = Store::open(tmp.path()).unwrap();
        let a = db.create("", "## 영상 기획", None).unwrap();
        let mut b = db.create_child(&a.id).unwrap();
        b.body = "\n\n 오프닝\n두번째 줄".into();
        db.update(&mut b).unwrap();
        let tree = db.tree().unwrap();
        assert_eq!(tree.title(&a.id), "영상 기획");
        assert_eq!(tree.title(&b.id), "오프닝");
    }
    #[test]
    fn unrelated_move_does_not_erase_edges_hidden_by_legacy_folder_edits() {
        let tmp = tempfile::tempdir().unwrap();
        let mut db = Store::open(tmp.path()).unwrap();
        let folder = db.add_folder("기획").unwrap();
        let a = db.create("a", "", None).unwrap();
        let mut b = db.create_child(&a.id).unwrap();
        b.folder = Some(folder);
        db.update(&mut b).unwrap();
        assert!(db.tree().unwrap().path(&b.id).is_empty());
        let z = db.create("z", "", None).unwrap();
        db.move_branch(&z.id, z.revision, Destination::Root(Some(folder)))
            .unwrap();
        b.folder = None;
        db.update(&mut b).unwrap();
        assert_eq!(db.tree().unwrap().path(&b.id), vec![a.id]);
    }
}
