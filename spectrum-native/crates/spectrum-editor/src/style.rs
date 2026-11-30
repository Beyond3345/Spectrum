//! From highlight roles to a theme's colours. A theme sets six syntax colours (2.8's roles:
//! commands, comments, brackets, maths, arguments, environments) and the text colour; the 28
//! roles of the language layer fold onto those, so the page stays calm.

use gpui::Hsla;
use spectrum_theme::EditorColours;

use crate::HighlightRole;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Face {
    Plain,
    Bold,
    Italic,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RoleStyle {
    pub colour: Hsla,
    pub face: Face,
    pub strike: bool,
}

pub(crate) fn role_style(role: HighlightRole, c: &EditorColours) -> RoleStyle {
    use HighlightRole as R;
    let (colour, face) = match role {
        R::Comment => (c.comment, Face::Italic),
        R::Strikethrough => (c.comment, Face::Plain),
        R::Command | R::Keyword | R::HeadingMarker | R::ListMarker | R::Escape => {
            (c.command, Face::Plain)
        }
        R::Environment | R::Field | R::Label => (c.environment, Face::Plain),
        R::Bracket => (c.bracket, Face::Plain),
        R::Math | R::MathDelimiter | R::Number | R::Constant | R::Placeholder => {
            (c.math, Face::Plain)
        }
        R::String | R::Code | R::Reference | R::Citation | R::Link => (c.argument, Face::Plain),
        R::Delimiter | R::Operator | R::Variable | R::Quote => (c.foreground, Face::Plain),
        R::Heading | R::Strong => (c.foreground, Face::Bold),
        R::Emphasis => (c.foreground, Face::Italic),
    };
    RoleStyle {
        colour,
        face,
        strike: role == R::Strikethrough,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use spectrum_theme::EditorTheme;

    /// WCAG relative luminance of an opaque colour.
    fn luminance(c: Hsla) -> f32 {
        let c = c.to_rgb();
        let lin = |v: f32| {
            if v <= 0.040_45 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
    }

    fn contrast(fg: Hsla, bg: Hsla) -> f32 {
        let (a, b) = (luminance(fg), luminance(bg));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// Every role of both Spectrum themes reads at 4.5:1 on the page and on the current line,
    /// and so do the line numbers.
    #[test]
    fn every_role_meets_4_5_to_1_on_its_background() {
        for dark in [false, true] {
            let c = EditorTheme::default_for(dark).colours();
            let active = c.background.blend(c.active_line);
            for role in HighlightRole::ALL {
                let colour = role_style(role, &c).colour;
                for (on, bg) in [("page", c.background), ("current line", active)] {
                    let ratio = contrast(colour, bg);
                    assert!(
                        ratio >= 4.5,
                        "{role:?} on the {on}, dark={dark}: {ratio:.2}"
                    );
                }
            }
            for (name, colour) in [("text", c.foreground), ("line numbers", c.gutter)] {
                let ratio = contrast(colour, c.background);
                assert!(ratio >= 4.5, "{name}, dark={dark}: {ratio:.2}");
            }
            assert!(contrast(c.foreground, active) >= 4.5);
        }
    }

    /// Prints each colour's contrast (run with `--nocapture` when tuning a theme).
    #[test]
    fn contrast_report() {
        for dark in [false, true] {
            let c = EditorTheme::default_for(dark).colours();
            let active = c.background.blend(c.active_line);
            for (name, colour) in [
                ("command", c.command),
                ("comment", c.comment),
                ("bracket", c.bracket),
                ("math", c.math),
                ("argument", c.argument),
                ("environment", c.environment),
                ("gutter", c.gutter),
            ] {
                eprintln!(
                    "dark={dark} {name:<12} page {:.2} current line {:.2}",
                    contrast(colour, c.background),
                    contrast(colour, active)
                );
            }
        }
    }
}
