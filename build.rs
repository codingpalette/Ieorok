fn main() {
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap();
    match os.as_str() {
        "macos" => build_mac(),
        "windows" => build_windows(),
        _ => panic!("Ieorok supports macOS and Windows"),
    }
}

fn build_mac() {
    println!("cargo:rerun-if-changed=src/player.m");
    cc::Build::new()
        .file("src/player.m")
        .flag("-fobjc-arc")
        .compile("player");
    println!("cargo:rerun-if-env-changed=IEOROK_SPARKLE_DIR");
    println!("cargo:rerun-if-changed=src/updates.m");
    let mut updates = cc::Build::new();
    updates
        .file("src/updates.m")
        .flag("-fobjc-arc")
        .flag("-fblocks");
    if let Ok(dir) = std::env::var("IEOROK_SPARKLE_DIR") {
        updates
            .flag(format!("-F{dir}"))
            .define("IEOROK_SPARKLE", "1");
        println!("cargo:rustc-link-search=framework={dir}");
        println!("cargo:rustc-link-lib=framework=Sparkle");
        println!("cargo:rustc-link-arg-bin=ieorok=-Wl,-rpath,@executable_path/../Frameworks");
    }
    updates.compile("updates");
    for framework in [
        "AppKit",
        "AVFoundation",
        "CoreMedia",
        "QuartzCore",
        "CoreGraphics",
    ] {
        println!("cargo:rustc-link-lib=framework={framework}");
    }
}

fn build_windows() {
    windows_resources();
    println!("cargo:rerun-if-changed=src/windows/media.cpp");
    cc::Build::new()
        .cpp(true)
        .file("src/windows/media.cpp")
        .flag("/std:c++17")
        .flag("/EHsc")
        .define("_WIN32_WINNT", "0x0A00")
        .compile("media");
    for lib in [
        "mfplat",
        "mfreadwrite",
        "mfuuid",
        "ole32",
        "oleaut32",
        "shlwapi",
        "user32",
        "gdiplus",
        "gdi32",
        "uuid",
        "delayimp",
    ] {
        println!("cargo:rustc-link-lib={lib}");
    }
    for dll in ["mfplat", "mfreadwrite"] {
        println!("cargo:rustc-link-arg=/DELAYLOAD:{dll}.dll");
    }
}

fn windows_resources() {
    use std::{env, fs, path::PathBuf, process::Command};
    println!("cargo:rerun-if-changed=src/windows/ieorok.ico");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let version = env!("CARGO_PKG_VERSION");
    let numbers = version.replace('.', ",");
    let res = out.join("ieorok.res");
    let source = out.join("ieorok.rc");
    fs::write(
        &source,
        format!(
            r#"
1 ICON "src/windows/ieorok.ico"
1 VERSIONINFO
FILEVERSION {numbers},0
PRODUCTVERSION {numbers},0
FILEOS 0x40004
FILETYPE 1
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904B0"
  BEGIN
    VALUE "FileDescription", "Ieorok"
    VALUE "FileVersion", "{version}"
    VALUE "ProductName", "Ieorok"
    VALUE "ProductVersion", "{version}"
    VALUE "OriginalFilename", "Ieorok.exe"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
    VALUE "Translation", 0x0409, 1200
 END
END
"#
        ),
    )
    .unwrap();
    let kits = env::var_os("ProgramFiles(x86)")
        .map(PathBuf::from)
        .and_then(|base| fs::read_dir(base.join("Windows Kits/10/bin")).ok());
    let tool = kits
        .into_iter()
        .flatten()
        .flatten()
        .map(|d| d.path().join("x64/rc.exe"))
        .filter(|path| path.is_file())
        .max()
        .unwrap_or_else(|| "rc.exe".into());
    let status = Command::new(tool)
        .args(["/nologo", "/fo"])
        .arg(&res)
        .arg(source)
        .status()
        .expect("Windows SDK resource compiler");
    assert!(
        status.success(),
        "building Windows icon and version resources"
    );
    println!("cargo:rustc-link-arg-bin=ieorok={}", res.display());
}
