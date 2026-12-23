//! What a program prints, read as text while it runs: a terminal's output, an agent's and a tool server's errors.

use tokio::io::{AsyncRead, AsyncReadExt as _};

/// Reads `stream` to its end and gives `add` its text piece by piece. A character that the end of a read cuts
/// in two waits for the rest of it.
pub(crate) async fn read_text(mut stream: impl AsyncRead + Unpin, mut add: impl FnMut(&str)) {
    let mut held = Vec::new();
    let mut chunk = [0u8; 4096];
    while let Ok(n @ 1..) = stream.read(&mut chunk).await {
        held.extend_from_slice(&chunk[..n]);
        // an invalid end with no error length is a character still missing bytes
        let cut = held.utf8_chunks().last().map_or(0, |last| {
            let bad = last.invalid();
            std::str::from_utf8(bad).map_or_else(|e| e.error_len().map_or(bad.len(), |_| 0), |_| 0)
        });
        let rest = held.split_off(held.len() - cut);
        add(&String::from_utf8_lossy(&held));
        held = rest;
    }
    if !held.is_empty() {
        add(&String::from_utf8_lossy(&held));
    }
}

/// Keeps the last `max` bytes of `text`, or a little less, and says whether it cut any.
pub(crate) fn keep_end(text: &mut String, max: usize) -> bool {
    let over = text.len().saturating_sub(max);
    let cut = text.ceil_char_boundary(over);
    text.drain(..cut);
    cut > 0
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    async fn read(bytes: &[u8]) -> String {
        let mut text = String::new();
        read_text(bytes, |t| text.push_str(t)).await;
        text
    }

    #[tokio::test]
    async fn a_character_cut_by_the_end_of_a_read_is_whole() {
        for text in [
            format!("a{}", "論文".repeat(3000)),
            format!("abc{}", "é😀".repeat(3000)),
        ] {
            assert_eq!(read(text.as_bytes()).await, text);
        }
        // bytes that are no text are marked, wherever they are, and nothing after them is lost
        let mut bytes = vec![b'a'; 4095];
        bytes.extend(b"\xe8b\xffc\xe8\xab");
        assert_eq!(read(&bytes).await[4095..], *"\u{fffd}b\u{fffd}c\u{fffd}");
    }

    #[test]
    fn the_end_is_kept_from_a_whole_character() {
        let mut text = "論文ab".to_owned();
        assert!(!keep_end(&mut text, 8));
        assert!(keep_end(&mut text, 4));
        assert_eq!(text, "ab");
    }
}
