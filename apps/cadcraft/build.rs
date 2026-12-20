//! Windows only: embed the app icon and version info into `cadcraft.exe`. Elsewhere a no-op.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../assets/app-icon/shapepilot.ico");
    println!("cargo:rerun-if-changed=../../assets/file-icons");
    println!("cargo:rerun-if-env-changed=CADCRAFT_REQUIRE_WINRES");
    println!("cargo:rerun-if-env-changed=CADCRAFT_BUILD_SHA");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    if std::path::Path::new("../../assets/app-icon/shapepilot.ico").exists() {
        res.set_icon("../../assets/app-icon/shapepilot.ico");
    }
    // File type icons (1.15.4): the registry points to them as "shapepilot.exe",-2 / -3 / -4
    // (crates/ui-shape/src/filetypes.rs, packaging/windows/shapepilot.iss).
    for (file, id) in [("drawing", "2"), ("template", "3"), ("stencil", "4")] {
        let p = format!("../../assets/file-icons/shapepilot-{file}.ico");
        if std::path::Path::new(&p).exists() {
            res.set_icon_with_id(&p, id);
        }
    }
    res.set("ProductName", "ShapePilot")
        .set("FileDescription", "ShapePilot - shapes with CAD precision")
        .set("CompanyName", "NEA1971")
        .set("LegalCopyright", "ShapePilot (c) 2026 NEA1971. Based on CADCraft, (c) 2026 ArtCraft Team and the CADCraft contributors. MIT OR Apache-2.0.")
        .set("OriginalFilename", "shapepilot.exe")
        .set("InternalName", "shapepilot");
    if let Err(e) = res.compile() {
        if std::env::var_os("CADCRAFT_REQUIRE_WINRES").is_some() {
            eprintln!("embedding Windows resources failed: {e}");
            std::process::exit(1);
        }
        println!("cargo:warning=cadcraft.exe built without icon/version resources: {e}");
    }
}
