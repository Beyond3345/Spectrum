//! Two PDFs of pdfTeX's, compared, as 2.8's `pdfObjects` and `samePages`.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Read;

use regex::bytes::Regex;

/// Patterns over a PDF's bytes; each is compiled by the tests.
#[allow(
    clippy::expect_used,
    reason = "constant patterns, each compiled by the tests"
)]
fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a constant pattern in pages.rs")
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

fn number(bytes: &[u8]) -> Option<usize> {
    std::str::from_utf8(bytes).ok()?.parse().ok()
}

/// A PDF's objects by number, each as bytes two builds of the same pages share: streams unpacked, objects kept in
/// object streams listed on their own, lengths, dates and the file's ID left out, and each font named by the
/// object that holds it (pdfTeX numbers fonts in the order they were loaded, which a format changes). In a page's
/// own stream the colour operators that set black before any other colour is set are left out: pdfTeX writes one
/// at the top of every page once a colour package has run in that pass. `None` when it can't be read that way.
fn pdf_objects(pdf: &[u8]) -> Option<BTreeMap<String, Vec<u8>>> {
    let mut objects: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    // the streams that are drawing (a page's, a form's), and those that are an image's, a font's or the metadata's
    let mut drawn = HashSet::new();
    let mut raw = HashSet::new();
    let length_re = re(r"(?-u)/Length\s+(\d+)");
    for c in re(r"(?s-u)(?:^|\n)(\d+) 0 obj\n(.*?)\nendobj").captures_iter(pdf) {
        let (id, body) = (String::from_utf8_lossy(&c[1]).into_owned(), &c[2]);
        let at = find(body, b"stream\n");
        let Some(at) = at.filter(|&at| re(r"(?-u)>>\s*$").is_match(&body[..at])) else {
            objects.insert(id, body.to_vec());
            continue;
        };
        let dict = &body[..at];
        if re(r"(?-u)/Type\s*/XRef\b").is_match(dict) {
            continue;
        }
        // by its stated length: the bytes may end in a line break of their own
        let length = number(&length_re.captures(dict)?[1])?;
        let start = at + 7;
        let mut content = body[start.min(body.len())..(start + length).min(body.len())].to_vec();
        if re(r"(?-u)/Filter\s*/FlateDecode\b").is_match(dict) {
            let mut out = Vec::new();
            flate2::read::ZlibDecoder::new(content.as_slice())
                .read_to_end(&mut out)
                .ok()?;
            content = out;
        }
        if re(r"(?-u)/Type\s*/ObjStm\b").is_match(dict) {
            let first = number(&re(r"(?-u)/First\s+(\d+)").captures(dict)?[1])?;
            let head = String::from_utf8_lossy(content.get(..first)?).into_owned();
            let index: Vec<usize> = head
                .split_whitespace()
                .map(str::parse)
                .collect::<Result<_, _>>()
                .ok()?;
            if index.len() % 2 == 1 {
                return None;
            }
            for (i, pair) in index.chunks(2).enumerate() {
                let from = (first + pair[1]).min(content.len());
                let to = index
                    .get(2 * i + 3)
                    .map_or(content.len(), |next| (first + next).min(content.len()));
                let inner = content.get(from..to.max(from)).unwrap_or_default();
                objects.insert(pair[0].to_string(), inner.trim_ascii().to_vec());
            }
            continue;
        }
        if re(r"(?-u)/Subtype\s*/Image\b|/Length1\b|/Type\s*/Metadata\b").is_match(dict) {
            raw.insert(id.clone());
        } else {
            drawn.insert(id.clone());
        }
        // the first length, with the space after it
        let mut text = re(r"(?-u)/Length\s+\d+\s*")
            .replace(dict, &b""[..])
            .into_owned();
        text.push(b'\n');
        text.extend_from_slice(&content);
        objects.insert(id, text);
    }
    if objects.is_empty() {
        return None;
    }
    // /F44 30 0 R in a page's or a form's font list
    let mut fonts: HashMap<Vec<u8>, Vec<u8>> = HashMap::new();
    let font_list = re(r"(?-u)/Font\s*<<([^>]*)>>");
    let font_entry = re(r"(?-u)/(F\d+)\s+(\d+)\s+0\s+R");
    for body in objects.values() {
        for list in font_list.captures_iter(body) {
            for entry in font_entry.captures_iter(&list[1]) {
                fonts.insert(entry[1].to_vec(), entry[2].to_vec());
            }
        }
    }
    let dates = re(r"(?-u)/(?:CreationDate|ModDate)\s*\(D:[^)]*\)");
    for (id, body) in &mut objects {
        // bytes are compared as they are (a font's may hold anything that looks like a name)
        if raw.contains(id) {
            continue;
        }
        let mut out = dates
            .replace_all(&named(body, &fonts), &b""[..])
            .into_owned();
        if drawn.contains(id) {
            drop_leading_black(&mut out);
        }
        *body = out;
    }
    Some(objects)
}

/// Each `/F12` (not followed by a word character or a dot) as `/F@<object>` when the font lists name it.
fn named(body: &[u8], fonts: &HashMap<Vec<u8>, Vec<u8>>) -> Vec<u8> {
    let mut out = Vec::with_capacity(body.len());
    let mut last = 0;
    for c in re(r"(?-u)/(F\d+)").captures_iter(body) {
        let (whole, name) = (c.get(0).map_or(0..0, |m| m.range()), &c[1]);
        let next = body.get(whole.end);
        let word = next.is_some_and(|&b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.');
        if let (false, Some(object)) = (word, fonts.get(name)) {
            out.extend_from_slice(&body[last..whole.start]);
            out.extend_from_slice(b"/F@");
            out.extend_from_slice(object);
            last = whole.end;
        }
    }
    out.extend_from_slice(&body[last..]);
    out
}

/// Each `0 g 0 G` set before any other colour is, a page starting black as it does.
fn drop_leading_black(out: &mut Vec<u8>) {
    const BLACK: &[u8] = b"0 g 0 G";
    // an operator that sets a colour: g G rg RG k K, and the colour spaces' own, then a space, [, / or the end
    let colour = re(
        r"(?-u)(?:^|[\s\]>])((?:[\d.]+\s+)(?:g|G)|(?:[\d.]+\s+){3}(?:rg|RG)|(?:[\d.]+\s+){4}(?:k|K)|/\S+\s+(?:cs|CS)|(?:[\d.]+\s+)*(?:sc|SC|scn|SCN))(?:[\s\[/]|$)",
    );
    while let Some(start) = colour
        .captures(out)
        .and_then(|c| c.get(1))
        .map(|m| m.start())
    {
        let rest = &out[start..];
        if !(rest.starts_with(BLACK) && rest.get(BLACK.len()).is_some_and(u8::is_ascii_whitespace))
        {
            break;
        }
        let mut end = start + BLACK.len();
        if out.get(end) == Some(&b'\n') {
            end += 1;
        }
        out.drain(start..end);
    }
}

/// Two PDFs hold the same pages: every object the same once read as [`pdf_objects`] reads them.
pub(super) fn same_pages(a: &[u8], b: &[u8]) -> bool {
    match (pdf_objects(a), pdf_objects(b)) {
        (Some(one), Some(two)) => one == two,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn deflate(bytes: &[u8]) -> Vec<u8> {
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        z.write_all(bytes).unwrap();
        z.finish().unwrap()
    }

    fn pdf(font: u32, page: &[u8], date: &str) -> Vec<u8> {
        let stream = deflate(page);
        let mut out = format!(
            "%PDF-1.5\n1 0 obj\n<< /Type /Page /Resources << /Font << /F{font} 4 0 R >> >> /Contents 2 0 R >>\nendobj\n2 0 obj\n<< /Length {} /Filter /FlateDecode >>\nstream\n",
            stream.len()
        )
        .into_bytes();
        out.extend_from_slice(&stream);
        out.extend_from_slice(
            format!("\nendstream\nendobj\n3 0 obj\n<< /CreationDate (D:{date}) >>\nendobj\n")
                .as_bytes(),
        );
        out
    }

    #[test]
    fn fonts_dates_and_a_leading_black_don_t_count() {
        let plain = pdf(44, b"BT /F44 9 Tf (Hi) Tj ET", "20261129");
        let renumbered = pdf(12, b"0 g 0 G\nBT /F12 9 Tf (Hi) Tj ET", "20261130");
        assert!(same_pages(&plain, &renumbered));
        let other_text = pdf(12, b"BT /F12 9 Tf (Ho) Tj ET", "20261130");
        assert!(!same_pages(&plain, &other_text));
        // a black set after another colour stays
        let red_then_black = pdf(44, b"1 0 0 rg 0 g 0 G BT /F44 9 Tf (Hi) Tj ET", "1");
        let red = pdf(44, b"1 0 0 rg BT /F44 9 Tf (Hi) Tj ET", "1");
        assert!(!same_pages(&red_then_black, &red));
        assert!(!same_pages(b"not a pdf", b"not a pdf"));
    }

    #[test]
    fn object_streams_are_listed_object_by_object() {
        let inner = b"5 0 6 11 << /A 1 >> << /B 2 >>";
        let packed = deflate(inner);
        let mut one = format!(
            "%PDF\n7 0 obj\n<< /Type /ObjStm /N 2 /First 9 /Length {} /Filter /FlateDecode >>\nstream\n",
            packed.len()
        )
        .into_bytes();
        one.extend_from_slice(&packed);
        one.extend_from_slice(b"\nendstream\nendobj\n");
        let objects = pdf_objects(&one).unwrap();
        assert_eq!(
            objects.get("5").map(Vec::as_slice),
            Some(&b"<< /A 1 >>"[..])
        );
        assert_eq!(
            objects.get("6").map(Vec::as_slice),
            Some(&b"<< /B 2 >>"[..])
        );
    }
}
