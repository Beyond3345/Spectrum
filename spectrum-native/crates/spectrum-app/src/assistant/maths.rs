//! Display maths in the Assistant's answers: the LaTeX the model writes, said again in Typst's maths
//! and drawn once by the bundled Typst to an SVG (the plan: no `KaTeX`). What this can't translate is
//! shown as its source.

use std::fmt::Write as _;
use std::path::Path;

// ponytail: a hand table of the common commands, not a TeX parser; an unknown command shows the
// source. Grow the tables when answers need more.
const SYMBOLS: &[(&str, &str)] = &[
    ("alpha", "alpha"),
    ("beta", "beta"),
    ("gamma", "gamma"),
    ("delta", "delta"),
    ("epsilon", "epsilon"),
    ("varepsilon", "epsilon.alt"),
    ("zeta", "zeta"),
    ("eta", "eta"),
    ("theta", "theta"),
    ("vartheta", "theta.alt"),
    ("iota", "iota"),
    ("kappa", "kappa"),
    ("lambda", "lambda"),
    ("mu", "mu"),
    ("nu", "nu"),
    ("xi", "xi"),
    ("pi", "pi"),
    ("rho", "rho"),
    ("sigma", "sigma"),
    ("tau", "tau"),
    ("upsilon", "upsilon"),
    ("phi", "phi"),
    ("varphi", "phi.alt"),
    ("chi", "chi"),
    ("psi", "psi"),
    ("omega", "omega"),
    ("Gamma", "Gamma"),
    ("Delta", "Delta"),
    ("Theta", "Theta"),
    ("Lambda", "Lambda"),
    ("Xi", "Xi"),
    ("Pi", "Pi"),
    ("Sigma", "Sigma"),
    ("Phi", "Phi"),
    ("Psi", "Psi"),
    ("Omega", "Omega"),
    ("cdot", "dot.op"),
    ("times", "times"),
    ("div", "div"),
    ("pm", "plus.minus"),
    ("mp", "minus.plus"),
    ("leq", "<="),
    ("le", "<="),
    ("geq", ">="),
    ("ge", ">="),
    ("neq", "!="),
    ("ne", "!="),
    ("approx", "approx"),
    ("equiv", "equiv"),
    ("sim", "tilde.op"),
    ("propto", "prop"),
    ("infty", "infinity"),
    ("partial", "partial"),
    ("nabla", "nabla"),
    ("sum", "sum"),
    ("prod", "product"),
    ("int", "integral"),
    ("iint", "integral.double"),
    ("oint", "integral.cont"),
    ("to", "->"),
    ("rightarrow", "->"),
    ("Rightarrow", "=>"),
    ("leftarrow", "<-"),
    ("Leftarrow", "<="),
    ("leftrightarrow", "<->"),
    ("Leftrightarrow", "<=>"),
    ("iff", "<=>"),
    ("implies", "=>"),
    ("mapsto", "|->"),
    ("in", "in"),
    ("notin", "in.not"),
    ("subset", "subset"),
    ("subseteq", "subset.eq"),
    ("supset", "supset"),
    ("cup", "union"),
    ("cap", "inter"),
    ("forall", "forall"),
    ("exists", "exists"),
    ("emptyset", "emptyset"),
    ("varnothing", "emptyset"),
    ("ldots", "dots"),
    ("dots", "dots"),
    ("cdots", "dots.c"),
    ("vdots", "dots.v"),
    ("quad", "quad"),
    ("qquad", "wide"),
    (",", "thin"),
    (";", "med"),
    (":", "med"),
    ("!", ""),
    (" ", " "),
    ("langle", "chevron.l"),
    ("rangle", "chevron.r"),
    ("|", "||"),
    ("mid", "|"),
    ("circ", "compose"),
    ("prime", "prime"),
    ("hbar", "planck"),
    ("ell", "ell"),
    ("{", "\\{"),
    ("}", "\\}"),
    ("%", "%"),
    ("&", "\\&"),
    ("_", "\\_"),
    ("#", "\\#"),
    ("lim", "lim"),
    ("sin", "sin"),
    ("cos", "cos"),
    ("tan", "tan"),
    ("log", "log"),
    ("ln", "ln"),
    ("exp", "exp"),
    ("max", "max"),
    ("min", "min"),
    ("det", "det"),
    ("sup", "sup"),
    ("inf", "inf"),
    ("deg", "deg"),
    ("displaystyle", ""),
    ("limits", ""),
    ("nolimits", ""),
    ("left", ""),
    ("right", ""),
    ("big", ""),
    ("Big", ""),
    ("bigg", ""),
    ("Bigg", ""),
    ("degree", "degree"),
    ("perp", "perp"),
    ("parallel", "parallel"),
    ("angle", "angle"),
    ("star", "star"),
    ("ast", "ast"),
    ("oplus", "plus.o"),
    ("otimes", "times.o"),
    ("ll", "<<"),
    ("gg", ">>"),
    ("lfloor", "floor.l"),
    ("rfloor", "floor.r"),
    ("lceil", "ceil.l"),
    ("rceil", "ceil.r"),
    ("neg", "not"),
    ("land", "and"),
    ("lor", "or"),
];

/// One-argument commands and the Typst function they become.
const WRAPS: &[(&str, &str)] = &[
    ("sqrt", "sqrt"),
    ("mathbf", "bold"),
    ("boldsymbol", "bold"),
    ("bm", "bold"),
    ("mathit", "italic"),
    ("mathcal", "cal"),
    ("mathbb", "bb"),
    ("mathfrak", "frak"),
    ("mathsf", "sans"),
    ("hat", "hat"),
    ("widehat", "hat"),
    ("bar", "overline"),
    ("overline", "overline"),
    ("underline", "underline"),
    ("vec", "arrow"),
    ("dot", "dot"),
    ("ddot", "dot.double"),
    ("tilde", "tilde"),
    ("widetilde", "tilde"),
    ("abs", "abs"),
    ("norm", "norm"),
];

struct Reader<'a> {
    chars: std::iter::Peekable<std::str::CharIndices<'a>>,
    text: &'a str,
}

impl<'a> Reader<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            chars: text.char_indices().peekable(),
            text,
        }
    }

    /// A command's name after its backslash: letters, or one other character.
    fn command(&mut self) -> &'a str {
        let Some(&(start, first)) = self.chars.peek() else {
            return "";
        };
        self.chars.next();
        let mut end = start + first.len_utf8();
        if first.is_ascii_alphabetic() {
            while let Some(&(at, c)) = self.chars.peek()
                && c.is_ascii_alphabetic()
            {
                self.chars.next();
                end = at + 1;
            }
        }
        &self.text[start..end]
    }

    fn skip_spaces(&mut self) {
        while self.chars.peek().is_some_and(|(_, c)| c.is_whitespace()) {
            self.chars.next();
        }
    }

    /// A `{…}` group's text, or the next single character or command.
    fn argument(&mut self) -> Option<&'a str> {
        self.skip_spaces();
        let &(start, first) = self.chars.peek()?;
        self.chars.next();
        match first {
            '{' => {
                let mut depth = 1;
                for (at, c) in self.chars.by_ref() {
                    match c {
                        '{' => depth += 1,
                        '}' => {
                            depth -= 1;
                            if depth == 0 {
                                return Some(&self.text[start + 1..at]);
                            }
                        }
                        _ => {}
                    }
                }
                None
            }
            '\\' => {
                let name = self.command();
                Some(&self.text[start..start + 1 + name.len()])
            }
            c => Some(&self.text[start..start + c.len_utf8()]),
        }
    }

    /// `[…]` if one comes next.
    fn optional(&mut self) -> Option<&'a str> {
        self.skip_spaces();
        let &(start, '[') = self.chars.peek()? else {
            return None;
        };
        self.chars.next();
        for (at, c) in self.chars.by_ref() {
            if c == ']' {
                return Some(&self.text[start + 1..at]);
            }
        }
        None
    }

    /// Everything up to `\end{name}`.
    fn environment_body(&mut self, name: &str) -> Option<&'a str> {
        let &(start, _) = self.chars.peek()?;
        let end = format!("\\end{{{name}}}");
        let at = self.text[start..].find(&end)? + start;
        while self.chars.peek().is_some_and(|&(i, _)| i < at + end.len()) {
            self.chars.next();
        }
        Some(&self.text[start..at])
    }
}

/// `tex` (maths, without its delimiters) as Typst maths; `None` for what isn't known.
pub(crate) fn tex_to_typst(tex: &str) -> Option<String> {
    let mut out = String::new();
    let mut reader = Reader::new(tex);
    // letters run together in TeX are a product; in Typst, one name
    let mut last_letter = false;
    while let Some((_, c)) = reader.chars.next() {
        let letter = c.is_alphabetic();
        match c {
            '\\' => {
                let name = reader.command();
                command(name, &mut reader, &mut out)?;
            }
            // a TeX group shows nothing (Typst's parentheses would show); `~` is a space
            '{' | '}' | '~' => out.push(' '),
            '^' | '_' => {
                out.push(c);
                let arg = reader.argument()?;
                out.push('(');
                out.push_str(&tex_to_typst(arg)?);
                out.push(')');
            }
            '"' => out.push_str("\\\""),
            '#' | '$' => {
                out.push('\\');
                out.push(c);
            }
            c if letter && last_letter => {
                out.push(' ');
                out.push(c);
            }
            c => out.push(c),
        }
        last_letter = letter;
        if matches!(c, '\\') {
            last_letter = false;
            out.push(' ');
        }
    }
    let out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    // an attachment hangs on what is right before it
    Some(out.replace(" _(", "_(").replace(" ^(", "^("))
}

/// `text` as a Typst string, which nothing in it can end.
fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

fn command(name: &str, reader: &mut Reader, out: &mut String) -> Option<()> {
    let arg = |reader: &mut Reader| reader.argument().and_then(tex_to_typst);
    match name {
        "frac" | "dfrac" | "tfrac" => {
            let (top, bottom) = (arg(reader)?, arg(reader)?);
            let _ = write!(out, " frac({top}, {bottom})");
        }
        "binom" => {
            let (n, k) = (arg(reader)?, arg(reader)?);
            let _ = write!(out, " binom({n}, {k})");
        }
        "sqrt" if reader.optional().is_some() => return None,
        "text" | "textrm" | "mbox" | "textit" | "textbf" => {
            let text = reader.argument()?;
            let _ = write!(out, " {} ", quoted(text));
        }
        "mathrm" | "operatorname" => {
            let text = reader.argument()?;
            let _ = write!(out, " upright({}) ", quoted(text));
        }
        "\\" => out.push_str(" \\ "),
        "begin" => {
            let env = reader.argument()?.to_owned();
            let body = reader.environment_body(&env)?;
            environment(&env, body, out)?;
        }
        _ => {
            if let Some((_, typst)) = WRAPS.iter().find(|(tex, _)| *tex == name) {
                let inner = arg(reader)?;
                let _ = write!(out, " {typst}({inner})");
            } else {
                let (_, typst) = SYMBOLS.iter().find(|(tex, _)| *tex == name)?;
                out.push(' ');
                out.push_str(typst);
            }
        }
    }
    Some(())
}

fn environment(env: &str, body: &str, out: &mut String) -> Option<()> {
    let rows: Vec<&str> = body
        .split("\\\\")
        .filter(|r| !r.trim().is_empty())
        .collect();
    let cells = |row: &str| -> Option<Vec<String>> { row.split('&').map(tex_to_typst).collect() };
    match env {
        "pmatrix" | "bmatrix" | "vmatrix" | "Vmatrix" | "matrix" | "Bmatrix" => {
            let delim = match env {
                "pmatrix" => "\"(\"",
                "bmatrix" => "\"[\"",
                "vmatrix" => "\"|\"",
                "Vmatrix" => "\"||\"",
                "Bmatrix" => "\"{\"",
                _ => "#none",
            };
            let rows: Vec<String> = rows
                .iter()
                .map(|r| cells(r).map(|c| c.join(", ")))
                .collect::<Option<_>>()?;
            let _ = write!(out, " mat(delim: {delim}, {})", rows.join("; "));
        }
        "cases" => {
            let rows: Vec<String> = rows
                .iter()
                .map(|r| cells(r).map(|c| c.join(" & ")))
                .collect::<Option<_>>()?;
            let _ = write!(out, " cases({})", rows.join(", "));
        }
        "aligned" | "align" | "align*" | "gathered" | "gather" | "gather*" | "split"
        | "equation" | "equation*" | "array" => {
            let rows: Vec<String> = rows
                .iter()
                .map(|r| cells(r).map(|c| c.join(" & ")))
                .collect::<Option<_>>()?;
            let _ = write!(out, " {}", rows.join(" \\ "));
        }
        _ => return None,
    }
    Some(())
}

/// The Typst document that draws `maths` on its own, in `colour` (`rgb("#…")`'s hex).
pub(crate) fn document(maths: &str, colour: &str) -> String {
    format!(
        "#set page(width: auto, height: auto, margin: 2pt, fill: none)\n#set text(fill: rgb(\"{colour}\"), size: 14pt)\n$ {maths} $\n"
    )
}

/// A formula in a sentence: text style, at the size of the text round it.
pub(crate) fn inline_document(maths: &str, colour: &str) -> String {
    format!(
        "#set page(width: auto, height: auto, margin: 1pt, fill: none)\n#set text(fill: rgb(\"{colour}\"), size: 10.5pt)\n${maths}$\n"
    )
}

/// An SVG's `width` and `height` (Typst writes points) in pixels, as GPUI draws it.
pub(crate) fn svg_size(svg: &[u8]) -> Option<(f32, f32)> {
    let head = std::str::from_utf8(svg.get(..svg.len().min(400))?).ok()?;
    let tag = &head[..head.find('>')?];
    let value = |name: &str| -> Option<f32> {
        let from = tag.find(&format!(" {name}=\""))? + name.len() + 3;
        let text = &tag[from..from + tag[from..].find('"')?];
        let number: f32 = text.trim_end_matches("pt").parse().ok()?;
        Some(if text.ends_with("pt") {
            number * 4. / 3.
        } else {
            number
        })
    };
    Some((value("width")?, value("height")?))
}

/// Draws a Typst document to SVG with the Typst at `typst`. Blocking: run it off the UI thread.
pub(crate) fn render(typst: &Path, source: &str) -> Result<Vec<u8>, String> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut command = Command::new(typst);
    command
        .args(["compile", "-", "-", "--format", "svg"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(source.as_bytes())
            .map_err(|e| e.to_string())?;
    }
    let output = child.wait_with_output().map_err(|e| e.to_string())?;
    if output.status.success() && output.stdout.starts_with(b"<svg") {
        Ok(output.stdout)
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_maths_becomes_typst() {
        let cases = [
            (r"\frac{a}{b}", "frac(a, b)"),
            (r"\sum_{i=1}^{n} x_i^2", "sum_(i=1)^(n) x_(i)^(2)"),
            (r"xy + \alpha\beta", "x y + alpha beta"),
            (r"\sqrt{x} \leq \infty", "sqrt(x) <= infinity"),
            (r"\text{if } x", "\"if \" x"),
            (
                r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}",
                "mat(delim: \"(\", a, b; c, d)",
            ),
            (r"\mathbb{R}^n", "bb(R)^(n)"),
            // a backslash before the quote doesn't end the string
            (r#"\text{x\" + y}"#, r#""x\\\" + y""#),
        ];
        for (tex, typst) in cases {
            assert_eq!(tex_to_typst(tex).as_deref(), Some(typst), "{tex}");
        }
        assert_eq!(tex_to_typst(r"\weird{x}"), None);
    }

    // the same names as the converter's (convert-b-22): Typst drops old ones
    #[test]
    fn every_symbol_is_one_typst_knows() {
        let Some(typst) = std::env::var_os("PATH")
            .and_then(|path| spectrum_compile::find_executable("typst", &path))
        else {
            return;
        };
        let all: Vec<String> = SYMBOLS
            .iter()
            .map(|(_, symbol)| format!("$ {symbol} $"))
            .chain(WRAPS.iter().map(|(_, wrap)| format!("$ {wrap}(x) $")))
            .collect();
        render(
            &typst,
            &format!("#set page(height: auto)\n{}", all.join("\n")),
        )
        .unwrap();
    }

    #[test]
    fn an_svgs_size_is_read_in_pixels() {
        let svg = br#"<svg viewBox="0 0 72 36" width="72pt" height="36pt" xmlns="http://www.w3.org/2000/svg"></svg>"#;
        assert_eq!(svg_size(svg), Some((96., 48.)));
        assert_eq!(svg_size(b"<svg></svg>"), None);
    }
}
