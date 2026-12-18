//! Thin line icons for notebook actions not covered by the component set.
use gpui::{AssetSource, Result, SharedString, Styled, px};
use gpui_component::Icon;
use std::borrow::Cow;

pub struct Assets;
pub const REFRESH: &str = "notebook/refresh.svg";
pub const COMPOSE: &str = "notebook/compose.svg";
pub const FILM: &str = "notebook/film.svg";
pub const WAND: &str = "notebook/wand.svg";
pub const HASH: &str = "notebook/tag.svg";
pub const NOTES: &str = "notebook/notes.svg";
pub const PLUG: &str = "notebook/plug.svg";

pub fn glyph(path: &'static str) -> Icon {
    Icon::empty().path(path).size(px(17.))
}

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let shape = match path {
            REFRESH => r#"<path d="M20 4v6h-6M20 10A8.3 8.3 0 1 0 19 17"/>"#,
            COMPOSE => {
                r#"<path d="M12 4H5a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h13a2 2 0 0 0 2-2v-7M18.5 2.5a2.12 2.12 0 0 1 3 3L12 15l-4 1 1-4z"/>"#
            }
            FILM => {
                r#"<rect x="2.2" y="4.4" width="19.6" height="15.2" rx="3"/><path d="M10 9l5 3-5 3z"/>"#
            }
            WAND => {
                r#"<path d="M10 4c.8 6 2 7.2 8 8-6 .8-7.2 2-8 8-.8-6-2-7.2-8-8 6-.8 7.2-2 8-8zM19 2v5m-2.5-2.5h5M19 17v4m-2-2h4"/>"#
            }
            HASH => r#"<path d="M10 3 6.5 21M17.5 3 14 21M4 9h17M3 15h17"/>"#,
            NOTES => {
                r#"<rect x="4" y="3" width="16" height="18" rx="2.5"/><path d="M8 8h8m-8 4h8m-8 4h5"/>"#
            }
            PLUG => {
                r#"<path d="m7.5 10.5 6 6m-4-4 4-4m-1 7 4-4M14 5l2-2a3.5 3.5 0 0 1 5 5l-3 3M6 13l-3 3a3.5 3.5 0 0 0 5 5l2-2"/>"#
            }
            _ => return gpui_component_assets::Assets.load(path),
        };
        Ok(Some(Cow::Owned(format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="black" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">{shape}</svg>"#).into_bytes())))
    }
    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut names = gpui_component_assets::Assets.list(path)?;
        names.extend(
            [REFRESH, COMPOSE, FILM, WAND, HASH, NOTES, PLUG]
                .into_iter()
                .filter(|n| n.starts_with(path))
                .map(SharedString::new),
        );
        Ok(names)
    }
}
