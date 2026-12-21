use gpui::{Bounds, Pixels, Window};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{ffi::c_void, path::Path, ptr::NonNull};

#[cfg(windows)]
type Unit = u16;
#[cfg(unix)]
type Unit = std::ffi::c_char;

fn filename(path: &Path) -> Option<Vec<Unit>> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        let mut name: Vec<_> = path.as_os_str().encode_wide().collect();
        if name.contains(&0) {
            return None;
        }
        name.push(0);
        Some(name)
    }
    #[cfg(unix)]
    {
        Some(
            std::ffi::CString::new(path.as_os_str().as_encoded_bytes())
                .ok()?
                .into_bytes_with_nul()
                .into_iter()
                .map(|v| v as Unit)
                .collect(),
        )
    }
}

unsafe extern "C" {
    fn movie_open(parent: *mut c_void, path: *const Unit) -> *mut c_void;
    fn movie_close(view: *mut c_void);
    fn movie_bounds(view: *mut c_void, x: f64, y: f64, width: f64, height: f64);
    fn movie_time(view: *mut c_void) -> f64;
    fn movie_has_video(view: *mut c_void) -> bool;
    fn movie_length(view: *mut c_void) -> f64;
    fn movie_seek(view: *mut c_void, seconds: f64);
    fn movie_rate(view: *mut c_void) -> f32;
    fn movie_set_rate(view: *mut c_void, rate: f32);
    fn movie_storyboard(
        path: *const Unit,
        times: *const u64,
        output: *mut c_void,
        receive: unsafe extern "C" fn(*mut c_void, *const u8, usize),
    );
}

// The native child view stays on GPUI's main thread and is detached on drop.
pub struct Player(NonNull<c_void>);

impl Player {
    pub fn open(window: &Window, path: &Path) -> Option<Self> {
        let parent = match HasWindowHandle::window_handle(window).ok()?.as_raw() {
            #[cfg(unix)]
            RawWindowHandle::AppKit(handle) => handle.ns_view.as_ptr(),
            #[cfg(windows)]
            RawWindowHandle::Win32(handle) => handle.hwnd.get() as *mut c_void,
            _ => return None,
        };
        let name = filename(path)?;
        NonNull::new(unsafe { movie_open(parent, name.as_ptr()) }).map(Self)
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

    pub fn has_video(&self) -> bool {
        unsafe { movie_has_video(self.0.as_ptr()) }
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
        // The synchronous callback borrows the native buffer only for this copy.
        unsafe { *output.cast::<Vec<u8>>() = std::slice::from_raw_parts(bytes, size).to_vec() };
    }
    let name = filename(movie)?;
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

    fn storyboard_is_a_wide_png() {
        let movie = std::env::var_os("IEOROK_TEST_MOVIE").unwrap_or_else(|| {
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("tests/pattern.mp4")
                .into_os_string()
        });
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
#[cfg(all(test, windows))]
mod windows_playback {
    use super::*;
    use std::time::{Duration, Instant};

    #[link(name = "user32")]
    unsafe extern "system" {
        fn CreateWindowExW(
            ex: u32,
            class: *const u16,
            title: *const u16,
            style: u32,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            parent: *mut c_void,
            menu: *mut c_void,
            module: *mut c_void,
            param: *mut c_void,
        ) -> *mut c_void;
        fn DestroyWindow(window: *mut c_void) -> i32;
        fn PeekMessageW(m: *mut c_void, hwnd: *mut c_void, min: u32, max: u32, flags: u32) -> i32;
        fn DispatchMessageW(m: *const c_void) -> isize;
    }
    fn wait_for(ready: impl Fn() -> bool) {
        let start = Instant::now();
        while !ready() {
            assert!(
                start.elapsed() < Duration::from_secs(20),
                "Media Foundation timed out"
            );
            unsafe {
                let mut msg = [0usize; 12];
                while PeekMessageW(msg.as_mut_ptr().cast(), std::ptr::null_mut(), 0, 0, 1) != 0 {
                    DispatchMessageW(msg.as_ptr().cast());
                }
            }
            std::thread::sleep(Duration::from_millis(15));
        }
    }
    #[test]
    fn loads_and_seeks_local_mp4() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("테스트 영상.mp4");
        std::fs::copy("tests/pattern.mp4", &path).unwrap();
        let name = filename(&path).unwrap();
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        let null = std::ptr::null_mut();
        unsafe {
            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                std::ptr::null(),
                0,
                0,
                0,
                320,
                180,
                null,
                null,
                null,
                null,
            );
            assert!(!hwnd.is_null());
            let player =
                Player(NonNull::new(movie_open(hwnd, name.as_ptr())).expect("media engine"));
            movie_bounds(player.0.as_ptr(), 0., 0., 320., 180.);
            wait_for(|| player.duration() != 0);
            assert!((11500..12500).contains(&player.duration()));
            player.seek(4000);
            wait_for(|| player.position().abs_diff(4000) < 500);
            player.rate(1.);
            wait_for(|| player.position() > 4500);
            player.rate(0.);
            wait_for(|| !player.playing());
            drop(player);
            DestroyWindow(hwnd);
        }
    }
}
