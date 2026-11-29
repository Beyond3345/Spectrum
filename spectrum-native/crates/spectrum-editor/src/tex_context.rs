//! Where the cursor is in LaTeX source: maths or text, and which environments are open. A port
//! of 2.8's `latexContext.ts` (`texContext`, `mathOpening`), one pass over the text before the
//! cursor. Offsets are UTF-8 bytes.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    Math,
    Text,
    /// In the body of a `\newcommand`, `\def` and the like, where either can come.
    Both,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TexContext {
    pub mode: Mode,
    /// The environments open at the cursor, innermost last.
    pub open_envs: Vec<String>,
}

/// The maths the cursor is in: how it opened (`$`, `$$`, `\(`, `\[` or an environment's name)
/// and where its content starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MathOpening {
    pub open: String,
    pub from: usize,
}

const MATH_ENVS: [&str; 29] = [
    "equation",
    "equation*",
    "align",
    "align*",
    "gather",
    "gather*",
    "multline",
    "multline*",
    "flalign",
    "flalign*",
    "alignat",
    "alignat*",
    "xalignat",
    "xalignat*",
    "displaymath",
    "math",
    "eqnarray",
    "eqnarray*",
    "dmath",
    "dmath*",
    "dgroup",
    "dgroup*",
    "IEEEeqnarray",
    "IEEEeqnarray*",
    "empheq",
    "numcases",
    "subnumcases",
    "tikzcd",
    "mathpar",
];
const VERBATIM_ENVS: [&str; 7] = [
    "verbatim",
    "verbatim*",
    "lstlisting",
    "minted",
    "comment",
    "Verbatim",
    "Verbatim*",
];
const TEXT_ARGS: [&str; 16] = [
    "text",
    "textrm",
    "textbf",
    "textit",
    "textsf",
    "texttt",
    "textnormal",
    "textup",
    "textsl",
    "textsc",
    "mbox",
    "hbox",
    "fbox",
    "intertext",
    "shortintertext",
    "operatorname",
];
const INLINE_VERBATIM: [&str; 4] = ["lstinline", "mintinline", "url", "href"];
const DEFINERS: [&str; 15] = [
    "newcommand",
    "renewcommand",
    "providecommand",
    "DeclareRobustCommand",
    "NewDocumentCommand",
    "RenewDocumentCommand",
    "ProvideDocumentCommand",
    "DeclareDocumentCommand",
    "DeclareMathOperator",
    "newenvironment",
    "renewenvironment",
    "def",
    "gdef",
    "edef",
    "xdef",
];

/// What is open: an environment by name, a maths delimiter, `{` for the argument of `\text` and
/// friends, or `\ensuremath{`. `at` is where its content starts.
#[derive(Clone, Debug)]
struct Frame {
    open: String,
    env: bool,
    depth: i32,
    at: usize,
}

/// The context at `pos` (clamped to a character boundary at or before it).
pub(crate) fn tex_context(text: &str, pos: usize) -> TexContext {
    scan(text, pos).0
}

/// The maths at `pos`: `None` in text, or in maths that `\ensuremath` or a definition holds.
pub(crate) fn math_opening(text: &str, pos: usize) -> Option<MathOpening> {
    let (context, frame) = scan(text, pos);
    let frame = frame?;
    (context.mode == Mode::Math && frame.open != "\\ensuremath{").then_some(MathOpening {
        open: frame.open,
        from: frame.at,
    })
}

fn floor_boundary(text: &str, mut pos: usize) -> usize {
    pos = pos.min(text.len());
    while !text.is_char_boundary(pos) {
        pos -= 1;
    }
    pos
}

fn is_letter(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'@'
}

/// One token of the scan, with where the text after it starts.
enum Token<'a> {
    /// `\begin`, `\end`, `\verb` or one of the commands the scan cares about.
    Command(&'a str),
    /// A backslash and the character after it: `\(`, `\$`, `\\`…
    Escaped(char),
    Dollar(bool),
    Open,
    Close,
    BlankLine,
}

struct Scanner<'a> {
    src: &'a str,
    at: usize,
}

impl<'a> Scanner<'a> {
    fn next(&mut self) -> Option<Token<'a>> {
        let bytes = self.src.as_bytes();
        while self.at < bytes.len() {
            let i = self.at;
            match bytes[i] {
                b'\\' => {
                    let Some(next) = self.src[i + 1..].chars().next() else {
                        self.at = bytes.len();
                        return None;
                    };
                    if next.is_ascii_alphabetic() || next == '@' {
                        let letters = bytes[i + 1..]
                            .iter()
                            .take_while(|b| b.is_ascii_alphabetic())
                            .count();
                        if &self.src[i + 1..i + 1 + letters] == "verb" {
                            self.at = i + 5;
                            return Some(Token::Command("verb"));
                        }
                        let len = bytes[i + 1..].iter().take_while(|b| is_letter(**b)).count();
                        let name = &self.src[i + 1..i + 1 + len];
                        self.at = i + 1 + len;
                        let wanted = matches!(name, "begin" | "end" | "ensuremath")
                            || INLINE_VERBATIM.contains(&name)
                            || TEXT_ARGS.contains(&name)
                            || DEFINERS.contains(&name);
                        if wanted {
                            return Some(Token::Command(name));
                        }
                    } else {
                        self.at = i + 1 + next.len_utf8();
                        return Some(Token::Escaped(next));
                    }
                }
                b'%' => {
                    self.at = self.src[i..].find('\n').map_or(bytes.len(), |n| i + n);
                }
                b'$' => {
                    let double = bytes.get(i + 1) == Some(&b'$');
                    self.at = i + 1 + usize::from(double);
                    return Some(Token::Dollar(double));
                }
                b'{' => {
                    self.at = i + 1;
                    return Some(Token::Open);
                }
                b'}' => {
                    self.at = i + 1;
                    return Some(Token::Close);
                }
                b'\n' => {
                    self.at = i + 1;
                    let rest = &bytes[i + 1..];
                    let spaces = rest
                        .iter()
                        .take_while(|b| **b == b' ' || **b == b'\t')
                        .count();
                    if rest.get(spaces) == Some(&b'\n') {
                        return Some(Token::BlankLine);
                    }
                }
                _ => self.at = i + 1,
            }
        }
        None
    }

    fn skip_spaces(&mut self) {
        let bytes = self.src.as_bytes();
        while self.at < bytes.len() && bytes[self.at].is_ascii_whitespace() {
            self.at += 1;
        }
    }

    /// `\s*\{([^{}\n]*)\}` here: the name, trimmed.
    fn env_name(&mut self) -> Option<&'a str> {
        let start = self.at;
        self.skip_spaces();
        let bytes = self.src.as_bytes();
        if bytes.get(self.at) != Some(&b'{') {
            self.at = start;
            return None;
        }
        let body = self.at + 1;
        let len = bytes[body..]
            .iter()
            .take_while(|b| !matches!(b, b'{' | b'}' | b'\n'))
            .count();
        if bytes.get(body + len) != Some(&b'}') {
            self.at = start;
            return None;
        }
        self.at = body + len + 1;
        Some(self.src[body..body + len].trim())
    }

    /// `\*?\s*\{` here.
    fn text_brace(&mut self) -> bool {
        let start = self.at;
        if self.src.as_bytes().get(self.at) == Some(&b'*') {
            self.at += 1;
        }
        self.skip_spaces();
        if self.src.as_bytes().get(self.at) == Some(&b'{') {
            self.at += 1;
            true
        } else {
            self.at = start;
            false
        }
    }

    /// `(?:\s|%[^\n]*\n)*[{[]` here, without moving.
    fn next_arg(&self) -> bool {
        let bytes = self.src.as_bytes();
        let mut i = self.at;
        loop {
            match bytes.get(i) {
                Some(b) if b.is_ascii_whitespace() => i += 1,
                Some(b'%') => match self.src[i..].find('\n') {
                    Some(n) => i += n + 1,
                    None => return false,
                },
                Some(b'{' | b'[') => return true,
                _ => return false,
            }
        }
    }

    /// Past an inline verbatim argument (`\verb|…|`, `\lstinline[…]{…}`, `\url{…}`): to its
    /// closing delimiter on the same line, else to the end of the line.
    fn skip_verbatim(&mut self, name: &str) {
        let bytes = self.src.as_bytes();
        let mut at = self.at;
        if name == "verb" {
            at += usize::from(bytes.get(at) == Some(&b'*'));
        } else {
            // [options], then \mintinline's {language}
            let spaces = |mut i: usize| {
                while bytes.get(i).is_some_and(u8::is_ascii_whitespace) {
                    i += 1;
                }
                i
            };
            at = spaces(at);
            if bytes.get(at) == Some(&b'[')
                && let Some(n) = bytes[at..].iter().position(|b| matches!(b, b']' | b'\n'))
                && bytes[at + n] == b']'
            {
                at = spaces(at + n + 1);
            }
            if name == "mintinline"
                && bytes.get(at) == Some(&b'{')
                && let Some(n) = bytes[at + 1..]
                    .iter()
                    .position(|b| matches!(b, b'{' | b'}' | b'\n'))
                && bytes[at + 1 + n] == b'}'
            {
                at += n + 2;
                while bytes.get(at).is_some_and(u8::is_ascii_whitespace) {
                    at += 1;
                }
            }
        }
        let eol = self.src[at..].find('\n').map(|n| at + n);
        let Some(delimiter) = self.src[at..].chars().next() else {
            self.at = self.src.len();
            return;
        };
        let closer = if name != "verb" && delimiter == '{' {
            '}'
        } else {
            delimiter
        };
        let from = at + delimiter.len_utf8();
        let end = self.src[from..].find(closer).map(|n| from + n);
        self.at = match (end, eol) {
            (Some(end), eol) if eol.is_none_or(|eol| end < eol) => end + closer.len_utf8(),
            (_, Some(eol)) => eol,
            _ => self.src.len(),
        };
    }
}

// one pass, kept whole so it reads against latexContext.ts line for line
#[allow(clippy::too_many_lines)]
fn scan(text: &str, pos: usize) -> (TexContext, Option<Frame>) {
    let src = &text[..floor_boundary(text, pos)];
    let mut scanner = Scanner { src, at: 0 };
    let mut stack: Vec<Frame> = Vec::new();
    let mut depth = 0i32;
    // where a definition started (the depth of its first brace)
    let mut def_at: Option<i32> = None;
    let last = |stack: &[Frame], test: &dyn Fn(&Frame) -> bool| stack.iter().rposition(test);
    // the frame that decides the mode: maths unless it is a `{` (text) or there is none
    let decider = |stack: &[Frame]| {
        stack
            .iter()
            .rposition(|f| !f.env || MATH_ENVS.contains(&f.open.as_str()))
    };
    let in_math = |stack: &[Frame]| decider(stack).is_some_and(|i| stack[i].open != "{");
    let innermost = |stack: &[Frame], open: &str, env: bool| {
        stack.iter().rposition(|f| f.open == open && f.env == env)
    };

    while let Some(token) = scanner.next() {
        // in a definition only the braces count, to find where it ends
        if def_at.is_some() && !matches!(token, Token::Open | Token::Close) {
            continue;
        }
        let push = |stack: &mut Vec<Frame>, open: &str, env: bool, depth: i32, at: usize| {
            stack.push(Frame {
                open: open.to_owned(),
                env,
                depth,
                at,
            });
        };
        match token {
            Token::Command(name) if DEFINERS.contains(&name) => def_at = Some(depth),
            Token::Command(name @ ("begin" | "end")) => {
                let Some(env) = scanner.env_name() else {
                    continue;
                };
                if name == "end" {
                    if let Some(i) = innermost(&stack, env, true) {
                        stack.truncate(i);
                    }
                } else {
                    push(&mut stack, env, true, depth, scanner.at);
                    if !VERBATIM_ENVS.contains(&env) {
                        continue;
                    }
                    let end = format!("\\end{{{env}}}");
                    // the cursor is inside it
                    let Some(n) = src[scanner.at..].find(&end) else {
                        break;
                    };
                    stack.pop();
                    scanner.at += n + end.len();
                }
            }
            Token::Command(name) if name == "verb" || INLINE_VERBATIM.contains(&name) => {
                scanner.skip_verbatim(name);
            }
            Token::Command(name) => {
                if (name == "ensuremath" || (TEXT_ARGS.contains(&name) && in_math(&stack)))
                    && scanner.text_brace()
                {
                    let open = if name == "ensuremath" {
                        "\\ensuremath{"
                    } else {
                        "{"
                    };
                    push(&mut stack, open, false, depth, scanner.at);
                    depth += 1;
                }
            }
            Token::Escaped(c @ ('(' | '[')) => {
                if !in_math(&stack) {
                    push(
                        &mut stack,
                        if c == '(' { "\\(" } else { "\\[" },
                        false,
                        depth,
                        scanner.at,
                    );
                }
            }
            Token::Escaped(c @ (')' | ']')) => {
                if let Some(i) = innermost(&stack, if c == ')' { "\\(" } else { "\\[" }, false) {
                    stack.truncate(i);
                }
            }
            Token::Escaped(_) => {}
            Token::Dollar(double) => {
                let i = decider(&stack);
                let top = i.map_or("{", |i| stack[i].open.as_str());
                if top == "$" {
                    stack.truncate(i.unwrap_or(0));
                    // $x$$y$: the first $ closes, the second opens again
                    if double {
                        scanner.at -= 1;
                    }
                } else if top == "$$" {
                    if double {
                        stack.truncate(i.unwrap_or(0));
                    }
                } else if top == "{" {
                    push(
                        &mut stack,
                        if double { "$$" } else { "$" },
                        false,
                        depth,
                        scanner.at,
                    );
                }
            }
            Token::Open => depth += 1,
            Token::Close => {
                depth -= 1;
                if let Some(i) = last(&stack, &|f: &Frame| {
                    f.open.ends_with('{') && !f.env && f.depth == depth
                }) {
                    stack.truncate(i);
                }
                if def_at.is_some_and(|at| depth <= at) && !scanner.next_arg() {
                    def_at = None;
                }
            }
            Token::BlankLine => {
                // a blank line ends inline and display maths (TeX would stop with an error)
                if let Some(i) = stack.iter().position(|f| !f.env && f.open != "{") {
                    stack.truncate(i);
                }
            }
        }
    }

    let top = decider(&stack).map(|i| stack[i].clone());
    let mode = if def_at.is_some() {
        Mode::Both
    } else if in_math(&stack) {
        Mode::Math
    } else {
        Mode::Text
    };
    let open_envs = stack
        .iter()
        .filter(|f| f.env)
        .map(|f| f.open.clone())
        .collect();
    (TexContext { mode, open_envs }, top)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mode(text: &str) -> Mode {
        let at = text.find('|').unwrap();
        tex_context(&text.replace('|', ""), at).mode
    }

    #[test]
    fn maths_and_text() {
        assert_eq!(mode("Let $x|$"), Mode::Math);
        assert_eq!(mode("Let $x$ |"), Mode::Text);
        assert_eq!(mode("$$a$$ b|"), Mode::Text);
        assert_eq!(mode("$x$$y|$"), Mode::Math);
        assert_eq!(mode("\\(a|"), Mode::Math);
        assert_eq!(mode("\\(a\\) |"), Mode::Text);
        assert_eq!(mode("\\[ x |"), Mode::Math);
        assert_eq!(mode("\\begin{align*} x |"), Mode::Math);
        assert_eq!(mode("\\begin{align*} x \\end{align*}|"), Mode::Text);
        assert_eq!(mode("$\\text{a |b}$"), Mode::Text);
        assert_eq!(mode("$\\text{a} |$"), Mode::Math);
        assert_eq!(mode("\\ensuremath{x|}"), Mode::Math);
        assert_eq!(mode("cost \\$ |"), Mode::Text);
        assert_eq!(mode("% $ comment\n|"), Mode::Text);
        assert_eq!(mode("$x\n\n|"), Mode::Text, "a blank line ends maths");
        assert_eq!(mode("\\verb|$| |"), Mode::Text);
        assert_eq!(mode("\\url{a$b} |"), Mode::Text);
        assert_eq!(mode("\\begin{verbatim}$\\end{verbatim} |"), Mode::Text);
        assert_eq!(mode("\\newcommand{\\x}{|}"), Mode::Both);
        assert_eq!(mode("\\newcommand{\\x}[1]{$#1$} |"), Mode::Text);
    }

    #[test]
    fn open_environments_and_the_maths_opening() {
        let text = "\\begin{document}\n\\begin{itemize}\n\\item $a + b$";
        let context = tex_context(text, text.len());
        assert_eq!(context.open_envs, ["document", "itemize"]);
        let text = "Let $x^2";
        assert_eq!(
            math_opening(text, text.len()),
            Some(MathOpening {
                open: "$".into(),
                from: 5
            })
        );
        assert_eq!(math_opening("\\ensuremath{x", 13), None);
        let text = "\\begin{align}\n a";
        assert_eq!(math_opening(text, text.len()).unwrap().open, "align");
    }
}
