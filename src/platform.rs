use std::path::PathBuf;

#[cfg(target_os = "macos")]
pub fn data_dir() -> PathBuf {
    std::env::home_dir()
        .expect("Home directory")
        .join("Library/Application Support/Ieorok")
}

#[cfg(windows)]
pub fn data_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|d| d.is_absolute())
        .or_else(|| std::env::home_dir().map(|d| d.join("AppData/Local")))
        .expect("Windows user folder")
        .join("Ieorok")
}

#[test]
fn storage_is_per_user() {
    let path = data_dir();
    assert!(path.is_absolute() && path.ends_with("Ieorok"));
}

pub const VIDEO: bool = true;
pub const AI: bool = true;

pub fn shortcut(mac: &'static str, win: &'static str) -> &'static str {
    if cfg!(windows) { win } else { mac }
}

#[cfg(windows)]
pub fn command(path: &std::path::Path) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    let mut command = std::process::Command::new(path);
    command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    command
}
#[cfg(windows)]
pub fn executable(name: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?)
        .filter(|d| d.is_absolute())
        .map(|d| d.join(name))
        .find(|p| p.is_file())
}
pub fn curl() -> std::process::Command {
    #[cfg(unix)]
    {
        std::process::Command::new("/usr/bin/curl")
    }
    #[cfg(windows)]
    {
        let dir = std::env::var_os("SystemRoot")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        command(&dir.join("System32/curl.exe"))
    }
}
