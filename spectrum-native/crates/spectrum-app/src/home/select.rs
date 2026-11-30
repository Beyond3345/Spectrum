//! Home's multi-select (2.8's `Home.tsx`, P11): ⌘/Ctrl-click adds or takes away a project or folder, ⇧-click
//! selects the run from the last one so clicked, a plain click clears the selection and opens. Move to folder… and
//! dragging take the selection along when what they start from is in it; Escape clears it, ⌘A selects everything
//! shown. Going to another place or searching clears it.

use gpui_kit::{App, Context, KeyDownEvent, Modifiers, Window};
use spectrum_core::folders::Item;

use super::HomeView;

/// A click on `item` among `order`: changes the selection, and says whether to open `item` (a plain click).
pub(super) fn click(
    selected: &mut Vec<Item>,
    anchor: &mut Option<Item>,
    order: &[Item],
    item: &Item,
    toggle: bool,
    range: bool,
) -> bool {
    // ⇧ with nothing to start from selects like ⌘
    if toggle || (range && anchor.is_none()) {
        *anchor = Some(item.clone());
        if let Some(i) = selected.iter().position(|s| s == item) {
            selected.remove(i);
        } else {
            selected.push(item.clone());
        }
        false
    } else if range {
        let from = anchor
            .as_ref()
            .and_then(|a| order.iter().position(|o| o == a));
        let to = order.iter().position(|o| o == item);
        *selected = match (from, to) {
            (Some(a), Some(b)) => order[a.min(b)..=a.max(b)].to_vec(),
            _ => vec![item.clone()],
        };
        false
    } else {
        selected.clear();
        true
    }
}

/// What an action started from `item` takes: the selection in Home's order when `item` is in it, else `item`.
pub(super) fn taking(selected: &[Item], order: &[Item], item: &Item) -> Vec<Item> {
    if selected.contains(item) {
        order
            .iter()
            .filter(|o| selected.contains(o))
            .cloned()
            .collect()
    } else {
        vec![item.clone()]
    }
}

impl HomeView {
    /// What the open place shows, as keys, in order.
    pub(super) fn item_keys(&self, cx: &App) -> Vec<Item> {
        self.items(cx)
            .iter()
            .map(super::projects::Item::key)
            .collect()
    }

    /// The selected projects and folders (tests).
    pub fn selection(&self) -> &[Item] {
        &self.selected
    }

    /// A click on a tile or row: whether to open it.
    pub fn select_click(
        &mut self,
        item: &Item,
        modifiers: Modifiers,
        cx: &mut Context<Self>,
    ) -> bool {
        let order = self.item_keys(cx);
        let toggle = modifiers.platform || modifiers.control;
        let open = click(
            &mut self.selected,
            &mut self.anchor,
            &order,
            item,
            toggle,
            modifiers.shift,
        );
        cx.notify();
        open
    }

    pub(super) fn taking(&self, item: &Item, cx: &App) -> Vec<Item> {
        taking(&self.selected, &self.item_keys(cx), item)
    }

    pub(super) fn clear_selection(&mut self) {
        self.selected.clear();
        self.anchor = None;
    }

    /// Escape clears the selection; ⌘A (Ctrl+A) selects everything shown, unless the search box has the keys.
    pub(super) fn selection_key(
        &mut self,
        e: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.sheet.is_some() {
            return;
        }
        if self.tile_key(e, window, cx) {
            cx.stop_propagation();
            return;
        }
        let k = &e.keystroke;
        if k.key == "escape" && !self.selected.is_empty() {
            self.clear_selection();
            cx.notify();
        } else if k.key == "a"
            && k.modifiers.secondary(cx)
            && !k.modifiers.shift
            && self.focus_handle.is_focused(window)
        {
            self.selected = self.item_keys(cx);
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(id: &str) -> Item {
        Item::Project(id.into())
    }

    #[test]
    fn clicks_select_as_2_8_does() {
        let order = [Item::Folder("f".into()), p("a"), p("b"), p("c")];
        let (mut sel, mut anchor) = (Vec::new(), None);
        // ⌘ adds, ⌘ again takes away
        assert!(!click(&mut sel, &mut anchor, &order, &p("a"), true, false));
        assert!(!click(&mut sel, &mut anchor, &order, &p("c"), true, false));
        assert_eq!(sel, [p("a"), p("c")]);
        assert!(!click(&mut sel, &mut anchor, &order, &p("a"), true, false));
        assert_eq!(sel, [p("c")]);
        // ⇧ runs from the last ⌘-clicked, either way
        assert!(!click(
            &mut sel,
            &mut anchor,
            &order,
            &order[0],
            false,
            true
        ));
        assert_eq!(sel, order[..2].to_vec());
        // what an action takes: the selection in order when it starts in it
        assert_eq!(taking(&[p("c"), p("a")], &order, &p("a")), [p("a"), p("c")]);
        assert_eq!(taking(&[p("c")], &order, &p("b")), [p("b")]);
        // a plain click clears and opens
        assert!(click(&mut sel, &mut anchor, &order, &p("b"), false, false));
        assert_eq!(sel, Vec::<Item>::new());
        // ⇧ with nothing to start from selects like ⌘
        let mut fresh = None;
        assert!(!click(&mut sel, &mut fresh, &order, &p("b"), false, true));
        assert_eq!(sel, [p("b")]);
    }
}
