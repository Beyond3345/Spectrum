//! TeX maths to Typst maths: a port of tex2typst 0.6.2 (Apache-2.0, <https://github.com/qwinsi/tex2typst>), the
//! TeX → Typst direction only, with the default options Spectrum 2.8 called it with (`nonStrict`,
//! `preferShorthands`, `fracToSlash` and `optimize` on; `keepSpaces` and `inftyToOo` off; no custom macros).
//!
//! The output is byte-identical to the JavaScript's, quirks included. Where the JavaScript would have written a
//! lone UTF-16 surrogate (it lexes a character outside the BMP as two code units), this writes U+FFFD, which is
//! what Node put in the file when 2.8 saved it.
//!
//! [`house_maths`] is what a conversion calls: the port with Spectrum's own rules around it.

mod convert;
mod house;
mod macros;
mod parser;
mod symbols_a;
mod symbols_b;
mod tex;
mod tokenizer;
mod typst;
mod writer;

#[cfg(test)]
mod tests;

pub(crate) use house::house_maths;

/// TeX maths as Typst maths, or `None` where tex2typst throws (a parse error or a construct it can't write).
#[cfg(test)]
fn tex2typst(tex: &str) -> Option<String> {
    let tree = parser::parse_tex(tex)?;
    let tree = macros::expand_predefined_macros(tree)?;
    let typst = convert::convert(&tree)?;
    writer::write(&typst)
}

/// tex2typst's `symbolMap`: a TeX command name (without the backslash) to its Typst symbol.
fn symbol(name: &str) -> Option<&'static str> {
    [symbols_a::FIRST, symbols_b::SECOND]
        .into_iter()
        .find_map(|table| {
            table
                .binary_search_by(|(key, _)| key.cmp(&name))
                .ok()
                .and_then(|i| table.get(i))
                .map(|(_, value)| *value)
        })
}

/// JavaScript's `\s`.
fn is_js_space(c: char) -> bool {
    const SPACES: &str =
        "\t\n\u{b}\u{c}\r \u{a0}\u{1680}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}\u{feff}";
    SPACES.contains(c) || ('\u{2000}'..='\u{200a}').contains(&c)
}

/// The characters JavaScript's `.` doesn't match.
fn is_line_terminator(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}
