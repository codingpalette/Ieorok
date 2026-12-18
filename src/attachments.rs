use crate::notes::Store;
use gpui::{Image, ImageFormat};
use std::{collections::HashMap, path::Path, sync::Arc};
pub type Images = HashMap<String, Arc<Image>>;
use sha2::{Digest, Sha256};
pub fn reference(s: &str) -> Option<&str> {
    let name = s.trim().strip_prefix("![사진](")?.strip_suffix(')')?;
    let hash = name.strip_prefix("ieorok-")?.strip_suffix(".png")?;
    (hash.len() == 64 && hash.bytes().all(|c| c.is_ascii_hexdigit())).then_some(name)
}
pub fn code(s: &str) -> Option<(&str, &str)> {
    let (header, rest) = s.split_once('\n')?;
    let header = header.trim_start();
    let mark = header.chars().next()?;
    if mark != '~' && mark != 96 as char {
        return None;
    }
    let lang = header.trim_start_matches(mark);
    let fence = &header[..header.len() - lang.len()];
    if fence.len() < 3 {
        return None;
    }
    let (body, last) = rest.rsplit_once('\n').unwrap_or(("", rest));
    Some((
        lang.trim(),
        if last.trim().starts_with(fence) && last.trim().trim_matches(mark).is_empty() {
            body
        } else {
            rest
        },
    ))
}
pub fn table_count(s: &str) -> usize {
    let t = s.trim();
    if !t.contains('|') {
        return 0;
    }
    t.trim_matches('|').split('|').count()
}
pub fn divider(s: &str) -> bool {
    table_count(s) > 1
        && s.trim().trim_matches('|').split('|').all(|c| {
            let v = c.trim().trim_matches(':');
            v.len() >= 3 && v.bytes().all(|b| b == b'-')
        })
}
pub fn save_files(dir: &Path, files: &Images) -> std::io::Result<()> {
    use std::{
        fs,
        io::{ErrorKind, Write},
    };
    for (name, img) in files {
        let path = dir.join(name);
        let mut temp = tempfile::NamedTempFile::new_in(dir)?;
        temp.write_all(&img.bytes)?;
        if let Err(e) = temp.persist_noclobber(&path) {
            if e.error.kind() != ErrorKind::AlreadyExists
                || fs::symlink_metadata(&path)?.file_type().is_symlink()
                || fs::read(path)? != img.bytes
            {
                return Err(e.error);
            }
        }
    }
    Ok(())
}

impl Store {
    fn attach(&self, bytes: &[u8]) -> Result<String, String> {
        const ERR: &str =
            "이미지를 열 수 없어요. 16MB 이하, 1600만 화소 이하의 PNG 또는 JPEG를 사용하세요.";
        if bytes.len() > 16 * 1024 * 1024 {
            return Err(ERR.into());
        }
        let reader = image::ImageReader::new(std::io::Cursor::new(bytes))
            .with_guessed_format()
            .map_err(|_| ERR)?;
        let (w, h) = reader.into_dimensions().map_err(|_| ERR)?;
        if w.saturating_mul(h) > 16_000_000 || w.max(h) > 8192 {
            return Err(ERR.into());
        }
        let rgb = image::load_from_memory(bytes)
            .map_err(|_| ERR)?
            .into_rgba8();
        let mut out = std::io::Cursor::new(Vec::new());
        rgb.write_to(&mut out, image::ImageFormat::Png)
            .map_err(|_| ERR)?;
        let data = out.into_inner();
        let name = format!("ieorok-{:x}.png", Sha256::digest(&data));
        self.0
            .execute(
                "INSERT OR IGNORE INTO note_images(name,png) VALUES (?1,?2)",
                rusqlite::params![name, data],
            )
            .map_err(crate::notes::failed)?;
        Ok(format!("![사진]({name})"))
    }
    pub fn images(&self, text: &str) -> Images {
        let mut files = Images::new();
        self.load_images(text, &mut files);
        files
    }
    pub fn load_images(&self, text: &str, files: &mut Images) {
        files.retain(|k, _| text.contains(k));
        for name in text.lines().filter_map(reference) {
            if files.contains_key(name) {
                continue;
            }
            if let Ok(bytes) =
                self.0
                    .query_row("SELECT png FROM note_images WHERE name=?", [name], |r| {
                        r.get::<_, Vec<u8>>(0)
                    })
                && format!("ieorok-{:x}.png", Sha256::digest(&bytes)) == name
            {
                files.insert(
                    name.into(),
                    Arc::new(Image::from_bytes(ImageFormat::Png, bytes)),
                );
            }
        }
    }
}
impl crate::Studio {
    pub fn paste_image(&mut self, w: &mut gpui::Window, cx: &mut gpui::Context<Self>) -> bool {
        use gpui::{EntityInputHandler, Focusable};
        let Some(d) = self.desk.as_mut() else {
            return false;
        };
        let Some(e) = d
            .editor
            .as_mut()
            .filter(|e| !e.note.trashed && !e.preview && e.ai.is_none())
        else {
            return false;
        };
        let field = if e.source {
            &e.body
        } else if let Some(l) = &e.line {
            &l.field
        } else {
            return false;
        };
        if !field.focus_handle(cx).is_focused(w) {
            return false;
        }
        let Some(item) = cx.read_from_clipboard() else {
            return false;
        };
        let Some(gpui::ClipboardEntry::Image(img)) = item.entries().first() else {
            return false;
        };
        match d.db.attach(&img.bytes) {
            Ok(markup) => {
                field.update(cx, |v, cx| {
                    let pos = v.cursor();
                    let prefix = if pos > 0 && !v.value()[..pos].ends_with('\n') {
                        "\n"
                    } else {
                        ""
                    };
                    v.replace_text_in_range(None, &format!("{prefix}{markup}\n"), w, cx);
                });
            }
            Err(err) => {
                d.error = err;
                cx.notify()
            }
        }
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn table_and_fence_grouping() {
        let text =
            "설명\n| 장면 | 길이 |\n|:---|---:|\n| 오프닝 | 2초 |\n\n~~~rs\nfn main() {}\n~~~";
        let r = crate::live::blocks(text);
        assert_eq!(r.len(), 4);
        assert_eq!(code(&text[r[3].clone()]), Some(("rs", "fn main() {}")));
        assert_eq!(crate::live::blocks("a|b\n일반\n| 내용 |").len(), 3);
    }
    #[test]
    fn png_round_trip_and_export_conflict() {
        let dir = tempfile::tempdir().unwrap();
        let db = Store::open(dir.path()).unwrap();
        let mut out = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(4, 3)
            .write_to(&mut out, image::ImageFormat::Png)
            .unwrap();
        let markup = db.attach(out.get_ref()).unwrap();
        assert_eq!(markup, db.attach(out.get_ref()).unwrap());
        assert!(db.attach(b"not an image").is_err());
        let name = reference(&markup).unwrap();
        assert!(reference("![사진](../private.png)").is_none());
        let files = db.images(&markup);
        assert_eq!(files.len(), 1);
        assert!(save_files(dir.path(), &files).is_ok());
        let path = dir.path().join(name);
        assert_eq!(std::fs::read(&path).unwrap(), files[name].bytes);
        std::fs::write(&path, b"other").unwrap();
        assert!(save_files(dir.path(), &files).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"other");
    }
}
