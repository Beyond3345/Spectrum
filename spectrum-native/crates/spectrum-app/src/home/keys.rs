//! Home from the keyboard (AX3; 2.8's `Home.tsx` keys): with Home itself focused (click its empty
//! space, or Tab to it), the arrows move a cursor over the tiles (up and down a row of the grid at
//! a time), Home and End go to the ends, Return opens, Space adds to or takes from the selection.
//! ⌘↑ (Alt+↑) goes up a folder; Escape and ⌘A are `select.rs`'s; each tile's ··· menu is a tab stop.

use gpui_kit::{Bounds, Context, KeyDownEvent, Pixels, Window, point};

use super::HomeView;
use super::projects::Item;

/// Where `key` takes the cursor from `at` among `len` tiles laid out `columns` to a row.
pub(super) fn step(at: Option<usize>, len: usize, columns: usize, key: &str) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let Some(at) = at else {
        // the first arrow puts the cursor on the first tile
        return matches!(key, "left" | "right" | "up" | "down" | "home" | "end")
            .then(|| if key == "end" { len - 1 } else { 0 });
    };
    let columns = columns.max(1);
    let to = match key {
        "right" => at + 1,
        "left" => at.saturating_sub(1),
        "down" => at + columns,
        "up" => at.saturating_sub(columns),
        "home" => 0,
        "end" => len - 1,
        _ => return None,
    };
    Some(to.min(len - 1))
}

/// Tiles to a row: those painted level with the first (2.8 counted them the same way).
pub(super) fn columns(tiles: &[Bounds<Pixels>]) -> usize {
    tiles.first().map_or(1, |first| {
        tiles.iter().take_while(|t| t.top() == first.top()).count()
    })
}

impl HomeView {
    /// The arrows, Home, End, Return and Space over the tiles. True when the key was one of them.
    pub(super) fn tile_key(
        &mut self,
        e: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let k = &e.keystroke;
        if k.modifiers.modified() || !self.focus_handle.is_focused(window) {
            return false;
        }
        let items = self.items(cx);
        let columns = columns(&self.tiles.borrow());
        match k.key.as_str() {
            "enter" => {
                let Some(item) = self.cursor.and_then(|ix| items.get(ix)) else {
                    return false;
                };
                self.clear_selection();
                match item {
                    Item::Folder(f) => {
                        self.open_folder(Some(f.id.clone()), cx);
                        // as 2.8 did, the keys go on in the folder from its first tile
                        self.cursor = Some(0);
                    }
                    Item::Project(p) => {
                        let p = p.clone();
                        self.open_project(&p, window, cx);
                    }
                }
            }
            "space" => {
                let Some(key) = self.cursor.and_then(|ix| items.get(ix)).map(Item::key) else {
                    return false;
                };
                self.anchor = Some(key.clone());
                match self.selected.iter().position(|s| *s == key) {
                    Some(i) => {
                        self.selected.remove(i);
                    }
                    None => self.selected.push(key),
                }
            }
            key => {
                let Some(to) = step(self.cursor, items.len(), columns, key) else {
                    return false;
                };
                self.cursor = Some(to);
                self.reveal_tile(to);
            }
        }
        cx.notify();
        true
    }

    /// Scrolls tile `ix` into view, from where it last painted.
    fn reveal_tile(&self, ix: usize) {
        let Some(tile) = self.tiles.borrow().get(ix).copied() else {
            return;
        };
        let view = self.items_scroll.bounds();
        if view.size.height <= Pixels::ZERO {
            return;
        }
        let offset = self.items_scroll.offset();
        let y = if tile.top() < view.top() {
            offset.y + (view.top() - tile.top())
        } else if tile.bottom() > view.bottom() {
            offset.y + (view.bottom() - tile.bottom())
        } else {
            return;
        };
        self.items_scroll.set_offset(point(offset.x, y));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{px, size};

    #[test]
    fn the_arrows_move_over_the_grid_as_2_8s_did() {
        // seven tiles, three to a row
        assert_eq!(
            step(None, 7, 3, "down"),
            Some(0),
            "the first arrow: the first tile"
        );
        assert_eq!(step(None, 7, 3, "end"), Some(6));
        assert_eq!(step(None, 7, 3, "x"), None);
        assert_eq!(step(Some(1), 7, 3, "right"), Some(2));
        assert_eq!(step(Some(1), 7, 3, "down"), Some(4));
        assert_eq!(
            step(Some(5), 7, 3, "down"),
            Some(6),
            "a short last row: its last tile"
        );
        assert_eq!(step(Some(4), 7, 3, "up"), Some(1));
        assert_eq!(step(Some(1), 7, 3, "up"), Some(0), "the top row stays");
        assert_eq!(step(Some(0), 7, 3, "left"), Some(0));
        assert_eq!(step(Some(6), 7, 3, "right"), Some(6));
        assert_eq!(step(Some(3), 7, 1, "down"), Some(4), "a list: one to a row");
        assert_eq!(step(Some(3), 0, 1, "down"), None);
        let at = |x: f32, y: f32| Bounds::new(point(px(x), px(y)), size(px(10.), px(10.)));
        assert_eq!(
            columns(&[at(0., 0.), at(20., 0.), at(40., 0.), at(0., 30.)]),
            3
        );
        assert_eq!(columns(&[]), 1);
    }
}
