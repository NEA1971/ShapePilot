//! Windows only: embed the app icon and version info into `cadcraft.exe`. Elsewhere a no-op.
//!
//! The build channel comes from `CADCRAFT_BUILD_CHANNEL`: `nightly-v1` compiles a Nightly build
//! with its own icon and version, `stable`/unset is the stable build, and anything else is refused
//! rather than silently producing a stable binary with a nightly name.

#[path = "src/build_channel.rs"]
mod build_channel;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../assets/app-icon/shapepilot.ico");
    println!("cargo:rerun-if-changed=../../assets/file-icons");
    println!("cargo:rerun-if-changed=src/build_channel.rs");
    println!("cargo:rerun-if-env-changed=CADCRAFT_REQUIRE_WINRES");
    println!("cargo:rerun-if-env-changed=CADCRAFT_BUILD_SHA");
    println!("cargo:rerun-if-env-changed=CADCRAFT_BUILD_CHANNEL");
    println!("cargo:rerun-if-env-changed=CADCRAFT_VERSION");
    println!("cargo:rerun-if-env-changed=CADCRAFT_BUILD_LABEL");
    println!("cargo:rustc-check-cfg=cfg(cadcraft_nightly_v1)");
    let nightly = match std::env::var("CADCRAFT_BUILD_CHANNEL").as_deref() {
        Ok("nightly-v1") => {
            println!("cargo:rustc-cfg=cadcraft_nightly_v1");
            true
        }
        // An empty value (an unset CI input) means the default stable build.
        Ok("stable" | "") | Err(std::env::VarError::NotPresent) => false,
        _ => {
            eprintln!("unsupported CADCRAFT_BUILD_CHANNEL (expected stable or nightly-v1)");
            std::process::exit(1);
        }
    };
    // The version the build reports: the prepared feed identity for a nightly (refused when it is
    // missing or is not a nightly identity), the crate version otherwise, followed by
    // `+<label>` when a downstream build sets CADCRAFT_BUILD_LABEL.
    let crate_version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let feed_identity = std::env::var("CADCRAFT_VERSION").ok();
    let label = std::env::var("CADCRAFT_BUILD_LABEL").ok();
    let built_version = match build_channel::built_version(nightly, &crate_version, feed_identity.as_deref(), label.as_deref()) {
        Ok(version) => version,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(1);
        }
    };
    println!("cargo:rustc-env=CADCRAFT_BUILT_VERSION={built_version}");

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
