fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rerun-if-changed=src/macos");
        cc::Build::new()
            .std("c11")
            .define("_DARWIN_C_SOURCE", None)
            .file("src/macos/handoff.c")
            .file("src/macos/open_utun.c")
            .file("src/macos/protected.c")
            .compile("moth_utun");
    }
}
