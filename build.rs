fn main() {
    println!("cargo:rerun-if-changed=src/player.m");
    cc::Build::new()
        .file("src/player.m")
        .flag("-fobjc-arc")
        .compile("player");
    for framework in ["AppKit", "AVFoundation", "CoreMedia", "QuartzCore"] {
        println!("cargo:rustc-link-lib=framework={framework}");
    }
}
