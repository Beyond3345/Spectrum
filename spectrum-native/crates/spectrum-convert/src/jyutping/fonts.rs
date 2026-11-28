//! The six CJK fonts Spectrum bundles (2.8's `data/fonts.json`), and the font line a CJK package gets.

use std::path::Path;

use super::preamble::CjkKind;
use super::slashed;

/// One of a font's files, with where to download it from and how to check it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FontFile {
    pub file: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    pub size: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BundledFont {
    pub id: &'static str,
    pub name: &'static str,
    pub name_zh: &'static str,
    /// `tc` (traditional) or `sc` (simplified)
    pub script: &'static str,
    /// `serif`, `sans` or `kai`
    pub style: &'static str,
    /// the licence file beside the fonts
    pub licence: &'static str,
    pub regular: FontFile,
    pub bold: Option<FontFile>,
}

/// The default font for each script, as a `cjkFont` value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DefaultFonts {
    pub tc: &'static str,
    pub sc: &'static str,
}

pub const DEFAULT_FONTS: DefaultFonts = DefaultFonts {
    tc: "bundled:noto-serif-tc",
    sc: "bundled:noto-serif-sc",
};

const fn file(file: &'static str, url: &'static str, sha256: &'static str, size: u64) -> FontFile {
    FontFile {
        file,
        url,
        sha256,
        size,
    }
}

macro_rules! noto {
    ($path:literal) => {
        concat!(
            "https://raw.githubusercontent.com/notofonts/noto-cjk",
            $path
        )
    };
}

pub const BUNDLED_FONTS: [BundledFont; 6] = [
    BundledFont {
        id: "noto-serif-tc",
        name: "Noto Serif TC",
        name_zh: "思源宋體",
        script: "tc",
        style: "serif",
        licence: "noto-cjk-OFL.txt",
        regular: file(
            "NotoSerifTC-Regular.otf",
            noto!("/Serif2.003/Serif/SubsetOTF/TC/NotoSerifTC-Regular.otf"),
            "63515eb0622d589a2f4062e8757c598b3da3bffd053f69abd181c210158ef10c",
            7_936_104,
        ),
        bold: Some(file(
            "NotoSerifTC-Bold.otf",
            noto!("/Serif2.003/Serif/SubsetOTF/TC/NotoSerifTC-Bold.otf"),
            "3ca2b3294ec84b795d0a45695e78e3612a44dce50f9fc776cd40206340a5768d",
            8_253_304,
        )),
    },
    BundledFont {
        id: "noto-serif-sc",
        name: "Noto Serif SC",
        name_zh: "思源宋体",
        script: "sc",
        style: "serif",
        licence: "noto-cjk-OFL.txt",
        regular: file(
            "NotoSerifSC-Regular.otf",
            noto!("/Serif2.003/Serif/SubsetOTF/SC/NotoSerifSC-Regular.otf"),
            "e8f396decc1f0963a016a989c3d8852e863d1350996f573860a80767c83a1cd3",
            11_625_800,
        ),
        bold: Some(file(
            "NotoSerifSC-Bold.otf",
            noto!("/Serif2.003/Serif/SubsetOTF/SC/NotoSerifSC-Bold.otf"),
            "24693d48bdb9152f0a06b02af625638a1097abd6de4010ebba027f6e82710527",
            12_094_336,
        )),
    },
    BundledFont {
        id: "noto-sans-tc",
        name: "Noto Sans TC",
        name_zh: "思源黑體",
        script: "tc",
        style: "sans",
        licence: "noto-cjk-OFL.txt",
        regular: file(
            "NotoSansTC-Regular.otf",
            noto!("/Sans2.004/Sans/SubsetOTF/TC/NotoSansTC-Regular.otf"),
            "5bab0cb3c1cf89dde07c4a95a4054b195afbcfe784d69d75c340780712237537",
            5_683_368,
        ),
        bold: Some(file(
            "NotoSansTC-Bold.otf",
            noto!("/Sans2.004/Sans/SubsetOTF/TC/NotoSansTC-Bold.otf"),
            "55420b259eb119bf5f2a0aadba10cf9d736c12d64ab93e78546d69ef5f43558b",
            5_839_972,
        )),
    },
    BundledFont {
        id: "noto-sans-sc",
        name: "Noto Sans SC",
        name_zh: "思源黑体",
        script: "sc",
        style: "sans",
        licence: "noto-cjk-OFL.txt",
        regular: file(
            "NotoSansSC-Regular.otf",
            noto!("/Sans2.004/Sans/SubsetOTF/SC/NotoSansSC-Regular.otf"),
            "faa6c9df652116dde789d351359f3d7e5d2285a2b2a1f04a2d7244df706d5ea9",
            8_331_336,
        ),
        bold: Some(file(
            "NotoSansSC-Bold.otf",
            noto!("/Sans2.004/Sans/SubsetOTF/SC/NotoSansSC-Bold.otf"),
            "c6cb5a93abaa9edc8ee7463b7ebb7f42d618d40e6ed2f7a5371c97b0b64767c0",
            8_543_168,
        )),
    },
    BundledFont {
        id: "lxgw-wenkai-tc",
        name: "LXGW WenKai TC",
        name_zh: "霞鶩文楷 TC",
        script: "tc",
        style: "kai",
        licence: "lxgw-wenkai-tc-OFL.txt",
        regular: file(
            "LXGWWenKaiTC-Regular.ttf",
            "https://github.com/lxgw/LxgwWenkaiTC/releases/download/v1.530/LXGWWenKaiTC-Regular.ttf",
            "6662480a3f95b4a90c80b189c679617a48adce3a505118a6af63ce5a482b83fa",
            15_341_148,
        ),
        bold: None,
    },
    BundledFont {
        id: "lxgw-wenkai-sc",
        name: "LXGW WenKai",
        name_zh: "霞鹜文楷",
        script: "sc",
        style: "kai",
        licence: "lxgw-wenkai-OFL.txt",
        regular: file(
            "LXGWWenKai-Regular.ttf",
            "https://github.com/lxgw/LxgwWenKai/releases/download/v1.530/LXGWWenKai-Regular.ttf",
            "2d73eea94ad808999d90c0000c239a84a33b09d4bc6ab6c5b8bbf1eda8a7fc8b",
            25_928_940,
        ),
        bold: None,
    },
];

/// The bundled fonts whose regular file is in `fonts_dir`, as the settings list them.
pub fn bundled_fonts(fonts_dir: &Path) -> Vec<&'static BundledFont> {
    BUNDLED_FONTS
        .iter()
        .filter(|f| fonts_dir.join(f.regular.file).exists())
        .collect()
}

/// The font's line for a CJK package: `\setmainjfont` for luatexja(-fontspec), `\setCJKmainfont` otherwise. A
/// bundled font (`''` is the traditional default) by its file names, found on the font search path a compile sets,
/// with `Path=` when `dir` is given and TeX can read it; any other font by its family name.
pub fn font_line(cjk_font: &str, kind: CjkKind, dir: Option<&Path>) -> String {
    let command = match kind {
        CjkKind::LuatexjaFontspec | CjkKind::Luatexja => "\\setmainjfont",
        CjkKind::Ctex | CjkKind::XeCjk => "\\setCJKmainfont",
    };
    let wanted = if cjk_font.is_empty() {
        DEFAULT_FONTS.tc
    } else {
        cjk_font
    };
    let Some(font) = BUNDLED_FONTS
        .iter()
        .find(|f| wanted.strip_prefix("bundled:") == Some(f.id))
    else {
        return format!("{command}{{{cjk_font}}}");
    };
    let mut features = Vec::new();
    if let Some(dir) = dir
        .and_then(slashed)
        .filter(|d| !d.contains(['\\', '{', '}', '%', '#', '~', '^', '$', '&']))
    {
        let sep = if dir.ends_with('/') { "" } else { "/" };
        features.push(format!("Path={{{dir}{sep}}}"));
    }
    if let Some(bold) = font.bold {
        features.push(format!("BoldFont={}", bold.file));
    }
    let regular = font.regular.file;
    if features.is_empty() {
        format!("{command}{{{regular}}}")
    } else {
        format!("{command}{{{regular}}}[{}]", features.join(","))
    }
}
