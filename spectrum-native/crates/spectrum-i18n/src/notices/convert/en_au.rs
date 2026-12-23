//! English (Australia): every key, the words the others fall back to.

use super::Key;

#[allow(clippy::match_same_arms, clippy::too_many_lines)] // a table; different strings read the same
pub(super) fn text(key: Key) -> &'static str {
    match key {
        Key::CantConvert => "This can’t be converted",
        Key::Stopped => "The conversion stopped",
        Key::FileTrouble => "A file couldn’t be read or written",
        Key::OnlyLatex => "Only a LaTeX document (.tex) converts to Typst.",
        Key::OnlyTypst => "Only a Typst document (.typ) converts to LaTeX.",
        Key::NoDocument => "That document doesn’t exist.",
        Key::OutsideProject => "“{path}” is outside the project.",
        Key::PandocMissing => {
            "Converting needs pandoc. Download it from Settings › Engines › Markdown."
        }
        Key::PandocTooOld => {
            "This pandoc ({version}) is too old for converting. Download pandoc {wanted} from Settings › Engines › Markdown."
        }
        Key::PandocCouldntRead => "pandoc couldn’t read the document.",
        Key::PandocCouldntReadWhy => "pandoc couldn’t read the document: {why}",
        Key::PandocCouldntReadFile => "pandoc couldn’t read “{file}”: {why}",
        Key::PandocTooSlow => {
            "pandoc was still reading “{file}” after a minute, so it was stopped. Look for tables or formulas nested many levels deep."
        }
        Key::TooDeep => {
            "“{file}” nests too deeply to convert. Look for brackets, lists or environments many levels inside each other."
        }
        Key::TooBig => {
            "“{file}” has a table or grid too big to convert: the most is 1,000 columns, or 100,000 cells."
        }
        Key::TypstMissing => "Typst isn’t available in this copy of Spectrum.",
        Key::NoBegin => {
            "“{file}” has no \\begin{document}, so it isn’t a LaTeX document Spectrum can convert."
        }
        Key::Beamer => {
            "This is a Beamer presentation. Spectrum has no Typst slides template, so it converts documents only: keep the slides in LaTeX."
        }
        Key::RecordNotWritten => "The conversion record couldn’t be written: {why}",
        Key::CouldntRead => "“{file}” couldn’t be read",
        Key::CouldntWrite => "“{file}” couldn’t be written",
        Key::NoWorkFolder => "A folder for the conversion couldn’t be made",
        Key::CouldntCopy => "The new project couldn’t be copied",
        Key::ModelTooSlow => "The model didn’t answer within two minutes.",
    }
}
