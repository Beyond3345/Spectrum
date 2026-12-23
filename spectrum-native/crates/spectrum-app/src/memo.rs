//! What a panel works out from a text to draw it, kept between redraws: an open panel is drawn again with
//! every keystroke in the editor, and its answers, code and diffs are mostly the ones of the last frame.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher as _};
use std::thread::LocalKey;

/// Results by their input's hash. For drawing only: what is written to a file is worked out afresh.
pub(crate) type Memo<V> = RefCell<HashMap<u64, V>>;

// ponytail: emptied whole when full, so a thread with more texts than this works them out at each redraw as
// before; drop the oldest first if one ever gets there
const KEPT: usize = 512;

/// `make`'s result for `key`, made once.
pub(crate) fn memo<V: Clone>(
    kept: &'static LocalKey<Memo<V>>,
    key: impl Hash,
    make: impl FnOnce() -> V,
) -> V {
    let mut hasher = DefaultHasher::new();
    key.hash(&mut hasher);
    let key = hasher.finish();
    if let Some(v) = kept.with_borrow(|m| m.get(&key).cloned()) {
        return v;
    }
    let v = make();
    kept.with_borrow_mut(|m| {
        if m.len() >= KEPT {
            m.clear();
        }
        m.insert(key, v.clone());
    });
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_result_is_worked_out_once_and_the_number_kept_is_limited() {
        thread_local!(static KEPT_HERE: Memo<usize> = RefCell::default());
        let mut made = 0;
        for text in ["one", "two", "one", "one"] {
            let len = memo(&KEPT_HERE, text, || {
                made += 1;
                text.len()
            });
            assert_eq!(len, 3);
        }
        assert_eq!(made, 2);
        for n in 0..3 * KEPT {
            memo(&KEPT_HERE, n, || n);
        }
        assert!(KEPT_HERE.with_borrow(HashMap::len) <= KEPT);
    }
}
