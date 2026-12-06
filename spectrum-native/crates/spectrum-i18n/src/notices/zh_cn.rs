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
        Key::InvalidApiKey => "API 密钥无效",
        Key::InvalidApiKeyDetail => "请检查密钥后重新输入。",
        Key::NoHomeFolder => "找不到个人文件夹",
        Key::NoHomeFolderDetail => "Spectrum 找不到你的个人文件夹。",
        Key::FileProblem => "无法使用文件",
        Key::FileProblemDetail => "“{path}”：{error}。",
        Key::CouldntSave => "无法保存",
        Key::CouldntWrite => "无法写入“{name}”。",
        Key::SettingsUnreadable => "无法读取设置档",
        Key::FileUnreadable => "无法读取“{path}”，因此没有更动。",
        Key::FixOrRemove => "请修正或移除这个文件，然后再试一次。",
        Key::ArchiveRefused => "已拒绝压缩档",
        Key::ArchiveEscapes => "压缩档中的“{entry}”指向项目以外的位置，因此没有导入任何内容。",
        Key::ArchiveUnreadable => "无法读取压缩档",
        Key::NoLatexSource => "没有 LaTeX 原始档",
        Key::ArxivPdfOnly => "这个 arXiv 项目没有 LaTeX 原始档（只有 PDF）。",
        Key::Keychain => "钥匙串",
        Key::CantFollow => "无法追踪变更",
        Key::CantWatch => "Spectrum 无法监看“{name}”的变更：{error}。",
        Key::ChooseFullPath => "请选择完整路径",
        Key::NotFullPath => "“{path}”必须是完整的文件夹路径。",
        Key::LegacyUnreadable => "无法读取 Spectrum 2.8 的设置",
        Key::LegacyUnreadableDetail => "无法读取“{path}”，因此 Spectrum 会以自己的设置启动。",
        Key::NotAProxy => "不是代理服务器地址",
        Key::ProxyForm => {
            "请以 http://host:port 或 socks5://host:port 的格式输入代理服务器；若需要名称和密码，请加在主机之前。"
        }
        Key::ChooseAnotherName => "请选择其他名称",
        Key::TemplateNotFound => "找不到模板",
        Key::TemplateExists => "模板已存在",
        Key::ChooseSection => "请选择分类",
        Key::TemplatesUnreadable => "无法读取模板",
        Key::FixTemplateList => "请修正或移除 Spectrum 文件夹中的 templates/manifest.json。",
        Key::NotATemplate => "不是模板",
        Key::UnsavedChanges => "有未保存的变更",
        Key::NoOriginal => "没有原始版本",
        Key::CantDelete => "无法删除",
        Key::NotZipTitle => "不是 .zip 压缩档",
        Key::ArxivImportFailed => "无法从 arXiv 导入",
        Key::UniverseLoadFailed => "无法加载 Typst Universe",
        Key::CouldntMakeProject => "无法建立项目",
        Key::BadTemplateName => "模板名称只能使用字母、数字、“.”、“-”和“_”。",
        Key::TemplateGoneAny => "这个模板已不存在。",
        Key::TemplateGone => "“{name}”模板已不存在。请改为另存成新模板。",
        Key::TemplateNameTaken => "已有同名的模板。",
        Key::TemplateNeedsName => "请为模板命名。",
        Key::TemplateNeedsSection => "请为模板选择分类。",
        Key::TemplateListUnreadable => "无法读取模板列表，因此没有更动任何内容。",
        Key::NotATemplateDraft => "这个项目不是正在编辑的模板。",
        Key::UnsavedTemplate => "这个模板有尚未保存的变更。",
        Key::NoOriginalDetail => "“{label}”不是 Spectrum 内建的模板，因此没有可还原的原始版本。",
        Key::NotYourTemplate => "只能删除你自己制作或上传的模板。",
        Key::NotZip => "这个文件不是有效的 .zip 压缩档。",
        Key::BadArxivId => "arXiv ID 无效。",
        Key::ArxivUnreachable => "无法连线到 arXiv。请检查网络连线后再试一次。",
        Key::ArxivNoSource => "arXiv 上没有这个 ID 的原始档。请检查 ID 或链接。",
        Key::ArxivHttp => "arXiv 返回错误（HTTP {status}）。请稍后再试。",
        Key::UniverseUnreachable => "无法连线到 Typst Universe（{error}）。请连上网络后再试一次。",
        Key::NotUniverseTemplate => "这不是 Typst Universe 模板。",
        Key::UniverseMissing => "{name} {version} 不是 Typst Universe 中的模板。",
        Key::UniverseDownload => "无法下载 {name} {version}。请连上网络后再试一次。",
        Key::KeysUnreadable => "无法读取钥匙串中 Spectrum 的密钥。",
        Key::KeysNotLoaded => "无法加载 Spectrum 的密钥。",
        Key::KeysNotSaved => "Spectrum 无法保存密钥。",
        Key::KeysDidntReadBack => "Spectrum 无法将密钥保存到钥匙串：保存后读回的内容不一致。",
        Key::KeyMissing => "钥匙串中保存的一组密钥不见了。请到“设置”重新输入。",
        Key::KeychainReadFailed => "Spectrum 无法从钥匙串读取密钥：{error}。",
        Key::KeychainSaveFailed => "Spectrum 无法将密钥保存到钥匙串：{error}。",
        Key::KeysReadFailed => "Spectrum 无法读取密钥：{error}。",
        Key::KeysSaveFailed => "Spectrum 无法保存密钥：{error}。",
        Key::NoKeychain => "这个系统没有 Spectrum 可用的钥匙串。",
        Key::RandomFailed => "系统的乱数来源发生错误：{error}。",
        Key::ProjectFolderMissing => "找不到项目文件夹",
        Key::ProjectFolderMoved => "这个项目的文件夹已不在 {path}。它可能已被移动、重命名或删除。",
        Key::CouldntRename => "无法重命名",
        Key::GiveProjectName => "请为项目命名。",
        Key::CantUseFolder => "无法使用该文件夹",
        Key::FolderMissing => "该文件夹不存在。",
        Key::PathIsFile => "该路径是文件，不是文件夹。",
        Key::FolderNotProject => "该文件夹无法作为项目。请选择其中的文件夹。",
        Key::ProjectNotFound => "找不到项目。",
        Key::FolderOfAnother => "该文件夹属于列表中的另一个项目。",
        Key::FolderContains => "该文件夹包含已在项目列表中的“{name}”。",
        Key::FolderInside => "该文件夹位于已在项目列表中的“{name}”之内。",
        Key::CouldntOpenFolder => "无法打开文件夹",
        Key::FolderHoldsProjects => "该文件夹内有其他项目。请改为打开其中一个。",
        Key::CloudCopy => {
            "这是 Spectrum 1.10 与这台电脑上的“{name}”保持同步的云端副本。请改从项目列表打开“{name}”。"
        }
        Key::CloudCopyUnnamed => {
            "这是 Spectrum 1.10 与这台电脑上某个项目保持同步的云端副本。请改从项目列表打开该项目。"
        }
        Key::CouldntOpenFile => "无法打开该文件",
        Key::UseFullPath => "请使用完整路径打开文件。",
        Key::FileMissing => "该文件不存在。",
        Key::OpensWhichFiles => "Spectrum 可打开 LaTeX、BibTeX、Typst 和 Markdown 文件。",
        Key::FileNeedsFolder => {
            "Spectrum 会连同文件所在的文件夹一起打开，但“{folder}”无法作为项目。请将“{file}”移到它专属的文件夹中。"
        }
        Key::CouldntUpdateRefs => "无法更新参照",
        Key::MoveOutside => "这次移动会移到项目以外。",
        Key::NotProjectFile => "“{path}”已不再是一般的项目文件。",
        Key::ChangedSincePlanned => "“{path}”在规划移动后已有变更。",
        Key::CouldntReadRefs => "无法读取参照",
        Key::CouldntFindDiagrams => "无法搜索旧图表",
        Key::CouldntSaveItem => "无法保存项目",
        Key::InvalidId => "“{id}”不是有效的 ID。",
        Key::CouldntChangeGroups => "无法变更待办事项分组",
        Key::InvalidGroupId => "分组 ID 无效。",
        Key::TooManyGroups => "一个项目最多只能有 {max} 个待办事项分组。",
        Key::UpdateUnreachable => "Spectrum 无法连线到 GitHub。半小时后会再检查一次。",
        Key::UpdateAnswer => {
            "GitHub 的发行页面回应异常（{status}）。Spectrum 会在半小时后再检查一次。"
        }
        Key::UpdateNoTag => "GitHub 的发行页面没有列出版本。Spectrum 会在半小时后再检查一次。",
        Key::DownloadStopped => "下载已中断：{error}。下次会从中断处继续。",
        Key::GithubAnswer => "GitHub 回应异常（{status}）。",
        Key::DownloadTooLarge => "下载的文件比发行版标示的还大，因此已删除。",
        Key::DownloadMismatch => "下载的文件与 SHA-256 总和检查码不符，因此已删除。",
        Key::DownloadPaused => "下载已暂停。下次会从中断处继续。",
        Key::DownloadNotSaved => "Spectrum 无法保存下载的文件：{error}",
        Key::UpdateGithubUnreachable => "Spectrum 无法连线到 GitHub。",
        Key::UpdateUnsigned => "这个发行版没有签署的更新，因此需从发行页面安装。",
        Key::UpdateDetailsTooLarge => "这个更新的信息比任何发行版的都大。",
        Key::UpdateBadSignature => "这个更新没有以 Spectrum 的发行密钥签署，因此未使用。",
        Key::UpdateUnreadable => "无法读取这个更新的信息。",
        Key::UpdateNotOffered => "这个更新适用的版本不是这份 Spectrum 可接受的（{why}）。",
        Key::UpdateNoAsset => "这个更新没有适用于这台电脑的下载文件。",
        Key::UpdateBadUrl => "这个更新的下载位置不在 GitHub 上，因此未使用。",
        Key::UpdateBadAsset => "这个更新缺少总和检查码或文件大小。",
        Key::InstallNotBundle => {
            "Spectrum 不是从 App 包运行，因此无法自行更新。新版本可从发行页面取得。"
        }
        Key::InstallReadOnly => {
            "请将 Spectrum 移到“应用程序”文件夹，才能直接更新。这份 Spectrum 是从磁碟映像档或无法更改的隔离文件夹运行。"
        }
        Key::InstallNotWritable => {
            "请将 Spectrum 移到“应用程序”文件夹，才能直接更新。你无法更改这份 Spectrum 所在的文件夹。"
        }
        Key::InstallUnsafe => "这个更新的压缩档包含 App 以外的路径（{path}），因此未使用。",
        Key::InstallNotSpectrum => "这个更新的压缩档不是 Spectrum {version} App。",
        Key::InstallStillRunning => "Spectrum 未能及时结束，因此没有应用更新。",
        Key::InstallIo => "无法应用更新：{error}。已保留你当前的 Spectrum。",
        Key::SearchEmpty => "请输入要搜索的文字。",
        Key::SearchBadRegex => "不是规则运算式：{error}",
        Key::SearchTooSlow => "这个运算式无法在 {path} 上完成。请改用较简单的写法。",
        Key::NameEmpty => "名称不能是空白的。",
        Key::NameDevice => {
            "Windows 将这个名称保留给装置使用（例如 CON、AUX 或 COM1）。请选择其他名称。"
        }
        Key::NameSync => "OneDrive 和 SharePoint 不会同步这个名称。请选择其他名称。",
        Key::NameCharacter => "名称不能包含 < > : \" / \\ | ? * 或控制字符。",
        Key::NameEdge => "名称的开头或结尾不能是空格，结尾也不能是句点。",
    })
}
