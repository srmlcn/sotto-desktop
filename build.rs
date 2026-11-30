fn main() {
    // Fluent matches the platform look closely enough on all three desktops and
    // follows the system light/dark setting.
    let config = slint_build::CompilerConfiguration::new().with_style("fluent".into());
    slint_build::compile_with_config("ui/app.slint", config).expect("Slint UI failed to compile");
}
