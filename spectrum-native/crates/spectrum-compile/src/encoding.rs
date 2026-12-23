//! Text files from before UTF-8 (older theses, journal templates, reference managers' exports): read in the
//! encoding they are in and written back in it.

use std::borrow::Cow;

use encoding_rs::{BIG5, Encoding, GB18030, WINDOWS_1252};

/// A file's encoding when it isn't UTF-8.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OldEncoding(&'static Encoding);

impl OldEncoding {
    /// Its name for the user ("Big5", "windows-1252").
    pub fn name(self) -> &'static str {
        self.0.name()
    }

    /// Reads a text file's bytes: UTF-8 (with no encoding), or else in `known`, the encoding the file names
    /// (`\usepackage[latin1]{inputenc}`) or the likeliest one. Only an encoding that gives the same bytes back is
    /// taken, so what isn't edited is never changed. `None`: not text. Text in ASCII alone stays in `known`.
    pub fn read(bytes: Vec<u8>, known: Option<Self>) -> Option<(String, Option<Self>)> {
        if bytes.contains(&0) {
            return None;
        }
        let bytes = match String::from_utf8(bytes) {
            Ok(text) => {
                let known = known.filter(|_| text.is_ascii());
                return Some((text, known));
            }
            Err(err) => err.into_bytes(),
        };
        let likely: &[&'static Encoding] = if in_pairs(&bytes) && simplified(&bytes) {
            &[GB18030, BIG5, WINDOWS_1252]
        } else if in_pairs(&bytes) {
            &[BIG5, GB18030, WINDOWS_1252]
        } else {
            &[WINDOWS_1252]
        };
        known
            .map(|k| k.0)
            .into_iter()
            .chain(named(&bytes))
            .chain(likely.iter().copied())
            .find_map(|encoding| {
                let text = encoding.decode_without_bom_handling_and_without_replacement(&bytes)?;
                let (back, _, lost) = encoding.encode(&text);
                (!lost && *back == *bytes).then(|| (text.into_owned(), Some(Self(encoding))))
            })
    }

    /// `text` as the file's bytes. With a character the encoding hasn't, the whole file is UTF-8 (`true`).
    pub fn write(encoding: Option<Self>, text: &str) -> (Cow<'_, [u8]>, bool) {
        let utf_8 = Cow::Borrowed(text.as_bytes());
        let Some(Self(encoding)) = encoding else {
            return (utf_8, false);
        };
        match encoding.encode(text) {
            (bytes, _, false) => (bytes, false),
            _ => (utf_8, true),
        }
    }
}

/// Bytes in the encoding a web page or its server names (`gb2312`, `Big5`), read as a browser reads them. `None`:
/// no encoding of that name.
pub fn decode_named(bytes: &[u8], label: &str) -> Option<String> {
    let encoding = Encoding::for_label(label.as_bytes())?;
    Some(encoding.decode(bytes).0.into_owned())
}

/// The encoding the file's preamble names.
fn named(bytes: &[u8]) -> Option<&'static Encoding> {
    static INPUTENC: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        crate::regex(
            r"(?m)^[^%\n]*\\(?:usepackage\s*\[([\w-]+)\]\s*\{inputenc\}|inputencoding\s*\{([\w-]+)\})",
        )
    });
    let top = String::from_utf8_lossy(&bytes[..bytes.len().min(16_384)]);
    let found = INPUTENC.captures(&top)?;
    let name = found.get(1).or_else(|| found.get(2))?.as_str();
    // TeX's own names for two of them
    let name = match name {
        "ansinew" => "windows-1252",
        "applemac" => "macintosh",
        name => name,
    };
    Encoding::for_label(name.as_bytes()).filter(|e| *e != encoding_rs::UTF_8)
}

/// Whether most letters outside ASCII stand in pairs and longer runs, as Chinese, Japanese and Korean do; an
/// accented letter stands between plain ones.
fn in_pairs(bytes: &[u8]) -> bool {
    let (mut alone, mut together) = (0_usize, 0_usize);
    for run in bytes.split(u8::is_ascii).filter(|run| !run.is_empty()) {
        if run.len() == 1 {
            alone += 1;
        } else {
            together += run.len();
        }
    }
    together > alone * 2
}

/// Whether Chinese bytes read better as GB than as Big5: most bytes are characters in both, so by how many are
/// among the everyday ones, which each encoding keeps in a block of its own.
fn simplified(bytes: &[u8]) -> bool {
    let (mut gb, mut big5) = (0_usize, 0_usize);
    let mut rest = bytes;
    while let [lead, after @ ..] = rest {
        rest = after;
        if let (false, [trail, after @ ..]) = (lead.is_ascii(), after) {
            rest = after;
            gb += usize::from((0xb0..=0xd7).contains(lead) && *trail >= 0xa1);
            big5 += usize::from((0xa4..=0xc6).contains(lead));
        }
    }
    gb > big5
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(bytes: &[u8]) -> Option<(String, Option<&'static str>)> {
        OldEncoding::read(bytes.to_vec(), None).map(|(text, e)| (text, e.map(OldEncoding::name)))
    }

    #[test]
    fn old_files_are_read_in_their_encoding_and_come_back_the_same() {
        let cases: [(&[u8], &str, Option<&str>); 6] = [
            ("Café 中文".as_bytes(), "Café 中文", None),
            (b"Caf\xe9 na\xefve", "Café naïve", Some("windows-1252")),
            (
                b"\xa4\xa4\xa4\xe5 and \xa4\xe5\xa5\xf3",
                "中文 and 文件",
                Some("Big5"),
            ),
            (
                b"\xd6\xd0\xce\xc4\xa3\xac\xce\xc4\xbc\xfe",
                "中文，文件",
                Some("gb18030"),
            ),
            (
                b"\\usepackage[latin2]{inputenc}\n\xb1",
                "\\usepackage[latin2]{inputenc}\n\u{105}",
                Some("ISO-8859-2"),
            ),
            (
                b"\\usepackage[applemac]{inputenc}\nCaf\x8e",
                "\\usepackage[applemac]{inputenc}\nCafé",
                Some("macintosh"),
            ),
        ];
        for (bytes, text, name) in cases {
            assert_eq!(read(bytes), Some((text.to_owned(), name)));
            let (found, encoding) = OldEncoding::read(bytes.to_vec(), None).unwrap();
            assert_eq!(OldEncoding::write(encoding, &found), (bytes.into(), false));
        }
        assert_eq!(read(b"\xe9\0"), None, "not text");
    }

    #[test]
    fn a_character_the_encoding_hasnt_makes_the_file_utf_8() {
        let (_, latin) = OldEncoding::read(b"\xe9".to_vec(), None).unwrap();
        assert!(latin.is_some());
        assert_eq!(
            OldEncoding::write(latin, "é中"),
            ("é中".as_bytes().into(), true)
        );
        // plain letters say nothing of an encoding: the one it had stays
        assert_eq!(
            OldEncoding::read(b"e".to_vec(), latin),
            Some(("e".into(), latin))
        );
        let now = OldEncoding::read("é中".as_bytes().to_vec(), latin);
        assert_eq!(now, Some(("é中".into(), None)));
    }
}
