//! 繁體中文（台灣）: `None` shows en-AU's words. Terms and style: GLOSSARY.md.

use super::Key;

// `None`: a key not translated here yet, shown in en-AU's words
#[allow(clippy::match_same_arms, clippy::unnecessary_wraps)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    Some(match key {
        Key::InvalidApiKey => "API 金鑰無效",
        Key::InvalidApiKeyDetail => "請檢查金鑰後重新輸入。",
        Key::NoHomeFolder => "找不到個人資料夾",
        Key::NoHomeFolderDetail => "Spectrum 找不到你的個人資料夾。",
        Key::FileProblem => "無法使用檔案",
        Key::FileProblemDetail => "「{path}」：{error}。",
        Key::CouldntSave => "無法儲存",
        Key::CouldntWrite => "無法寫入「{name}」。",
        Key::SettingsUnreadable => "無法讀取設定檔",
        Key::FileUnreadable => "無法讀取「{path}」，因此沒有更動。",
        Key::FixOrRemove => "請修正或移除這個檔案，然後再試一次。",
        Key::ArchiveRefused => "已拒絕壓縮檔",
        Key::ArchiveEscapes => "壓縮檔中的「{entry}」指向專案以外的位置，因此沒有匯入任何內容。",
        Key::ArchiveUnreadable => "無法讀取壓縮檔",
        Key::NoLatexSource => "沒有 LaTeX 原始檔",
        Key::ArxivPdfOnly => "這個 arXiv 項目沒有 LaTeX 原始檔（只有 PDF）。",
        Key::Keychain => "鑰匙圈",
        Key::CantFollow => "無法追蹤變更",
        Key::CantWatch => "Spectrum 無法監看「{name}」的變更：{error}。",
        Key::ChooseFullPath => "請選擇完整路徑",
        Key::NotFullPath => "「{path}」必須是完整的資料夾路徑。",
        Key::LegacyUnreadable => "無法讀取 Spectrum 2.8 的設定",
        Key::LegacyUnreadableDetail => "無法讀取「{path}」，因此 Spectrum 會以自己的設定啟動。",
        Key::NotAProxy => "不是代理伺服器位址",
        Key::ProxyForm => {
            "請以 http://host:port 或 socks5://host:port 的格式輸入代理伺服器；若需要名稱和密碼，請加在主機之前。"
        }
        Key::ChooseAnotherName => "請選擇其他名稱",
        Key::TemplateNotFound => "找不到範本",
        Key::TemplateExists => "範本已存在",
        Key::ChooseSection => "請選擇分類",
        Key::TemplatesUnreadable => "無法讀取範本",
        Key::FixTemplateList => "請修正或移除 Spectrum 資料夾中的 templates/manifest.json。",
        Key::NotATemplate => "不是範本",
        Key::UnsavedChanges => "有未儲存的變更",
        Key::NoOriginal => "沒有原始版本",
        Key::CantDelete => "無法刪除",
        Key::NotZipTitle => "不是 .zip 壓縮檔",
        Key::ArxivImportFailed => "無法從 arXiv 匯入",
        Key::UniverseLoadFailed => "無法載入 Typst Universe",
        Key::CouldntMakeProject => "無法建立專案",
        Key::BadTemplateName => "範本名稱只能使用字母、數字、「.」、「-」和「_」。",
        Key::TemplateGoneAny => "這個範本已不存在。",
        Key::TemplateGone => "「{name}」範本已不存在。請改為另存成新範本。",
        Key::TemplateNameTaken => "已有同名的範本。",
        Key::TemplateNeedsName => "請為範本命名。",
        Key::TemplateNeedsSection => "請為範本選擇分類。",
        Key::TemplateListUnreadable => "無法讀取範本清單，因此沒有更動任何內容。",
        Key::NotATemplateDraft => "這個專案不是正在編輯的範本。",
        Key::UnsavedTemplate => "這個範本有尚未儲存的變更。",
        Key::NoOriginalDetail => "「{label}」不是 Spectrum 內建的範本，因此沒有可還原的原始版本。",
        Key::NotYourTemplate => "只能刪除你自己製作或上傳的範本。",
        Key::NotZip => "這個檔案不是有效的 .zip 壓縮檔。",
        Key::BadArxivId => "arXiv ID 無效。",
        Key::ArxivUnreachable => "無法連線到 arXiv。請檢查網路連線後再試一次。",
        Key::ArxivNoSource => "arXiv 上沒有這個 ID 的原始檔。請檢查 ID 或連結。",
        Key::ArxivHttp => "arXiv 傳回錯誤（HTTP {status}）。請稍後再試。",
        Key::UniverseUnreachable => "無法連線到 Typst Universe（{error}）。請連上網路後再試一次。",
        Key::NotUniverseTemplate => "這不是 Typst Universe 範本。",
        Key::UniverseMissing => "{name} {version} 不是 Typst Universe 中的範本。",
        Key::UniverseDownload => "無法下載 {name} {version}。請連上網路後再試一次。",
        Key::KeysUnreadable => "無法讀取鑰匙圈中 Spectrum 的金鑰。",
        Key::KeysNotLoaded => "無法載入 Spectrum 的金鑰。",
        Key::KeysNotSaved => "Spectrum 無法儲存金鑰。",
        Key::KeysDidntReadBack => "Spectrum 無法將金鑰儲存到鑰匙圈：儲存後讀回的內容不一致。",
        Key::KeyMissing => "鑰匙圈中儲存的一組金鑰不見了。請到「設定」重新輸入。",
        Key::KeychainReadFailed => "Spectrum 無法從鑰匙圈讀取金鑰：{error}。",
        Key::KeychainSaveFailed => "Spectrum 無法將金鑰儲存到鑰匙圈：{error}。",
        Key::KeysReadFailed => "Spectrum 無法讀取金鑰：{error}。",
        Key::KeysSaveFailed => "Spectrum 無法儲存金鑰：{error}。",
        Key::NoKeychain => "這個系統沒有 Spectrum 可用的鑰匙圈。",
        Key::RandomFailed => "系統的亂數來源發生錯誤：{error}。",
        Key::ProjectFolderMissing => "找不到專案資料夾",
        Key::ProjectFolderMoved => {
            "這個專案的資料夾已不在 {path}。它可能已被移動、重新命名或刪除。"
        }
        Key::CouldntRename => "無法重新命名",
        Key::GiveProjectName => "請為專案命名。",
        Key::CantUseFolder => "無法使用該資料夾",
        Key::FolderMissing => "該資料夾不存在。",
        Key::PathIsFile => "該路徑是檔案，不是資料夾。",
        Key::FolderNotProject => "該資料夾無法作為專案。請選擇其中的資料夾。",
        Key::ProjectNotFound => "找不到專案。",
        Key::FolderOfAnother => "該資料夾屬於清單中的另一個專案。",
        Key::FolderContains => "該資料夾包含已在專案清單中的「{name}」。",
        Key::FolderInside => "該資料夾位於已在專案清單中的「{name}」之內。",
        Key::CouldntOpenFolder => "無法開啟資料夾",
        Key::FolderHoldsProjects => "該資料夾內有其他專案。請改為開啟其中一個。",
        Key::CloudCopy => {
            "這是 Spectrum 1.10 與這台電腦上的「{name}」保持同步的雲端副本。請改從專案清單開啟「{name}」。"
        }
        Key::CloudCopyUnnamed => {
            "這是 Spectrum 1.10 與這台電腦上某個專案保持同步的雲端副本。請改從專案清單開啟該專案。"
        }
        Key::CouldntOpenFile => "無法開啟該檔案",
        Key::UseFullPath => "請使用完整路徑開啟檔案。",
        Key::FileMissing => "該檔案不存在。",
        Key::OpensWhichFiles => "Spectrum 可開啟 LaTeX、BibTeX、Typst 和 Markdown 檔案。",
        Key::FileNeedsFolder => {
            "Spectrum 會連同檔案所在的資料夾一起開啟，但「{folder}」無法作為專案。請將「{file}」移到它專屬的資料夾中。"
        }
        Key::CouldntUpdateRefs => "無法更新參照",
        Key::MoveOutside => "這次移動會移到專案以外。",
        Key::NotProjectFile => "「{path}」已不再是一般的專案檔案。",
        Key::ChangedSincePlanned => "「{path}」在規劃移動後已有變更。",
        Key::CouldntReadRefs => "無法讀取參照",
        Key::CouldntFindDiagrams => "無法搜尋舊圖表",
        Key::CouldntSaveItem => "無法儲存項目",
        Key::InvalidId => "「{id}」不是有效的 ID。",
        Key::CouldntChangeGroups => "無法變更待辦事項群組",
        Key::InvalidGroupId => "群組 ID 無效。",
        Key::TooManyGroups => "一個專案最多只能有 {max} 個待辦事項群組。",
        Key::UpdateUnreachable => "Spectrum 無法連線到 GitHub。半小時後會再檢查一次。",
        Key::UpdateAnswer => {
            "GitHub 的發行頁面回應異常（{status}）。Spectrum 會在半小時後再檢查一次。"
        }
        Key::UpdateNoTag => "GitHub 的發行頁面沒有列出版本。Spectrum 會在半小時後再檢查一次。",
        Key::DownloadStopped => "下載已中斷：{error}。下次會從中斷處繼續。",
        Key::GithubAnswer => "GitHub 回應異常（{status}）。",
        Key::DownloadTooLarge => "下載的檔案比發行版本標示的還大，因此已刪除。",
        Key::DownloadMismatch => "下載的檔案與 SHA-256 總和檢查碼不符，因此已刪除。",
        Key::DownloadPaused => "下載已暫停。下次會從中斷處繼續。",
        Key::DownloadNotSaved => "Spectrum 無法儲存下載的檔案：{error}",
        Key::UpdateGithubUnreachable => "Spectrum 無法連線到 GitHub。",
        Key::UpdateUnsigned => "這個發行版本沒有簽署的更新，因此需從發行頁面安裝。",
        Key::UpdateDetailsTooLarge => "這個更新的資訊比任何發行版本的都大。",
        Key::UpdateBadSignature => "這個更新沒有以 Spectrum 的發行金鑰簽署，因此未使用。",
        Key::UpdateUnreadable => "無法讀取這個更新的資訊。",
        Key::UpdateNotOffered => "這個更新適用的版本不是這份 Spectrum 可接受的（{why}）。",
        Key::UpdateNoAsset => "這個更新沒有適用於這台電腦的下載檔案。",
        Key::UpdateBadUrl => "這個更新的下載位置不在 GitHub 上，因此未使用。",
        Key::UpdateBadAsset => "這個更新缺少總和檢查碼或檔案大小。",
        Key::InstallNotBundle => {
            "Spectrum 不是從 App 套件執行，因此無法自行更新。新版本可從發行頁面取得。"
        }
        Key::InstallReadOnly => {
            "請將 Spectrum 移到「應用程式」資料夾，才能直接更新。這份 Spectrum 是從磁碟映像檔或無法更改的隔離資料夾執行。"
        }
        Key::InstallNotWritable => {
            "請將 Spectrum 移到「應用程式」資料夾，才能直接更新。你無法更改這份 Spectrum 所在的資料夾。"
        }
        Key::InstallUnsafe => "這個更新的壓縮檔包含 App 以外的路徑（{path}），因此未使用。",
        Key::InstallNotSpectrum => "這個更新的壓縮檔不是 Spectrum {version} App。",
        Key::InstallStillRunning => "Spectrum 未能及時結束，因此沒有套用更新。",
        Key::InstallIo => "無法套用更新：{error}。已保留你目前的 Spectrum。",
        Key::SearchEmpty => "請輸入要搜尋的文字。",
        Key::SearchBadRegex => "不是規則運算式：{error}",
        Key::SearchTooSlow => "這個運算式無法在 {path} 上完成。請改用較簡單的寫法。",
        Key::NameEmpty => "名稱不能是空白的。",
        Key::NameDevice => {
            "Windows 將這個名稱保留給裝置使用（例如 CON、AUX 或 COM1）。請選擇其他名稱。"
        }
        Key::NameSync => "OneDrive 和 SharePoint 不會同步這個名稱。請選擇其他名稱。",
        Key::NameCharacter => "名稱不能包含 < > : \" / \\ | ? * 或控制字元。",
        Key::NameEdge => "名稱的開頭或結尾不能是空格，結尾也不能是句點。",
        Key::LicenceNote => {
            "這個授權與 MIT 授權不相容。分享或發布以這個範本製作的專案前，請先閱讀它的條款。"
        }
    })
}
