fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=assets/mist-deck.rc");
        println!("cargo:rerun-if-changed=assets/app-icon.ico");
        embed_resource::compile(
            "assets/mist-deck.rc",
            embed_resource::ParamsIncludeDirs(["assets"]),
        )
        .manifest_optional()
        .unwrap();
    }
}
