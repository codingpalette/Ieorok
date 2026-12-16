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
    fn movie_storyboard(
        path: *const c_char,
        times: *const u64,
        output: *mut c_void,
        receive: unsafe extern "C" fn(*mut c_void, *const u8, usize),
    );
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

pub fn capture(movie: &Path, times: [u64; 5]) -> Option<Vec<u8>> {
    unsafe extern "C" fn receive(output: *mut c_void, bytes: *const u8, size: usize) {
        // The synchronous callback borrows the NSData only for this copy.
        unsafe { *output.cast::<Vec<u8>>() = std::slice::from_raw_parts(bytes, size).to_vec() };
    }
    let name = CString::new(movie.as_os_str().as_encoded_bytes()).ok()?;
    let mut data = Vec::<u8>::new();
    unsafe {
        movie_storyboard(
            name.as_ptr(),
            times.as_ptr(),
            std::ptr::from_mut(&mut data).cast(),
            receive,
        );
    }
    (!data.is_empty()).then_some(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires IEOROK_TEST_MOVIE pointing to a local video of at least 11 seconds"]
    fn storyboard_is_a_wide_png() {
        let movie = std::env::var_os("IEOROK_TEST_MOVIE").unwrap();
        let png = capture(Path::new(&movie), [0, 2500, 5000, 7500, 10000]).unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), 1920);
        assert_eq!(u32::from_be_bytes(png[20..24].try_into().unwrap()), 540);
    }

    #[test]
    fn invalid_movie_cannot_supply_a_frame() {
        let file = tempfile::NamedTempFile::new().unwrap();
        assert!(capture(file.path(), [0; 5]).is_none());
    }
}
