//! 简体中文: `None` shows en-AU's words. Terms and style: GLOSSARY.md.

use super::Key;

// `None`: a key not translated here yet, shown in en-AU's words
#[allow(
    clippy::match_same_arms,
    clippy::too_many_lines,
    clippy::unnecessary_wraps
)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    Some(match key {
        Key::Cancelled => "已取消。",
        Key::CancelledTitle => "已取消",
        Key::NotFoundTitle => "找不到",
        Key::LinkNotOpened => "未打开链接",
        Key::LookupFailed => "查询失败",
        Key::CantDoThat => "无法运行",
        Key::CouldntSave => "无法保存",
        Key::AllowInZotero => "在 Zotero 中允许 Spectrum",
        Key::ZoteroNotOpen => "Zotero 尚未打开。请启动 Zotero 后再试一次。",
        Key::AddedFromZotero => "已从 Zotero 将 {key} 添加到 {bib}",
        Key::ZoteroApiOff => {
            "Zotero 的本地 API 已关闭。请在 Zotero 的“设置 › 高级”中勾选“Allow other applications on this computer to communicate with Zotero”。"
        }
        Key::ZoteroKeyRefused => {
            "Zotero 不再接受 Spectrum 的权限。请到“设置 › Zotero”再次允许 Spectrum，并选择“Always Allow”。"
        }
        Key::ZoteroNeedsTen => {
            "Zotero {version} 可让 Spectrum 读取你的文献库。若要为每个项目保留一个收藏集，需要 Zotero 10。"
        }
        Key::ZoteroNeedsTenUnknown => {
            "这个版本的 Zotero 可让 Spectrum 读取你的文献库。若要为每个项目保留一个收藏集，需要 Zotero 10。"
        }
        Key::ZoteroTooSlow => "Zotero 响应时间过长。",
        Key::ZoteroHttp => "Zotero 响应 HTTP {status}。",
        Key::BetterBibtexSilent => "Better BibTeX 没有响应。",
        Key::ZoteroRefusedChange => "Zotero 拒绝了这项变更（HTTP {status}）。",
        Key::ZoteroRefusedChangeDetail => "Zotero 拒绝了这项变更（HTTP {status}：{detail}）。",
        Key::ZoteroDidntAllow => "Zotero 没有允许 Spectrum。请再试一次，并选择“Always Allow”。",
        Key::ZoteroNoPermission => "Zotero 无法授予 Spectrum 权限（HTTP {status}）。",
        Key::ZoteroNoKey => "Zotero 的响应中没有权限信息。",
        Key::ZoteroCouldntExport => "Zotero 无法导出“{item}”（HTTP {status}）。",
        Key::ZoteroPickerHttp => "Zotero 的引用选择器响应 HTTP {status}。",
        Key::ZoteroItemGone => "该项目已不在你的 Zotero 文献库中。",
        Key::CouldntWriteTo => "无法写入 {file}：{why}",
        Key::BibNotUtf8 => {
            "它不是以 UTF-8 保存的（较旧的文件常是 Latin-1），因此没有添加任何内容。请先将它转换为 UTF-8。"
        }
        Key::ZoteroNoCollection => "Zotero 没有创建收藏集：{why}。",
        Key::ZoteroKeptChanging => {
            "Spectrum 将项目加入收藏集时，Zotero 一直在变更该项目。下次会再试一次。"
        }
        Key::NoReason => "未提供原因",
        Key::ZoteroDidntTakeOne => "Zotero 未接受 1 个项目：{why}。",
        Key::ZoteroDidntTake => "Zotero 未接受 {count} 个项目：{why}。",
    })
}
