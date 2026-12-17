//! Windows v1.9 only exposes notes. No media resources are opened.
use gpui::{Bounds, Pixels, Window};
use std::path::Path;
pub enum Player {}
impl Player {
    pub fn open(_: &Window, _: &Path) -> Option<Self> {
        None
    }
    pub fn position(&self) -> u64 {
        match *self {}
    }
    pub fn duration(&self) -> i64 {
        match *self {}
    }
    pub fn layout(&self, _: Bounds<Pixels>) {
        match *self {}
    }
    pub fn seek(&self, _: u64) {
        match *self {}
    }
    pub fn rate(&self, _: f32) {
        match *self {}
    }
    pub fn playing(&self) -> bool {
        match *self {}
    }
}
pub fn capture(_: &Path, _: [u64; 5]) -> Option<Vec<u8>> {
    None
}
