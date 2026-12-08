fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rerun-if-changed=src/engine/darwin_packet.c");
        cc::Build::new()
            .file("src/engine/darwin_packet.c")
            .compile("moth_packet_observation");
    }
}
