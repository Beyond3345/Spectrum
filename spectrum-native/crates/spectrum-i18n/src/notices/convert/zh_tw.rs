//! 繁體中文（台灣）: `None` shows en-AU's words. Terms and style: GLOSSARY.md.

use super::Key;

// `None`: a key not translated here yet, shown in en-AU's words
#[allow(
    clippy::match_same_arms,
    clippy::too_many_lines,
    clippy::unnecessary_wraps
)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    Some(match key {
        Key::CantConvert => "無法轉換這份文件",
        Key::Stopped => "轉換已停止",
        Key::FileTrouble => "無法讀取或寫入檔案",
        Key::OnlyLatex => "只有 LaTeX 文件（.tex）可以轉換成 Typst。",
        Key::OnlyTypst => "只有 Typst 文件（.typ）可以轉換成 LaTeX。",
        Key::NoDocument => "該文件不存在。",
        Key::OutsideProject => "「{path}」不在專案內。",
        Key::PandocMissing => "轉換需要 pandoc。請在「設定 › 編譯引擎 › Markdown」下載。",
        Key::PandocTooOld => {
            "這個 pandoc（{version}）太舊，無法用於轉換。請在「設定 › 編譯引擎 › Markdown」下載 pandoc {wanted}。"
        }
        Key::PandocCouldntRead => "pandoc 無法讀取這份文件。",
        Key::PandocCouldntReadWhy => "pandoc 無法讀取這份文件：{why}",
        Key::PandocCouldntReadFile => "pandoc 無法讀取「{file}」：{why}",
        Key::PandocTooSlow => {
            "pandoc 讀取「{file}」超過一分鐘仍未完成，已將它停止。請檢查是否有層層巢狀的表格或公式。"
        }
        Key::TooDeep => "「{file}」的巢狀層數太多，無法轉換。請檢查層層相套的括號、清單或環境。",
        Key::TooBig => "「{file}」中有表格或網格太大，無法轉換：最多 1,000 欄或 100,000 個儲存格。",
        Key::TypstMissing => "這份 Spectrum 沒有 Typst。",
        Key::NoBegin => {
            "「{file}」沒有 \\begin{document}，因此不是 Spectrum 可以轉換的 LaTeX 文件。"
        }
        Key::Beamer => {
            "這是 Beamer 簡報。Spectrum 沒有 Typst 投影片範本，只能轉換文件：請繼續用 LaTeX 製作投影片。"
        }
        Key::RecordNotWritten => "無法寫入轉換記錄：{why}",
        Key::CouldntRead => "無法讀取「{file}」",
        Key::CouldntWrite => "無法寫入「{file}」",
        Key::NoWorkFolder => "無法建立轉換用的資料夾",
        Key::CouldntCopy => "無法複製新專案",
        Key::ModelTooSlow => "模型在兩分鐘內沒有回應。",
    })
}
