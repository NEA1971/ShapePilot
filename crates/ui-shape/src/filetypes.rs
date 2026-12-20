//! Files with ShapePilot: how this copy is installed, and registering the file types (.spdx,
//! .sptx, .spss; Visio files under "Open with") for the user. Linux: entries under
//! ~/.local/share (program entry, file types, icon). Windows: under HKCU\Software\Classes (the
//! setup registers them for all users itself).

use std::path::{Path, PathBuf};

/// Whether ShapePilot (not the CAD interface) opens `p`: drawings, templates, stencils, Visio and
/// draw.io files.
pub fn opens_here(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["spdx", "sptx", "spss", "vsdx", "vssx", "drawio", "dio", "xml"].iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// The desktop id and icon name.
pub const APP_ID: &str = "io.github.nea1971.ShapePilot";
/// The app icon written next to the file types.
#[cfg(target_os = "linux")]
const ICON_PNG: &[u8] = include_bytes!("../../../assets/app-icon/shapepilot-256.png");

/// The icon of a file type in the icon theme ("application/x-shapepilot-drawing" →
/// "application-x-shapepilot-drawing").
pub fn mime_icon(mime: &str) -> String {
    mime.replace('/', "-")
}

/// The file type icons for the icon theme (Linux): size, type and PNG.
#[cfg(target_os = "linux")]
macro_rules! type_icons {
    ($($size:literal),*) => {
        [$(
            ($size, "drawing", include_bytes!(concat!("../../../assets/app-icon/hicolor/", $size, "x", $size, "/mimetypes/application-x-shapepilot-drawing.png")).as_slice()),
            ($size, "template", include_bytes!(concat!("../../../assets/app-icon/hicolor/", $size, "x", $size, "/mimetypes/application-x-shapepilot-template.png")).as_slice()),
            ($size, "stencil", include_bytes!(concat!("../../../assets/app-icon/hicolor/", $size, "x", $size, "/mimetypes/application-x-shapepilot-stencil.png")).as_slice()),
        )*]
    };
}
#[cfg(target_os = "linux")]
const TYPE_ICONS: [(u32, &str, &[u8]); 21] = type_icons!(16, 24, 32, 48, 64, 128, 256);

/// Windows: the resource id of each own type's icon in shapepilot.exe (see apps/cadcraft/build.rs).
pub const WIN_ICON_IDS: [(&str, u32); 3] = [("spdx", 2), ("sptx", 3), ("spss", 4)];

/// ShapePilot's own file types: extension, Linux MIME type, Windows ProgID, German and English name.
pub const OWN_TYPES: [(&str, &str, &str, &str, &str); 3] = [
    ("spdx", "application/x-shapepilot-drawing", "ShapePilot.Drawing", "ShapePilot-Zeichnung", "ShapePilot drawing"),
    ("sptx", "application/x-shapepilot-template", "ShapePilot.Template", "ShapePilot-Vorlage", "ShapePilot template"),
    ("spss", "application/x-shapepilot-stencil", "ShapePilot.Stencil", "ShapePilot-Schablone", "ShapePilot stencil"),
];
/// Visio files: offered under "Open with", the default only when asked for (Linux).
pub const VISIO_TYPES: [(&str, &str, &str); 2] =
    [("vsdx", "application/vnd.ms-visio.drawing.main+xml", "ShapePilot.Visio"), ("vssx", "application/vnd.ms-visio.stencil.main+xml", "ShapePilot.VisioStencil")];

/// How this copy of ShapePilot runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Install {
    /// A Linux AppImage at this path.
    AppImage(PathBuf),
    /// Installed by the Windows setup.
    WinSetup,
    /// From the Windows portable ZIP.
    WinZip,
    /// Anything else (built from source, other packages).
    Other,
}

/// How this copy runs: an AppImage, or the PACKAGE file next to the program ("winsetup", "winzip").
pub fn install() -> Install {
    if let Some(p) = std::env::var_os("APPIMAGE").map(PathBuf::from).filter(|p| p.is_file()) {
        return Install::AppImage(p);
    }
    let marker = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("PACKAGE")));
    match marker.and_then(|m| std::fs::read_to_string(m).ok()).as_deref().map(str::trim) {
        Some("winsetup") => Install::WinSetup,
        Some("winzip") => Install::WinZip,
        _ => Install::Other,
    }
}

/// The program file that opens the files: the AppImage file itself, else this program.
pub fn program() -> Option<PathBuf> {
    match install() {
        Install::AppImage(p) => Some(p),
        _ => std::env::current_exe().ok(),
    }
}

/// Whether this system can register the file types from within ShapePilot (Linux, the portable
/// Windows copy; the Windows setup does it itself).
pub fn can_register() -> bool {
    cfg!(target_os = "linux") || (cfg!(windows) && install() != Install::WinSetup)
}

/// Whether ShapePilot asks at the first start.
pub fn ask_at_start() -> bool {
    match install() {
        Install::AppImage(_) | Install::WinZip => true,
        Install::WinSetup => false,
        Install::Other => false,
    }
}

// ---------------------------------------------------------------------------------------------
// Linux

/// ~/.local/share (or $XDG_DATA_HOME).
#[cfg(target_os = "linux")]
fn data_home() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
}

/// ~/.config (or $XDG_CONFIG_HOME).
#[cfg(target_os = "linux")]
fn config_home() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
}

/// The MIME description of the own file types.
pub fn mime_xml() -> String {
    let mut o = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<mime-info xmlns=\"http://www.freedesktop.org/standards/shared-mime-info\">\n");
    for (ext, mime, _, de, en) in OWN_TYPES {
        o.push_str(&format!(
            "  <mime-type type=\"{mime}\">\n    <comment>{en}</comment>\n    <comment xml:lang=\"de\">{de}</comment>\n    <icon name=\"{}\"/>\n    <glob pattern=\"*.{ext}\"/>\n  </mime-type>\n",
            mime_icon(mime)
        ));
    }
    o.push_str("</mime-info>\n");
    o
}

/// The program entry: starts `program` with the files.
pub fn desktop_entry(program: &Path) -> String {
    let mimes: Vec<&str> = OWN_TYPES.iter().map(|t| t.1).chain(VISIO_TYPES.iter().map(|t| t.1)).collect();
    // Exec quoting (Desktop Entry spec): the path in double quotes, with \ " ` $ escaped.
    let mut quoted = String::new();
    for c in program.to_string_lossy().chars() {
        if matches!(c, '\\' | '"' | '`' | '$') {
            quoted.push('\\');
        }
        quoted.push(c);
    }
    format!(
        "[Desktop Entry]\nType=Application\nName=ShapePilot\nGenericName=Drawing\nGenericName[de]=Zeichnen\nComment=Draw with shapes and CAD precision\nComment[de]=Zeichnen mit Shapes und CAD-Präzision\nExec=\"{quoted}\" %F\nIcon={APP_ID}\nTerminal=false\nStartupNotify=true\nStartupWMClass={APP_ID}\nCategories=Graphics;Engineering;VectorGraphics;\nMimeType={};\nKeywords=diagram;shapes;visio;drawing;\nX-ShapePilot-Program={}\n",
        mimes.join(";"),
        program.display()
    )
}

/// The program the registered entry starts, if ShapePilot's file types are registered.
#[cfg(target_os = "linux")]
pub fn registered_program() -> Option<PathBuf> {
    let text = std::fs::read_to_string(data_home()?.join("applications").join(format!("{APP_ID}.desktop"))).ok()?;
    text.lines().find_map(|l| l.strip_prefix("X-ShapePilot-Program=")).map(|p| PathBuf::from(p.trim()))
}

#[cfg(not(target_os = "linux"))]
pub fn registered_program() -> Option<PathBuf> {
    None
}

/// Register the file types for this user; `visio`: also make ShapePilot the default for Visio files.
#[cfg(target_os = "linux")]
pub fn register(visio: bool, _german: bool) -> Result<(), String> {
    let program = program().ok_or("?")?;
    let home = data_home().ok_or("no home folder")?;
    let write = |p: PathBuf, bytes: &[u8]| -> Result<(), String> {
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
        }
        std::fs::write(&p, bytes).map_err(|e| format!("{}: {e}", p.display()))
    };
    write(home.join("mime/packages").join(format!("{APP_ID}.xml")), mime_xml().as_bytes())?;
    write(home.join("applications").join(format!("{APP_ID}.desktop")), desktop_entry(&program).as_bytes())?;
    write(home.join("icons/hicolor/256x256/apps").join(format!("{APP_ID}.png")), ICON_PNG)?;
    for (size, kind, png) in TYPE_ICONS {
        write(home.join(format!("icons/hicolor/{size}x{size}/mimetypes/application-x-shapepilot-{kind}.png")), png)?;
    }
    refresh(&home);
    let desktop = format!("{APP_ID}.desktop");
    let mut args = vec!["default", desktop.as_str()];
    args.extend(OWN_TYPES.iter().map(|t| t.1));
    run("xdg-mime", &args);
    set_visio_default(visio);
    Ok(())
}

/// Make ShapePilot the default for Visio files, or take that back.
#[cfg(target_os = "linux")]
pub fn set_visio_default(on: bool) {
    let desktop = format!("{APP_ID}.desktop");
    let visio: Vec<&str> = VISIO_TYPES.iter().map(|t| t.1).collect();
    if on {
        let mut args = vec!["default", desktop.as_str()];
        args.extend(&visio);
        run("xdg-mime", &args);
    } else {
        forget_defaults(&visio);
    }
}

/// Take the registration away again.
#[cfg(target_os = "linux")]
pub fn unregister() -> Result<(), String> {
    let home = data_home().ok_or("no home folder")?;
    let icons = TYPE_ICONS.iter().map(|(size, kind, _)| home.join(format!("icons/hicolor/{size}x{size}/mimetypes/application-x-shapepilot-{kind}.png")));
    for p in [home.join("mime/packages").join(format!("{APP_ID}.xml")), home.join("applications").join(format!("{APP_ID}.desktop"))].into_iter().chain(icons) {
        match std::fs::remove_file(&p) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("{}: {e}", p.display())),
        }
    }
    let all: Vec<&str> = OWN_TYPES.iter().map(|t| t.1).chain(VISIO_TYPES.iter().map(|t| t.1)).collect();
    forget_defaults(&all);
    refresh(&home);
    Ok(())
}

/// Remove ShapePilot from the user's default applications for `mimes` (mimeapps.list).
#[cfg(target_os = "linux")]
fn forget_defaults(mimes: &[&str]) {
    let Some(path) = config_home().map(|c| c.join("mimeapps.list")) else { return };
    let Ok(text) = std::fs::read_to_string(&path) else { return };
    let desktop = format!("{APP_ID}.desktop");
    let out = without_app(&text, mimes, &desktop);
    if out != text {
        let _ = std::fs::write(&path, out);
    }
}

/// `text` (a mimeapps.list) without `desktop` for `mimes`; entries left empty go.
pub fn without_app(text: &str, mimes: &[&str], desktop: &str) -> String {
    let mut out = String::new();
    for line in text.lines() {
        if let Some((k, v)) = line.split_once('=')
            && mimes.contains(&k.trim())
        {
            let rest: Vec<&str> = v.split(';').map(str::trim).filter(|a| !a.is_empty() && *a != desktop).collect();
            if rest.is_empty() {
                continue;
            }
            out.push_str(&format!("{}={};\n", k.trim(), rest.join(";")));
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// Let the system read the new entries again.
#[cfg(target_os = "linux")]
fn refresh(home: &Path) {
    let (mime, apps, icons) = (home.join("mime"), home.join("applications"), home.join("icons/hicolor"));
    run("update-mime-database", &[mime.to_string_lossy().as_ref()]);
    run("update-desktop-database", &[apps.to_string_lossy().as_ref()]);
    run("gtk-update-icon-cache", &["-f", "-t", icons.to_string_lossy().as_ref()]);
}

/// Run a helper program; a missing one or a failure is not an error (the entries are written).
#[cfg(target_os = "linux")]
fn run(prog: &str, args: &[&str]) {
    let _ = std::process::Command::new(prog).args(args).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
}

// ---------------------------------------------------------------------------------------------
// Windows

/// The registry entries for this user (key, value name or "" for the default, data).
pub fn windows_entries(program: &Path, german: bool) -> Vec<(String, String, String)> {
    let exe = program.display().to_string();
    let mut v = Vec::new();
    let cls = "HKCU\\Software\\Classes";
    for (ext, _, progid, de, en) in OWN_TYPES {
        let name = if german { de } else { en };
        v.push((format!("{cls}\\.{ext}"), String::new(), progid.to_string()));
        v.push((format!("{cls}\\{progid}"), String::new(), name.to_string()));
        let icon = WIN_ICON_IDS.iter().find(|(e, _)| *e == ext).map_or(0, |(_, id)| -i64::from(*id));
        v.push((format!("{cls}\\{progid}\\DefaultIcon"), String::new(), format!("\"{exe}\",{icon}")));
        v.push((format!("{cls}\\{progid}\\shell\\open\\command"), String::new(), format!("\"{exe}\" \"%1\"")));
    }
    for (ext, _, progid) in VISIO_TYPES {
        let name = match (ext, german) {
            ("vsdx", true) => "Visio-Zeichnung (ShapePilot)",
            ("vsdx", false) => "Visio drawing (ShapePilot)",
            (_, true) => "Visio-Schablone (ShapePilot)",
            (_, false) => "Visio stencil (ShapePilot)",
        };
        v.push((format!("{cls}\\{progid}"), String::new(), name.to_string()));
        v.push((format!("{cls}\\{progid}\\DefaultIcon"), String::new(), format!("\"{exe}\",0")));
        v.push((format!("{cls}\\{progid}\\shell\\open\\command"), String::new(), format!("\"{exe}\" \"%1\"")));
        v.push((format!("{cls}\\.{ext}\\OpenWithProgids"), progid.to_string(), String::new()));
    }
    v
}

#[cfg(windows)]
fn reg(args: &[&str]) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let s = std::process::Command::new("reg").args(args).creation_flags(CREATE_NO_WINDOW).status().map_err(|e| format!("reg: {e}"))?;
    if s.success() { Ok(()) } else { Err(format!("reg {}: {s}", args.first().copied().unwrap_or(""))) }
}

#[cfg(windows)]
pub fn register(_visio: bool, german: bool) -> Result<(), String> {
    let program = program().ok_or("?")?;
    for (key, name, data) in windows_entries(&program, german) {
        if name.is_empty() {
            reg(&["add", &key, "/ve", "/d", &data, "/f"])?;
        } else {
            reg(&["add", &key, "/v", &name, "/t", "REG_NONE", "/f"])?;
        }
    }
    refresh_windows();
    Ok(())
}

#[cfg(windows)]
pub fn set_visio_default(_on: bool) {}

#[cfg(windows)]
pub fn unregister() -> Result<(), String> {
    let cls = "HKCU\\Software\\Classes";
    for (ext, _, progid, _, _) in OWN_TYPES {
        let _ = reg(&["delete", &format!("{cls}\\.{ext}"), "/f"]);
        let _ = reg(&["delete", &format!("{cls}\\{progid}"), "/f"]);
    }
    for (ext, _, progid) in VISIO_TYPES {
        let _ = reg(&["delete", &format!("{cls}\\{progid}"), "/f"]);
        let _ = reg(&["delete", &format!("{cls}\\.{ext}\\OpenWithProgids"), "/v", progid, "/f"]);
    }
    refresh_windows();
    Ok(())
}

/// Ask Explorer to show the new icons (best effort).
#[cfg(windows)]
fn refresh_windows() {
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new("ie4uinit.exe").arg("-show").creation_flags(0x0800_0000).status();
}

#[cfg(not(any(target_os = "linux", windows)))]
pub fn register(_visio: bool, _german: bool) -> Result<(), String> {
    Err("not on this system".into())
}

#[cfg(not(any(target_os = "linux", windows)))]
pub fn set_visio_default(_on: bool) {}

#[cfg(not(any(target_os = "linux", windows)))]
pub fn unregister() -> Result<(), String> {
    Ok(())
}

/// The registration is from before the file type icons (1.15.4).
#[cfg(target_os = "linux")]
fn icons_outdated() -> bool {
    registered_program().is_some() && data_home().is_some_and(|h| !h.join("icons/hicolor/48x48/mimetypes/application-x-shapepilot-drawing.png").is_file())
}

#[cfg(windows)]
fn icons_outdated() -> bool {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new("reg")
        .args(["query", "HKCU\\Software\\Classes\\ShapePilot.Drawing\\DefaultIcon", "/ve"])
        .creation_flags(0x0800_0000)
        .output();
    out.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains(",0"))
}

#[cfg(not(any(target_os = "linux", windows)))]
fn icons_outdated() -> bool {
    false
}

/// At start, when the types are registered for another program file (an updated AppImage): take
/// the registration over. True when it did.
pub fn follow_program(visio: bool, german: bool) -> bool {
    if icons_outdated() {
        return register(visio, german).is_ok();
    }
    let (Some(reg), Some(now)) = (registered_program(), program()) else { return false };
    if reg == now {
        return false;
    }
    register(visio, german).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_name_the_program_and_types() {
        let d = desktop_entry(Path::new("/home/a b/Shape\"Pilot.AppImage"));
        assert!(d.contains("Exec=\"/home/a b/Shape\\\"Pilot.AppImage\" %F"), "{d}");
        assert!(d.contains("application/x-shapepilot-stencil;") && d.contains("vnd.ms-visio.drawing.main+xml"));
        assert!(!d.contains("dxf") && !d.contains("dwg"));
        let m = mime_xml();
        assert!(m.contains("<glob pattern=\"*.spdx\"/>") && m.contains("<glob pattern=\"*.spss\"/>"));
        assert!(m.contains("<icon name=\"application-x-shapepilot-template\"/>"));
        let w = windows_entries(Path::new("C:\\Programme\\ShapePilot\\shapepilot.exe"), true);
        assert!(w.iter().any(|(k, _, d)| k.ends_with("\\.spdx") && d == "ShapePilot.Drawing"));
        assert!(w.iter().any(|(k, n, _)| k.ends_with("\\.vsdx\\OpenWithProgids") && n == "ShapePilot.Visio"));
        assert!(w.iter().any(|(k, _, d)| k.ends_with("ShapePilot.Stencil\\DefaultIcon") && d.ends_with("shapepilot.exe\",-4")));
        assert!(w.iter().any(|(k, _, d)| k.ends_with("ShapePilot.Drawing\\shell\\open\\command") && d == "\"C:\\Programme\\ShapePilot\\shapepilot.exe\" \"%1\""));
    }

    #[test]
    fn defaults_lose_only_shapepilot() {
        let text = "[Default Applications]\napplication/x-shapepilot-drawing=io.github.nea1971.ShapePilot.desktop;\napplication/vnd.ms-visio.drawing.main+xml=other.desktop;io.github.nea1971.ShapePilot.desktop;\ntext/plain=gedit.desktop;\n";
        let out = without_app(text, &["application/x-shapepilot-drawing", "application/vnd.ms-visio.drawing.main+xml"], "io.github.nea1971.ShapePilot.desktop");
        assert_eq!(out, "[Default Applications]\napplication/vnd.ms-visio.drawing.main+xml=other.desktop;\ntext/plain=gedit.desktop;\n");
    }
}
