fn main() {
    // Fluent matches the platform look closely enough on all three desktops and
    // follows the system light/dark setting.
    let config = slint_build::CompilerConfiguration::new().with_style("fluent".into());
    slint_build::compile_with_config("ui/app.slint", config).expect("Slint UI failed to compile");

    // Release builds get their version from the tag (see scripts/release-version.sh).
    println!("cargo:rerun-if-env-changed=SOTTO_VERSION");

    #[cfg(windows)]
    windows_resources();
}

/// Gives the .exe its icon and a version that Explorer shows under Properties.
#[cfg(windows)]
fn windows_resources() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let version = std::env::var("SOTTO_VERSION").unwrap_or_else(|_| "0.0.0.0".into());
    // FILEVERSION holds four 16-bit numbers, so the full four-part version fits.
    let packed = version
        .split('.')
        .map(|p| p.parse::<u64>().unwrap_or(0).min(0xffff))
        .chain(std::iter::repeat(0))
        .take(4)
        .fold(0u64, |acc, p| (acc << 16) | p);
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/icons/icon.ico")
        .set("ProductName", "Sotto")
        .set("FileDescription", "Sotto")
        .set("ProductVersion", &version)
        .set("FileVersion", &version)
        .set_version_info(winresource::VersionInfo::FILEVERSION, packed)
        .set_version_info(winresource::VersionInfo::PRODUCTVERSION, packed);
    res.compile().expect("failed to embed Windows resources");
}
