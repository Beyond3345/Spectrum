//! TeX breaks its log's lines at 79 columns, through paths, messages and line numbers. The compile asks TeX Live
//! not to (`max_print_line` in `runner/latex.rs`), as a line that ends at column 79 of itself can't be told from
//! a broken one; `MiKTeX`, Tectonic and logs from elsewhere still have broken lines. pdfTeX and `LuaTeX` count
//! bytes, `XeTeX` (and so Tectonic) UTF-16 units. A break inside a letter is gone already: `process::lines` takes
//! it out, as half a letter can't be read, so a line can stand for several of TeX's.

/// Where TeX breaks its lines.
pub(crate) const WIDTH: usize = 79;

/// Follows a log line by line, to know which of its lines TeX broke.
pub(crate) struct Wrapping {
    /// TeX broke this log's lines at all.
    broken: bool,
    bytes: bool,
}

impl Wrapping {
    /// For a log of these lines: one longer than TeX's own in a pass shows that TeX breaks none.
    pub(crate) fn of<'a>(lines: impl IntoIterator<Item = &'a str>) -> Self {
        let mut wrapping = Self {
            broken: true,
            bytes: false,
        };
        let mut in_pass = false;
        for line in lines {
            if line.starts_with("This is ") {
                // the banner itself is never broken
                in_pass = line.contains("TeX, Version") && !line.starts_with("This is BibTeX");
                wrapping.banner(line);
            } else if line.contains("Transcript written on")
                || line.starts_with("Here is how much of")
            {
                // the memory report's last line is never broken either
                in_pass = false;
            } else if in_pass && !own(line) && wrapping.too_long(line) {
                wrapping.broken = false;
                break;
            }
        }
        wrapping.bytes = false;
        wrapping
    }

    fn banner(&mut self, line: &str) {
        if ["This is pdfTeX", "This is LuaHBTeX", "This is LuaTeX"]
            .iter()
            .any(|banner| line.starts_with(banner))
        {
            self.bytes = true;
        } else if line.starts_with("This is XeTeX") {
            self.bytes = false;
        }
    }

    fn too_long(&self, line: &str) -> bool {
        if self.bytes {
            line.len() > WIDTH && line.is_char_boundary(WIDTH)
        } else {
            line.encode_utf16().count() > WIDTH
        }
    }

    /// Whether `line` goes on in the next one.
    pub(crate) fn goes_on(&mut self, line: &str) -> bool {
        self.banner(line);
        if !self.broken || own(line) {
            return false;
        }
        if self.bytes {
            Self::full(line)
        } else {
            line.encode_utf16().count() == WIDTH
        }
    }

    /// A line of 79 bytes, or of several times that when each break in it fell inside a letter.
    pub(crate) fn full(line: &str) -> bool {
        !line.is_empty()
            && line.len().is_multiple_of(WIDTH)
            && (1..line.len() / WIDTH).all(|n| !line.is_char_boundary(n * WIDTH))
    }

    /// `line` broken as TeX breaks it, except inside a letter.
    pub(crate) fn wrap(&self, line: &str) -> Vec<String> {
        if !self.broken {
            return vec![line.to_owned()];
        }
        let mut out = Vec::new();
        let mut piece = String::new();
        let mut units = 0;
        for c in line.chars() {
            piece.push(c);
            units += c.len_utf16();
            let full = if self.bytes {
                Self::full(&piece)
            } else {
                units >= WIDTH
            };
            if full {
                out.push(std::mem::take(&mut piece));
                units = 0;
            }
        }
        if !piece.is_empty() || out.is_empty() {
            out.push(piece);
        }
        out
    }
}

/// The app's own lines are never broken.
fn own(line: &str) -> bool {
    line.starts_with("[spectrum") || line.starts_with("Compiled ")
}

/// The lines as TeX meant them.
pub(crate) fn join<'a>(lines: impl Iterator<Item = &'a str> + Clone) -> Vec<String> {
    let mut wrapping = Wrapping::of(lines.clone());
    let mut out = Vec::new();
    let mut carry = String::new();
    for line in lines {
        carry.push_str(line);
        if !wrapping.goes_on(line) {
            out.push(std::mem::take(&mut carry));
        }
    }
    if !carry.is_empty() {
        out.push(carry);
    }
    out
}

/// A log's lines with TeX's breaks at 79 columns taken out.
pub fn joined_lines(log: &str) -> Vec<String> {
    join(super::lines(log))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_engine_s_width_is_counted_its_way() {
        let long =
            "(./第三章-线性变换与矩阵表示的基本性质及其应用-第一稿-第二稿.tex, again and again)";
        for (banner, bytes) in [
            ("This is pdfTeX, Version 3", true),
            ("This is LuaHBTeX, Version 1", true),
            ("This is XeTeX, Version 3", false),
            ("note: Running TeX ...", false),
        ] {
            let long = long.repeat(3);
            let mut lines = vec![banner.to_owned()];
            lines.extend(
                Wrapping {
                    broken: true,
                    bytes,
                }
                .wrap(&long),
            );
            assert!(lines.len() > 3, "{banner}: {lines:?}");
            lines.push("next".to_owned());
            assert_eq!(
                join(lines.iter().map(String::as_str)),
                [banner, &long, "next"],
                "{banner}"
            );
        }
    }

    #[test]
    fn a_log_with_a_longer_line_has_no_broken_ones() {
        let full = "x".repeat(79);
        let pass = |line: &str| format!("This is pdfTeX, Version 3\n{full}\nnext\n{line}");
        assert_eq!(joined_lines(&pass("short"))[1], format!("{full}next"));
        assert_eq!(joined_lines(&pass(&"y".repeat(80)))[1..3], [&full, "next"]);
        // other programs' lines and the app's own say nothing about TeX's
        for line in [
            format!("Transcript written on a.log.\n{}", "y".repeat(80)),
            format!("[spectrum note] {}", "y".repeat(80)),
        ] {
            assert_eq!(joined_lines(&pass(&line))[1], format!("{full}next"));
        }
    }
}
