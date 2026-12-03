//! Pinpoints the exact offending character or token on a source line for a [`Diagnostic`],
//! and scans source text for missing Unicode characters when TeX omits the file or line number.

use super::Diagnostic;
use super::missing_char;
use std::ops::Range;

/// Returns the portion of a TeX line before any unescaped `%` comment.
pub fn strip_tex_comment(line: &str) -> &str {
    let mut escaped = false;
    for (i, ch) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
        } else if ch == '%' {
            return &line[..i];
        }
    }
    line
}

/// Finds every non-comment occurrence of `ch` in `source`, returning `(line_1based, col_0based_chars, byte_range_in_line)`.
pub fn find_char_occurrences(source: &str, ch: char) -> Vec<(u32, u32, Range<usize>)> {
    let mut out = Vec::new();
    for (line_ix, raw_line) in source.split('\n').enumerate() {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        let code = strip_tex_comment(line);
        for (char_ix, (byte_ix, c)) in code.char_indices().enumerate() {
            if c == ch {
                let Ok(line_num) = u32::try_from(line_ix + 1) else {
                    break;
                };
                let Ok(col_num) = u32::try_from(char_ix) else {
                    break;
                };
                out.push((line_num, col_num, byte_ix..byte_ix + c.len_utf8()));
            }
        }
    }
    out
}

/// Formats a short readable snippet around `range` on `line`, rendering invisible characters as
/// `⟪U+XXXX⟫` and visible characters as `⟪ch⟫` so the user can see where the problem sits.
pub fn format_char_context(line: &str, range: Range<usize>, ch: char) -> String {
    let start = range.start.min(line.len());
    let end = range.end.min(line.len());
    if !line.is_char_boundary(start) || !line.is_char_boundary(end) || start > end {
        return String::new();
    }
    let before = &line[..start];
    let after = &line[end..];
    let before_chars: Vec<char> = before.chars().collect();
    let after_chars: Vec<char> = after.chars().collect();
    let keep = 24;
    let lead_cut = before_chars.len().saturating_sub(keep);
    let prefix: String = before_chars[lead_cut..].iter().collect();
    let suffix: String = after_chars[..after_chars.len().min(keep)].iter().collect();
    let marker = if missing_char::is_invisible(ch) || ch.is_control() {
        format!("⟪U+{:04X}⟫", ch as u32)
    } else {
        format!("⟪{ch}⟫")
    };
    let mut out = String::new();
    if lead_cut > 0 {
        out.push('…');
    }
    out.push_str(prefix.trim_start());
    out.push_str(&marker);
    out.push_str(suffix.trim_end());
    if after_chars.len() > keep {
        out.push('…');
    }
    out
}

/// Returns the exact byte range within `line` (without trailing newline) that `diagnostic` points
/// to, or `None` when the line-level fallback should be used.
pub fn pinpoint_in_line(line: &str, diagnostic: &Diagnostic) -> Option<Range<usize>> {
    // 1. Missing character: highlight the exact character (at column if known, else first in code).
    if let Some(ch) = diagnostic.missing_char() {
        if let Some(col) = diagnostic.column
            && let Some((byte_ix, c)) = line.char_indices().nth(col as usize)
            && c == ch
        {
            return Some(byte_ix..byte_ix + c.len_utf8());
        }
        let code = strip_tex_comment(line);
        if let Some(byte_ix) = code.find(ch) {
            return Some(byte_ix..byte_ix + ch.len_utf8());
        }
    }

    // 2. Explicit column (Typst or pre-resolved): highlight the token starting at `column`.
    if let Some(col) = diagnostic.column {
        let trimmed_end = line.trim_end().len();
        let (byte_ix, ch) = line.char_indices().nth(col as usize)?;
        let start = byte_ix.min(trimmed_end);
        let word_end = line[start..]
            .find(char::is_whitespace)
            .map_or(trimmed_end, |len| start + len);
        let min_end = (start + ch.len_utf8()).min(trimmed_end);
        let end = word_end.max(min_end).min(trimmed_end);
        return (start < end).then_some(start..end);
    }

    // 3. TeX `l.N ...` context line: TeX stops right after the offending token.
    if let Some(ctx) = diagnostic.context.as_deref()
        && let Some(range) = pinpoint_from_context(line, ctx)
    {
        return Some(range);
    }

    // 4. Heuristic pinpointing from the diagnostic message itself.
    pinpoint_from_message(line, &diagnostic.message)
}

fn pinpoint_from_context(line: &str, context: &str) -> Option<Range<usize>> {
    let snippet = strip_l_prefix(context).trim();
    if snippet.is_empty() {
        return None;
    }
    // Strip leading `...` when TeX truncated the beginning of a long line.
    let needle = snippet.strip_prefix("...").unwrap_or(snippet).trim();
    if needle.is_empty() {
        return None;
    }
    // Exact prefix match on the source line: the error is at the end of `needle`.
    if let Some(pos) = line.find(needle) {
        let end = pos + needle.len();
        let last_token = last_tex_token(needle);
        if !last_token.is_empty() && end >= last_token.len() {
            let start = end - last_token.len();
            if line.is_char_boundary(start) && line.is_char_boundary(end) {
                return Some(start..end);
            }
        }
        return Some(pos..end);
    }
    // Fallback: match the last multi-char token (e.g. `\badcommand`) on the line.
    let token = last_tex_token(needle);
    if token.len() > 1
        && let Some(at) = line.rfind(token)
    {
        return Some(at..at + token.len());
    }
    None
}

fn strip_l_prefix(ctx: &str) -> &str {
    let trimmed = ctx.trim_start();
    if let Some(rest) = trimmed.strip_prefix("l.") {
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 {
            return &rest[digits..];
        }
    }
    trimmed
}

/// Extracts the final TeX token at the end of a context snippet: a `\command`, `{`, `}`, `$`,
/// `_`, `^`, `&`, or the last non-whitespace word.
fn last_tex_token(s: &str) -> &str {
    let s = s.trim_end();
    if s.is_empty() {
        return "";
    }
    let last_ch = s.chars().next_back().unwrap_or(' ');
    // Single-character TeX delimiter/special at the very end (unless escaped with `\`).
    if matches!(last_ch, '{' | '}' | '$' | '_' | '^' | '&') {
        let start = s.len() - last_ch.len_utf8();
        let escaped = start > 0 && s[..start].ends_with('\\');
        return if escaped {
            &s[start - 1..]
        } else {
            &s[start..]
        };
    }
    // Trailing `\command` (e.g. `foo\badcmd` without whitespace before `\`).
    if last_ch.is_ascii_alphabetic() {
        let word_start = s
            .rfind(|c: char| !c.is_ascii_alphabetic())
            .map_or(0, |i| i + s[i..].chars().next().map_or(1, char::len_utf8));
        if word_start > 0 && s[..word_start].ends_with('\\') {
            return &s[word_start - 1..];
        }
    }
    s.split_whitespace().last().unwrap_or("")
}

fn pinpoint_from_message(line: &str, message: &str) -> Option<Range<usize>> {
    let msg = message.trim().trim_end_matches('.');
    let code = strip_tex_comment(line);

    // Extra closing brace / group
    if matches!(
        msg,
        "Too many }'s"
            | "Extra }, or forgotten $"
            | "Extra }, or forgotten \\endgroup"
            | "Extra \\endgroup"
    ) && let Some(range) = find_extra_closing_brace(code)
    {
        return Some(range);
    }

    // Unclosed opening brace
    if matches!(msg, "Missing } inserted" | "Runaway argument?")
        && let Some(range) = find_unclosed_opening_brace(code)
    {
        return Some(range);
    }

    // Missing $ inserted: bare `_` or `^` outside math mode
    if msg == "Missing $ inserted"
        && let Some(range) = find_bare_math_token(code)
    {
        return Some(range);
    }

    // Environment mismatch: `\begin{foo} on input line N ended by \end{bar}`
    if let Some(after) = msg.split("ended by ").nth(1) {
        let token = after.trim().trim_end_matches('.');
        if !token.is_empty()
            && let Some(at) = code.find(token)
        {
            return Some(at..at + token.len());
        }
    }

    // Undefined reference / citation: `Reference `foo' on page ...` or `Citation 'bar' ...`
    if (msg.starts_with("Reference ") || msg.starts_with("Citation "))
        && let Some(key) = extract_quoted_key(msg)
        && let Some(at) = code.find(key)
    {
        return Some(at..at + key.len());
    }

    None
}

fn find_extra_closing_brace(code: &str) -> Option<Range<usize>> {
    let mut depth: i32 = 0;
    let mut escaped = false;
    for (i, ch) in code.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' => escaped = true,
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth < 0 {
                    return Some(i..i + 1);
                }
            }
            _ => {}
        }
    }
    None
}

fn find_unclosed_opening_brace(code: &str) -> Option<Range<usize>> {
    let mut stack = Vec::new();
    let mut escaped = false;
    for (i, ch) in code.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' => escaped = true,
            '{' => stack.push(i),
            '}' => {
                stack.pop();
            }
            _ => {}
        }
    }
    stack.last().map(|&i| i..i + 1)
}

fn find_bare_math_token(code: &str) -> Option<Range<usize>> {
    let mut in_math = false;
    let mut escaped = false;
    for (i, ch) in code.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' => escaped = true,
            '$' => in_math = !in_math,
            '_' | '^' if !in_math => return Some(i..i + 1),
            _ => {}
        }
    }
    None
}

fn extract_quoted_key(msg: &str) -> Option<&str> {
    let start = msg.find('`').or_else(|| msg.find('\''))? + 1;
    let rest = &msg[start..];
    let end = rest.find('\'')?;
    let key = &rest[..end];
    (!key.is_empty()).then_some(key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::log_parser::{DiagnosticKind, Severity};

    fn diag(message: &str, context: Option<&str>) -> Diagnostic {
        Diagnostic {
            path: None,
            line: Some(1),
            column: None,
            severity: Severity::Error,
            message: message.into(),
            kind: DiagnosticKind::General,
            context: context.map(Into::into),
        }
    }

    #[test]
    fn pinpoints_invisible_and_math_missing_chars() {
        let line = "Hello \u{200B}world and 𝑇 = 1";
        let d_zwsp = diag(
            "Missing character: There is no \u{FFFD}\u{FFFD}\u{FFFD} (\"200B) in font cmr8!",
            None,
        );
        let r = pinpoint_in_line(line, &d_zwsp).unwrap();
        assert_eq!(&line[r.clone()], "\u{200B}");
        assert_eq!(
            format_char_context(line, r, '\u{200B}'),
            "Hello ⟪U+200B⟫world and 𝑇 = 1"
        );

        let d_math = diag(
            "Missing character: There is no \u{FFFD} (\"1D447) in font cmr8!",
            None,
        );
        let r = pinpoint_in_line(line, &d_math).unwrap();
        assert_eq!(&line[r], "𝑇");
    }

    #[test]
    fn skips_comments_when_scanning_for_missing_chars() {
        let src = "% comment with \u{200B}\nreal \u{200B} text\n";
        let occ = find_char_occurrences(src, '\u{200B}');
        assert_eq!(occ.len(), 1);
        assert_eq!(occ[0].0, 2); // 1-based line 2
        assert_eq!(occ[0].1, 5); // 0-based char col 5
    }

    #[test]
    fn pinpoints_braces_math_refs_and_context_tokens() {
        let line = r"\section{Results}}";
        let d = diag("Too many }'s", None);
        let r = pinpoint_in_line(line, &d).unwrap();
        assert_eq!(r, 17..18);
        assert_eq!(&line[r], "}");

        let line2 = r"\textbf{unclosed text";
        let d2 = diag("Missing } inserted", None);
        let r2 = pinpoint_in_line(line2, &d2).unwrap();
        assert_eq!(&line2[r2], "{");

        let line3 = r"foo_bar is unescaped";
        let d3 = diag("Missing $ inserted", None);
        let r3 = pinpoint_in_line(line3, &d3).unwrap();
        assert_eq!(&line3[r3], "_");

        let line4 = r"See \ref{fig:missing} for details.";
        let d4 = diag("Reference `fig:missing' on page 2 undefined", None);
        let r4 = pinpoint_in_line(line4, &d4).unwrap();
        assert_eq!(&line4[r4], "fig:missing");

        let line5 = r"Some \badcmd{x} here";
        let d5 = diag("Undefined control sequence", Some(r"l.5 Some \badcmd"));
        let r5 = pinpoint_in_line(line5, &d5).unwrap();
        assert_eq!(&line5[r5], r"\badcmd");
    }
}
