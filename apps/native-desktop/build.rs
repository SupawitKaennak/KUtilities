fn main() {
    println!("cargo:rerun-if-changed=native.rc");
    println!("cargo:rerun-if-changed=native.manifest");
    println!("cargo:rerun-if-changed=../desktop/src-tauri/icons/icon.ico");
    println!("cargo:rerun-if-changed=../desktop/src-tauri/icons/icon.png");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("native.rc", embed_resource::NONE)
            .manifest_optional()
            .expect("failed to embed KUtilities icon");
    }
}
