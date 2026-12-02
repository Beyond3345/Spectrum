//! 繁體中文（香港）overrides; everything else falls back to zh-TW.

use super::Key;

#[allow(clippy::match_same_arms, clippy::too_many_lines)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    match key {
        Key::ConnectTimeout => {
            Some("連線到 {host} 逾時。請檢查你的網絡或 VPN 連線，然後再試一次。")
        }
        Key::NoRoute => Some("這台電腦無法連到 {host}。請檢查你的網絡或 VPN 連線。"),
        _ => None,
    }
}
