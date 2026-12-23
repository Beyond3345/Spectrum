//! 繁體中文（香港）overrides; everything else falls back to zh-TW.

use super::Key;

#[allow(clippy::match_same_arms, clippy::too_many_lines)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    match key {
        Key::Undo => Some("還原"),
        Key::NoLongerInProject => Some("它已經不在項目中了。"),
        Key::Bin => Some("廢紙簍"),
        Key::NoDataFiles => Some("項目中沒有 .csv、.tsv、.dat 或 .txt 檔案。"),
        Key::NoTables => Some("項目的文件中沒有表格。"),
        Key::TablesListed => {
            Some("項目中 TeX、Typst、Markdown、CSV 和 TSV 檔案裡的表格會列在這裡。")
        }
        Key::DataFileGone => Some("項目中沒有 {file}，因此沒有畫在這裡"),
        _ => None,
    }
}
