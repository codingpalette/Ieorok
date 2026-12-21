use super::{Vault, err};
use crate::notes::Store;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};
type Result<T> = std::result::Result<T, String>;
fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
#[derive(Default)]
pub struct Report {
    pub sent: usize,
    pub received: usize,
    pub conflicts: usize,
    pub waiting: usize,
}

use rusqlite::Connection;
use std::io::Write;
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
struct Doc {
    id: String,
    kind: String,
    title: String,
    body: String,
    folder: Option<String>,
    parent: Option<String>,
    trashed: bool,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    parts: BTreeMap<String, String>,
}
#[derive(Clone, Serialize, Deserialize)]
struct Change {
    doc: Doc,
    parents: Vec<String>,
    time: i64,
}
type Log = BTreeMap<String, Change>;
fn digest(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}
fn json(v: &impl Serialize) -> Result<Vec<u8>> {
    serde_json::to_vec(v).map_err(err)
}
fn directory(v: &Vault, name: &str) -> Result<PathBuf> {
    let dir = v.path.join(name);
    if !dir.try_exists().map_err(err)?
        && let Err(e) = fs::create_dir(&dir)
        && e.kind() != std::io::ErrorKind::AlreadyExists
    {
        return Err(err(e));
    }
    if !fs::symlink_metadata(&dir).map_err(err)?.is_dir() {
        return Err("보관함 하위 폴더를 확인하세요.".into());
    }
    Ok(dir)
}
fn read(path: &Path, key: &str) -> Result<Vec<u8>> {
    let m = fs::symlink_metadata(path).map_err(err)?;
    if !m.is_file() || m.len() > 128 * 1024 * 1024 {
        return Err("동기화 파일 형식 또는 크기를 확인하세요.".into());
    }
    let bytes = fs::read(path).map_err(err)?;
    if hash(&bytes) != key {
        return Err("다운로드가 덜 됐거나 파일이 변경됐어요. 로컬 데이터를 유지합니다.".into());
    }
    Ok(bytes)
}
fn put(dir: &Path, key: &str, ext: &str, data: &[u8]) -> Result<()> {
    if !digest(key) || hash(data) != key || data.len() > 128 * 1024 * 1024 {
        return Err("동기화 파일 크기 또는 내용 오류".into());
    }
    let path = dir.join(format!("{key}.{ext}"));
    if path.try_exists().map_err(err)? {
        read(&path, key)?;
        return Ok(());
    }
    let mut f = tempfile::NamedTempFile::new_in(dir).map_err(err)?;
    f.write_all(data).map_err(err)?;
    f.as_file().sync_all().map_err(err)?;
    if let Err(e) = f.persist_noclobber(&path) {
        if e.error.kind() != std::io::ErrorKind::AlreadyExists {
            return Err(err(e));
        }
        read(&path, key)?;
    }
    Ok(())
}
fn records<T: serde::de::DeserializeOwned>(dir: &Path) -> Result<BTreeMap<String, T>> {
    let mut out = BTreeMap::new();
    for f in fs::read_dir(dir).map_err(err)? {
        let p = f.map_err(err)?.path();
        if let Some(key) = p
            .file_name()
            .and_then(|s| s.to_str())
            .and_then(|s| s.strip_suffix(".json"))
            .filter(|k| digest(k))
        {
            out.insert(
                key.into(),
                serde_json::from_slice(&read(&p, key)?).map_err(err)?,
            );
        }
    }
    Ok(out)
}
fn log(v: &Vault) -> Result<Log> {
    let changes = records::<Change>(&directory(v, "Changes")?)?;
    for c in changes.values() {
        let d = &c.doc;
        if !digest(&d.body)
            || d.id.is_empty()
            || d.id.len() > 128
            || !d.id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            || !matches!(d.kind.as_str(), "markdown" | "video")
            || (d.kind == "video" && !digest(&d.id))
        {
            return Err("지원하지 않는 노트 정보가 있어요.".into());
        }
        if c.parents
            .iter()
            .any(|id| changes.get(id).is_none_or(|p| p.doc.id != d.id))
        {
            return Err(
                "이전 변경 기록을 기다리는 중이에요. 폴더 다운로드 상태를 확인하세요.".into(),
            );
        }
    }
    Ok(changes)
}
fn heads(changes: &Log) -> BTreeMap<String, Vec<String>> {
    let used: BTreeSet<_> = changes.values().flat_map(|c| c.parents.iter()).collect();
    let mut h = BTreeMap::<String, Vec<String>>::new();
    for (key, c) in changes {
        if !used.contains(key) {
            h.entry(c.doc.id.clone()).or_default().push(key.clone())
        }
    }
    h
}
fn locals(db: &Connection, video: bool) -> Result<BTreeMap<String, (Doc, String)>> {
    let mut stmt=db.prepare("SELECT n.id,n.kind,n.title,n.body,f.name,t.parent,n.trashed FROM notes n LEFT JOIN folders f ON n.folder=f.id LEFT JOIN note_parents t ON t.child=n.id WHERE n.kind='markdown' OR ?").map_err(err)?;
    let rows = stmt
        .query_map([video], |r| {
            let body: String = r.get(3)?;
            let doc = Doc {
                id: r.get(0)?,
                kind: r.get(1)?,
                title: r.get(2)?,
                body: hash(body.as_bytes()),
                folder: r.get(4)?,
                parent: r.get(5)?,
                trashed: r.get(6)?,
                parts: BTreeMap::new(),
            };
            Ok((doc.id.clone(), (doc, body)))
        })
        .map_err(err)?;
    let mut all = rows
        .collect::<rusqlite::Result<BTreeMap<_, _>>>()
        .map_err(err)?;
    if video {
        let mut q=db.prepare("SELECT note,part,data FROM assets WHERE part IN ('json','draft.json','refs.json','writer.txt')").map_err(err)?;
        let mut entries = q.query([]).map_err(err)?;
        while let Some(row) = entries.next().map_err(err)? {
            if let Some((doc, _)) = all.get_mut(&row.get::<_, String>(0).map_err(err)?) {
                doc.parts.insert(
                    row.get(1).map_err(err)?,
                    hash(&row.get::<_, Vec<u8>>(2).map_err(err)?),
                );
            }
        }
    }
    Ok(all)
}
fn base(db: &Connection, v: &Vault, id: &str) -> Result<Option<String>> {
    db.query_row(
        "SELECT head FROM cloud_base WHERE vault=? AND note=?",
        params![v.id, id],
        |r| r.get(0),
    )
    .optional()
    .map_err(err)
}
fn remember(db: &Connection, v: &Vault, id: &str, key: &str) -> Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO cloud_base(vault,note,head) VALUES(?,?,?)",
        params![v.id, id, key],
    )
    .map_err(err)?;
    Ok(())
}
fn publish(v: &Vault, change: &Change) -> Result<String> {
    let data = json(change)?;
    let key = hash(&data);
    put(&directory(v, "Changes")?, &key, "json", &data)?;
    Ok(key)
}
fn upload(db: &Connection, v: &Vault, d: &Doc, body: &str) -> Result<()> {
    for (part, key) in &d.parts {
        let bytes: Vec<u8> = db
            .query_row(
                "SELECT data FROM assets WHERE note=? AND part=?",
                params![d.id, part],
                |r| r.get(0),
            )
            .map_err(err)?;
        validate_part(part, &bytes)?;
        put(&directory(v, "Videos")?, key, ext(part), &bytes)?;
    }
    put(&directory(v, "Notes")?, &d.body, "md", body.as_bytes())?;
    for name in body.lines().filter_map(crate::attachments::reference) {
        let png: Vec<u8> = db
            .query_row("SELECT png FROM note_images WHERE name=?", [name], |r| {
                r.get(0)
            })
            .map_err(err)?;
        put(&directory(v, "Attachments")?, &name[7..71], "png", &png)?;
    }
    Ok(())
}

fn ext(name: &str) -> &'static str {
    if name == "writer.txt" { "txt" } else { "json" }
}
fn validate_part(part: &str, data: &[u8]) -> Result<()> {
    match part {
        "json" => {
            serde_json::from_slice::<Vec<crate::Cue>>(data).map_err(err)?;
        }
        "draft.json" => {
            let d = serde_json::from_slice::<crate::draft::Draft>(data).map_err(err)?;
            if !crate::draft::INTERVALS.contains(&d.step)
                || !d.rows.windows(2).all(|w| w[0].ms < w[1].ms)
            {
                return Err("초안의 시간 순서를 확인하세요.".into());
            }
        }
        "refs.json" => {
            serde_json::from_slice::<Vec<crate::references::Reference>>(data).map_err(err)?;
        }
        "writer.txt" => {
            std::str::from_utf8(data).map_err(err)?;
        }
        _ => return Err("지원하지 않는 대본 파일이에요.".into()),
    }
    Ok(())
}
struct Payload {
    body: String,
    images: BTreeMap<String, Vec<u8>>,
    parts: BTreeMap<String, Vec<u8>>,
}
fn fetch(v: &Vault, d: &Doc) -> Result<Option<Payload>> {
    let path = directory(v, "Notes")?.join(format!("{}.md", d.body));
    if !path.try_exists().map_err(err)? {
        return Ok(None);
    }
    let body = String::from_utf8(read(&path, &d.body)?).map_err(err)?;
    let mut images = BTreeMap::new();
    let mut parts = BTreeMap::new();
    for name in body.lines().filter_map(crate::attachments::reference) {
        let key = &name[7..71];
        let p = directory(v, "Attachments")?.join(format!("{key}.png"));
        if !p.try_exists().map_err(err)? {
            return Ok(None);
        }
        images.insert(name.to_owned(), read(&p, key)?);
    }
    for (part, key) in &d.parts {
        if !digest(key) || d.kind != "video" {
            return Err("잘못된 영상 자료예요.".into());
        }
        let p = directory(v, "Videos")?.join(format!("{key}.{}", ext(part)));
        if !p.try_exists().map_err(err)? {
            return Ok(None);
        }
        let data = read(&p, key)?;
        validate_part(part, &data)?;
        parts.insert(part.clone(), data);
    }
    Ok(Some(Payload {
        body,
        images,
        parts,
    }))
}
fn receive(db: &Connection, d: &Doc, payload: &Payload) -> Result<()> {
    let body = &payload.body;
    for (name, data) in &payload.images {
        db.execute(
            "INSERT OR IGNORE INTO note_images VALUES(?,?)",
            params![name, data],
        )
        .map_err(err)?;
    }
    if let Some(f) = &d.folder {
        db.execute("INSERT OR IGNORE INTO folders(name) VALUES(?)", [f])
            .map_err(err)?;
    }
    let n=db.execute("INSERT INTO notes(id,kind,title,body,folder,trashed) VALUES(?1,?2,?3,?4,(SELECT id FROM folders WHERE name=?5),?6)
 ON CONFLICT(id) DO UPDATE SET title=excluded.title,body=excluded.body,folder=excluded.folder,trashed=excluded.trashed,revision=revision+1,updated=unixepoch() WHERE notes.kind=excluded.kind",params![d.id,d.kind,d.title,body,d.folder,d.trashed]).map_err(err)?;
    if n != 1 {
        return Err("노트 종류가 달라 동기화를 중지했어요.".into());
    }
    if d.kind == "video" {
        db.execute("DELETE FROM assets WHERE note=? AND part IN ('json','draft.json','refs.json','writer.txt')",[&d.id]).map_err(err)?;
        for (part, data) in &payload.parts {
            db.execute(
                "INSERT INTO assets VALUES(?,?,?)",
                params![d.id, part, data],
            )
            .map_err(err)?;
        }
    }
    db.execute("DELETE FROM note_parents WHERE child=?", [&d.id])
        .map_err(err)?;
    Ok(())
}
fn link(db: &Connection, d: &Doc) -> Result<()> {
    if let Some(parent) = &d.parent {
        let cycle:bool=db.query_row("WITH RECURSIVE path(id) AS (SELECT ?1 UNION SELECT t.parent FROM note_parents t JOIN path ON t.child=path.id) SELECT EXISTS(SELECT 1 FROM path WHERE id=?2)",params![parent,d.id],|r|r.get(0)).map_err(err)?;
        if cycle {
            return Err("하위 노트 순서를 확인하세요.".into());
        }
        db.execute(
            "INSERT INTO note_parents(child,parent) VALUES(?,?)",
            params![d.id, parent],
        )
        .map_err(err)?;
    }
    Ok(())
}

pub fn run(root: &Path, v: &Vault, protect: Option<&str>) -> Result<Report> {
    v.verify()?;
    let mut db = Store::open(root)?;
    db.0.execute_batch("CREATE TABLE IF NOT EXISTS cloud_base(vault TEXT,note TEXT,head TEXT,PRIMARY KEY(vault,note))").map_err(err)?;
    let mut changes = log(v)?;
    let mut report = Report::default();
    let folders = directory(v, "Folders")?;
    for (_, name) in db.folders()? {
        let b = json(&name)?;
        let k = hash(&b);
        if !folders.join(format!("{k}.json")).exists() {
            put(&folders, &k, "json", &b)?;
            report.sent += 1;
        }
    }
    let names = records::<String>(&folders)?;
    let local = locals(&db.0, v.video)?;
    let remote = heads(&changes);
    for (id, (d, body)) in &local {
        let last = base(&db.0, v, id)?;
        if let Some(key) = &last {
            let prev = changes
                .get(key)
                .ok_or("동기화 기록을 기다리는 중이에요. 폴더를 다운로드하세요.")?;
            if prev.doc == *d {
                continue;
            }
        }
        if let Some(same) = remote
            .get(id)
            .and_then(|ids| ids.iter().find(|k| changes[*k].doc == *d))
        {
            remember(&db.0, v, id, same)?;
            continue;
        }
        upload(&db.0, v, d, body)?;
        let change = Change {
            doc: d.clone(),
            parents: last.into_iter().collect(),
            time: chrono::Utc::now().timestamp_millis(),
        };
        let key = publish(v, &change)?;
        remember(&db.0, v, id, &key)?;
        changes.insert(key, change);
        report.sent += 1;
    }
    let mut incoming = vec![];
    for (id, keys) in heads(&changes) {
        if !v.video && changes[&keys[0]].doc.kind == "video" {
            continue;
        }
        if keys.len() != 1 {
            report.conflicts += 1;
            continue;
        }
        let key = &keys[0];
        let d = &changes[key].doc;
        if local.get(&id).is_some_and(|(old, _)| old == d) {
            // A merge may select the local contents. Advance the ancestor even then.
            if base(&db.0, v, &id)?.as_ref() != Some(key) {
                remember(&db.0, v, &id, key)?;
            }
            continue;
        }
        if protect == Some(id.as_str()) {
            report.waiting += 1;
            continue;
        }
        let Some(payload) = fetch(v, d)? else {
            report.waiting += 1;
            continue;
        };
        incoming.push((key.clone(), d, payload));
    }
    // iCloud can deliver child revisions before a parent, including entire subtrees.
    loop {
        let known: BTreeSet<String> = local
            .keys()
            .cloned()
            .chain(incoming.iter().map(|(_, d, _)| d.id.clone()))
            .collect();
        let before = incoming.len();
        incoming.retain(|(_, d, _)| d.parent.as_ref().is_none_or(|id| known.contains(id)));
        report.waiting += before - incoming.len();
        if before == incoming.len() {
            break;
        }
    }
    v.verify()?;
    let tx = db.0.transaction().map_err(err)?;
    if !incoming.is_empty() && locals(&tx, v.video)? != local {
        return Err("편집 중인 변경을 다음 동기화에서 확인합니다.".into());
    }
    for name in names.values() {
        report.received += tx
            .execute("INSERT OR IGNORE INTO folders(name) VALUES(?)", [name])
            .map_err(err)?;
    }
    for (key, d, payload) in &incoming {
        receive(&tx, d, payload)?;
        remember(&tx, v, &d.id, key)?;
        report.received += 1;
    }
    for (_, d, _) in &incoming {
        link(&tx, d)?;
    }
    tx.commit().map_err(err)?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notes::Scope;
    #[test]
    fn conflict_choice_and_undo_replicate_without_losing_history() {
        let (_tmp, a, b, v) = pair();
        let l = Store::open(&a).unwrap();
        let r = Store::open(&b).unwrap();
        let mut n = l.create("제목", "원문", None).unwrap();
        run(&a, &v, None).unwrap();
        run(&b, &v, None).unwrap();
        let mut other = r.get(&n.id).unwrap();
        other.body = "B 수정".into();
        r.update(&mut other).unwrap();
        n.body = "A 수정".into();
        l.update(&mut n).unwrap();
        run(&a, &v, None).unwrap();
        run(&b, &v, None).unwrap();
        let versions = history(&v, None).unwrap();
        assert_eq!(versions.len(), 2);
        let chosen = versions
            .iter()
            .find(|v| v.preview.contains("B 수정"))
            .unwrap();
        restore(&a, &v, chosen).unwrap();
        assert_eq!(l.get(&n.id).unwrap().body, "B 수정");
        assert!(restore(&b, &v, chosen).is_err());
        assert_eq!(run(&b, &v, None).unwrap().conflicts, 0);
        other.body = "B 추가".into();
        r.update(&mut other).unwrap();
        assert_eq!(run(&b, &v, None).unwrap().conflicts, 0);
        run(&a, &v, None).unwrap();
        let versions = history(&v, Some(&n.id)).unwrap();
        assert_eq!(versions.len(), 5);
        restore(
            &a,
            &v,
            versions
                .iter()
                .find(|v| v.preview.contains("원문"))
                .unwrap(),
        )
        .unwrap();
        run(&b, &v, None).unwrap();
        assert_eq!(r.get(&n.id).unwrap().body, "원문");
        assert_eq!(history(&v, Some(&n.id)).unwrap().len(), 6);
    }
    #[test]
    fn reject_restore_over_unpublished_changes() {
        let (_tmp, a, _, v) = pair();
        let l = Store::open(&a).unwrap();
        let mut n = l.create("메모", "처음", None).unwrap();
        run(&a, &v, None).unwrap();
        n.body = "둘".into();
        l.update(&mut n).unwrap();
        run(&a, &v, None).unwrap();
        let versions = history(&v, Some(&n.id)).unwrap();
        let old = versions
            .iter()
            .find(|v| v.preview.contains("처음"))
            .unwrap();
        n.body = "셋".into();
        l.update(&mut n).unwrap();
        assert!(restore(&a, &v, old).is_err());
        assert_eq!(l.get(&n.id).unwrap().body, "셋");
        assert_eq!(log(&v).unwrap().len(), 2);
    }
    fn pair() -> (tempfile::TempDir, PathBuf, PathBuf, Vault) {
        let t = tempfile::tempdir().unwrap();
        let a = t.path().join("a");
        let b = t.path().join("b");
        let dir = t.path().join("shared");
        for d in [&a, &b, &dir] {
            fs::create_dir(d).unwrap()
        }
        let v = Vault::connect(&a, &dir).unwrap();
        (t, a, b, v)
    }
    #[test]
    fn mirror_tree_images_trash_and_edits_in_both_directions() {
        let (_tmp, a, b, v) = pair();
        let mut left = Store::open(&a).unwrap();
        let right = Store::open(&b).unwrap();
        let f = left.add_folder("업무").unwrap();
        left.add_folder("빈 폴더").unwrap();
        let root = left.create("시작", "일정", Some(f)).unwrap();
        let mut n = left.create_child(&root.id).unwrap();
        let mut png = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(3, 2)
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        let name = format!("ieorok-{}.png", hash(png.get_ref()));
        left.0
            .execute(
                "INSERT INTO note_images VALUES(?,?)",
                params![name, png.get_ref()],
            )
            .unwrap();
        n.body = format!("한글 🎬\n- [ ] 촬영\n![사진]({name})");
        left.update(&mut n).unwrap();
        run(&a, &v, None).unwrap();
        run(&b, &v, None).unwrap();
        let mut other = right.get(&n.id).unwrap();
        assert_eq!(other.body, n.body);
        assert_eq!(right.images(&other.body).len(), 1);
        assert_eq!(right.folders().unwrap().len(), 2);
        assert_eq!(right.tree().unwrap().children(&root.id), &[n.id.clone()]);
        other.trashed = true;
        other.body = "수정".into();
        right.update(&mut other).unwrap();
        run(&b, &v, None).unwrap();
        run(&a, &v, None).unwrap();
        assert!(left.get(&n.id).unwrap().trashed);
        assert_eq!(left.get(&n.id).unwrap().body, "수정");
        assert_eq!(run(&a, &v, None).unwrap().sent, 0);
        assert_eq!(right.list(Scope::All).unwrap().len(), 1);
    }
    #[test]
    fn concurrent_edits_are_not_overwritten() {
        let (_tmp, a, b, v) = pair();
        let l = Store::open(&a).unwrap();
        let r = Store::open(&b).unwrap();
        let mut n = l.create("제목", "처음", None).unwrap();
        run(&a, &v, None).unwrap();
        run(&b, &v, None).unwrap();
        let mut m = r.get(&n.id).unwrap();
        m.body = "오른쪽".into();
        r.update(&mut m).unwrap();
        n.body = "왼쪽".into();
        l.update(&mut n).unwrap();
        run(&a, &v, None).unwrap();
        run(&b, &v, None).unwrap();
        assert!(run(&a, &v, None).unwrap().conflicts > 0);
        assert_eq!(l.get(&n.id).unwrap().body, "왼쪽");
        assert_eq!(r.get(&n.id).unwrap().body, "오른쪽");
    }
}

#[cfg(test)]
mod partial {
    use super::*;
    #[test]
    fn missing_parent_does_not_block_other_notes() {
        let temp = tempfile::tempdir().unwrap();
        let a = temp.path().join("a");
        let b = temp.path().join("b");
        let dir = temp.path().join("shared");
        fs::create_dir(&dir).unwrap();
        let mut db = Store::open(&a).unwrap();
        let vault = Vault::connect(&a, &dir).unwrap();
        let p = db.create("위", "", None).unwrap();
        let child = db.create_child(&p.id).unwrap();
        let independent = db.create("기타", "일정", None).unwrap();
        run(&a, &vault, None).unwrap();
        let key = base(&db.0, &vault, &p.id).unwrap().unwrap();
        let path = dir.join(format!("Changes/{key}.json"));
        fs::rename(&path, temp.path().join("later")).unwrap();
        assert!(run(&b, &vault, None).unwrap().waiting > 0);
        let other = Store::open(&b).unwrap();
        assert_eq!(other.get(&independent.id).unwrap().body, "일정");
        fs::rename(temp.path().join("later"), path).unwrap();
        run(&b, &vault, None).unwrap();
        assert_eq!(other.tree().unwrap().children(&p.id), &[child.id]);
    }
}

#[cfg(test)]
mod video_tests {
    use super::*;
    use crate::{library, script::Cue};
    #[test]
    fn video_assets_follow_note_but_file_locations_are_private() {
        let t = tempfile::tempdir().unwrap();
        let a = t.path().join("a");
        let b = t.path().join("b");
        let s = t.path().join("shared");
        fs::create_dir(&s).unwrap();
        let left = Store::open(&a).unwrap();
        let mut right = Store::open(&b).unwrap();
        let mut v = Vault::connect(&a, &s).unwrap();
        let path = a.join("private-folder").join("촬영.mp4");
        let script = library::attach(&a, &path).unwrap();
        let id = script.file_stem().unwrap().to_str().unwrap();
        let cues = vec![Cue {
            ms: 3545,
            text: "안녕 🎬".into(),
        }];
        library::apply(&script, &cues, &Default::default()).unwrap();
        library::save(&script.with_extension("writer.txt"), "작가 메모".as_bytes()).unwrap();
        library::save(&script.with_extension("refs.json"),br#"[{"url":"https://youtu.be/abcdefghijk","title":"clip","enabled":true,"style":"casual"}]"#).unwrap();
        run(&a, &v, None).unwrap();
        assert!(log(&v).unwrap().is_empty());
        v.video = true;
        run(&a, &v, None).unwrap();
        assert!(
            !String::from_utf8(json(&log(&v).unwrap()).unwrap())
                .unwrap()
                .contains("private-folder")
        );
        run(&b, &v, None).unwrap();
        let n = right.get(id).unwrap();
        assert_eq!(n.movie, None);
        assert_eq!(right.cues(id).unwrap(), cues);
        let local = b.join("다른 위치.mp4");
        fs::write(&local, b"movie").unwrap();
        library::relink(&mut right.0, &n, &local).unwrap();
        let p = library::attach(&b, &local).unwrap();
        assert_eq!(
            library::text(&p.with_extension("writer.txt")).unwrap(),
            "작가 메모"
        );
        assert_eq!(crate::references::load(&p).unwrap()[0].title, "clip");
        assert!(library::read(&p.with_extension("draft.json")).is_ok());
        assert_eq!(run(&b, &v, None).unwrap().sent, 0);
        library::save(&p, b"[]").unwrap();
        run(&b, &v, None).unwrap();
        assert!(run(&a, &v, Some(id)).unwrap().waiting > 0);
        assert_eq!(left.cues(id).unwrap(), cues);
        run(&a, &v, None).unwrap();
        assert!(left.cues(id).unwrap().is_empty());
        assert_eq!(left.get(id).unwrap().movie.as_deref(), path.to_str());
    }
}

#[cfg(test)]
mod same_path {
    use super::*;
    #[test]
    fn imported_video_keeps_custom_title_on_first_local_open() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let db = Store::open(root).unwrap();
        let path = root.join("clip.mp4");
        let script = crate::library::attach(root, &path).unwrap();
        let id = script.file_stem().unwrap().to_str().unwrap();
        db.0.execute(
            "UPDATE notes SET movie=NULL,title='내 제목' WHERE id=?",
            [id],
        )
        .unwrap();
        crate::library::attach(root, &path).unwrap();
        assert_eq!(db.get(id).unwrap().title, "내 제목");
    }
}

#[cfg(test)]
mod pending {
    use super::*;
    #[test]
    fn missing_markdown_waits_without_blocking_other_documents() {
        let tmp = tempfile::tempdir().unwrap();
        let s = tmp.path().join("s");
        fs::create_dir(&s).unwrap();
        let a = tmp.path().join("a");
        let b = tmp.path().join("b");
        let left = Store::open(&a).unwrap();
        let right = Store::open(&b).unwrap();
        let v = Vault::connect(&a, &s).unwrap();
        let n = left.create("늦음", "보류", None).unwrap();
        let m = left.create("나머지", "도착", None).unwrap();
        run(&a, &v, None).unwrap();
        let path = s
            .join("Notes")
            .join(format!("{}.md", hash("보류".as_bytes())));
        fs::rename(&path, tmp.path().join("tmp")).unwrap();
        assert_eq!(run(&b, &v, None).unwrap().waiting, 1);
        assert!(right.get(&n.id).is_err());
        assert_eq!(right.get(&m.id).unwrap().body, "도착");
        fs::rename(tmp.path().join("tmp"), path).unwrap();
        run(&b, &v, None).unwrap();
        assert_eq!(right.get(&n.id).unwrap().body, "보류");
    }
}

#[derive(Clone)]
pub struct Version {
    key: String,
    heads: Vec<String>,
    pub id: String,
    pub preview: String,
    pub title: String,
    pub conflict: bool,
    pub current: bool,
    pub time: i64,
}

pub fn history(v: &Vault, selected: Option<&str>) -> Result<Vec<Version>> {
    v.verify()?;
    let changes = log(v)?;
    let tips = heads(&changes);
    let mut out = vec![];
    for (key, c) in &changes {
        let d = &c.doc;
        if d.kind == "video" && !v.video {
            continue;
        }
        let keys = &tips[&d.id];
        let is_tip = keys.contains(key);
        let conflict = is_tip && keys.len() > 1;
        if !conflict && selected != Some(d.id.as_str()) {
            continue;
        }
        let title = if d.title.is_empty() {
            "제목 없음"
        } else {
            d.title.as_str()
        };
        let date = chrono::DateTime::from_timestamp_millis(c.time)
            .map(|t| {
                t.with_timezone(&chrono::Local)
                    .format("%Y-%m-%d %H:%M:%S")
                    .to_string()
            })
            .unwrap_or_default();
        out.push(Version {
            key: key.clone(),
            heads: keys.clone(),
            id: d.id.clone(),
            conflict,
            current: is_tip && !conflict,
            time: c.time,
            title: format!(
                "{}{}  ·  {}  ·  {}",
                if d.trashed { "휴지통 · " } else { "" },
                title,
                date,
                &key[..6]
            ),
            preview: String::new(),
        });
    }
    out.sort_by_key(|x| std::cmp::Reverse((x.conflict, x.time)));
    // Read previews only for the newest versions and unresolved branches.
    for (i, ver) in out.iter_mut().enumerate() {
        if i >= 50 && !ver.conflict {
            break;
        }
        let d = &changes[&ver.key].doc;
        let preview = match fetch(v, d)? {
            None => "파일 다운로드 대기 중".into(),
            Some(payload) => {
                let mut text = payload.body;
                if let Some(cues) = payload
                    .parts
                    .get("json")
                    .and_then(|b| serde_json::from_slice::<Vec<crate::script::Cue>>(b).ok())
                {
                    text = format!(
                        "대사 {}개 · {} {}",
                        cues.len(),
                        cues.first().map(|c| c.text.as_str()).unwrap_or_default(),
                        text
                    )
                }
                text.chars()
                    .take(160)
                    .collect::<String>()
                    .replace(['\n', '\r'], " ")
            }
        };
        ver.preview = preview;
    }
    Ok(out)
}

// A choice is a new revision descending from every branch. No prior revision is removed.
pub fn restore(root: &Path, v: &Vault, version: &Version) -> Result<()> {
    v.verify()?;
    let changes = log(v)?;
    let stale = "내용이 바뀌었어요. 동기화 후 기록을 다시 열어 주세요.";
    if heads(&changes).get(&version.id) != Some(&version.heads) {
        return Err(stale.into());
    }
    let d = &changes.get(&version.key).ok_or(stale)?.doc;
    if d.id != version.id || (d.kind == "video" && !v.video) {
        return Err(stale.into());
    }
    let payload = fetch(v, d)?.ok_or("파일을 모두 다운로드한 후 다시 시도하세요.")?;
    let mut db = Store::open(root)?;
    let tx =
        db.0.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(err)?;
    let local = locals(&tx, v.video)?;
    if let Some((old, _)) = local.get(&d.id) {
        let key = base(&tx, v, &d.id)?.ok_or(stale)?;
        if changes.get(&key).is_none_or(|c| c.doc != *old) {
            return Err(stale.into());
        }
    }
    if d.parent.as_ref().is_some_and(|id| !local.contains_key(id)) {
        return Err("상위 노트를 먼저 동기화하세요.".into());
    }
    receive(&tx, d, &payload)?;
    link(&tx, d)?;
    v.verify()?;
    let merged = publish(
        v,
        &Change {
            doc: d.clone(),
            parents: version.heads.clone(),
            time: chrono::Utc::now().timestamp_millis(),
        },
    )?;
    remember(&tx, v, &d.id, &merged)?;
    tx.commit().map_err(err)
}
