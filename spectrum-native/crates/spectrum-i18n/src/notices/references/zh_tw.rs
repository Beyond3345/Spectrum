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
        Key::Cancelled => "已取消。",
        Key::CancelledTitle => "已取消",
        Key::NotFoundTitle => "找不到",
        Key::LinkNotOpened => "未開啟連結",
        Key::LookupFailed => "查詢失敗",
        Key::CantDoThat => "無法執行",
        Key::CouldntSave => "無法儲存",
        Key::AllowInZotero => "在 Zotero 中允許 Spectrum",
        Key::ZoteroNotOpen => "Zotero 尚未開啟。請啟動 Zotero 後再試一次。",
        Key::AddedFromZotero => "已從 Zotero 將 {key} 加入 {bib}",
        Key::ZoteroApiOff => {
            "Zotero 的本機 API 已關閉。請在 Zotero 的「設定 › 進階」中勾選「Allow other applications on this computer to communicate with Zotero」。"
        }
        Key::ZoteroKeyRefused => {
            "Zotero 不再接受 Spectrum 的權限。請到「設定 › Zotero」再次允許 Spectrum，並選擇「Always Allow」。"
        }
        Key::ZoteroNeedsTen => {
            "Zotero {version} 可讓 Spectrum 讀取你的文獻庫。若要為每個專案保留一個收藏集，需要 Zotero 10。"
        }
        Key::ZoteroNeedsTenUnknown => {
            "這個版本的 Zotero 可讓 Spectrum 讀取你的文獻庫。若要為每個專案保留一個收藏集，需要 Zotero 10。"
        }
        Key::ZoteroTooSlow => "Zotero 回應時間過長。",
        Key::ZoteroHttp => "Zotero 回應 HTTP {status}。",
        Key::BetterBibtexSilent => "Better BibTeX 沒有回應。",
        Key::ZoteroRefusedChange => "Zotero 拒絕了這項變更（HTTP {status}）。",
        Key::ZoteroRefusedChangeDetail => "Zotero 拒絕了這項變更（HTTP {status}：{detail}）。",
        Key::ZoteroDidntAllow => "Zotero 沒有允許 Spectrum。請再試一次，並選擇「Always Allow」。",
        Key::ZoteroNoPermission => "Zotero 無法授予 Spectrum 權限（HTTP {status}）。",
        Key::ZoteroNoKey => "Zotero 的回應中沒有權限資訊。",
        Key::ZoteroCouldntExport => "Zotero 無法匯出「{item}」（HTTP {status}）。",
        Key::ZoteroPickerHttp => "Zotero 的引用選擇器回應 HTTP {status}。",
        Key::ZoteroItemGone => "該項目已不在你的 Zotero 文獻庫中。",
        Key::CouldntWriteTo => "無法寫入 {file}：{why}",
        Key::BibNotUtf8 => {
            "它不是以 UTF-8 儲存（較舊的檔案常是 Latin-1），因此沒有加入任何內容。請先將它轉換為 UTF-8。"
        }
        Key::ZoteroNoCollection => "Zotero 沒有建立收藏集：{why}。",
        Key::ZoteroKeptChanging => {
            "Spectrum 將項目加入收藏集時，Zotero 一直在變更該項目。下次會再試一次。"
        }
        Key::NoReason => "未提供原因",
        Key::ZoteroDidntTakeOne => "Zotero 未接受 1 個項目：{why}。",
        Key::ZoteroDidntTake => "Zotero 未接受 {count} 個項目：{why}。",
        Key::JoinSentences => "{first}{second}",
        Key::CouldntCreateFile => "無法建立 {path}：{why}",
        Key::CouldntSaveFile => "無法儲存 {path}：{why}",
        Key::CouldntDeleteFile => "無法刪除 {path}：{why}",
        Key::CouldntOpenFile => "無法開啟 {path}：{why}",
        Key::HostTooSlow => "{host} 回應時間過長。",
        Key::HostUnreachable => "無法連線到 {host}。",
        Key::ServiceUnreachable => "無法連線到該服務。",
        Key::HostReturned => "{host} 傳回 {status}。",
        Key::HostReturnedSaid => "{host} 傳回 {status}：{said}",
        Key::HostLimiting => "{host} 正在限制請求次數，或方案的搜尋額度已用完：{said}",
        Key::HostUnreadable => "無法讀取 {host} 傳回的內容。",
        Key::RedirectNotWeb => "該連結重新導向到不是網址的位置。",
        Key::RedirectTooMany => "該連結重新導向次數過多。",
        Key::LinkNotHttp => "只能查詢 http 和 https 連結。",
        Key::LinkHasPassword => "包含使用者名稱或密碼的連結不會傳送到引用服務。",
        Key::LinkIsLocal => "該連結指向這台電腦或區域網路，因此沒有開啟。",
        Key::PageRefused => "該網站沒有傳回網頁。請在瀏覽器中開啟，再改為貼上 DOI。",
        Key::NoRecordForDoi => "找不到 DOI {doi} 的記錄。",
        Key::DoiHttp => "無法取得 DOI {doi} 的資料（HTTP {status}）。",
        Key::ArxivHttp => "arXiv 查詢失敗（HTTP {status}）。",
        Key::NoArxivPaper => "找不到 ID 為 {id} 的 arXiv 論文。",
        Key::LinkHttp => "無法開啟該連結（HTTP {status}）。",
        Key::LinkNotAPage => "該連結不是附有引用資料的網頁。",
        Key::PageNoCitation => "在該網頁上找不到引用資料。",
        Key::PageNoCitationFor => "找不到該網頁的引用資料。",
        Key::CrossrefHttp => "Crossref 搜尋失敗（HTTP {status}）。",
        Key::NoWorks => "找不到相符的作品。",
        Key::BookHttp => "書籍搜尋失敗（HTTP {status}）。",
        Key::NoBook => "找不到 ISBN {isbn} 的書籍。",
        Key::NotOpenLibrary => "這不是 Open Library 的作品。",
        Key::ArxivSearchHttp => "arXiv 搜尋失敗：{status}",
        Key::AlreadyIn => "已在 {file} 中，引用鍵為 {key}。",
        Key::ChooseWork => "有多個作品相符。請選擇正確的一個。",
        Key::BibNotValid => "該參考文獻檔案無效。",
        Key::EntryUnreadable => "無法讀取該條目。",
        Key::PasteSomething => "請貼上 DOI、連結、arXiv ID 或標題。",
        Key::OnlyFirst => "只處理了前 {count} 筆參考文獻。請分次貼上其餘的部分。",
        Key::NotAnIdentifier => "這不是 DOI、arXiv ID、ISBN 或連結。",
        Key::NewEntry => "新增條目",
        Key::SourceWebPage => "來自該網頁",
        Key::SourceBibtex => "來自你貼上的 BibTeX",
        Key::SourceRis => "來自你貼上的 RIS",
        Key::KeyCharacters => "引用鍵不能包含空格或下列字元：{characters}",
        Key::KeyTaken => "{key} 已在專案中使用",
        Key::ChooseKind => "請選擇條目類型",
        Key::NotAField => "不是欄位名稱",
        Key::FieldTooLong => "太長",
        Key::BraceUnmatched => "每個 {open} 都要有對應的 {close}",
        Key::NeedsTitle => "請為條目加上標題",
        Key::NeedsKey => "{name} 需要 API 金鑰",
        Key::SourceNeedsKey => "{name} 需要你的 API 金鑰。請在「來源」中加入。",
        Key::UnknownProvider => "不明的搜尋服務「{name}」",
        Key::UnknownSource => "不明的來源「{name}」。",
        Key::NoUsableResults => "沒有可用的結果。",
        Key::SetUpSearch => "請在「設定 › 搜尋與網路」中設定搜尋連線。",
        Key::DdgsTooSlow => "DDGS 回應時間過長。請再試一次。",
        Key::DdgsNoPython => {
            "找不到 Python（{python}）。請安裝 Python 3，然後執行：{python} -m pip install ddgs"
        }
        Key::DdgsCouldntRun => "無法執行 {python}：{why}",
        Key::DdgsMissing => "{python} 尚未安裝 DDGS。請執行：{python} -m pip install ddgs",
        Key::DdgsNothing => {
            "DDGS 沒有找到任何結果。它使用的搜尋引擎可能正在限制請求次數：請稍候一分鐘再試，或換個說法搜尋。"
        }
        Key::DdgsFailed => "DDGS 失敗：{why}",
        Key::DdgsNoAnswer => "{python} 沒有回應",
        Key::SelectText => "請先在編輯器中選取一些文字。",
        Key::SuggestPlain => "無法詢問模型，因此這些是以該段文字直接搜尋的結果，未經排序。{why}",
        Key::SuggestOpenAlex => "你的搜尋連線沒有結果，因此改為搜尋 OpenAlex。{why}",
        Key::ModelTooSlow => "模型回應時間過長。",
        Key::ModelUnreadable => "無法讀取模型的回應。",
        Key::SortNeedsModel => "請在「設定 › 模型」中設定模型，以便整理結果。",
        Key::SessionGone => "找不到該研究工作階段。",
        Key::ResultGone => "該結果不在這個工作階段中。",
        Key::QuestionLength => "問題須為 1 至 500 個字元。",
        Key::ResultNoId => "這項結果沒有可供查詢的 DOI、arXiv ID 或連結。",
        Key::PdfNeedsEmail => {
            "目前找不到這篇論文的開放取用版本。請在「設定 › 搜尋與網路」中加入你的電子郵件，讓 Spectrum 向 Unpaywall 查詢。"
        }
        Key::PdfNone => "找不到這篇論文的開放取用 PDF。",
        Key::PdfNotDownloadable => {
            "找到的開放取用版本都不是 Spectrum 可以下載的 PDF。請改為開啟論文的網頁。"
        }
        Key::NotInZotero => "{key} 不在你的 Zotero 文獻庫中。",
        Key::SwitchNow => "已改為 {standard}，使用 {way}。",
        Key::SwitchAlready => "已經是 {standard}，使用 {way}。",
        Key::SwitchTookOut => "已移除 {list}。",
        Key::SwitchBiblatex => "BibLaTeX（Biber），style={style}",
        Key::SwitchBibtex => "natbib 與 BibTeX，{style}",
        Key::SwitchTypst => "樣式 {style}",
        Key::SwitchByHandOne => "natbib 沒有 {commands}：請自行修改。",
        Key::SwitchByHand => "natbib 沒有 {commands}：請自行修改。",
        Key::SwitchInParts => {
            "在它引入的檔案中，請將 \\parencite 和 \\autocite 改為 \\citep，將 \\textcite 改為 \\citet。"
        }
        Key::StyleNoBibtex => "{standard} 沒有 BibTeX 樣式。若要使用，請選擇 BibLaTeX（Biber）。",
        Key::SetupElsewhere => "參考文獻是在主文件讀取的 {file} 中設定的。請在該檔案中修改。",
        Key::NatbibLoaded => {
            "{name} 會載入 natbib，而 BibLaTeX 無法與它同時使用。請改選 BibTeX（natbib）。"
        }
        Key::ClassOwnStyle => "{name} 使用自己的引用樣式，因此無法在這裡更改。",
    })
}
