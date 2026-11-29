//! The fontconfig file Tectonic needs on Windows.

use std::path::Path;
#[cfg(windows)]
use std::path::PathBuf;

/// Windows has no font system Tectonic knows, so it is pointed at the Windows and per-user font folders by one
/// small fontconfig file, written once. ponytail: a font put in a folder later isn't seen until the file goes.
#[cfg_attr(
    not(windows),
    allow(dead_code, reason = "Windows only; tested everywhere")
)]
pub(super) fn fontconfig_xml(system_root: &Path, local: Option<&Path>, cache: &Path) -> String {
    let xml = |p: &Path| {
        p.to_string_lossy()
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    let mut lines = vec![
        r#"<?xml version="1.0"?>"#.to_owned(),
        r#"<!DOCTYPE fontconfig SYSTEM "fonts.dtd">"#.to_owned(),
        "<fontconfig>".to_owned(),
        format!("  <dir>{}</dir>", xml(&system_root.join("Fonts"))),
    ];
    if let Some(local) = local {
        lines.push(format!(
            "  <dir>{}</dir>",
            xml(&local.join("Microsoft").join("Windows").join("Fonts"))
        ));
    }
    lines.push(format!("  <cachedir>{}</cachedir>", xml(cache)));
    lines.push("</fontconfig>".to_owned());
    lines.push(String::new());
    lines.join("\n")
}

#[cfg(windows)]
pub(super) fn tectonic_fontconfig(engines_dir: &Path) -> Option<PathBuf> {
    let file = engines_dir.join("fonts.conf");
    if !file.exists() {
        let root = std::env::var_os("SystemRoot")
            .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
        let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        let text = fontconfig_xml(
            &root,
            local.as_deref(),
            &engines_dir.join("fontconfig-cache"),
        );
        std::fs::create_dir_all(engines_dir).ok()?;
        std::fs::write(&file, text).ok()?;
    }
    Some(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fontconfig_names_the_windows_font_folders() {
        let xml = fontconfig_xml(
            Path::new("C:/Windows"),
            Some(Path::new("C:/Users/A&B/AppData/Local")),
            Path::new("C:/cache"),
        );
        assert!(
            xml.contains("<dir>C:/Windows/Fonts</dir>")
                || xml.contains(r"<dir>C:/Windows\Fonts</dir>")
        );
        assert!(xml.contains("A&amp;B"));
        assert!(xml.contains("<cachedir>C:/cache</cachedir>"));
    }
}
