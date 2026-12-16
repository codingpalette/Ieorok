use gpui::{Bounds, Pixels, Window};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    ffi::{CString, c_char, c_void},
    path::Path,
    ptr::NonNull,
};

unsafe extern "C" {
    fn movie_open(parent: *mut c_void, path: *const c_char) -> *mut c_void;
    fn movie_close(view: *mut c_void);
    fn movie_bounds(view: *mut c_void, x: f64, y: f64, width: f64, height: f64);
    fn movie_time(view: *mut c_void) -> f64;
    fn movie_length(view: *mut c_void) -> f64;
    fn movie_seek(view: *mut c_void, seconds: f64);
    fn movie_rate(view: *mut c_void) -> f32;
    fn movie_set_rate(view: *mut c_void, rate: f32);
}

// The retained NSView stays on GPUI's main thread and is detached on drop.
pub struct Player(NonNull<c_void>);

impl Player {
    pub fn open(window: &Window, path: &Path) -> Option<Self> {
        let RawWindowHandle::AppKit(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw()
        else {
            return None;
        };
        let name = CString::new(path.as_os_str().as_encoded_bytes()).ok()?;
        NonNull::new(unsafe { movie_open(handle.ns_view.as_ptr(), name.as_ptr()) }).map(Self)
    }

    pub fn layout(&self, rect: Bounds<Pixels>) {
        unsafe {
            movie_bounds(
                self.0.as_ptr(),
                rect.origin.x.to_f64(),
                rect.origin.y.to_f64(),
                rect.size.width.to_f64(),
                rect.size.height.to_f64(),
            );
        }
    }

    pub fn position(&self) -> u64 {
        (unsafe { movie_time(self.0.as_ptr()) } * 1000.).round() as u64
    }

    pub fn duration(&self) -> i64 {
        (unsafe { movie_length(self.0.as_ptr()) } * 1000.).round() as i64
    }

    pub fn seek(&self, ms: u64) {
        unsafe { movie_seek(self.0.as_ptr(), ms as f64 / 1000.0) }
    }

    pub fn playing(&self) -> bool {
        unsafe { movie_rate(self.0.as_ptr()) > 0. }
    }

    pub fn rate(&self, speed: f32) {
        unsafe { movie_set_rate(self.0.as_ptr(), speed) }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        unsafe { movie_close(self.0.as_ptr()) }
    }
}
