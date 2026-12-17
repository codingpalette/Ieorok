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
