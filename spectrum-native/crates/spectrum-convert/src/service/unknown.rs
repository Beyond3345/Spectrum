//! Commands Spectrum doesn't know, read for their text: 2.8's `convertService.js` `argumentsAt`,
//! `textual`, `textArgs` and `commandText`, and xcolor's own colours, which a command's colour
//! argument names.

use std::sync::LazyLock;

use regex::Regex;

use crate::js::regex;
use crate::latex_read::{brace_arg, optional_arg};

/// xcolor's own colours, as Typst writes them.
pub(crate) const XCOLORS: &[(&str, &str)] = &[
    ("red", "rgb(\"#ff0000\")"),
    ("green", "rgb(\"#00ff00\")"),
    ("blue", "rgb(\"#0000ff\")"),
    ("cyan", "rgb(\"#00ffff\")"),
    ("magenta", "rgb(\"#ff00ff\")"),
    ("yellow", "rgb(\"#ffff00\")"),
    ("black", "black"),
    ("white", "white"),
    ("gray", "rgb(\"#808080\")"),
    ("darkgray", "rgb(\"#404040\")"),
    ("lightgray", "rgb(\"#bfbfbf\")"),
    ("brown", "rgb(\"#bf8040\")"),
    ("lime", "rgb(\"#bfff00\")"),
    ("olive", "rgb(\"#808000\")"),
    ("orange", "rgb(\"#ff8000\")"),
    ("pink", "rgb(\"#ffbfbf\")"),
    ("purple", "rgb(\"#bf0040\")"),
    ("teal", "rgb(\"#008080\")"),
    ("violet", "rgb(\"#800080\")"),
];

/// An xcolor colour's Typst, by its name.
pub(crate) fn xcolor(name: &str) -> Option<&'static str> {
    XCOLORS.iter().find(|(n, _)| *n == name).map(|(_, v)| *v)
}

/// Commands whose arguments are settings, never text: `\color{red}` or `\sethlcolor{yellow}`
/// prints no red or yellow.
pub(crate) static SETTING: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"^(?:set|new|renew|provide|use|add|define|step|refstep|include|enlarge)|(?:colou?r|set|setup|style|counter|numbering|font|family|series|shape|spread|stretch|label|library)$",
    )
});

/// One `[…]` or `{…}` argument after a command: its inside, where it starts and ends, and whether
/// it was braced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CommandArg {
    pub arg: String,
    pub start: usize,
    pub end: usize,
    pub brace: bool,
}

/// The `[…]` and `{…}` arguments of a command whose name ends at from.
pub(crate) fn arguments_at(text: &str, from: usize) -> Vec<CommandArg> {
    let mut out = Vec::new();
    let mut end = from;
    loop {
        let (found, brace) = match optional_arg(text, end) {
            Some(o) => (o, false),
            None => match brace_arg(text, end) {
                Some(b) => (b, true),
                None => return out,
            },
        };
        end = found.end;
        out.push(CommandArg {
            start: found.end - found.arg.len() - 2,
            end: found.end,
            arg: found.arg,
            brace,
        });
    }
}

static COMMAND: LazyLock<Regex> = LazyLock::new(|| regex(r"\\[A-Za-z@]+\*?"));
static LETTER: LazyLock<Regex> = LazyLock::new(|| regex(r"\p{L}"));
static LENGTH: LazyLock<Regex> =
    LazyLock::new(|| regex(r"^\s*-?\d*\.?\d+\s*(?:pt|mm|cm|in|em|ex|bp|pc|sp)\s*$"));
static MIX: LazyLock<Regex> =
    LazyLock::new(|| regex(r"^\s*[A-Za-z]+(?:!\d*\.?\d+)+(?:![A-Za-z]+)?\s*$"));

/// Whether an argument reads as words: letters outside commands, no key=value, no length, no
/// colour mix (red!20).
pub(crate) fn textual(arg: &str) -> bool {
    LETTER.is_match(&COMMAND.replace_all(arg, " "))
        && !arg.contains('=')
        && !LENGTH.is_match(arg)
        && !MIX.is_match(arg)
}

fn colour_name(arg: &str) -> bool {
    xcolor(arg.trim()).is_some()
}

/// The `{arguments}` of a command that read as words, but a colour's name before the text it
/// colours: `\foo{orange}{Text}` is Text.
pub(crate) fn text_args(args: &[CommandArg]) -> Vec<&CommandArg> {
    let texts: Vec<&CommandArg> = args.iter().filter(|a| a.brace && textual(&a.arg)).collect();
    texts
        .iter()
        .enumerate()
        .filter(|(k, a)| {
            !(colour_name(&a.arg) && texts[k + 1..].iter().any(|b| !colour_name(&b.arg)))
        })
        .map(|(_, a)| *a)
        .collect()
}

static NAME: LazyLock<Regex> = LazyLock::new(|| regex(r"^\\([A-Za-z@]+)\*?"));

/// An unknown command's text, from its raw TeX: the `{arguments}` that read as words,
/// `\raisebox{1pt}{Up}` is Up; else None.
pub(crate) fn command_text(raw: &str) -> Option<String> {
    let name = NAME.captures(raw)?;
    if SETTING.is_match(&name[1]) {
        return None;
    }
    let args = arguments_at(raw, name.get(0)?.end());
    let texts = text_args(&args);
    (!texts.is_empty()).then(|| {
        texts
            .iter()
            .map(|a| a.arg.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_commands_text_is_its_wordy_arguments() {
        assert_eq!(command_text("\\raisebox{1pt}{Up}").as_deref(), Some("Up"));
        assert_eq!(
            command_text("\\cvitem{Languages}{English}").as_deref(),
            Some("Languages English")
        );
        assert_eq!(command_text("\\sethlcolor{yellow}"), None);
        assert_eq!(
            command_text("\\foo{orange}{bright words}").as_deref(),
            Some("bright words")
        );
        assert_eq!(
            command_text("\\qux{red!20}{mixed words}").as_deref(),
            Some("mixed words")
        );
        assert_eq!(
            command_text("\\quux{blue}{2pt}{tinted}").as_deref(),
            Some("tinted")
        );
        assert_eq!(
            command_text("\\cvitem{Colour}{red}").as_deref(),
            Some("Colour red")
        );
        assert_eq!(
            command_text("\\resizebox{2cm}{!}{Outlet}").as_deref(),
            Some("Outlet")
        );
        let args = arguments_at("\\x[a]{b} c", 2);
        assert_eq!((args[0].start, args[0].end, args[1].start), (2, 5, 5));
    }
}
