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
