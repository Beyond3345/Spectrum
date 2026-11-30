//! The main window's size and place, kept in `DATA_DIR/window-state.json` and given back at the next
//! start: windowed, maximised or full screen, on the same display (by its UUID; on macOS bounds are
//! that display's), put back only where the display still shows it.

use std::path::{Path, PathBuf};

use gpui_kit::{Bounds, Pixels, Size, WindowBounds, point, px, size};
use serde::{Deserialize, Serialize};

/// How much of the window's top a display must show for the saved place to be used.
const VISIBLE: f32 = 80.;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowState {
    /// The windowed bounds (also what a maximised or full-screen window goes back to).
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    #[serde(default)]
    pub maximized: bool,
    #[serde(default)]
    pub fullscreen: bool,
    /// The display's UUID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display: Option<String>,
}

impl WindowState {
    pub fn of(bounds: WindowBounds, display: Option<String>) -> Self {
        let (b, maximized, fullscreen) = match bounds {
            WindowBounds::Windowed(b) => (b, false, false),
            WindowBounds::Maximized(b) => (b, true, false),
            WindowBounds::Fullscreen(b) => (b, false, true),
        };
        Self {
            x: f32::from(b.origin.x),
            y: f32::from(b.origin.y),
            width: f32::from(b.size.width),
            height: f32::from(b.size.height),
            maximized,
            fullscreen,
            display,
        }
    }

    /// The bounds to open with on a display with `display` bounds, when it shows the window's top;
    /// at least `min` in size.
    pub fn bounds(&self, display: Bounds<Pixels>, min: Size<Pixels>) -> Option<WindowBounds> {
        let finite = [self.x, self.y, self.width, self.height]
            .iter()
            .all(|n| n.is_finite());
        if !finite {
            return None;
        }
        let b = Bounds {
            origin: point(px(self.x), px(self.y)),
            size: size(
                px(self.width).max(min.width),
                px(self.height).max(min.height),
            ),
        };
        let top = Bounds {
            origin: b.origin,
            size: size(b.size.width, px(VISIBLE)),
        };
        let seen = display.intersect(&top);
        if f32::from(seen.size.width) < VISIBLE || f32::from(seen.size.height) < VISIBLE / 2. {
            return None;
        }
        Some(if self.fullscreen {
            WindowBounds::Fullscreen(b)
        } else if self.maximized {
            WindowBounds::Maximized(b)
        } else {
            WindowBounds::Windowed(b)
        })
    }
}

/// A title bar's one row (`spectrum_ui::title_bar_row`), which in macOS full screen takes back the
/// room the kit keeps for the traffic lights (hidden there), so the layout follows full screen.
pub fn title_row(window: &gpui_kit::Window) -> gpui_kit::Div {
    use gpui_kit::Styled as _;
    // the kit's 80 px traffic-light room; it adds a 12 px margin of its own in full screen
    let full = cfg!(target_os = "macos") && window.is_fullscreen();
    let row = spectrum_ui::title_bar_row();
    if full { row.ml(px(-80.)) } else { row }
}

pub fn file(data_dir: &Path) -> PathBuf {
    data_dir.join("window-state.json")
}

/// The kept state, if there is one that reads.
pub fn load(data_dir: &Path) -> Option<WindowState> {
    serde_json::from_slice(&std::fs::read(file(data_dir)).ok()?).ok()
}

/// Keeps `state` (blocking; small).
pub fn save(data_dir: &Path, state: &WindowState) {
    let written = serde_json::to_vec_pretty(state)
        .map_err(|e| e.to_string())
        .and_then(|json| {
            spectrum_core::write_atomic(&file(data_dir), &json).map_err(|e| e.to_string())
        });
    if let Err(err) = written {
        tracing::warn!(%err, "can't keep the window's size and place");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds {
            origin: point(px(x), px(y)),
            size: size(px(w), px(h)),
        }
    }

    #[test]
    fn the_window_comes_back_where_it_was() {
        let tmp = tempfile::tempdir().unwrap();
        let display = rect(0., 0., 2560., 1440.);
        let min = size(px(860.), px(520.));
        for bounds in [
            WindowBounds::Windowed(rect(1300., 40., 1200., 800.)),
            WindowBounds::Maximized(rect(100., 50., 1000., 700.)),
            WindowBounds::Fullscreen(rect(0., 0., 2560., 1440.)),
        ] {
            save(tmp.path(), &WindowState::of(bounds, Some("D1".into())));
            let back = load(tmp.path()).unwrap();
            assert_eq!(back.display.as_deref(), Some("D1"));
            assert_eq!(back.bounds(display, min), Some(bounds));
        }
    }

    #[test]
    fn a_place_the_display_doesnt_show_is_dropped() {
        let display = rect(0., 0., 1512., 982.);
        let min = size(px(860.), px(520.));
        let at = |x, y, w, h| WindowState::of(WindowBounds::Windowed(rect(x, y, w, h)), None);
        assert_eq!(
            at(3000., 100., 1200., 800.).bounds(display, min),
            None,
            "off the display"
        );
        assert_eq!(
            at(100., -900., 1200., 800.).bounds(display, min),
            None,
            "title bar out of reach"
        );
        assert_eq!(
            at(10., 10., 100., 100.).bounds(display, min),
            Some(WindowBounds::Windowed(rect(10., 10., 860., 520.))),
            "never under the smallest size"
        );
        assert!(load(Path::new("/nonexistent")).is_none());
    }
}
