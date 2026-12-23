//! LaTeX packages the house style has a counterpart for, written as that counterpart before
//! anything reads the document: minted and fancyvrb's code as listings, subfig's `\subfloat` as
//! subcaption's `subfigure`, and algorithmic's capitals (`\STATE`) as algpseudocode's `\State`.
//! Comments and code stay as they are.

use super::re::{all, g, re, replace, test};
use crate::js::trim;
use crate::latex_read::{
    CODE_ENVIRONMENTS, brace_arg, command_args, comment_end, environment_at, literal_end,
    match_brace, optional_arg,
};

/// algorithmic's commands with algpseudocode's, and whether each takes a `{condition}`.
const PSEUDOCODE: [(&str, &str, bool); 27] = [
    ("STATE", "State", false),
    ("IF", "If", true),
    ("ELSIF", "ElsIf", true),
    ("ELSE", "Else", false),
    ("ENDIF", "EndIf", false),
    ("FOR", "For", true),
    ("FORALL", "ForAll", true),
    ("ENDFOR", "EndFor", false),
    ("WHILE", "While", true),
    ("ENDWHILE", "EndWhile", false),
    ("REPEAT", "Repeat", false),
    ("UNTIL", "Until", true),
    ("LOOP", "Loop", false),
    ("ENDLOOP", "EndLoop", false),
    ("REQUIRE", "Require", false),
    ("ENSURE", "Ensure", false),
    ("COMMENT", "Comment", false),
    ("RETURN", "State \\Return", false),
    ("PRINT", "State \\textbf{print}", false),
    ("AND", "\\textbf{and}", false),
    ("OR", "\\textbf{or}", false),
    ("XOR", "\\textbf{xor}", false),
    ("NOT", "\\textbf{not}", false),
    ("TO", "\\textbf{to}", false),
    ("TRUE", "\\textbf{true}", false),
    ("FALSE", "\\textbf{false}", false),
    ("BODY", "Statex", false),
];

/// The document with each such package's commands written as the house style's.
pub(crate) fn counterparts(text: &str) -> String {
    rewritten(text, false)
}

/// pseudocode: the text is an algorithmic's, where the capitals are its commands.
fn rewritten(text: &str, pseudocode: bool) -> String {
    let b = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let (mut last, mut i) = (0, 0);
    while i < b.len() {
        match b[i] {
            b'%' => i = comment_end(text, i),
            b'\\' => {
                if let Some((new, end)) = counterpart(text, i, pseudocode) {
                    out.push_str(&text[last..i]);
                    out.push_str(&new);
                    last = end;
                    i = end;
                } else {
                    i = literal_end(text, i).unwrap_or(i + 2);
                }
            }
            _ => i += 1,
        }
    }
    out.push_str(&text[last..]);
    out
}

/// Code in a sentence between delimiters it hasn't got.
fn verb(code: &str) -> Option<String> {
    let mark = "|!+@=/;".chars().find(|c| !code.contains(*c))?;
    (!code.contains('\n')).then(|| format!("\\verb{mark}{code}{mark}"))
}

/// The house style's LaTeX for the command at i, and where the command ends; None for one that
/// stays.
fn counterpart(text: &str, i: usize, pseudocode: bool) -> Option<(String, usize)> {
    let rest = &text[i + 1..];
    let letters = rest.bytes().take_while(u8::is_ascii_alphabetic).count();
    let after = i + 1 + letters;
    match &rest[..letters] {
        "begin" => environment(text, i),
        "mintinline" => {
            let lang = command_args(text, after, "om")?;
            if text.as_bytes().get(lang.end) == Some(&b'{') {
                let close = match_brace(text, lang.end)?;
                Some((verb(&text[lang.end + 1..close])?, close + 1))
            } else {
                Some(("\\verb".to_owned(), lang.end))
            }
        }
        // pandoc ends \lstinline{f{x}} at its first }, and can't read a % in \path
        name @ ("lstinline" | "path") => {
            let options = (name == "lstinline").then(|| optional_arg(text, after));
            let open = options.flatten().map_or(after, |o| o.end);
            if text.as_bytes().get(open) != Some(&b'{') {
                return None;
            }
            let close = match_brace(text, open)?;
            let code = &text[open + 1..close];
            (name == "path" || code.contains('{'))
                .then(|| verb(code))
                .flatten()
                .map(|code| (code, close + 1))
        }
        "inputminted" => {
            let a = command_args(text, after, "omm")?;
            Some((code_file(a.get(0), a.get(1), a.get(2)), a.end))
        }
        "verbatiminput" | "VerbatimInput" => {
            let a = command_args(text, after, "om")?;
            Some((code_file(a.get(0), "", a.get(1)), a.end))
        }
        "subfloat" | "subfigure" => {
            // \subfloat[for the list][caption]{…}
            let a = command_args(text, after, "oom")?;
            let caption = a.args[1].as_deref().or(a.args[0].as_deref());
            Some((panel(caption, a.get(2)), a.end))
        }
        "subcaptionbox" => {
            let star = usize::from(rest[letters..].starts_with('*'));
            let a = command_args(text, after + star, "omoom")?;
            Some((panel(Some(a.get(1)), a.get(4)), a.end))
        }
        name if pseudocode => {
            let (_, new, takes) = PSEUDOCODE.iter().find(|(old, ..)| *old == name)?;
            // \IF[a comment]{condition}
            let comment = (*takes || matches!(name, "ELSE" | "REPEAT" | "LOOP"))
                .then(|| optional_arg(text, after))
                .flatten();
            let new = if new.starts_with('\\') {
                (*new).to_owned()
            } else {
                format!("\\{new}")
            };
            let Some(comment) = comment else {
                return Some((new, after));
            };
            let (condition, end) = if *takes {
                let condition = brace_arg(text, comment.end)?;
                let inner = rewritten(&condition.arg, true);
                (format!("{{{inner}}}"), condition.end)
            } else {
                (String::new(), comment.end)
            };
            Some((
                format!("{new}{condition} \\Comment{{{}}}", comment.arg),
                end,
            ))
        }
        _ => None,
    }
}

/// `\lstinputlisting` for a file of code: minted's options that listings has too.
fn code_file(options: &str, language: &str, file: &str) -> String {
    let lines = all(re!(r"\b(firstline|lastline)\s*=\s*\d+"), options);
    let mut kept = vec![format!("language={{{language}}}")];
    kept.extend(lines.iter().map(|m| g(m, 0).to_owned()));
    format!("\\lstinputlisting[{}]{{{file}}}", kept.join(","))
}

/// A sub-figure as subcaption writes it: its caption and the label in it after its body.
fn panel(caption: Option<&str>, body: &str) -> String {
    let caption = caption.map(trim).filter(|c| !c.is_empty());
    let caption = caption.map_or(String::new(), |c| format!("\n\\caption{{{c}}}"));
    let body = rewritten(body, false);
    format!("\\begin{{subfigure}}{{0.48\\linewidth}}{body}{caption}\n\\end{{subfigure}}")
}

/// An environment's counterpart, whole: minted's code, a listing float around one piece of code,
/// fancyvrb's boxes, alltt, and algorithmic's capitals.
fn environment(text: &str, i: usize) -> Option<(String, usize)> {
    let env = environment_at(text, i)?;
    let made = match env.name.as_str() {
        "minted" => {
            let a = command_args(&env.body, 0, "om")?;
            let code = &env.body[a.end..];
            format!(
                "\\begin{{lstlisting}}[language={{{}}}]{code}\\end{{lstlisting}}",
                a.get(1)
            )
        }
        "listing" | "listing*" => listing_float(&env.body)?,
        "BVerbatim" | "LVerbatim" | "BVerbatim*" | "LVerbatim*" => {
            format!("\\begin{{Verbatim}}{}\\end{{Verbatim}}", env.body)
        }
        // alltt has commands of its own, but no comments
        "alltt" if env.body.contains('\\') => {
            let body = replace(re!(r"(?<!\\)%"), &env.body, |_| "\\%".to_owned());
            format!("\\begin{{alltt}}{body}\\end{{alltt}}")
        }
        "alltt" => format!("\\begin{{verbatim}}{}\\end{{verbatim}}", env.body),
        "algorithm*" => format!(
            "\\begin{{algorithm}}{}\\end{{algorithm}}",
            rewritten(&env.body, false)
        ),
        "algorithmic" => {
            let body = rewritten(&env.body, true);
            format!("\\begin{{algorithmic}}{body}\\end{{algorithmic}}")
        }
        _ => return None,
    };
    Some((made, env.end))
}

/// A float around one piece of code, its caption and label the listing's own; None for any other.
fn listing_float(body: &str) -> Option<String> {
    let body = &body[optional_arg(body, 0).map_or(0, |o| o.end)..];
    let body = rewritten(body, false);
    let (mut caption, mut label, mut code) = (None, None, None);
    let mut i = 0;
    while i < body.len() {
        let Some(at) = body[i..].find(['\\', '%']).map(|at| i + at) else {
            break;
        };
        let words = |t: &str| test(re!(r"[^\s{}]"), t);
        if words(&body[i..at]) {
            return None;
        }
        if body.as_bytes()[at] == b'%' {
            i = comment_end(&body, at);
            continue;
        }
        let name = body[at + 1..]
            .bytes()
            .take_while(u8::is_ascii_alphabetic)
            .count();
        let after = at + 1 + name;
        i = match &body[at + 1..after] {
            "caption" => {
                let a = command_args(&body, after, "om")?;
                // the label is often inside the caption
                let text = replace(re!(r"\\label\s*\{([^}]*)\}"), a.get(1), |m| {
                    label = Some(g(m, 1).to_owned());
                    String::new()
                });
                caption = Some(text);
                a.end
            }
            "label" => {
                let a = brace_arg(&body, after)?;
                label = Some(a.arg);
                a.end
            }
            "centering" | "small" | "footnotesize" | "scriptsize" => after,
            "lstinputlisting" if code.is_none() => {
                let a = command_args(&body, after, "om")?;
                code = Some((
                    "\\lstinputlisting",
                    a.get(0).to_owned(),
                    format!("{{{}}}", a.get(1)),
                ));
                a.end
            }
            "begin" if code.is_none() => {
                let env = environment_at(&body, at)?;
                if !CODE_ENVIRONMENTS.contains(&env.name.as_str()) {
                    return None;
                }
                let options = optional_arg(&env.body, 0);
                let from = options.as_ref().map_or(0, |o| o.end);
                let options = options.map(|o| o.arg).filter(|_| env.name == "lstlisting");
                code = Some((
                    "\\begin{lstlisting}",
                    options.unwrap_or_default(),
                    format!("{}\\end{{lstlisting}}", &env.body[from..]),
                ));
                env.end
            }
            _ => return None,
        };
    }
    if test(re!(r"[^\s{}]"), body.get(i..).unwrap_or("")) {
        return None;
    }
    let (begin, options, code) = code?;
    let mut all: Vec<String> = Some(options)
        .filter(|o| !trim(o).is_empty())
        .into_iter()
        .collect();
    all.extend(caption.map(|c| format!("caption={{{c}}}")));
    all.extend(label.map(|l| format!("label={{{}}}", trim(&l))));
    Some(format!("{begin}[{}]{code}", all.join(",")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_packages_commands_become_the_house_ones() {
        for (from, to) in [
            (
                "\\begin{minted}[linenos]{python}\nx = 5 % 3\n\\end{minted}",
                "\\begin{lstlisting}[language={python}]\nx = 5 % 3\n\\end{lstlisting}",
            ),
            (
                "\\begin{listing}[ht]\\centering\n\\begin{minted}{c}\nx;\n\\end{minted}\n\\caption{Two\\label{lst:x}}\n\\end{listing}",
                "\\begin{lstlisting}[language={c},caption={Two},label={lst:x}]\nx;\n\\end{lstlisting}",
            ),
            (
                "\\begin{listing}\\inputminted[firstline=2, fontsize=\\small]{c}{a.c}\\caption{A}\\end{listing}",
                "\\lstinputlisting[language={c},firstline=2,caption={A}]{a.c}",
            ),
            (
                "\\mintinline{c}{a{b}%} \\mintinline{c}|x|",
                "\\verb|a{b}%| \\verb|x|",
            ),
            (
                "\\path{a/%20} \\lstinline{x} \\lstinline{f{x}}",
                "\\verb|a/%20| \\lstinline{x} \\verb|f{x}|",
            ),
            (
                "\\subfloat[Left\\label{a}]{\\includegraphics{a}}",
                "\\begin{subfigure}{0.48\\linewidth}\\includegraphics{a}\n\\caption{Left\\label{a}}\n\\end{subfigure}",
            ),
            (
                "\\begin{algorithm*}\\begin{algorithmic}\\STATE a \\IF[why]{$x$ \\AND y}\\RETURN b % \\STATE\n\\ENDIF\\end{algorithmic}\\end{algorithm*}",
                "\\begin{algorithm}\\begin{algorithmic}\\State a \\If{$x$ \\textbf{and} y} \\Comment{why}\\State \\Return b % \\STATE\n\\EndIf\\end{algorithmic}\\end{algorithm}",
            ),
            (
                "\\begin{alltt}a % \\textbf{b}\\end{alltt}",
                "\\begin{alltt}a \\% \\textbf{b}\\end{alltt}",
            ),
        ] {
            assert_eq!(counterparts(from), to);
        }
        for same in [
            "% \\subfloat[a]{b}\n\\verb|\\subfloat{a}| \\STATE",
            "\\begin{lstlisting}\n\\begin{minted}{c}\\end{minted}\n\\end{lstlisting}",
            "\\begin{listing}two words\\end{listing}",
        ] {
            assert_eq!(counterparts(same), same);
        }
    }
}
