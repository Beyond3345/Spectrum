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
        Key::JoinSentences => "{first}{second}",
        Key::CouldntCreateFile => "无法创建 {path}：{why}",
        Key::CouldntSaveFile => "无法保存 {path}：{why}",
        Key::CouldntDeleteFile => "无法删除 {path}：{why}",
        Key::CouldntOpenFile => "无法打开 {path}：{why}",
        Key::HostTooSlow => "{host} 响应时间过长。",
        Key::HostUnreachable => "无法连接到 {host}。",
        Key::ServiceUnreachable => "无法连接到该服务。",
        Key::HostReturned => "{host} 返回了 {status}。",
        Key::HostReturnedSaid => "{host} 返回了 {status}：{said}",
        Key::HostLimiting => "{host} 正在限制请求次数，或套餐的搜索额度已用完：{said}",
        Key::HostUnreadable => "无法读取 {host} 返回的内容。",
        Key::RedirectNotWeb => "该链接重定向到了不是网址的位置。",
        Key::RedirectTooMany => "该链接重定向次数过多。",
        Key::LinkNotHttp => "只能查询 http 和 https 链接。",
        Key::LinkHasPassword => "包含用户名或密码的链接不会发送到引用服务。",
        Key::LinkIsLocal => "该链接指向这台电脑或局域网，因此没有打开。",
        Key::PageRefused => "该网站没有返回网页。请在浏览器中打开，再改为粘贴 DOI。",
        Key::NoRecordForDoi => "找不到 DOI {doi} 的记录。",
        Key::DoiHttp => "无法获取 DOI {doi} 的信息（HTTP {status}）。",
        Key::ArxivHttp => "arXiv 查询失败（HTTP {status}）。",
        Key::NoArxivPaper => "找不到 ID 为 {id} 的 arXiv 论文。",
        Key::LinkHttp => "无法打开该链接（HTTP {status}）。",
        Key::LinkNotAPage => "该链接不是附有引用信息的网页。",
        Key::PageNoCitation => "在该网页上找不到引用信息。",
        Key::PageNoCitationFor => "找不到该网页的引用信息。",
        Key::CrossrefHttp => "Crossref 搜索失败（HTTP {status}）。",
        Key::NoWorks => "找不到匹配的作品。",
        Key::BookHttp => "图书搜索失败（HTTP {status}）。",
        Key::NoBook => "找不到 ISBN {isbn} 的图书。",
        Key::NotOpenLibrary => "这不是 Open Library 的作品。",
        Key::ArxivSearchHttp => "arXiv 搜索失败：{status}",
        Key::AlreadyIn => "已在 {file} 中，引用键为 {key}。",
        Key::ChooseWork => "有多个作品匹配。请选择正确的一个。",
        Key::BibNotValid => "该参考文献文件无效。",
        Key::EntryUnreadable => "无法读取该条目。",
        Key::PasteSomething => "请粘贴 DOI、链接、arXiv ID 或标题。",
        Key::OnlyFirst => "只处理了前 {count} 条参考文献。请分次粘贴其余部分。",
        Key::NotAnIdentifier => "这不是 DOI、arXiv ID、ISBN 或链接。",
        Key::NewEntry => "新建条目",
        Key::SourceWebPage => "来自该网页",
        Key::SourceBibtex => "来自你粘贴的 BibTeX",
        Key::SourceRis => "来自你粘贴的 RIS",
        Key::KeyCharacters => "引用键不能包含空格或下列字符：{characters}",
        Key::KeyTaken => "{key} 已在项目中使用",
        Key::ChooseKind => "请选择条目类型",
        Key::NotAField => "不是字段名",
        Key::FieldTooLong => "太长",
        Key::BraceUnmatched => "每个 {open} 都要有对应的 {close}",
        Key::NeedsTitle => "请为条目加上标题",
        Key::NeedsKey => "{name} 需要 API 密钥",
        Key::SourceNeedsKey => "{name} 需要你的 API 密钥。请在“来源”中添加。",
        Key::UnknownProvider => "未知的搜索服务“{name}”",
        Key::UnknownSource => "未知的来源“{name}”。",
        Key::NoUsableResults => "没有可用的结果。",
        Key::SetUpSearch => "请在“设置 › 搜索与网络”中设置搜索连接。",
        Key::DdgsTooSlow => "DDGS 响应时间过长。请再试一次。",
        Key::DdgsNoPython => {
            "找不到 Python（{python}）。请安装 Python 3，然后运行：{python} -m pip install ddgs"
        }
        Key::DdgsCouldntRun => "无法运行 {python}：{why}",
        Key::DdgsMissing => "{python} 尚未安装 DDGS。请运行：{python} -m pip install ddgs",
        Key::DdgsNothing => {
            "DDGS 没有找到任何结果。它使用的搜索引擎可能正在限制请求次数：请等一分钟再试，或换个说法搜索。"
        }
        Key::DdgsFailed => "DDGS 失败：{why}",
        Key::DdgsNoAnswer => "{python} 没有响应",
        Key::SelectText => "请先在编辑器中选中一些文字。",
        Key::SuggestPlain => "无法询问模型，因此这些是以该段文字直接搜索的结果，未经排序。{why}",
        Key::SuggestOpenAlex => "你的搜索连接没有结果，因此改为搜索 OpenAlex。{why}",
        Key::ModelTooSlow => "模型响应时间过长。",
        Key::ModelUnreadable => "无法读取模型的响应。",
        Key::SortNeedsModel => "请在“设置 › 模型”中设置模型，以便整理结果。",
        Key::SessionGone => "找不到该研究会话。",
        Key::ResultGone => "该结果不在这个会话中。",
        Key::QuestionLength => "问题须为 1 至 500 个字符。",
        Key::ResultNoId => "这项结果没有可供查询的 DOI、arXiv ID 或链接。",
        Key::PdfNeedsEmail => {
            "目前找不到这篇论文的开放获取版本。请在“设置 › 搜索与网络”中添加你的电子邮件，让 Spectrum 向 Unpaywall 查询。"
        }
        Key::PdfNone => "找不到这篇论文的开放获取 PDF。",
        Key::PdfNotDownloadable => {
            "找到的开放获取版本都不是 Spectrum 可以下载的 PDF。请改为打开论文的网页。"
        }
        Key::NotInZotero => "{key} 不在你的 Zotero 文献库中。",
        Key::SwitchNow => "已改为 {standard}，使用 {way}。",
        Key::SwitchAlready => "已经是 {standard}，使用 {way}。",
        Key::SwitchTookOut => "已移除 {list}。",
        Key::SwitchBiblatex => "BibLaTeX（Biber），style={style}",
        Key::SwitchBibtex => "natbib 与 BibTeX，{style}",
        Key::SwitchTypst => "样式 {style}",
        Key::SwitchByHandOne => "natbib 没有 {commands}：请自行修改。",
        Key::SwitchByHand => "natbib 没有 {commands}：请自行修改。",
        Key::SwitchInParts => {
            "在它引入的文件中，请将 \\parencite 和 \\autocite 改为 \\citep，将 \\textcite 改为 \\citet。"
        }
        Key::StyleNoBibtex => "{standard} 没有 BibTeX 样式。若要使用，请选择 BibLaTeX（Biber）。",
        Key::SetupElsewhere => "参考文献是在主文档读取的 {file} 中设置的。请在该文件中修改。",
        Key::NatbibLoaded => {
            "{name} 会加载 natbib，而 BibLaTeX 无法与它同时使用。请改选 BibTeX（natbib）。"
        }
        Key::ClassOwnStyle => "{name} 使用自己的引用样式，因此无法在这里更改。",
    })
}
