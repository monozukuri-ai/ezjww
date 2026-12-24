fn main() {
    println!("cargo:rerun-if-changed=Cargo.toml");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        // winresource takes ProductName and both versions from Cargo.
        winresource::WindowsResource::new()
            .set("OriginalFilename", "_core.pyd")
            .set_version_info(winresource::VersionInfo::FILETYPE, 2) // VFT_DLL
            .compile()
            .expect("could not embed Windows version information in ezjww._core");
    }
}
