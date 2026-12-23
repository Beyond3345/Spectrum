//! 繁體中文（香港）overrides; everything else falls back to zh-TW.

use super::Key;

#[allow(clippy::match_same_arms, clippy::too_many_lines)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    match key {
        Key::ConnectTimeout => {
            Some("連線到 {host} 逾時。請檢查你的網絡或 VPN 連線，然後再試一次。")
        }
        Key::NoRoute => Some("這台電腦無法連到 {host}。請檢查你的網絡或 VPN 連線。"),
        Key::NoQuota => {
            Some("服務供應商表示這個帳戶已沒有額度或點數。請向服務供應商確認你的方案與帳單。")
        }
        Key::NameNotFound => Some(
            "找不到名稱 {host}。請到「設定 › 服務供應商」檢查端點，並檢查你的網絡或 VPN 連線。",
        ),
        Key::Reset => Some(
            "與 {host} 的連線在回應前就中斷了，VPN 或不穩定的網絡可能造成這種情況。請再試一次。",
        ),
        Key::MemoryFull => Some("Spectrum 最多為每個項目記住 {count} 行。請先刪除一行。"),
        Key::NoteOllama => Some(
            "執行安裝在 Ollama 中的模型，可在這台電腦或網絡上的另一台電腦執行，不需要金鑰。請在 Ollama 的設定中將 Context length 設為 32k 以上，才能放得下整份文件。",
        ),
        Key::SkillBuiltIn => Some("內置技能不能更改。請先複製一份再編輯。"),
        Key::SkillOff => Some("這個技能在此項目中已關閉。"),
        _ => None,
    }
}
