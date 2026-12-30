#[allow(dead_code)] // the app reads what is only written here
#[path = "../crates/batriq-core/src/pack.rs"]
mod pack;

/// The skills, the extension and the licences go into the program, so that they are there wherever its file is put.
fn came_with() -> std::io::Result<()> {
    let top = std::path::Path::new("..");
    let mut all = pack::inside(&top.join("seed"), "seed/")?;
    let extension = top.join("extension/dist");
    if extension.exists() {
        all.extend(pack::inside(&extension, "extension/")?);
    }
    all.push(("THIRD_PARTY_LICENSES.md".into(), top.join("THIRD_PARTY_LICENSES.md")));
    for d in [
        "../seed",
        "../extension/dist",
        "../THIRD_PARTY_LICENSES.md",
        "../crates/batriq-core/src/pack.rs",
        "../assets/app.ico",
    ] {
        println!("cargo::rerun-if-changed={d}");
    }
    let out = std::env::var("OUT_DIR").map_err(std::io::Error::other)?;
    std::fs::write(std::path::Path::new(&out).join("came-with"), pack::pack(&all)?)
}
fn main() {
    came_with().unwrap();
    let config = slint_build::CompilerConfiguration::new()
        .with_bundled_translations("lang")
        .with_default_translation_context(slint_build::DefaultTranslationContext::None)
        .with_style("cupertino".into());
    slint_build::compile_with_config("ui/app.slint", config).unwrap();
    let mut r = winresource::WindowsResource::new();
    r.set_icon("../assets/app.ico").set("ProductName", "Batriq").set("FileDescription", "Batriq");
    r.compile().unwrap();
}
