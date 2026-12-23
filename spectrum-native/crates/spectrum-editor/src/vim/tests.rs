//! Vim command sequences on a document: a stand-in editor that carries out the [`Op`]s as the
//! view does (typing in Insert mode is the editor's, so the stand-in types it).

use super::*;
use spectrum_i18n::{Locale, Message as _};

/// The pill's message in en-AU.
fn said(d: &Doc) -> Option<String> {
    let (key, named) = d.vim.message.as_ref()?;
    Some(key.fill(Locale::EnAu, &[("command", named), ("pattern", named)]))
}

struct Doc {
    text: String,
    cursor: usize,
    anchor: usize,
    vim: Vim,
    clipboard: Option<String>,
    clipboard_reads: std::cell::Cell<usize>,
    history: Vec<(String, usize)>,
    grouped: bool,
    dispatched: Vec<&'static str>,
}

impl Doc {
    fn new(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            cursor: 0,
            anchor: 0,
            vim: Vim::default(),
            clipboard: None,
            clipboard_reads: std::cell::Cell::default(),
            history: Vec::new(),
            grouped: false,
            dispatched: Vec::new(),
        }
    }

    /// Keys as Vim writes them: each character is a key; `<esc>`, `<cr>`, `<bs>`, `<c-r>` and
    /// the like are named keys.
    fn keys(&mut self, keys: &str) -> &mut Self {
        let mut rest = keys;
        while let Some(c) = rest.chars().next() {
            let key = if c == '<'
                && rest.contains('>')
                && rest.len() > 2
                && rest[1..].starts_with(|c: char| c.is_ascii_alphabetic())
            {
                let end = rest.find('>').unwrap();
                let name = &rest[1..end];
                rest = &rest[end + 1..];
                match name {
                    "esc" => "escape".to_owned(),
                    "cr" => "enter".to_owned(),
                    "bs" => "backspace".to_owned(),
                    n if n.starts_with("c-") => format!("ctrl-{}", &n[2..]),
                    n => n.to_owned(),
                }
            } else {
                rest = &rest[c.len_utf8()..];
                c.to_string()
            };
            self.key(&key);
        }
        self
    }

    fn key(&mut self, key: &str) {
        // the view hands over no text for a key that shouldn't need it
        let text = if self.vim.reads_text(key) {
            self.text.clone()
        } else {
            String::new()
        };
        let ctx = Ctx {
            text: &text,
            anchor: self.anchor,
            cursor: self.cursor,
            clipboard: &|| {
                self.clipboard_reads.set(self.clipboard_reads.get() + 1);
                self.clipboard.clone()
            },
            page: 20,
        };
        let outcome = self.vim.key(key, &ctx);
        if !outcome.consumed {
            // the editor's own keys: typing in Insert mode
            if self.vim.mode() == VimMode::Insert {
                match key {
                    "backspace" => self.apply(&Op::Backspace),
                    "enter" => self.apply(&Op::Newline),
                    k if k.chars().count() == 1 => self.apply(&Op::Type(k.to_owned())),
                    _ => {}
                }
            }
            return;
        }
        for op in &outcome.ops {
            self.apply(op);
        }
        if !outcome.replay.is_empty() {
            self.vim.set_replaying(true);
            for key in &outcome.replay {
                self.key(key);
            }
            self.vim.set_replaying(false);
        }
    }

    fn snapshot(&mut self) {
        if !self.grouped {
            self.history.push((self.text.clone(), self.cursor));
        }
    }

    fn apply(&mut self, op: &Op) {
        match op {
            Op::Select { anchor, head } => {
                self.anchor = *anchor;
                self.cursor = *head;
            }
            Op::Edit { edits, cursor } => {
                self.snapshot();
                let mut edits = edits.clone();
                edits.sort_by_key(|(r, _)| std::cmp::Reverse(r.start));
                for (range, with) in edits {
                    self.text.replace_range(range, &with);
                }
                self.cursor = *cursor;
                self.anchor = *cursor;
            }
            Op::Undo => {
                if let Some((text, cursor)) = self.history.pop() {
                    self.text = text;
                    self.cursor = cursor;
                }
            }
            Op::Redo => {}
            Op::BeginGroup => {
                self.snapshot();
                self.grouped = true;
            }
            Op::EndGroup => self.grouped = false,
            Op::Type(t) => {
                self.snapshot();
                self.text.insert_str(self.cursor, t);
                self.cursor += t.len();
            }
            Op::Backspace => {
                self.snapshot();
                if self.cursor > 0 {
                    let p = m::prev(&self.text, self.cursor);
                    self.text.replace_range(p..self.cursor, "");
                    self.cursor = p;
                }
            }
            Op::Newline => {
                self.snapshot();
                self.text.insert(self.cursor, '\n');
                self.cursor += 1;
            }
            Op::Clipboard(t) => self.clipboard = Some(t.clone()),
            Op::Dispatch(name) => self.dispatched.push(name),
        }
        if !matches!(op, Op::Select { .. }) {
            self.anchor = self.cursor;
        }
    }

    fn selected(&self) -> &str {
        &self.text[self.anchor.min(self.cursor)..self.anchor.max(self.cursor)]
    }
}

fn at(doc: &Doc) -> (usize, &str) {
    (doc.cursor, &doc.text)
}

#[test]
fn motions_land_where_vim_puts_them() {
    let mut d = Doc::new("hello world, foo\n  bar baz\n\nend");
    assert_eq!(d.keys("w").cursor, 6);
    assert_eq!(d.keys("w").cursor, 11, "punctuation is a word");
    assert_eq!(d.keys("W").cursor, 13);
    assert_eq!(d.keys("b").cursor, 11);
    assert_eq!(d.keys("e").cursor, 15);
    assert_eq!(d.keys("0").cursor, 0);
    assert_eq!(d.keys("$").cursor, 15, "on the last character");
    assert_eq!(d.keys("j").cursor, 25, "j keeps the column, clamped");
    assert_eq!(d.keys("^").cursor, 19);
    assert_eq!(d.keys("}").cursor, 27, "the empty line");
    assert_eq!(d.keys("G").cursor, 28);
    assert_eq!(d.keys("gg").cursor, 0);
    assert_eq!(d.keys("2G").cursor, 19);
    assert_eq!(d.keys("fz").cursor, 25);
    assert_eq!(d.keys("Fa").cursor, 24);
    assert_eq!(d.keys("0tb").cursor, 18);
    assert_eq!(d.keys(";").cursor, 22, "t stays before the same match");
    assert_eq!(d.keys("3l").cursor, 25);
    assert_eq!(d.keys("10h").cursor, 17, "h stops at the line's start");
}

#[test]
fn operators_take_motions_doubles_and_counts() {
    let mut d = Doc::new("one two three four\nline two\nline three");
    d.keys("dw");
    assert_eq!(at(&d), (0, "two three four\nline two\nline three"));
    d.keys("d2w");
    assert_eq!(d.text, "four\nline two\nline three");
    d.keys("dd");
    assert_eq!(at(&d), (0, "line two\nline three"));
    d.keys("wD");
    assert_eq!(at(&d), (4, "line \nline three"));
    d.keys("ggdj");
    assert_eq!(d.text, "", "dj takes both lines");
    d.keys("u");
    assert_eq!(d.text, "line \nline three");

    let mut d = Doc::new("a b c d e");
    d.keys("3x");
    assert_eq!(d.text, " c d e");
    d.keys("$X");
    assert_eq!(d.text, " c de");
    d.keys("0dfc");
    assert_eq!(d.text, " de");
    d.keys("de");
    assert_eq!(d.text, "", "de from a space takes the next word");
}

#[test]
fn change_types_and_dot_repeats() {
    let mut d = Doc::new("alpha beta gamma");
    d.keys("cwnew<esc>");
    assert_eq!(at(&d), (2, "new beta gamma"), "Escape steps back one");
    d.keys("w.");
    assert_eq!(d.text, "new new gamma");
    d.keys("w.");
    assert_eq!(d.text, "new new new");
    d.keys("u");
    assert_eq!(d.text, "new new gamma", "an insert is one undo step");

    let mut d = Doc::new("x one\nx two\nx three");
    d.keys("dw");
    d.keys("j0.");
    assert_eq!(d.text, "one\ntwo\nx three");
    d.keys("A!<esc>j.");
    assert_eq!(d.text, "one\ntwo!\nx three!");
    d.keys("ggoadded<esc>");
    assert_eq!(d.text, "one\nadded\ntwo!\nx three!");
    d.keys("Otop<esc>");
    assert_eq!(d.text, "one\ntop\nadded\ntwo!\nx three!");
    d.keys("ccswap<esc>");
    assert_eq!(d.text, "one\nswap\nadded\ntwo!\nx three!");
}

#[test]
fn yank_put_and_registers() {
    let mut d = Doc::new("first\nsecond");
    d.keys("yyp");
    assert_eq!(at(&d), (6, "first\nfirst\nsecond"));
    d.keys("ggyiwjP");
    assert_eq!(d.text, "first\nfirstfirst\nsecond");
    d.keys("G\"ayy\"_ddgg\"ap");
    assert_eq!(d.text, "first\nsecond\nfirstfirst");
    d.keys("\"+yy");
    assert_eq!(d.clipboard.as_deref(), Some("second\n"));
    d.clipboard = Some("clip".into());
    d.keys("$\"+p");
    assert_eq!(d.text, "first\nsecondclip\nfirstfirst");
    // a deleted line goes to "1, the one before to "2
    d.keys("ggddjdd\"2p");
    assert_eq!(d.text, "secondclip\nfirst");
}

#[test]
fn small_commands() {
    let mut d = Doc::new("hello World\n    next\nlast");
    d.keys("~~");
    assert_eq!(at(&d), (2, "HEllo World\n    next\nlast"));
    d.keys("rX");
    assert_eq!(d.text, "HEXlo World\n    next\nlast");
    d.keys("J");
    assert_eq!(d.text, "HEXlo World next\nlast", "J takes the indent");
    d.keys(">>");
    assert_eq!(d.text, "    HEXlo World next\nlast");
    d.keys("<<");
    assert_eq!(d.text, "HEXlo World next\nlast");
    d.keys("2>>");
    assert_eq!(d.text, "    HEXlo World next\n    last");
    d.keys("Ystart<esc>");
    assert_eq!(d.vim.registers[&'0'].text, "    HEXlo World next");
}

#[test]
fn text_objects() {
    let mut d = Doc::new("f(a, (b)) and \"quoted text\" here");
    d.keys("faci(x<esc>");
    assert_eq!(
        d.text, "f(x) and \"quoted text\" here",
        "i( around the cursor's a"
    );
    d.keys("ftdi\"");
    assert_eq!(d.text, "f(x) and \"\" here");
    d.keys("u0fqda\"");
    assert_eq!(d.text, "f(x) and  here");
    d.keys("0fadaw");
    assert_eq!(d.text, "f(x) here", "aw takes the spaces after");
    let mut d = Doc::new("\\textbf{bold words}");
    d.keys("foci{x<esc>");
    assert_eq!(d.text, "\\textbf{x}");
}

#[test]
fn visual_modes() {
    let mut d = Doc::new("one two three\nfour five\nsix");
    d.keys("vee");
    assert_eq!(d.vim.mode(), VimMode::Visual);
    assert_eq!(d.selected(), "one two");
    d.keys("d");
    assert_eq!(d.text, " three\nfour five\nsix");
    assert_eq!(d.vim.mode(), VimMode::Normal);
    d.keys("jVjy");
    assert_eq!(
        d.vim.registers[&'"'],
        Register {
            text: "four five\nsix".into(),
            linewise: true
        }
    );
    d.keys("ggVd");
    assert_eq!(d.text, "four five\nsix");
    d.keys("viwU");
    assert_eq!(d.text, "FOUR five\nsix");
    d.keys("wviwc5<esc>");
    assert_eq!(d.text, "FOUR 5\nsix");
    d.keys("v<esc>");
    assert_eq!(d.vim.mode(), VimMode::Normal);
}

#[test]
fn search_and_star() {
    let mut d = Doc::new("cat dog\ncat bird\ndog");
    d.keys("/dog<cr>");
    assert_eq!(d.cursor, 4);
    d.keys("n");
    assert_eq!(d.cursor, 17);
    d.keys("n");
    assert_eq!(d.cursor, 4, "wraps round");
    d.keys("N");
    assert_eq!(d.cursor, 17);
    d.keys("gg*");
    assert_eq!(d.cursor, 8);
    d.keys("?bird<cr>");
    assert_eq!(d.cursor, 12);
    d.keys("/zebra<cr>");
    assert_eq!(said(&d), Some("Pattern not found: zebra".into()));
    assert_eq!(d.cursor, 12);
}

#[test]
fn ex_commands() {
    let mut d = Doc::new("a b a\nb a b\nlast");
    d.keys(":w<cr>");
    assert_eq!(d.dispatched, ["spectrum::SaveFile"], "2.8's :w saves");
    d.keys(":2<cr>");
    assert_eq!(d.cursor, 6);
    d.keys(":s/a/X/<cr>");
    assert_eq!(d.text, "a b a\nb X b\nlast");
    d.keys(":%s/a/Y/g<cr>");
    assert_eq!(d.text, "Y b Y\nb X b\nlYst");
    d.keys(":1,2s/b/(&)/g<cr>");
    assert_eq!(d.text, "Y (b) Y\n(b) X (b)\nlYst");
    // patterns are the regex crate's, much as 2.8's were JavaScript's
    d.keys(":%s/(\\w)/<\\1>/<cr>");
    assert_eq!(d.text, "<Y> (b) Y\n(<b>) X (b)\n<l>Yst");
    d.keys(":3d<cr>");
    assert_eq!(at(&d), (10, "<Y> (b) Y\n(<b>) X (b)"));
    d.keys(":nonsense<cr>");
    assert_eq!(said(&d), Some("Not an editor command: nonsense".into()));
    d.keys(":wq<cr>");
    assert_eq!(
        d.dispatched,
        [
            "spectrum::SaveFile",
            "spectrum::SaveFile",
            "spectrum::CloseTab"
        ]
    );
    d.keys(":q<bs><bs>x");
    assert_eq!(
        d.vim.mode(),
        VimMode::Normal,
        "backspacing past : leaves the command line"
    );
    assert_eq!(d.text, "<Y> (b) Y\n<b>) X (b)");
}

#[test]
fn escape_with_nothing_pending_goes_to_the_editor() {
    let mut vim = Vim::default();
    let ctx = Ctx {
        text: "abc",
        anchor: 0,
        cursor: 0,
        clipboard: &|| None,
        page: 20,
    };
    assert!(!vim.key("escape", &ctx).consumed);
    assert!(vim.key("d", &ctx).consumed);
    assert!(vim.key("escape", &ctx).consumed, "Escape cancels the d");
    assert_eq!(vim.pending(), "");
    vim.key("2", &ctx);
    vim.key("d", &ctx);
    assert_eq!(vim.pending(), "2d");
}

/// editor-03
#[test]
fn find_on_an_empty_line_does_nothing() {
    for keys in ["fx", "tx", "dfx", "fo;", "fo,"] {
        let mut d = Doc::new("one\n\ntwo");
        d.keys("j");
        assert_eq!(d.cursor, 4);
        d.keys(keys);
        assert_eq!((d.cursor, d.text.as_str()), (4, "one\n\ntwo"), "{keys}");
    }
}

/// editor-04
#[test]
fn dot_after_changing_a_selection_types_no_commands() {
    let mut d = Doc::new("dig one two three");
    d.keys("wviwcdog<esc>");
    assert_eq!(d.text, "dig dog two three");
    d.keys("w.");
    assert_eq!(d.text, "dig dog dog three");
}

/// editor-04: `.` takes as much text as the selection the change was made to.
#[test]
fn dot_repeats_a_change_to_a_selection() {
    let after = |text: &str, keys: &str| {
        let mut d = Doc::new(text);
        d.keys(keys);
        d.text.clone()
    };
    // characters, deleted, replaced, and counted as characters in Chinese
    assert_eq!(after("abcdef", "vlx."), "ef");
    assert_eq!(after("abcdef", "vlrzll."), "zzzzef");
    assert_eq!(after("一二三四五", "vlx."), "五");
    // no further than the line's end
    assert_eq!(after("abc de\nfg", "vllxl."), " \nfg");
    // lines, and a selection over a line break
    assert_eq!(after("a\nb\nc\nd\ne", "Vjd."), "e");
    assert_eq!(after("a\nb\nc\nd", "VjJj."), "a b\nc d");
    assert_eq!(after("a\nb\nc", "V>j."), "    a\n    b\nc");
    assert_eq!(after("abc\ndef\nghi\njkl", "vjx."), "hi\njkl");
    // past the last line it stops at the end
    assert_eq!(after("a\nb\nc", "Vjd."), "");
    // a yank or a move in Visual mode is no change: `.` repeats the one before
    assert_eq!(after("abcdef", "xvly."), "cdef");
    // a named register comes back with the change
    assert_eq!(after("one two six", "\"ayiwwviw\"apw."), "one one one");
}

/// editor-05: what the mouse or another command selects is what Vim's keys act on.
#[test]
fn a_selection_made_outside_vim_is_visual_mode() {
    let mut d = Doc::new("one 二三 four\nfive\nsix");
    // forwards and backwards, `d` takes what is shown and no more
    for (anchor, cursor) in [(4, 10), (10, 4)] {
        (d.anchor, d.cursor) = (anchor, cursor);
        d.keys("d");
        assert_eq!(d.text, "one  four\nfive\nsix");
        assert_eq!(d.vim.mode(), VimMode::Normal);
        d.keys("u");
        assert_eq!(d.text, "one 二三 four\nfive\nsix");
    }
    // a motion goes on from its end
    (d.anchor, d.cursor) = (0, 3);
    d.keys("l");
    assert_eq!((d.selected(), d.vim.mode()), ("one ", VimMode::Visual));
    // a click ends it, and a count typed before it
    (d.anchor, d.cursor) = (17, 17);
    d.keys("x");
    assert_eq!(d.text, "one 二三 four\nfve\nsix");
    // lines that moved because of an edit above them stay lines
    d.keys("Vj");
    d.text.insert_str(0, "new\n");
    (d.anchor, d.cursor) = (d.anchor + 4, d.cursor + 4);
    d.keys("d");
    assert_eq!(d.text, "new\none 二三 four");
}

/// editor-09
#[test]
fn only_putting_from_the_clipboard_reads_it() {
    let mut d = Doc::new("one two");
    d.clipboard = Some("clip".into());
    d.keys("wihello <esc>yiwp.\"+yy");
    assert_eq!(d.clipboard_reads.get(), 0);
    d.keys("\"+p");
    assert_eq!(d.clipboard_reads.get(), 1);
}

/// The text after some keys.
fn after(text: &str, keys: &str) -> String {
    Doc::new(text).keys(keys).text.clone()
}

/// editor-10: a command Vim has and this doesn't changes nothing, whatever its later keys mean
/// by themselves.
#[test]
fn unsupported_commands_change_nothing() {
    let text = "one two\nthree\n\nfour";
    for keys in [
        "gqip", "gqq", "gqgq", "=ip", "==", "!ip", "gwap", "g?iw", "zfip", "g;", "gJ", "gi", "grx",
        "ma", "mx", "qa", "@a", "'a", "`x", "[s", "]p", "ZZ", "Rabc", "K", "Q", "&", "ds", "yd",
        "d'a", "dp", "dJ", "vgq", "v=", "vma",
    ] {
        let mut d = Doc::new(text);
        d.keys(keys);
        assert_eq!(d.text, text, "{keys}");
        assert_ne!(d.vim.mode(), VimMode::Insert, "{keys}");
        d.keys("<esc><esc>x");
        assert_eq!(d.text.len(), text.len() - 1, "{keys} is over");
    }
    let mut d = Doc::new(text);
    d.keys("gqip");
    assert_eq!(said(&d), Some("Not an editor command: gq".into()));
    d.keys("ma");
    assert_eq!(said(&d), Some("Not an editor command: ma".into()));
    // a motion with nowhere to go is no such thing
    d.keys("%");
    assert_eq!(said(&d), None);
}

#[test]
fn case_operators() {
    assert_eq!(after("word two", "gUiw"), "WORD two");
    assert_eq!(after("word two", "gUiww."), "WORD TWO");
    assert_eq!(after("ONE Two\nTHREE", "guu"), "one two\nTHREE");
    assert_eq!(after("one\ntwo\nthree", "gUj"), "ONE\nTWO\nthree");
    assert_eq!(after("one two", "gUgU"), "ONE TWO");
    assert_eq!(after("One tWo", "g~~"), "oNE TwO");
    assert_eq!(after("One tWo", "vegU"), "ONE tWo");
    // ß has two capitals
    assert_eq!(after("Straße x", "viwU"), "STRASSE x");
    assert_eq!(after("Straße x", "gUiw"), "STRASSE x");
    let mut d = Doc::new("ßa");
    d.keys("~");
    assert_eq!(at(&d), (2, "SSa"));
}

#[test]
fn paragraph_objects() {
    let text = "a\nb\n\nc\n  \nd";
    assert_eq!(after(text, "dip"), "\nc\n  \nd");
    assert_eq!(after(text, "jdap"), "c\n  \nd");
    assert_eq!(
        after(text, "Gdap"),
        "a\nb\n\nc",
        "with none after, those before"
    );
    assert_eq!(after(text, "2jdip"), "a\nb\nc\n  \nd");
    let mut d = Doc::new(text);
    d.keys("vip");
    assert_eq!((d.selected(), d.vim.mode()), ("a\nb", VimMode::VisualLine));
}

#[test]
fn motions_that_cannot_go_take_nothing() {
    assert_eq!(after("one\ntwo", "dk"), "one\ntwo");
    assert_eq!(after("one\ntwo", "jdj"), "one\ntwo");
    assert_eq!(
        after("one\ntwo", "d5j"),
        "",
        "part of the way is some of it"
    );
    let mut d = Doc::new("one two.\n\nthree");
    d.keys("Gge");
    assert_eq!(d.cursor, 9, "an empty line is a word");
    d.keys("ge");
    assert_eq!(d.cursor, 7);
    d.keys("ge");
    assert_eq!(d.cursor, 6);
    d.keys("ge");
    assert_eq!(d.cursor, 2, "the word's end, not its start");
    d.keys("ge");
    assert_eq!(d.cursor, 0);
    let mut d = Doc::new("字　二");
    d.keys("$ge");
    assert_eq!(d.cursor, 0, "over a full-width space");
}

#[test]
fn searches_after_an_operator_and_by_line() {
    let mut d = Doc::new("one word two word\n\\section{a}\nx \\section\n\\section{b}");
    d.keys("d/word<cr>");
    assert_eq!(
        d.text,
        "word two word\n\\section{a}\nx \\section\n\\section{b}"
    );
    d.keys("l.");
    assert_eq!(d.text, "wword\n\\section{a}\nx \\section\n\\section{b}");
    d.keys("gg/^\\\\section<cr>n");
    assert_eq!(d.cursor, d.text.rfind("\\section").unwrap());
    // Escape and a pattern that isn't there drop the operator
    assert_eq!(after("a b c", "d/b<esc>x"), " b c");
    assert_eq!(after("a b c", "d/z<cr>x"), " b c");
    assert_eq!(after("a b c", "c/c<cr>X<esc>"), "Xc");
    assert_eq!(after("a b b b", "2d/b<cr>"), "b b");
    let mut d = Doc::new("a b c");
    d.keys("v/c<cr>");
    assert_eq!(
        d.selected(),
        "a b c",
        "a search in Visual mode selects up to it"
    );
}

#[test]
fn substitutions_refuse_what_they_cannot_do() {
    let text = "a a\na\na";
    let after_ex = |keys: &str| {
        let mut d = Doc::new(text);
        d.keys(keys);
        (d.text.clone(), said(&d))
    };
    let unchanged = |said: &str| (text.to_owned(), Some(said.to_owned()));
    assert_eq!(
        after_ex(":s/a/b/gc<cr>"),
        unchanged("Flag not supported: c")
    );
    assert_eq!(
        after_ex(":%s//b/g<cr>"),
        unchanged("No earlier search to repeat")
    );
    assert_eq!(after_ex(":2,9d<cr>"), unchanged("No such lines: 2,9d"));
    assert_eq!(
        after_ex(":3,1s/a/b/<cr>"),
        unchanged("No such lines: 3,1s/a/b/")
    );
    assert_eq!(after_ex("Vj:s/a/b/<cr>").0, "b a\nb\na");
    assert_eq!(
        after_ex("Vj:s/a/b/<cr>x").0,
        "b a\n\na",
        "Normal mode again"
    );
    assert_eq!(after_ex(":%s/ /\\r/<cr>").0, "a\na\na\na");
    assert_eq!(after_ex("/a<cr>:%s//b/g<cr>").0, "b b\nb\nb");
    assert_eq!(after_ex(":.,+1s/a/b/<cr>").0, "b a\nb\na");
    assert_eq!(after_ex(":2,$s/a/b/<cr>").0, "a a\nb\nb");
}

#[test]
fn ex_lines_and_global() {
    let text = "one\nkeep\none two\nlast one";
    let mut d = Doc::new(text);
    d.keys(":+2<cr>");
    assert_eq!(d.cursor, 9);
    d.keys(":-1<cr>");
    assert_eq!(d.cursor, 4);
    d.keys(":99<cr>");
    assert_eq!(d.cursor, 17);
    d.keys(":1,2d<cr>");
    assert_eq!(at(&d), (0, "one two\nlast one"));
    d.keys("p");
    assert_eq!(d.text, "one two\none\nkeep\nlast one", "what :d took");
    assert_eq!(after(text, ":g/one/d<cr>"), "keep");
    assert_eq!(after(text, ":g/^one/d<cr>"), "keep\nlast one");
    assert_eq!(after(text, ":v/one/d<cr>"), "one\none two\nlast one");
    assert_eq!(after(text, ":g!/one/d<cr>"), "one\none two\nlast one");
    assert_eq!(after(text, ":g/one/s//1/<cr>"), "1\nkeep\n1 two\nlast 1");
    assert_eq!(after(text, ":g/./d<cr>"), "");
    let mut d = Doc::new(text);
    d.keys(":g/one/normal x<cr>");
    assert_eq!(
        said(&d),
        Some("Not an editor command: g/one/normal x".into())
    );
    assert_eq!(d.text, text);
}

#[test]
fn dot_repeats_a_line_deleted_and_not_a_yank() {
    assert_eq!(after("a\nb\nc\nd", "dd."), "c\nd");
    assert_eq!(after("a\nb\nc", ">>j."), "    a\n    b\nc");
    assert_eq!(after("abc def", "xyw."), "c def");
}

/// editor-11
#[test]
fn letters_and_emoji_of_several_parts_stay_whole() {
    let family = "👨‍👩‍👧";
    assert_eq!(after(&format!("{family}ab"), "x"), "ab");
    assert_eq!(after("cafe\u{301} x", "4lx"), "cafe\u{301}x");
    assert_eq!(after("e\u{301}a", "x"), "a");
    assert_eq!(after("e\u{301}a", "re"), "ea");
    assert_eq!(after("e\u{301}a", "vrz"), "za");
    assert_eq!(after("ae\u{301}b", "lylp"), "ae\u{301}e\u{301}b");
    assert_eq!(after("cafe\u{301}s x", "dw"), "x");
    assert_eq!(after("cafe\u{301}s x", "$bbiz<esc>"), "zcafe\u{301}s x");
    assert_eq!(after("cafe\u{301}s x", "ea!<esc>"), "cafe\u{301}s! x");
    assert_eq!(
        after("e\u{301}e\u{301}x\nabc", "2ljx"),
        "e\u{301}e\u{301}x\nab"
    );
}
