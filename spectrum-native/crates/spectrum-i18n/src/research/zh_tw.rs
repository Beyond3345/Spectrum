//! 繁體中文（台灣）: `None` shows en-AU's words. Terms and style: GLOSSARY.md.

use super::Key;

// `None`: a key not translated here yet, shown in en-AU's words
#[allow(
    clippy::match_same_arms,
    clippy::unnecessary_wraps,
    clippy::too_many_lines
)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    Some(match key {
        Key::Research => "研究",
        Key::References => "參考文獻",
        Key::Todos => "待辦事項",
        Key::Checkpoints => "檢查點",
        Key::Versions => "版本",

        // ── group A: Research and References (research/*, references/*) ──
        Key::ResearchShowAll => "全部 {count}",
        Key::ResearchShowKept => "保留 {count}",
        Key::ResearchShowDropped => "捨棄 {count}",
        Key::ResearchShowUndecided => "待決定 {count}",
        Key::ResearchQuestionPlaceholder => "你在找什麼？",
        Key::ResearchYearFrom => "起",
        Key::ResearchYearTo => "迄",
        Key::ResearchChooseSource => "請選擇要搜尋的來源。",
        Key::ResearchYearsInvalid => "請輸入完整的年份，起始年份不可晚於結束年份。",
        Key::ResearchSearching => "正在搜尋⋯",
        Key::ResearchResultsOne => "這個工作階段有 1 筆結果。",
        Key::ResearchResultsMany => "這個工作階段有 {count} 筆結果。",
        Key::ResearchFailedOne => "1 個來源失敗，詳見搜尋記錄。",
        Key::ResearchFailedMany => "{count} 個來源失敗，詳見搜尋記錄。",
        Key::ResearchSentences => "{first}{second}",
        Key::ResearchSearchFailed => "搜尋失敗：{error}",
        Key::ResearchDeleteSessionTitle => "要刪除這個工作階段嗎？",
        Key::ResearchDeleteSessionBody => {
            "這個工作階段的搜尋與決定會從專案中移除，筆記、PDF 與 .bib 條目則會保留。"
        }
        Key::ResearchDelete => "刪除",
        Key::ResearchSaveFailed => "無法儲存變更：{error}",
        Key::ResearchWhyKeep => "為什麼保留？（選填）",
        Key::ResearchWhyDrop => "為什麼捨棄？（選填）",
        Key::ResearchPdfExists => "「{path}」已在專案中。",
        Key::ResearchPdfSaved => "已儲存「{path}」。",
        Key::ResearchAddedTo => "已將 {keys} 加入「{file}」。",
        Key::ResearchCouldntAdd => "無法加入 {items}。",
        Key::ResearchBibNotIncluded => "主檔案尚未納入「{file}」。",
        Key::ResearchQuoted => "「{text}」",
        Key::ResearchWithReason => "{item}（{reason}）",
        Key::ResearchNoLookup => "沒有 DOI、arXiv ID 或連結",
        Key::ResearchListSeparator => "；",
        Key::ResearchSelectTextTitle => "請先選取文字",
        Key::ResearchSelectTextBody => "在編輯器中選取一段文字，AI 就會尋找支持它的論文。",
        Key::ResearchLookingForPapers => "正在尋找論文⋯",
        Key::ResearchNoPapers => "找不到合適的論文。",
        Key::ResearchAddingToBib => "正在加入參考書目⋯",
        Key::ResearchNothingAdded => "沒有加入任何項目。",
        Key::ResearchCited => "已引用 {keys}。",
        Key::ResearchDeleteClaimFailed => "無法刪除這項主張：{error}",
        Key::ResearchEtAl => "{author} 等",
        Key::ResearchDoiVerified => "DOI 已驗證",
        Key::ResearchRatingSupported => "有依據",
        Key::ResearchRatingPartly => "部分",
        Key::ResearchRatingUnsupported => "無依據",
        Key::ResearchRatingNeedsCite => "需要引用",
        Key::ResearchRatingNotCheckable => "無法查核",
        Key::ResearchCountSupported => "{count} 項有依據",
        Key::ResearchCountPartly => "{count} 項部分有依據",
        Key::ResearchCountUnsupported => "{count} 項無依據",
        Key::ResearchCountNeedsSource => "{count} 項需要來源",
        Key::ResearchCountNotCheckable => "{count} 項無法查核",
        Key::ResearchReadAbstract => "僅摘要",
        Key::ResearchReadFull => "全文",
        Key::ResearchReadFullPage => "全文，第 {page} 頁",
        Key::ResearchPreprints => "預印本",
        Key::ResearchSortWithAi => "以 AI 排序",
        Key::ResearchSearch => "搜尋",
        Key::ResearchSearchAgain => "再次搜尋",
        Key::ResearchDeepResearch => "深度研究",
        Key::ResearchTypeQuestion => "請先輸入問題。",
        Key::ResearchCitedCount => "被引用 {count} 次",
        Key::ResearchOpenAccess => "開放取用",
        Key::ResearchPreprint => "預印本",
        Key::ResearchInBib => "已在 .bib · {key}",
        Key::ResearchCiting => "正在引用⋯",
        Key::ResearchCiteNew => "+ 引用",
        Key::ResearchCite => "引用",
        Key::ResearchSuggestKeep => "保留？{why}",
        Key::ResearchSuggestDrop => "捨棄？{why}",
        Key::ResearchKeep => "保留",
        Key::ResearchDrop => "捨棄",
        Key::ResearchOpening => "正在開啟⋯",
        Key::ResearchOpenNote => "開啟筆記",
        Key::ResearchGettingPdf => "正在取得 PDF⋯",
        Key::ResearchGetPdf => "取得 PDF",
        Key::ResearchLedgerVerify => "主張清單（查核主張）",
        Key::ResearchLedgerEmpty => "尚未查核任何主張。「查核主張」會比對開啟的檔案與其來源。",
        Key::ResearchSourceFailed => "{source} 失敗",
        Key::ResearchSessionActions => "工作階段動作",
        Key::ResearchDraftRelatedWork => "草擬相關研究",
        Key::ResearchVerifyClaims => "查核主張",
        Key::ResearchDeleteSessionMenu => "刪除工作階段⋯",
        Key::ResearchAllSessions => "‹ 所有工作階段",
        Key::ResearchRunsOne => "搜尋 1 次，最近一次：{when}",
        Key::ResearchRunsMany => "搜尋 {count} 次，最近一次：{when}",
        Key::ResearchRunsWithSources => "{runs}。{sources}",
        Key::ResearchAddKeptOne => "將 1 篇保留的論文加入 .bib",
        Key::ResearchAddKeptMany => "將 {count} 篇保留的論文加入 .bib",
        Key::ResearchNothingFound => "什麼都沒找到。試試其他字詞，或更多來源。",
        Key::ResearchNoResultsHere => "這裡沒有結果。",
        Key::ResearchSearchedFor => "已搜尋：{queries}",
        Key::ResearchAddAndCite => "加入 .bib 並引用",
        Key::ResearchKeptCount => "保留 {count} 篇",
        Key::ResearchDeleteSession => "刪除工作階段",
        Key::ResearchWorkflows => "工作流程",
        Key::ResearchFindCitations => "為選取範圍尋找引用",
        Key::ResearchSessions => "工作階段",
        Key::ResearchSessionsEmpty => {
            "你搜尋的每個問題都會以工作階段保存在這裡，連同結果與你的決定。"
        }
        Key::ResearchAddTodo => "加入待辦事項",
        Key::ResearchClaimsLedger => "主張清單",
        Key::ResearchClaimsLedgerHeading => "主張清單",
        Key::ResearchRefresh => "重新整理",
        Key::ResearchClaimsEmpty => {
            "「查核主張」會將開啟檔案中的每項主張與它引用的來源比對，並把結果記錄在這裡。"
        }
        Key::ResearchProblemsFirst => "問題優先",
        Key::ResearchCopyAsTable => "複製為表格",
        Key::ResearchCopiedTable => "已將主張複製為表格。",
        Key::ResearchPinned => "已釘選：{pinned}／{shown} •",
        Key::ResearchPinInSettings => "在設定中釘選",
        Key::ResearchAddedTodo => "已加入待辦事項",
        Key::SourceApiKey => "{source} API 金鑰",
        Key::SourceKeyFailed => "無法保存金鑰",
        Key::SourceMore => "來源：{count} {arrow}",
        Key::SourceKeySet => "金鑰 ✓",
        Key::SourceAddKey => "加入金鑰⋯",
        Key::SourceUnpin => "取消釘選",
        Key::SourcePin => "釘選",
        Key::SourceKeyHelp => "{source}：金鑰只存放在這台電腦的鑰匙圈中。留空即可移除。",
        Key::SourceSaveKey => "儲存金鑰",
        Key::SourceCancel => "取消",
        Key::SourcePresetsHeading => "預設組合",
        Key::SourceZeroKeyHeading => "免金鑰來源",
        Key::SourceOptionalKeyHeading => "需要金鑰",
        Key::SourcePinHelp => {
            "釘選的來源會留在上方的按鈕列；排列順序請到「設定 › 搜尋與網路」調整。"
        }
        Key::SourcePresetGeneral => "一般",
        Key::SourcePresetCsEng => "資工與工程",
        Key::SourcePresetPhysicsAstro => "物理與天文",
        Key::SourcePresetBiomed => "生醫",
        Key::SourcePresetBooksHumanities => "書籍與人文",
        Key::SourcePresetDatasetsCode => "資料集與程式碼",
        Key::SourceWeb => "網頁",
        Key::ZoteroSearchPlaceholder => "搜尋 Zotero",
        Key::ZoteroSyncOff => "在 Zotero 中允許 Spectrum，即可為這個專案保存一個文獻集。",
        Key::ZoteroSyncEmpty => "目前還沒有要保存到 Zotero 的項目。",
        Key::ZoteroSynced => {
            "Spectrum › {collection} 已是最新狀態（加入 {added} 筆，在 Zotero 中新增 {created} 筆）。"
        }
        Key::ZoteroWaiting => "正在等你在 Zotero 中確認⋯",
        Key::ZoteroDenied => "Zotero 未允許 Spectrum",
        Key::ZoteroPicking => "請在 Zotero 中挑選參考文獻⋯",
        Key::ZoteroSearching => "正在搜尋你的文獻庫⋯",
        Key::ZoteroNoMatch => "你的文獻庫中沒有相符的項目。",
        Key::ZoteroVersion => "Zotero {version} · 本機 API {api}",
        Key::ZoteroApiOn => "已開啟",
        Key::ZoteroApiOff => "已關閉",
        Key::ZoteroApiMissing => "不存在",
        Key::ZoteroNoBetterBibtex => "尚未安裝 Better BibTeX",
        Key::ZoteroAllowed => "Spectrum 已獲准保存文獻集",
        Key::ZoteroNotAllowed => "Spectrum 尚未獲准寫入",
        Key::ZoteroLooking => "正在尋找 Zotero⋯",
        Key::ZoteroOpen => "Zotero 已開啟",
        Key::ZoteroNotOpen => "Zotero 未開啟",
        Key::ZoteroCouldntAdd => "無法從 Zotero 加入",
        Key::ZoteroNoEntry => "Zotero 沒有提供這個項目的資料。",
        Key::ZoteroCheckAgain => "再檢查一次",
        Key::ZoteroAllow => "在 Zotero 中允許 Spectrum⋯",
        Key::ZoteroCiteFrom => "從 Zotero 引用⋯",
        Key::ZoteroSync => "同步文獻集",
        Key::ZoteroSyncFailed => "未能更新 Zotero 文獻集",
        Key::ZoteroDisconnect => "中斷連線",
        Key::RefInputPlaceholder => "DOI、arXiv ID、連結或文字",
        Key::RefOnStandardChange => "切換標準時（例如 {from} → {to}）：",
        Key::RefLastStandardChange => "上次切換標準（{from} → {to}）：",
        Key::RefOwnStyle => "自訂樣式",
        Key::RefLookingUp => "正在查詢⋯",
        Key::RefAlreadyHas => "「{file}」中已有這筆，引用鍵為 {key}。",
        Key::RefAddedNotIncluded => "已將 {key} 加入「{file}」，但主檔案尚未納入它。",
        Key::RefAuthorsLabel => "作者（以「and」分隔）",
        Key::RefDefaultStandard => "{standard}（預設）",
        Key::RefNoModel => "未設定",
        Key::RefTabAssistant => "助理",
        Key::RefTabHelper => "參考文獻助手",
        Key::RefQuickModel => "快速模型：",
        Key::RefAutoInsert => "自動插入",
        Key::RefOn => "：開",
        Key::RefOff => "：關",
        Key::RefClose => "關閉",
        Key::RefNowStyle => "目前：{style}（不在這些之中）",
        Key::RefNeedsBiblatex => "需要 BibLaTeX",
        Key::RefStandardLabel => "標準：",
        Key::RefAutoRewrites => "✓ 自動改寫 {code} 並移除過時的 bib 程式碼",
        Key::RefWritesWith => "寫入格式",
        Key::RefNothingToChange => "（沒有需要變更的地方）",
        Key::RefResolveHeading => "解析 DOI、arXiv ID、網址或文字",
        Key::RefResolving => "正在解析⋯",
        Key::RefResolve => "解析為 BibTeX",
        Key::RefNewEntry => "新增條目",
        Key::RefChecksNote => {
            "先查詢 Crossref、arXiv 與 Semantic Scholar；再用快速的 {model} 模型整理標題、引用鍵與缺漏欄位，並找出 {bib} 中的重複條目"
        }
        Key::RefDefaultBib => "refs.bib",
        Key::RefTryInput => "試用輸入：",
        Key::RefSampleIsbn => "ISBN 書籍",
        Key::RefSampleApa => "已排版的 APA 引用",
        Key::RefSampleManual => "硬體手冊（@manual）",
        Key::RefSampleBibtex => "貼上的 BibTeX",
        Key::RefAddedLine => "已將 {key} 加入「{file}」",
        Key::RefAlreadyIn => "已在「{file}」中，引用鍵為 {key}",
        Key::RefWhich => "是哪一個「{input}」？",
        Key::RefNotFoundLine => "{input}：{reason}",
        Key::RefNotFound => "找不到",
        Key::RefEditions => "版次（{count}）▾",
        Key::RefNewBadge => "✓ 新條目",
        Key::RefSourceManual => "手動新增的條目",
        Key::RefNotFoundOnline => "線上找不到 · 保留貼上的內容",
        Key::RefFrom => "來自 {source}",
        Key::RefFoundOn => "在 {source} 上找到",
        Key::RefLocatorNone => "無",
        Key::RefLocatorPage => "頁（p.）",
        Key::RefLocatorPages => "頁碼範圍（pp.）",
        Key::RefLocatorChapter => "章（Ch.）",
        Key::RefLocatorSection => "節（§）",
        Key::RefCiteLocator => "引用位置",
        Key::RefAddToCite => "加入「{file}」並 \\cite",
        Key::RefAddTo => "加入「{file}」",
        Key::RefType => "類型：",
        Key::RefFieldsOpen => "欄位 ▴",
        Key::RefEditFields => "編輯欄位 ▾",
        Key::RefCopy => "複製",
        Key::RefEmpty => "找到的每筆參考文獻都會以卡片顯示在這裡，讓你在加入 .bib 前先檢查。",
        Key::RefAdded => "已加入 {keys}",
        Key::RefOpenDocToCite => "請開啟文件並點一下要放引用的位置，然後再引用一次。",
        Key::RefNoMainTitle => "沒有主文件",
        Key::RefNoMainBody => "請設定專案的主檔案，或開啟要設定參考書目的文件。",
        Key::RefStandardSet => "引用標準：{standard}",
        Key::RefTypeArticle => "文章",
        Key::RefTypeInproceedings => "會議論文",
        Key::RefTypeBook => "書籍",
        Key::RefTypeInbook => "書籍的一部分",
        Key::RefTypeIncollection => "文集中的章節",
        Key::RefTypeManual => "手冊或規格書",
        Key::RefTypeSoftware => "軟體",
        Key::RefTypeOnline => "網頁",
        Key::RefTypeReport => "報告或標準",
        Key::RefTypeThesis => "學位論文",
        Key::RefTypeMisc => "其他",
        Key::RefFieldEditor => "編者",
        Key::RefFieldTitle => "標題",
        Key::RefFieldJournal => "期刊",
        Key::RefFieldBooktitle => "書籍或論文集",
        Key::RefFieldChapter => "章節",
        Key::RefFieldEdition => "版次",
        Key::RefFieldVersion => "版本",
        Key::RefFieldKind => "類型",
        Key::RefFieldYear => "年份",
        Key::RefFieldDate => "日期",
        Key::RefFieldOrganisation => "組織",
        Key::RefFieldVolume => "卷",
        Key::RefFieldNumber => "期",
        Key::RefFieldSeries => "叢書",
        Key::RefFieldPages => "頁碼",
        Key::RefFieldPublisher => "出版者",
        Key::RefFieldInstitution => "機構",
        Key::RefFieldSchool => "學校",
        Key::RefFieldPlace => "地點",
        Key::RefFieldHowPublished => "發表方式",
        Key::RefFieldUrl => "網址",
        Key::RefFieldAccessed => "存取日期",
        Key::RefFieldNote => "附註",
        // ── end group A ──

        // ── group B: Insights, To-dos, Checkpoints and Versions ──
        Key::InsightsTitle => "文件洞察",
        Key::InsightsOpenCount => "{n} 項未完成",
        Key::InsightsTabOverview => "概覽",
        Key::InsightsTabHeadings => "標題",
        Key::InsightsTabFigures => "圖",
        Key::InsightsTabTables => "表格",
        Key::InsightsTabEquations => "方程式",
        Key::InsightsTabLabels => "標籤",
        Key::InsightsTabCitations => "引用",
        Key::InsightsNoHeadings => "尚無標題",
        Key::InsightsNoFigures => "尚無加上標題的圖",
        Key::InsightsNoTables => "尚無加上標題的表格",
        Key::InsightsNoEquations => "尚無編號的方程式",
        Key::InsightsNoLabels => "尚無標籤",
        Key::InsightsNothingCited => "尚未引用任何文獻",
        Key::InsightsNoTodos => "原始碼中沒有待辦事項",
        Key::InsightsProblemUnresolvedOne => "1 個參照未指向任何標籤",
        Key::InsightsProblemUnresolvedMany => "{n} 個參照未指向任何標籤",
        Key::InsightsProblemMissingOne => "1 個引用不在 .bib 中",
        Key::InsightsProblemMissingMany => "{n} 個引用不在 .bib 中",
        Key::InsightsProblemTwiceOne => "1 個標籤重複定義",
        Key::InsightsProblemTwiceMany => "{n} 個標籤重複定義",
        Key::InsightsProblemUnusedOne => "1 個標籤從未被參照",
        Key::InsightsProblemUnusedMany => "{n} 個標籤從未被參照",
        Key::InsightsListJoin => "、",
        Key::InsightsListLast => "{rest}，以及 {last}",
        Key::InsightsFound => "發現 {problems}。",
        Key::InsightsEstimateWindows => {
            "估計值：安裝 TeX Live 或 MiKTeX，即可用 texcount 取得精確字數。"
        }
        Key::InsightsEstimateMac => "估計值：安裝 MacTeX，即可用 texcount 取得精確字數。",
        Key::InsightsEstimateFailed => "估計值：texcount 執行失敗（{why}）。",
        Key::InsightsEstimateFailedWindows => {
            "估計值：texcount 執行失敗（{why}）。texcount 需要 Perl：TeX Live 內建 Perl，MiKTeX 則需要 Strawberry Perl 和 texcount 套件。"
        }
        Key::InsightsTexcountTimedOut => "執行超過 20 秒，已停止。",
        Key::InsightsTexcountUnread => "無法讀取 {name}。",
        Key::InsightsTexcountFailed => "執行失敗。",
        Key::InsightsCountedTexcount => "以 texcount 從 {doc} 計算。",
        Key::InsightsCountedTinymist => "由 Tinymist 計算 {doc} 的 PDF：{chars} 個字元。",
        Key::InsightsCountedTinymistCjk => {
            "由 Tinymist 計算 {doc} 的 PDF：{chars} 個字元，其中 {cjk} 個為中日韓文字。"
        }
        Key::InsightsEstimatedTypst => "依原始碼估計；Tinymist 編譯完成後會改為計算 PDF。",
        Key::InsightsCountedProse => "計算 {doc} 的內文：不含前置資料、程式碼、數學式和引用。",
        Key::InsightsWords => "字數",
        Key::InsightsReadMinutes => "{n} 分鐘",
        Key::InsightsReadTime => "閱讀時間",
        Key::InsightsWordsInText => "內文字數",
        Key::InsightsWordsInHeadings => "標題字數",
        Key::InsightsWordsOutsideText => "內文以外字數",
        Key::InsightsInlineMaths => "行內數學式",
        Key::InsightsDisplayedMaths => "獨立數學式",
        Key::InsightsSubmissionMetadata => "投稿資訊",
        Key::InsightsCopy => "複製",
        Key::InsightsCopiedMetadata => "已複製投稿資訊",
        Key::InsightsMetaTitle => "題名",
        Key::InsightsMetaAuthors => "作者",
        Key::InsightsMetaKeywords => "關鍵字",
        Key::InsightsMetaDate => "日期",
        Key::InsightsNoAbstract => "尚無摘要",
        Key::InsightsNotInBib => "不在 .bib 中",
        Key::InsightsCitedOnce => "1 次",
        Key::InsightsCitedTimes => "{n} 次",
        Key::InsightsNoCaption => "沒有標題",
        Key::InsightsPage => "第 {page} 頁",
        Key::InsightsFlagUnused => "未使用",
        Key::InsightsFlagDuplicate => "重複",
        Key::InsightsCompileForNumbers => "編譯後即可看到編號和頁碼。",
        Key::InsightsNumbersFromCompile => "編號和頁碼來自上次編譯。",
        Key::InsightsSourceChanged => "原始碼之後已有變更。",
        Key::InsightsCounting => "計算中⋯",
        Key::InsightsRefresh => "重新整理",
        Key::InsightsNoDocument => {
            "設定主檔案，或開啟 LaTeX、Typst 或 Markdown 文件，即可查看它的洞察。"
        }
        Key::InsightsReading => "正在讀取文件⋯",
        Key::TodoAddPlaceholder => "新增待辦事項⋯",
        Key::TodoAddToGroup => "加入「{group}」⋯",
        Key::TodoSearchPlaceholder => "搜尋待辦事項",
        Key::TodoChooseGroup => "選擇要加入的群組",
        Key::TodoAddTo => "加入",
        Key::TodoAddTip => "新增待辦事項（Return）",
        Key::TodoShowOpen => "未完成",
        Key::TodoShowDone => "已完成",
        Key::TodoShowAll => "全部",
        Key::TodoDeletedOne => "已刪除待辦事項",
        Key::TodoDeletedMany => "已刪除 {n} 個待辦事項",
        Key::TodoMovedPlace => "已將「{text}」移到第 {place} 個位置（共 {count} 個）",
        Key::TodoMovedPlaceIn => {
            "已將「{text}」移到「{group}」的第 {place} 個位置（共 {count} 個）"
        }
        Key::TodoMovedTo => "已將「{text}」移到「{group}」",
        Key::TodoMovedToNoGroup => "已將「{text}」移出群組",
        Key::TodoNotePlaceholder => "附註",
        Key::TodoPlaceholder => "待辦事項",
        Key::TodoGroupNamePlaceholder => "群組名稱",
        Key::TodoGroupExists => "已有名為「{name}」的群組",
        Key::TodoChooseAnotherName => "請選擇其他名稱。",
        Key::TodoGroupDeleted => "已刪除群組「{name}」。其中的待辦事項現在不屬於任何群組。",
        Key::TodoCouldntSave => "無法儲存待辦事項",
        Key::TodoCouldntDelete => "無法刪除待辦事項",
        Key::TodoCouldntAdd => "無法新增待辦事項",
        Key::TodoCouldntChangeGroups => "無法變更待辦事項群組",
        Key::TodoMarkDone => "將「{text}」標示為已完成",
        Key::TodoMarkNotDone => "將「{text}」標示為未完成",
        Key::TodoActions => "待辦事項動作",
        Key::TodoEdit => "編輯",
        Key::TodoAddNote => "新增附註",
        Key::TodoSendToAgent => "傳送給代理程式",
        Key::TodoMoveUp => "上移",
        Key::TodoMoveDown => "下移",
        Key::TodoMoveTo => "移到",
        Key::TodoNoGroup => "無群組",
        Key::TodoDelete => "刪除",
        Key::TodoShowLess => "顯示較少",
        Key::TodoShowWholeNote => "顯示完整附註",
        Key::TodoSourceTip => "{file} 第 {line} 行的 {what}",
        Key::TodoPage => "第 {page} 頁",
        Key::TodoFilePage => "{name}，第 {page} 頁",
        Key::TodoGroupActions => "群組動作",
        Key::TodoRename => "重新命名⋯",
        Key::TodoColour => "顏色",
        Key::TodoDeleteGroup => "刪除群組",
        Key::TodoDropNoGroup => "拖放到這裡即可移出群組",
        Key::TodoNothingOpen => "這裡沒有未完成的項目。",
        Key::TodoNothingYet => "這裡還沒有項目。將待辦事項拖到這裡即可移入。",
        Key::TodoClearDone => "清除已完成",
        Key::TodoStarterGroups => "建議群組",
        Key::TodoNewGroup => "新增群組",
        Key::TodoFromComments => "來自檔案中的註解",
        Key::TodoFromCommentsHelp => {
            "來自 LaTeX 的 % TODO 和 \\todo、Typst 的 // TODO，以及 Markdown 的 <!-- TODO -->。刪除註解即可勾選完成。"
        }
        Key::TodoEmptyNone => {
            "在上方輸入工作，或在編輯器的任一行或 PDF 頁面上按右鍵，即可連結待辦事項。"
        }
        Key::TodoEmptySearch => "沒有符合「{search}」的待辦事項。",
        Key::TodoEmptyDone => "尚未勾選任何項目。",
        Key::TodoEmptyAllDone => "全部完成。已勾選的項目在「已完成」中。",
        Key::TodoLinkLine => "{name}，第 {line} 行：「{words}」",
        Key::TodoLinkLines => "{name}，第 {start} 至 {end} 行：「{words}」",
        Key::TodoLinkLineRemoved => "{name}，第 {line} 行：文字已移除",
        Key::TodoLinkLinesRemoved => "{name}，第 {start} 至 {end} 行：文字已移除",
        Key::TodoLinkLineChanged => "{name}，第 {line} 行：文字已變更",
        Key::TodoLinkLinesChanged => "{name}，第 {start} 至 {end} 行：文字已變更",
        Key::TodoHueRed => "紅色",
        Key::TodoHueOrange => "橙色",
        Key::TodoHueAmber => "琥珀色",
        Key::TodoHueYellow => "黃色",
        Key::TodoHueGreen => "綠色",
        Key::TodoHueMint => "薄荷綠",
        Key::TodoHueTeal => "藍綠色",
        Key::TodoHueCyan => "青色",
        Key::TodoHueBlue => "藍色",
        Key::TodoHueIndigo => "靛藍色",
        Key::TodoHuePurple => "紫色",
        Key::TodoWhereLine => "{name}，第 {line} 行",
        Key::TodoWhereLines => "{name}，第 {start} 至 {end} 行",
        Key::TodoCouldntOpenLine => "無法開啟待辦事項所在的行",
        Key::TodoNotProjectFile => "{file} 不是這個專案的檔案。",
        Key::TodoCouldntFindReference => "找不到參考文獻",
        Key::TodoReferenceNotInProject => "它不在這個專案中。",
        Key::TodoAdded => "已將「{text}」加入待辦事項",
        Key::TodoAddATodo => "新增待辦事項",
        Key::TodoDeleteNotesOne => "要刪除這份 PDF 上的 1 則附註嗎？",
        Key::TodoDeleteNotesMany => "要刪除這份 PDF 上的 {n} 則附註嗎？",
        Key::TodoNotesRemoved => "附註會從專案中移除。",
        Key::TodoDeletedNote => "已刪除附註",
        Key::TodoDeletedNotes => "已刪除 {n} 則附註",
        Key::TodoCancel => "取消",
        Key::TodoAdd => "新增",
        Key::TodoCouldntSaveNote => "無法儲存附註",
        Key::TodoCouldntDeleteNote => "無法刪除附註",
        Key::CheckpointSaving => "儲存中⋯",
        Key::CheckpointSave => "儲存檢查點",
        Key::CheckpointLabelPlaceholder => "選填標籤，例如：已投稿的草稿",
        Key::CheckpointActions => "檢查點動作",
        Key::CheckpointCompareCurrent => "與目前版本比較",
        Key::CheckpointWhatChanged => "變更內容",
        Key::CheckpointRestoreThis => "還原這個檢查點⋯",
        Key::CheckpointRename => "重新命名⋯",
        Key::CheckpointDeleteMenu => "刪除⋯",
        Key::CheckpointCleanup => "刪除舊的自動檢查點⋯",
        Key::CheckpointOlderWeek => "超過一週",
        Key::CheckpointOlderMonth => "超過一個月",
        Key::CheckpointOlderThreeMonths => "超過三個月",
        Key::CheckpointOlderYear => "超過一年",
        Key::CheckpointDeleteOlderWeek => "要刪除超過一週的自動檢查點嗎？",
        Key::CheckpointDeleteOlderMonth => "要刪除超過一個月的自動檢查點嗎？",
        Key::CheckpointDeleteOlderThreeMonths => "要刪除超過三個月的自動檢查點嗎？",
        Key::CheckpointDeleteOlderYear => "要刪除超過一年的自動檢查點嗎？",
        Key::CheckpointNoneOlderWeek => "沒有超過一週的自動檢查點。",
        Key::CheckpointNoneOlderMonth => "沒有超過一個月的自動檢查點。",
        Key::CheckpointNoneOlderThreeMonths => "沒有超過三個月的自動檢查點。",
        Key::CheckpointNoneOlderYear => "沒有超過一年的自動檢查點。",
        Key::CheckpointDeleteOlderDetail => {
            "編譯後自動儲存的檢查點會被刪除。你自己儲存的和「⋯前」的檢查點會保留，你的檔案也不會變更。"
        }
        Key::CheckpointCouldntDeleteMany => "無法刪除這些檢查點",
        Key::CheckpointDeletedOne => "已刪除 1 個自動檢查點",
        Key::CheckpointDeletedMany => "已刪除 {n} 個自動檢查點",
        Key::CheckpointReading => "正在讀取檢查點⋯",
        Key::CheckpointNone => "尚無檢查點",
        Key::CheckpointCountOne => "1 個檢查點",
        Key::CheckpointCountMany => "{n} 個檢查點",
        Key::CheckpointHelp => {
            "檢查點保存在這台電腦上專案的隱藏 .spectrum 資料夾中。在 AI 變更、還原和更換範本之前，以及每次編譯成功之後（若「設定 › 檢查點」已開啟），也會自動儲存一個檢查點。"
        }
        Key::CheckpointFirst => "第一個檢查點",
        Key::CheckpointEdited => "已編輯 {file}",
        Key::CheckpointUpdatedOne => "已更新 1 個檔案",
        Key::CheckpointUpdatedMany => "已更新 {n} 個檔案",
        Key::CheckpointBeforeAi => "AI 變更前",
        Key::CheckpointBeforeRestore => "還原前",
        Key::CheckpointBeforeTemplate => "更換範本前",
        Key::CheckpointAfterCompile => "編譯後",
        Key::CheckpointDayFormat => "%Y 年 %-m 月 %-d 日",
        Key::CheckpointCouldntRename => "無法重新命名檢查點",
        Key::CheckpointDeleteQuestion => "要刪除檢查點 {number} 嗎？",
        Key::CheckpointDeleteDetail => "這個檢查點會從歷史記錄中移除，你的檔案不會變更。",
        Key::CheckpointDelete => "刪除",
        Key::CheckpointCouldntDelete => "無法刪除檢查點",
        Key::CheckpointRestoreQuestion => "要還原檢查點 {number} 嗎？",
        Key::CheckpointRestoreDetail => {
            "每個檔案都會回到這個檢查點時的狀態。系統會先為目前狀態儲存一個檢查點，因此可以復原。"
        }
        Key::CheckpointRestore => "還原",
        Key::CheckpointRestoreFileQuestion => "要從檢查點 {number} 還原 {path} 嗎？",
        Key::CheckpointRestoreFileDetail => {
            "這個檔案會回到這個檢查點時的狀態。系統會先為目前狀態儲存一個檢查點。"
        }
        Key::CheckpointSameText => "兩邊的文字相同。",
        Key::CheckpointSameLineOne => "1 行相同",
        Key::CheckpointSameLines => "{n} 行相同",
        Key::CheckpointReadingFile => "讀取中⋯",
        Key::CheckpointBinary => "二進位檔案，無法預覽。",
        Key::CheckpointUntracked => {
            "檢查點不會保存這個檔案（檔案太大或無法讀取），因此無法預覽。還原時會將目前的檔案另存為「(before restore)」。"
        }
        Key::CheckpointStatusAdded => "已新增",
        Key::CheckpointStatusRemoved => "已移除",
        Key::CheckpointStatusChanged => "已變更",
        Key::CheckpointStatusNotTracked => "未追蹤",
        Key::CheckpointCurrent => "目前",
        Key::CheckpointBefore => "之前",
        Key::CheckpointRestoreFile => "還原這個檔案",
        Key::CheckpointCompareTitle => "檢查點 {number} 與目前檔案的比較",
        Key::CheckpointChangesTitle => "檢查點 {number} 的變更內容",
        Key::CheckpointReadingOne => "正在讀取檢查點⋯",
        Key::CheckpointNoDifferences => "沒有差異，檔案與這個檢查點相同。",
        Key::CheckpointNoFileChanges => "沒有檔案變更。",
        Key::CheckpointDone => "完成",
        Key::CheckpointCompileFailed => "編譯後無法儲存檢查點：{error}",
        Key::CheckpointNamesJoin => "、",
        Key::CheckpointNamesMore => "{names} 及另外 {n} 個檔案",
        Key::CheckpointLeftOut => {
            "編譯後的檢查點略過了 {names}，因為這些檔案無法儲存（太大或無法讀取）。"
        }
        Key::CheckpointMovedOne => {
            "Spectrum 現在會將圖表編輯器的圖表放在 diagrams/，插入的圖片放在 figures/，因此已將 1 個檔案移到那裡。若要復原，請還原檢查點「{checkpoint}」。"
        }
        Key::CheckpointMovedMany => {
            "Spectrum 現在會將圖表編輯器的圖表放在 diagrams/，插入的圖片放在 figures/，因此已將 {n} 個檔案移到那裡。若要復原，請還原檢查點「{checkpoint}」。"
        }
        Key::CheckpointCouldntSave => "無法儲存檢查點",
        Key::CheckpointNothingChanged => "自上個檢查點以來沒有任何變更。",
        Key::CheckpointNothingChangedTitle => "自上個檢查點以來沒有任何變更",
        Key::CheckpointSaved => "已儲存檢查點 {number}。",
        Key::CheckpointSavedSkippedOne => {
            "已儲存檢查點 {number}。{file} 太大或無法讀取，未能保存。"
        }
        Key::CheckpointSavedSkippedMany => {
            "已儲存檢查點 {number}。有 {n} 個檔案太大或無法讀取，未能保存。"
        }
        Key::CheckpointNameIt => "命名",
        Key::CheckpointLabelInstead => "要改為將檢查點 {number} 標記為「{label}」嗎？",
        Key::CheckpointAddLabel => "加上標籤",
        Key::CheckpointLabelled => "已將檢查點 {number} 標記為「{label}」",
        Key::CheckpointRestored => "已還原 {what}",
        Key::CheckpointRestoredKept => "已還原 {what}。你目前的 {files} 已另外保留在旁邊。",
        Key::CheckpointNumber => "檢查點 {number}",
        Key::CheckpointCouldntRestore => "無法還原",
        // ── end group B ──

        // ── group C: Insert figure and table, Review ──
        Key::InsertNothingYet => "還沒有可插入的內容",
        Key::InsertCopiedFigure => "已複製圖片。",
        Key::InsertCopiedTable => "已複製表格。",
        Key::InsertNoPackages => "{language} • 不需額外套件",
        Key::InsertAutoPackages => "{language} • 自動加入套件：{packages}",
        Key::InsertTabFigure => "圖片",
        Key::InsertTabTable => "表格",
        Key::InsertCopySource => "複製原始碼",
        Key::InsertAtCursor => "在游標處插入",
        Key::InsertCloseTip => "關閉（Esc）",
        Key::InsertGeneratedSource => "產生的原始碼（可編輯）",
        Key::InsertAutoAdds => "自動加入 {packages}",
        Key::InsertHideKey => "隱藏說明",
        Key::InsertShowKey => "這些選項是什麼意思？",
        Key::InsertNeedsDocument => "請先在編輯器中開啟文件，才能插入內容。",
        Key::InsertCaption => "標題",
        Key::InsertLabel => "標籤",
        Key::InsertAutomatic => "自動：{label}",
        Key::InsertPlacementHeading => "位置",
        Key::InsertPlaceInText => "文中",
        Key::InsertPlaceTop => "頁面頂端",
        Key::InsertPlaceBottom => "頁面底端",
        Key::InsertPlaceTopOrBottom => "頂端或底端",
        Key::InsertSpanColumns => "跨兩欄",
        Key::InsertKeyFiles => "檔案",
        Key::InsertKeyFilesText => {
            "圖片會存到 figures/，絕不覆寫已有的檔案。PNG、JPEG、PDF 與 EPS 會原樣放入；HEIC 照片會轉成 JPEG，GIF、WebP、BMP、TIFF 與 SVG 則轉成 LaTeX 能讀取的 PNG。"
        }
        Key::InsertKeyLayouts => "單張、子圖、格狀與各自獨立",
        Key::InsertKeyLayoutsText => {
            "「單張」在一個圖中放一張圖片。「子圖」把選取的圖片排成一列，共用一行；「格狀」則依所選的欄數排成多列。順序就是你選取的順序：再按一次圖塊可將它移除，再按一次則放到最後。"
        }
        Key::InsertKeyLetters => "(a)、(b)：子圖",
        Key::InsertKeyLettersText => {
            "一個圖只有一個編號與標題，其中的圖片以 (a)、(b) 標示，各附簡短標題，使用 subcaption 套件（目前仍有維護的做法；subfig 與 subfigure 會與它衝突）。搭配 cleveref 時，對圖片的標籤使用 \\cref 會印出「Figure 2a」。取消勾選字母則只用一個標題。"
        }
        Key::InsertKeySeparate => "各自獨立的圖",
        Key::InsertKeySeparateText => {
            "每張圖片都是完整的圖，有自己的編號、標題與標籤，並排放在同一個浮動物件中。不需額外套件。"
        }
        Key::InsertKeyTops => "頂端對齊",
        Key::InsertKeyTopsText => {
            "同一列中高度不同的圖片如何對齊：沿頂端對齊，或（取消勾選時）沿底端對齊，讓下方的標題保持在同一高度。"
        }
        Key::InsertKeySize => "大小",
        Key::InsertKeySizeText => {
            "「比例」把寬度設為行寬的一部分，或在一列中設為該圖片所佔區塊的一部分。「寬度」與「高度」以毫米設定確切大小並維持長寬比。「符合方框」會在指定的寬度與高度內盡量放大且不變形（keepaspectratio）。「縮放」則把圖片的原始大小乘上倍數。"
        }
        Key::InsertKeyCrop => "裁切邊緣",
        Key::InsertKeyCropText => {
            "以 trim 與 clip 從每個邊緣裁掉數毫米，用來去除截圖中的空白或邊框。檔案本身不會變更。"
        }
        Key::InsertKeyAlt => "替代文字",
        Key::InsertKeyAltText => {
            "說明圖片的內容，讓看不到的人也能理解。Typst 會把它寫入 PDF，這是 PDF/UA-1 的要求。"
        }
        Key::InsertKeyGraphicx => return None,
        Key::InsertKeyGraphicxText => {
            "\\includegraphics 的標準套件，圖片放進任何 LaTeX 文件時都會加入。圖表編輯器的圖表則以 \\includestandalone 與 standalone 套件放入。"
        }
        Key::InsertKeyGrid => "表格編輯區",
        Key::InsertKeyGridText => {
            "按 Return 會往下移動，到底部時新增一列。從 Excel、Numbers 或 CSV 檔案複製的列貼到儲存格後，會從該處開始填入，「貼上 CSV」也是如此。按一下兩列或兩欄之間，或沿著邊緣，即可加上或移除線條。"
        }
        Key::InsertKeyTabular => return None,
        Key::InsertKeyTabularText => {
            "LaTeX 內建的表格：每欄的寬度等於該欄最寬的儲存格。最適合簡短的項目與數字。不需套件。"
        }
        Key::InsertKeyTabularx => return None,
        Key::InsertKeyTabularxText => {
            "寬度剛好等於行寬的表格。其中的「填滿 (X)」欄會分攤剩下的寬度並自動換行，適合放句子。使用 tabularx 套件，會自動加入。"
        }
        Key::InsertKeyXltabular => return None,
        Key::InsertKeyXltabularText => {
            "與 tabularx 相似，但可以跨越多頁：標題列會在每頁頂端重複。它自帶標題，因此不會浮動。使用 xltabular 套件，會自動加入。"
        }
        Key::InsertKeyAlign => "L、C、R 與 X",
        Key::InsertKeyAlignText => {
            "欄中文字的對齊方式。「填滿 (X)」用於 tabularx 與 xltabular：該欄會佔用多出的寬度並換行。"
        }
        Key::InsertKeySiunitx => return None,
        Key::InsertKeySiunitxText => {
            "讓數字依小數點對齊，使 12.5 位於 3.25 的正上方。Spectrum 會從輸入的數字算出該欄的 table-format。數字請直接輸入，不要加逗號；標題仍是文字。"
        }
        Key::InsertKeyLines => "Booktabs、格線、簡約與無",
        Key::InsertKeyLinesText => {
            "Booktabs 繪製期刊常用的橫線（\\toprule、\\midrule、\\bottomrule），不畫直線。「格線」在每列下方畫 \\hline，並在欄與欄之間畫線。「簡約」只在頂端、標題列下方與底端畫簡單的線。「無」則完全不畫線。"
        }
        Key::InsertKeyMerged => "合併儲存格",
        Key::InsertKeyMergedText => {
            "「合併」將儲存格與右邊的儲存格合併（\\multicolumn，內建）；「向下合併」則與下方的合併（\\multirow，來自 multirow 套件，會自動加入）。會穿過合併儲存格的線會在它的兩側中斷。"
        }
        Key::InsertKeyShortRule => "短橫線",
        Key::InsertKeyShortRuleText => {
            "只畫在該儲存格所在欄下方的橫線，例如一組欄位的共同標題下方：使用 booktabs 時為 \\cmidrule，否則為 \\cline。"
        }
        Key::InsertKeyBreaks => "換行與註解",
        Key::InsertKeyBreaksText => {
            "開啟「儲存格內換行」後，儲存格中的 \\\\ 會在儲存格內換行，透過 makecell。表格註解放在表格下方，寬度與表格相同，透過 threeparttable：以 \\tnote{a} 標示儲存格，並以 a: 作為該註解那一行的開頭。"
        }
        Key::InsertKeyEscape => "跳脫特殊字元",
        Key::InsertKeyEscapeText => {
            "讓 & % # _ 等字元在儲存格中照原樣印出。若要輸入使用這些字元的 LaTeX 指令，請關閉此選項。"
        }
        Key::InsertKeyPlacement => "位置",
        Key::InsertKeyPlacementText => {
            "LaTeX 可以放置的位置：{letters}。沒有選任何字母時，LaTeX 使用 tbp。「跨兩欄」使用 figure* 或 table*，只能放在頁面頂端或只含浮動物件的頁面。在 Typst 中，浮動物件會放在文中、頁面頂端或底端。"
        }
        Key::InsertKeyPlacementItem => "{letter}：{meaning}",
        Key::InsertKeyPlacementSeparator => "；",
        Key::InsertPlaceH => "就在這裡，不再浮動（需要 float 套件，會自動加入）",
        Key::InsertPlaceHere => "大約在文中此處，如果頁面還有空間",
        Key::InsertPlaceT => "頁面頂端",
        Key::InsertPlaceB => "頁面底端",
        Key::InsertPlaceP => "只放浮動物件的獨立頁面",
        Key::InsertPlaceBang => "忽略 LaTeX 對一頁能放多少浮動物件、以及它們能佔多少版面的限制",
        Key::FigurePdfRefused => {
            "Typst {version} 無法顯示 PDF 圖片。請在編譯選單中選擇 Typst 0.14 或更新版本。"
        }
        Key::FigureCaptionHint => "這張圖呈現的內容。",
        Key::FigureLabelHint => return None,
        Key::FigureAltHint => "為看不到圖片的人描述它的內容。",
        Key::FigurePanelCaptionHint => "這張圖片的標題",
        Key::FigurePanelAltHint => "替代文字",
        Key::FigureNeedsImage => "拖放、貼上或選擇圖片，或從專案的圖片中挑選一張。",
        Key::FigureDiagramNotCompiled => "{path} 旁邊還沒有 PDF 或 PNG：請先編譯這張圖表。",
        Key::FigureDoneOne => "已將 {path} 插入為圖片。",
        Key::FigureDoneImages => "已將 {count} 張圖片插入為一個圖。",
        Key::FigureDoneSavedOne => "已儲存 {path} 並插入圖片。",
        Key::FigureDoneSaved => "已將 {count} 張圖片儲存到 figures/ 並插入圖片。",
        Key::FigureChoosePrompt => "插入",
        Key::FigureReading => "正在讀取圖片⋯",
        Key::FigureDropHint => "拖放、貼上（{paste}）或選擇圖片",
        Key::FigureSavedIn => {
            "存到 {code}，不覆寫既有檔案 • HEIC／WebP／SVG 會自動轉換供 pdfLaTeX 使用"
        }
        Key::FigureTileNew => "新增",
        Key::FigureLayoutSingle => "單張",
        Key::FigureLayoutSub => "子圖 (a)(b)",
        Key::FigureLayoutGrid => "格狀（2–4 欄）",
        Key::FigureLayoutSeparate => "各自獨立的圖",
        Key::FigureProjectHeading => "專案的圖片與圖表（按一下以選取／重新排序）",
        Key::FigureSelected => "已選取 {count} 個",
        Key::FigureNoneInProject => "專案中還沒有圖片。",
        Key::FigureMultiLayout => "多圖版面",
        Key::FigureAlignTops => "頂端對齊",
        Key::FigureColumns => "欄數",
        Key::FigureLetters => "以 (a)、(b) 標示各圖，共用一個標題",
        Key::FigureAltField => "替代文字（無障礙 • Typst PDF/UA-1）",
        Key::FigureAltReady => "已填寫",
        Key::FigureAltNeeded => "PDF/UA-1 需要",
        Key::FigureAltUsedByTypst => "供 Typst 使用",
        Key::FigureSizeShare => "比例",
        Key::FigureSizeWidth => "寬度",
        Key::FigureSizeHeight => "高度",
        Key::FigureSizeScale => "縮放",
        Key::FigureSizeShareItem => "佔行寬比例",
        Key::FigureSizeWidthItem => "寬度（mm）",
        Key::FigureSizeHeightItem => "高度（mm）",
        Key::FigureSizeCrop => "大小與裁切",
        Key::FigureFitBox => "符合方框",
        Key::FigureCropEdges => "裁切邊緣",
        Key::FigureTrimLeft => "左",
        Key::FigureTrimBottom => "下",
        Key::FigureTrimRight => "右",
        Key::FigureTrimTop => "上",
        Key::FigureImageUnreadable => "無法讀取「{name}」。請另存為 PNG 或 JPEG 後再試一次。",
        Key::FigureImageUnreadableUnnamed => "無法讀取這張圖片。請另存為 PNG 或 JPEG 後再試一次。",
        Key::FigureNotImage => {
            "「{name}」不是圖片。請使用 PNG、JPEG、PDF、EPS、GIF、WebP、HEIC、BMP、TIFF 或 SVG。"
        }
        Key::FigureNotImageUnnamed => {
            "這不是圖片。請使用 PNG、JPEG、PDF、EPS、GIF、WebP、HEIC、BMP、TIFF 或 SVG。"
        }
        Key::FigureTurnedUpright => "已依此處顯示的方向轉正：pdfLaTeX 會忽略相機的旋轉標記。",
        Key::FigureConvertedFrom => "已將 {from} 轉換為 LaTeX 能讀取的 {format}。",
        Key::FigureConverted => "已轉換為 LaTeX 能讀取的 {format}。",
        Key::FigureEps => "EPS 會原樣放入：pdfLaTeX 編譯時會以 epstopdf 轉換。",
        Key::FigureEpsDir => {
            "主檔案位於 {dir}/ 時，figures/ 中的 EPS 無法編譯：請先另存為 PDF 或 PNG。"
        }
        Key::FigureCouldntRead => "無法讀取「{name}」。",
        Key::TableNotesHint => "a: 表格下方的註解，對應 \\tnote{a}",
        Key::TableCaptionHint => "這個表格呈現的內容。",
        Key::TableLabelHint => return None,
        Key::TableDone => "已插入表格。",
        Key::TableEnvMenu => "環境：{env} ▾",
        Key::TablePreset => "樣式：{name}",
        Key::TablePresetBooktabs => return None,
        Key::TablePresetGrid => "格線",
        Key::TablePresetMinimal => "簡約",
        Key::TablePresetNone => "無",
        Key::TablePasteCsv => "貼上 CSV／Excel",
        Key::TableColumn => "第 {n} 欄：",
        Key::TableAlignFill => "X（填滿）",
        Key::TableAddRow => "+ 列",
        Key::TableAddCol => "+ 欄",
        Key::TableRemoveRow => "− 列",
        Key::TableRemoveCol => "− 欄",
        Key::TableMerge => "合併（\\multicolumn）",
        Key::TableMergeDown => "向下合併（\\multirow）",
        Key::TableUnmerge => "取消合併",
        Key::TableShortRule => "短橫線（\\cmidrule）",
        Key::TableLineAbove => "上框線",
        Key::TableLineBelow => "下框線",
        Key::TableLineBefore => "左框線",
        Key::TableLineAfter => "右框線",
        Key::TableLineBreak => "儲存格內換行（makecell）",
        Key::TableRuleHint => "按一下列或欄之間以切換框線",
        Key::TablePasteHint => "從 Excel、Numbers 或 CSV 檔案複製列，再貼到儲存格中。",
        Key::TableClipped => "表格最多 {rows} 列、{cols} 欄，其餘內容未貼上。",
        Key::TableHeaderRow => "標題列",
        Key::TableEscape => "跳脫特殊字元",
        Key::TableOutputs => "LaTeX／Typst {code}／Markdown 管線表格",
        Key::TableCaptionField => "標題（放在表格上方）",
        Key::TableMultiPage => "跨頁",
        Key::TableRepeatsHeader => "{code} 會重複標題列",
        Key::TableNotes => "表格註解",
        Key::TableInFloat => "放在浮動物件中，附標題與標籤",
        Key::InsertFigureFailed => "無法加入圖片",
        Key::InsertNoBeginDocument => "{name} 沒有 {begin}，請自行加入 {packages}。",
        Key::InsertAddedPackages => "已將 {packages} 加入 {name}。",
        Key::InsertMenu => "插入",
        Key::InsertMenuNeedsFile => "請先開啟檔案再插入",
        Key::InsertMenuFigure => "圖片⋯",
        Key::InsertMenuTable => "表格⋯",
        Key::InsertMenuDiagram => "繪製圖表⋯",
        Key::InsertMenuJyutping => "粵拼⋯",
        Key::InsertSection => "節",
        Key::InsertSubsection => "小節",
        Key::InsertSubsubsection => "子小節",
        Key::InsertItemize => "項目清單",
        Key::InsertEnumerate => "編號清單",
        Key::InsertEquation => "方程式",
        Key::InsertAlgorithm => "演算法",
        Key::InsertCodeListing => "程式碼清單",
        Key::InsertCitation => "引用",
        Key::InsertReference => "交互參照",
        Key::InsertFootnote => "註腳",
        Key::InsertComment => "註解",
        Key::InsertLink => "連結",
        Key::InsertHeading => "標題",
        Key::InsertEmphasis => "強調",
        Key::InsertStrong => "加重強調",
        Key::InsertList => "清單",
        Key::InsertMaths => "數學式",
        Key::InsertBlockMaths => "獨立數學式",
        Key::InsertCodeBlock => "程式碼區塊",
        Key::ReviewTitle => "審閱",
        Key::ReviewCompile => "編譯與版面",
        Key::ReviewReferences => "參考文獻與資源",
        Key::ReviewVerify => "核對引用",
        Key::ReviewPrivacy => "隱私與匿名審查",
        Key::ReviewSubmission => "投稿準備",
        Key::ReviewAccessibility => "無障礙",
        Key::ReviewAi => "AI 審閱",
        Key::ReviewBriefCompile => "（錯誤、過滿的方框、??）",
        Key::ReviewBriefReferencesLatex => "（未定義／未使用、圖片）",
        Key::ReviewBriefReferences => "（引用、標籤、圖片）",
        Key::ReviewBriefVerify => "（Crossref、arXiv、OpenAlex）",
        Key::ReviewBriefPrivacy => "（金鑰、註記、匿名檢查）",
        Key::ReviewBriefSubmission => "（字型、PDF 版本、路徑）",
        Key::ReviewBriefAccessibility => "（標題、語言、PDF/UA）",
        Key::ReviewBriefAi => "（審稿人的角度）",
        Key::ReviewAboutCompile => "讀取建置記錄與 PDF，找出排版與版面問題。",
        Key::ReviewAboutReferences => {
            "只從原始碼檢查引用、交互參照、參考文獻列表與圖片路徑（不需編譯）。"
        }
        Key::ReviewAboutVerify => "在線上查詢每筆參考文獻條目，找出錯誤的資料與撤稿。",
        Key::ReviewAboutPrivacy => "掃描專案中外洩的金鑰、遺留的草稿註記，以及透露作者身分的內容。",
        Key::ReviewAboutSubmission => {
            "投稿單位與 arXiv 會拒收的項目：字型、PDF 版本、可攜的路徑、書籤與標題順序。"
        }
        Key::ReviewAboutAccessibility => {
            "螢幕閱讀器能從 PDF 讀到的內容：標題與語言、沒有文字的頁面，以及含糊的連結。"
        }
        Key::ReviewAboutAi => "由你的主要模型以唯讀方式審稿，檢查邏輯、符號、缺少的引用與清晰度。",
        Key::ReviewTagTexErrors => "TeX 錯誤",
        Key::ReviewTagCompileErrors => "編譯錯誤",
        Key::ReviewTagMargin => "超出邊界的行",
        Key::ReviewTagUnresolved => "未解析的 ??",
        Key::ReviewTagGlyphs => "缺字",
        Key::ReviewTagPageSize => "頁面大小不符",
        Key::ReviewTagEdge => "超出頁緣的文字",
        Key::ReviewTagTypstCites => return None,
        Key::ReviewTagDuplicateLabels => "重複的標籤",
        Key::ReviewTagBibFields => "缺少的 BibTeX 欄位",
        Key::ReviewTagTypstImages => "缺少的 #image 檔案",
        Key::ReviewTagMarkdownCites => "[@key] 引用",
        Key::ReviewTagImages => "缺少的圖片",
        Key::ReviewTagFileLinks => "檔案連結",
        Key::ReviewTagUndefined => "未定義的 \\cite 與 \\ref",
        Key::ReviewTagUnreferenced => "未被引用的圖片",
        Key::ReviewTagCrossref => "Crossref 與 DOI",
        Key::ReviewTagArxiv => "arXiv 與 OpenAlex",
        Key::ReviewTagDetails => "標題、作者與年份",
        Key::ReviewTagRetractions => "撤稿",
        Key::ReviewTagKeys => "外洩的金鑰與 .env 檔案",
        Key::ReviewTagTodo => "TODO 註記",
        Key::ReviewTagMetadata => "作者與 PDF 中繼資料",
        Key::ReviewTagLatexTodo => "\\todo 與 TODO 註記",
        Key::ReviewTagHighlights => "\\hl 螢光標示",
        Key::ReviewTagFonts => "內嵌字型與 Type 3 字型",
        Key::ReviewTagPdfVersion => "PDF 版本",
        Key::ReviewTagCase => "區分大小寫的路徑",
        Key::ReviewTagAbsolute => "絕對路徑",
        Key::ReviewTagBookmarks => "書籤與小於 6pt 的文字",
        Key::ReviewTagHeadings => "標題層級",
        Key::ReviewTagAbstract => "摘要與關鍵字",
        Key::ReviewTagPdfTitle => "PDF 標題與語言",
        Key::ReviewTagNoText => "沒有文字的頁面",
        Key::ReviewTagLinks => "含糊的連結文字",
        Key::ReviewTagPdfTags => "PDF 標記與替代文字",
        Key::ReviewTagLogic => "邏輯與主張",
        Key::ReviewTagNotation => "符號與資料",
        Key::ReviewTagCitationNeeded => "需要引用",
        Key::ReviewTagLines => "對應到行的意見",
        Key::ReviewSaving => "正在儲存⋯",
        Key::ReviewStopped => "已停止。",
        Key::ReviewStoppedBeforePdf => "在 PDF 檢查執行前就已停止。",
        Key::ReviewErrorOne => "{count} 個錯誤",
        Key::ReviewErrorMany => "{count} 個錯誤",
        Key::ReviewWarningOne => "{count} 個警告",
        Key::ReviewWarningMany => "{count} 個警告",
        Key::ReviewNoteOne => "{count} 則附註",
        Key::ReviewNoteMany => "{count} 則附註",
        Key::ReviewMajorCount => "{count} 個重大問題",
        Key::ReviewMinorCount => "{count} 個次要問題",
        Key::ReviewNotChecked => "未檢查",
        Key::ReviewCountRetracted => "{count} 筆已撤稿",
        Key::ReviewCountNotFound => "{count} 筆找不到",
        Key::ReviewCountDiffersOne => "{count} 筆有差異",
        Key::ReviewCountDiffersMany => "{count} 筆有差異",
        Key::ReviewCountNotChecked => "{count} 筆未檢查",
        Key::ReviewCountFound => "{count} 筆已找到",
        Key::ReviewPass => "通過",
        Key::ReviewFailed => "失敗",
        Key::ReviewRunning => "執行中⋯",
        Key::ReviewNotRun => "尚未執行",
        Key::ReviewLookingUp => "正在查詢參考文獻⋯",
        Key::ReviewLookupFailed => "無法查詢參考文獻：{error}",
        Key::ReviewAiStep => "AI 審閱中⋯",
        Key::ReviewAiPart => "AI 審閱中（{part}）⋯",
        Key::ReviewRequestFailed => "請求失敗：{error}",
        Key::ReviewReadingSource => "正在讀取原始碼⋯",
        Key::ReviewReadingPdf => "正在讀取 PDF⋯",
        Key::ReviewCompilingForPdf => "正在為 PDF 檢查進行編譯⋯",
        Key::ReviewCompiling => "正在編譯⋯",
        Key::ReviewCompileStopped => "編譯已停止，因此沒有執行 PDF 檢查。",
        Key::ReviewProjectUnreadable => "無法再次讀取專案。",
        Key::ReviewRetracted => "已撤稿",
        Key::ReviewNotFound => "找不到",
        Key::ReviewDiffers => "有差異",
        Key::ReviewFound => "已找到",
        Key::ReviewSeverityError => "錯誤",
        Key::ReviewSeverityWarning => "警告",
        Key::ReviewSeverityNote => "附註",
        Key::ReviewSeverityMajor => "重大",
        Key::ReviewSeverityMinor => "次要",
        Key::ReviewSeverityNotes => "附註",
        Key::ReviewNoDocument => "沒有可審閱的文件",
        Key::ReviewReset => "重設",
        Key::ReviewStop => "停止",
        Key::ReviewRunAll => "全部執行",
        Key::ReviewRun => "執行",
        Key::ReviewLastRun => "上次執行：{when}",
        Key::ReviewSourceChanged => "原始碼已變更",
        Key::ReviewCopyReport => "複製報告",
        Key::ReviewCopiedReport => "已複製報告",
        Key::ReviewDoubleBlind => {
            "雙盲審查：作者、\\thanks、所屬機構、致謝與 PDF 的 Author 欄位也列入檢查"
        }
        Key::ReviewTagsOption => {
            "標記與替代文字：PDF 需加上標記，每張圖片都要有替代文字（預設關閉，因為標準 LaTeX 範本的每張圖都無法通過）"
        }
        Key::ReviewNeedsModel => "請先在「設定 › 服務供應商」中設定模型。",
        Key::ReviewFixWithAi => "用 AI 修正",
        Key::ReviewSendToAgent => "傳送給代理程式",
        Key::ReviewDismiss => "略過",
        Key::ReviewPage => "第 {page} 頁",
        Key::ReviewScreenReader => "螢幕閱讀器檢視",
        Key::ReviewFixAll => "全部用 AI 修正",
        Key::ReviewNoProblems => "未發現問題",
        Key::ReviewFieldDiffers => "{field}：.bib 中為「{bib}」，紀錄中為「{record}」",
        Key::ReviewRetractionFrom => "{label}，來源：{source}",
        Key::ReviewReadAt => "讀取自 {source}",
        Key::ReviewFoundOne => "1 筆條目與紀錄相符。",
        Key::ReviewFoundMany => "{count} 筆條目與紀錄相符。",
        Key::ReviewNoEntries => "沒有可檢查的條目",
        Key::ReviewNoPoints => "沒有提出任何意見",
        Key::ReviewShowInPdf => "在 PDF 中顯示",
        Key::ReviewLocationNotFound => "找不到位置",
        Key::ReviewReport => "報告",
        Key::ReviewStrengths => "優點",
        Key::ReviewLimits => "本次審閱的限制",
        Key::ReviewReaderEmpty => "這一頁沒有螢幕閱讀器能讀取的文字",
        Key::ReviewReaderIntro => {
            "螢幕閱讀器從 {pdf} 讀到的文字，依讀取順序列出。這裡缺少或順序錯亂的文字，螢幕閱讀器讀到的也一樣。"
        }
        Key::ReviewPrevious => "上一頁",
        Key::ReviewNext => "下一頁",
        Key::ReviewDone => "完成",
        Key::ReviewPageOf => "第 {page} 頁，共 {count} 頁",
        Key::ReviewRestoreOne => "再次顯示 {count} 個已略過的項目",
        Key::ReviewRestoreMany => "再次顯示 {count} 個已略過的項目",
        Key::ReviewEmpty => "請設定主檔案，或開啟 LaTeX、Typst 或 Markdown 文件以進行審閱。",
        // ── end group C ──

        // ── group D: GitHub and Git, Convert, Jyutping, grammar panel, Logs and Tools ──
        Key::ToolsTabLogs => "記錄",
        Key::ToolsTabReview => "審閱",
        Key::ToolsClose => "關閉",
        Key::LogsCompilingWith => "正在使用 {engine} 編譯⋯",
        Key::LogsCompiling => "正在編譯⋯",
        Key::LogsNotCompiled => "尚未編譯",
        Key::LogsErrorsOne => "1 個錯誤",
        Key::LogsErrorsMany => "{count} 個錯誤",
        Key::LogsWarningsOne => "1 個警告",
        Key::LogsWarningsMany => "{count} 個警告",
        Key::LogsFound => "{errors}，{warnings}",
        Key::LogsCompiledWith => "已使用 {engine} 編譯 · {found}",
        Key::LogsStoppedWithErrors => "{engine} 因錯誤而停止 · {found}",
        Key::LogsCompileStopped => "編譯已停止",
        Key::LogsCompileTimedOut => "編譯時間過長，已停止",
        Key::LogsStarting => "正在開始⋯",
        Key::LogsGroupErrors => "錯誤",
        Key::LogsGroupWarnings => "警告",
        Key::LogsGroupBoxes => "過滿與欠滿的方框",
        Key::LogsLabelError => "錯誤",
        Key::LogsLabelWarning => "警告",
        Key::LogsLabelBox => "方框",
        Key::LogsLine => "第 {line} 行",
        Key::LogsFixWithAi => "用 AI 修正",
        Key::LogsFilterAll => "全部 {count}",
        Key::LogsFilterErrors => "錯誤 {count}",
        Key::LogsFilterWarnings => "警告 {count}",
        Key::LogsFilterBoxes => "方框 {count}",
        Key::LogsFixAllWithAi => "全部用 AI 修正",
        Key::LogsOriginal => "原始訊息",
        Key::LogsFullLog => "完整記錄",
        Key::LogsRawEmpty => "編譯後，完整記錄會顯示在這裡。",
        Key::LogsEmptyCompiling => "編譯完成後，錯誤與警告會顯示在這裡。",
        Key::LogsEmptyNever => "編譯後即可在這裡查看錯誤與警告。",
        Key::LogsEmptyClean => "沒有錯誤或警告。",
        Key::LogsEmptyFiltered => "上次編譯沒有這類項目。",
        Key::LogsBiberNeeded => {
            "這份文件的參考文獻使用 biblatex 搭配 Biber。內建的 Tectonic 需要自己的 Biber 才能處理，而 Spectrum 無法自行下載。"
        }
        Key::LogsBiberDownloading => "正在下載 Biber⋯",
        Key::LogsBiberDownload => "下載 Biber 並編譯",
        Key::GrammarTitle => "文法",
        Key::GrammarThisFile => "這個檔案",
        Key::GrammarCheckAgain => "重新檢查",
        Key::GrammarCloseShowPdf => "關閉並顯示 PDF",
        Key::GrammarCheckingLanguageTool => {
            "正在使用 LanguageTool 檢查⋯⋯較長的檔案可能需要一分鐘。"
        }
        Key::GrammarCheckingFile => "正在檢查「{file}」⋯",
        Key::GrammarCancel => "取消",
        Key::GrammarCancelled => "已取消。",
        Key::GrammarUnsupported => {
            "文法檢查適用於 LaTeX、Typst、Markdown 和 .txt 檔案。開啟其中一種檔案即可檢查。"
        }
        Key::GrammarFileChanged => "檢查期間檔案已變更。",
        Key::GrammarNoIssues => "在「{file}」中沒有找到文法問題。",
        Key::GrammarIssuesOne => "1 個問題",
        Key::GrammarIssuesMany => "{count} 個問題",
        Key::GrammarOpenSettings => "開啟設定",
        Key::GrammarDownloadLanguageTool => "下載（約 300 MB）",
        Key::GrammarSuggested => "建議：{fix}，請避開標記手動修改。",
        Key::GrammarIgnore => "忽略",
        Key::GrammarIgnoreRule => "忽略規則",
        Key::GrammarStopFlagging => "在這個專案中不再標示「{rule}」",
        Key::GrammarIncludeStyle => "包含風格建議",
        Key::GrammarStyleSuggestions => "風格建議",
        Key::GrammarSerialComma => "牛津逗號",
        Key::GrammarOxfordFlag => "標示出來",
        Key::GrammarOxfordRequire => "必須使用",
        Key::GrammarOxfordOff => "不檢查",
        Key::GrammarParagraphsOne => "1 個段落",
        Key::GrammarParagraphsMany => "{count} 個段落",
        Key::GrammarNoChecker => "未檢查：{language} 的 {paragraphs}，這個語言沒有文法檢查工具。",
        Key::GrammarNeedsLanguageTool => {
            "{language} 需要 LanguageTool。請在「設定 › 拼字與文法」中開啟。"
        }
        Key::GrammarNotDownloaded => "尚未下載 LanguageTool。",
        Key::GrammarStoppedEarly => "LanguageTool 在完成前就停止了。",
        Key::GrammarLanguageMessage => "{language}：{message}",
        Key::GrammarPartsChecked => "{message}（已檢查 {done}／{parts} 個部分）",
        Key::GrammarCancelledParts => "已取消：已檢查 {done}／{parts} 個部分。",
        Key::GrammarFallback => "LanguageTool 無法檢查 {language}，因此改由 Harper 檢查。",
        Key::GrammarFallbackOff => {
            "LanguageTool 無法檢查 {language}（LanguageTool 已關閉），因此改由 Harper 檢查。"
        }
        Key::GrammarFallbackNotDownloaded => {
            "LanguageTool 無法檢查 {language}（尚未下載 LanguageTool），因此改由 Harper 檢查。"
        }
        Key::GrammarFixRemove => "移除",
        Key::GrammarFixAdd => "加入「{text}」",
        Key::GrammarFixReplace => "「{text}」",
        Key::GrammarDownloadingLanguageTool => "正在下載 LanguageTool",
        Key::GrammarDownloadingWhere => "可在「設定 › 拼字與文法」查看下載進度。",
        Key::GrammarCouldntSave => "無法儲存",
        Key::GrammarKindAgreement => "一致性",
        Key::GrammarKindWordBoundary => "斷詞",
        Key::GrammarKindCapitalisation => "大小寫",
        Key::GrammarKindWordChoice => "用詞",
        Key::GrammarKindClarity => "清晰度",
        Key::GrammarKindFormatting => "格式",
        Key::GrammarKindGrammar => "文法",
        Key::GrammarKindNonstandard => "非標準用法",
        Key::GrammarKindPunctuation => "標點符號",
        Key::GrammarKindReadability => "可讀性",
        Key::GrammarKindRedundancy => "冗詞",
        Key::GrammarKindRegionalWord => "地區用語",
        Key::GrammarKindRepetition => "重複",
        Key::GrammarKindSpelling => "拼字",
        Key::GrammarKindStyle => "風格",
        Key::GrammarKindTypo => "錯字",
        Key::GrammarKindUsage => "用法",
        Key::GrammarKindWordOrder => "詞序",
        Key::ConvertMenuToTypst => "轉換成 Typst 專案⋯",
        Key::ConvertMenuToLatex => "轉換成 LaTeX 專案⋯",
        Key::ConvertCompiles => "可以編譯。",
        Key::ConvertNotCompiling => "目前還無法編譯：{first}。",
        Key::ConvertSeeLogs => "請查看記錄",
        Key::ConvertNoLabels => "沒有標籤",
        Key::ConvertLabelsKept => "保留了 {source} 個標籤中的 {kept} 個",
        Key::ConvertNoReferences => "沒有交互參照",
        Key::ConvertReferencesKept => "保留了 {source} 個交互參照中的 {kept} 個",
        Key::ConvertNoCitations => "沒有引用",
        Key::ConvertCitationsKept => "保留了 {source} 個引用中的 {kept} 個",
        Key::ConvertEquationsOne => "1 個編號方程式",
        Key::ConvertEquationsMany => "{count} 個編號方程式",
        Key::ConvertEquationsAfter => "{equations}，轉換後為 {after}",
        Key::ConvertUnknown => "未知",
        Key::ConvertNoFloats => "沒有浮動物件",
        Key::ConvertListSeparator => "、",
        Key::ConvertFloatsBeforeAfter => "{kinds}：轉換前 {before}，轉換後 {after}",
        Key::ConvertFigureOne => "1 張圖",
        Key::ConvertFigureMany => "{count} 張圖",
        Key::ConvertFigures => "圖",
        Key::ConvertSubfigureOne => "1 張子圖",
        Key::ConvertSubfigureMany => "{count} 張子圖",
        Key::ConvertSubfigures => "子圖",
        Key::ConvertTableOne => "1 個表格",
        Key::ConvertTableMany => "{count} 個表格",
        Key::ConvertTables => "表格",
        Key::ConvertListingOne => "1 個程式碼清單",
        Key::ConvertListingMany => "{count} 個程式碼清單",
        Key::ConvertListings => "程式碼清單",
        Key::ConvertAlgorithmOne => "1 個演算法",
        Key::ConvertAlgorithmMany => "{count} 個演算法",
        Key::ConvertAlgorithms => "演算法",
        Key::ConvertTheoremOne => "1 個定理",
        Key::ConvertTheoremMany => "{count} 個定理",
        Key::ConvertTheorems => "定理",
        Key::ConvertWords => "保留了 {percent}% 的文字",
        Key::ConvertWordsLost => "缺少的文字：{words}",
        Key::ConvertFoldersUnknown => "尚未取得 Spectrum 的資料夾位置。",
        Key::ConvertNoEngines => "Spectrum 無法讀取編譯引擎清單。",
        Key::ConvertMadeToast => "已建立「{name}」。",
        Key::ConvertEditsNotKept => "AI 的修改未保留：這些修改需在轉換視窗中審閱，而視窗已關閉。",
        Key::ConvertCouldntMake => "無法建立 {target} 專案",
        Key::ConvertMadeTitle => "已建立「{name}」",
        Key::ConvertDoneAll => {
            "原始內容已全部轉換。新專案中的 conversion/notes.md 列出了保留為 PDF 的圖片，以及以近似方式轉換的部分。"
        }
        Key::ConvertDoneSome => {
            "部分原始內容未能轉換。新專案中的 conversion/notes.md 列出了保留為 PDF 的圖片，以及以近似方式轉換的部分。"
        }
        Key::ConvertFlaggedOne => "1 個",
        Key::ConvertFlaggedMany => "{count} 個",
        Key::ConvertTidied => "AI 模型整理了 {done} 個標記的部分（共 {parts}）。",
        Key::ConvertTidiedSomeKept => {
            "AI 模型整理了 {done} 個標記的部分（共 {parts}）；{kept} 個維持轉換結果，並加上 TODO 註解。"
        }
        Key::ConvertTidiedSomeLeft => {
            "AI 模型整理了 {done} 個標記的部分（共 {parts}），另有 {left} 個留待下次處理。"
        }
        Key::ConvertTidiedKeptAndLeft => {
            "AI 模型整理了 {done} 個標記的部分（共 {parts}）；{kept} 個維持轉換結果，並加上 TODO 註解，另有 {left} 個留待下次處理。"
        }
        Key::ConvertTidyStopped => "{line}（已停止：{error}）",
        Key::ConvertTidyReview => "{line}（保留前請先審閱這些修改。）",
        Key::ConvertClose => "關閉",
        Key::ConvertReviewEdits => "審閱 AI 的修改⋯",
        Key::ConvertOpenNew => "開啟新專案",
        Key::ConvertAskTitle => "要轉換成 {target} 專案嗎？",
        Key::ConvertIntro => {
            "Spectrum 會從這份 {source} 建立新的 {target} 專案，這個專案保持不變。圖片會編譯成 PDF，並保留原始碼在旁；新專案中的 conversion/notes.md 會列出需要檢查的地方。"
        }
        Key::ConvertIntroLatex => {
            "Spectrum 會從這份 {source} 建立新的 {target} 專案，這個專案保持不變。圖片會編譯成 PDF，並保留原始碼在旁；新專案中的 conversion/notes.md 會列出需要檢查的地方。產生的 LaTeX 會用你的 LaTeX 編譯引擎編譯來檢查。"
        }
        Key::ConvertCancel => "取消",
        Key::ConvertConverting => "正在轉換⋯",
        Key::ConvertGo => "轉換",
        Key::ConvertDownloadPandoc => "在設定中下載 pandoc⋯",
        Key::ConvertStepReading => "讀取中",
        Key::ConvertStepConverting => "轉換中",
        Key::ConvertStepChecking => "檢查中",
        Key::ConvertStepPictures => "圖片（{done}／{count}）",
        Key::ConvertStepTidying => "整理中（{done}／{count} 個區塊）",
        Key::ConvertExperimental => "實驗性",
        Key::ConvertTidySwitch => "用 AI 模型整理標記的部分",
        Key::ConvertTidyHelp => {
            "你的快速模型（設定 › 模型）會逐一改寫規則只能近似轉換的部分（例如標題頁、履歷頁首、表格），Spectrum 會確認每個回答都保留文字、標籤、參照與數學式，而且仍能編譯，才會採用。之後由你審閱這些修改。"
        }
        Key::ConvertChangedSince => "「{file}」在轉換後已變更",
        Key::ConvertEditLeftOut => "已略過這項修改，你的內容不會被覆寫。",
        Key::ConvertCouldntWrite => "無法寫入「{file}」",
        Key::ConvertAccept => "接受",
        Key::ConvertReject => "拒絕",
        Key::ConvertReviewHelp => {
            "這些修改都還沒寫入新專案：你接受的修改會寫入，拒絕的部分則維持轉換結果。"
        }
        Key::ConvertRejectAll => "全部拒絕",
        Key::ConvertAcceptAll => "全部接受",
        Key::ConvertDone => "完成",
        Key::ConvertReviewTitle => "審閱 AI 的修改",
        Key::JyutpingTitle => "粵拼",
        Key::JyutpingModeOff => "關閉",
        Key::JyutpingModeAuto => "編譯時套用",
        Key::JyutpingModeManual => "寫入 .tex 檔",
        Key::JyutpingOffHelp => "Spectrum 不會為這個專案加上粵拼。",
        Key::JyutpingAutoHelp => {
            "Spectrum 每次編譯時都會為中文文字加上粵拼，你的 .tex 檔不會改變。"
        }
        Key::JyutpingUpdatePreamble => "更新導言區",
        Key::JyutpingAddPreamble => "加入導言區",
        Key::JyutpingRemovePreamble => "從導言區移除",
        Key::JyutpingWrapScope => "以 scope 環境包住選取內容",
        Key::JyutpingWrapStar => "以 \\xjyutping* 包住選取內容",
        Key::JyutpingInsertScope => "在游標處插入 scope 環境",
        Key::JyutpingManualHelp => {
            "套件會以這些選項和字型加入導言區。請把中文文字放在 jyutpingscope 或 \\xjyutping*{…} 中。"
        }
        Key::JyutpingFontTraditional => "繁體",
        Key::JyutpingFontSimplified => "簡體",
        Key::JyutpingOtherFont => "這台電腦上安裝的其他字型⋯",
        Key::JyutpingFontsFailed => "無法列出字型",
        Key::JyutpingLoading => "正在載入⋯",
        Key::JyutpingChineseFont => "中文字型",
        Key::JyutpingFontHelp => {
            "Spectrum 的字型皆為開放原始碼，會自動載入。文件需要時會自動開啟 CJK 支援。"
        }
        Key::JyutpingCompiling => "正在編譯⋯",
        Key::JyutpingPreviewEmpty => "這行文字會連同粵拼顯示在這裡。",
        Key::JyutpingPreview => "預覽",
        Key::JyutpingPreviewFailed => "無法編譯預覽：{why}",
        Key::JyutpingPreviewDidntCompile => "預覽未能編譯。",
        Key::JyutpingSize => "大小",
        Key::JyutpingSizeHelp => "粵拼相對於正文的大小。",
        Key::JyutpingHeight => "高度",
        Key::JyutpingHeightHelp => "粵拼在字上方的高度。",
        Key::JyutpingSpacing => "間距",
        Key::JyutpingSpacingHelp => "字與字之間的距離。可伸縮的部分讓各行能左右對齊。",
        Key::JyutpingFont => "粵拼字型",
        Key::JyutpingFontOptionHelp => "粵拼使用的字型。",
        Key::JyutpingFontPlaceholder => "字型名稱，例如 Songti TC",
        Key::JyutpingFormat => "格式",
        Key::JyutpingFormatHelp => "額外的格式設定，例如 \\color{gray}。",
        Key::JyutpingGuessed => "推測的讀音",
        Key::JyutpingGuessedHelp => "推測讀音的格式，方便校對。",
        Key::JyutpingOptions => "選項",
        Key::JyutpingCellWidth => "格寬",
        Key::JyutpingAuto => "自動",
        Key::JyutpingNatural => "自然",
        Key::JyutpingFixed => "固定",
        Key::JyutpingCellWidthHelp => {
            "「自動」依區塊中最長的粵拼決定寬度，「自然」讓每格依需要調整寬度，「固定」則排成格線。"
        }
        Key::JyutpingScript => "字體",
        Key::JyutpingScriptSimplified => "簡體",
        Key::JyutpingScriptTraditional => "繁體",
        Key::JyutpingScriptHelp => "「自動」會逐段判斷。全文使用簡體字的文件適合選「簡體」。",
        Key::JyutpingLazy => "懶音",
        Key::JyutpingOff => "關閉",
        Key::JyutpingOn => "開啟",
        Key::JyutpingAll => "全部",
        Key::JyutpingLazyHelp => {
            "「開啟」會把 n- 讀成 l-，並省略 ng-（你 lei5，我 o5）。「全部」另外會把 -ng 讀成 -n，-k 讀成 -t。"
        }
        Key::JyutpingAlignment => "對齊",
        Key::JyutpingJustify => "左右對齊",
        Key::JyutpingLeft => "靠左",
        Key::JyutpingCentre => "置中",
        Key::JyutpingRight => "靠右",
        Key::JyutpingAlignmentHelp => "scope 環境中各行的排列方式。",
        Key::JyutpingFancy => "聲調圖示",
        Key::JyutpingFancyHelp => "以音高筆畫畫出聲調，與 Visual Jyutping 相同。",
        Key::JyutpingLineBreaks => "保留換行",
        Key::JyutpingLineBreaksHelp => "保留原文的分行，適用於詩詞和歌詞。",
        Key::JyutpingDebug => "除錯",
        Key::JyutpingDebugHelp => "記錄每段文字是如何判讀的。",
        Key::JyutpingInfo => "xjyutping {version}，{source}。{engine}。",
        Key::JyutpingFromFolder => "來自你的資料夾",
        Key::JyutpingBuiltIn => "內建",
        Key::JyutpingPackageMissing => "找不到 xjyutping 套件：{error}",
        Key::JyutpingCopyMissing => "找不到 Spectrum 內建的 xjyutping。",
        Key::JyutpingReset => "重設為預設值",
        Key::JyutpingDone => "完成",
        Key::JyutpingNoDocument => "沒有可加上粵拼的文件",
        Key::JyutpingCouldntChangePreamble => "無法修改導言區",
        Key::JyutpingEngineError => {
            "粵拼（xjyutping）需要 TeX 發行版中的 XeLaTeX 或 LuaLaTeX，內建 Tectonic 的 LaTeX 版本太舊。請安裝 MacTeX、TeX Live 或 MiKTeX，或在「設定 › 編譯引擎 › LaTeX」中選擇其資料夾。"
        }
        Key::GitFilesOne => "1 個檔案",
        Key::GitFilesMany => "{count} 個檔案",
        Key::GitConflictsOne => "1 個衝突",
        Key::GitConflictsMany => "{count} 個衝突",
        Key::GitCommitsOne => "1 個提交",
        Key::GitCommitsMany => "{count} 個提交",
        Key::GitLinesOne => "1 行",
        Key::GitLinesMany => "{count} 行",
        Key::GitUpToDate => "已與 GitHub 同步，沒有新內容。",
        Key::GitFromGitHub => "從 GitHub 取得 {files}。",
        Key::GitFromGitHubOneCopy => "從 GitHub 取得 {files}，並在你的檔案旁留下 1 個衝突副本。",
        Key::GitFromGitHubCopies => {
            "從 GitHub 取得 {files}，並在你的檔案旁留下 {count} 個衝突副本。"
        }
        Key::GitSyncedLead => "已同步「{name}」。{summary}",
        Key::GitLinkedLead => "已連結「{name}」。{summary}",
        Key::GitToBackUp => "待備份：{commits}",
        Key::GitToPull => "待拉取：{commits}",
        Key::GitLinkTitle => "要將「{name}」與 GitHub 連結嗎？",
        Key::GitLinkBody => {
            "將從 GitHub 取得 {files}，{conflicts}。在兩台電腦上都有變更的檔案會保留這台電腦的版本，GitHub 的版本則放在旁邊。會先儲存檢查點。"
        }
        Key::GitLink => "連結",
        Key::GitDeleteFilesTitle => "確定要刪除 {files}？",
        Key::GitDeleteFilesBody => {
            "這些檔案已從 GitHub 上的專案中移除，一次刪除的數量比平常多。會先儲存檢查點，之後可在「工具 › 版本」中復原。"
        }
        Key::GitDelete => "刪除",
        Key::GitPersonalBackedUp => "聊天、待辦事項、筆記和研究也會備份到 GitHub。",
        Key::GitBackedUp => "已將「{name}」備份到 GitHub。",
        Key::GitBackedUpLeavingOut => "已備份「{name}」，但略過了 {left}。",
        Key::GitInitialised => "這個專案現在是 Git 存放庫了。",
        Key::GitInSyncFolder => "這個專案位於同步軟體的資料夾中。",
        Key::GitInSyncApp => "這個專案位於 {app} 中，而同步軟體會損壞 Git 存放庫。",
        Key::GitMoveTitle => "要將這個專案移到這台電腦嗎？",
        Key::GitMoveBody => {
            "{why} Spectrum 會將它拷貝到你的專案資料夾，之後在那裡處理。同步軟體資料夾中的那份會保持原樣。"
        }
        Key::GitMoveButton => "移到這台電腦",
        Key::GitMoved => "已將「{name}」移到這台電腦，之後 Spectrum 會從那裡開啟。",
        Key::GitCouldntMove => "無法移動專案：{error}",
        Key::GitBackUpTitle => "要將「{name}」備份到 GitHub 嗎？",
        Key::GitBackUpBody => {
            "Spectrum 會在你的 GitHub 上為它建立私人存放庫，並從此保持更新，讓你的其他電腦也能取得。"
        }
        Key::GitBackUp => "備份",
        Key::GitSettingsButton => "設定 › GitHub⋯",
        Key::GitRefusal => "Spectrum 不會變動這個存放庫",
        Key::GitInApp => "位於 {app}",
        Key::GitSyncAppWarning => {
            "同步軟體會損壞 Git 存放庫，所以 Spectrum 不會從 {app} 將這個專案備份到 GitHub。請先將它移到這台電腦：Spectrum 會把它拷貝到你的專案資料夾，{app} 中的那份則保持原樣。"
        }
        Key::GitMoveHere => "移到這台電腦⋯",
        Key::GitNotBackedUpSince => "尚未備份（上次備份：{when}）",
        Key::GitNotBackedUpYet => "尚未備份",
        Key::GitKeepOnGitHub => "將這個專案保存在 GitHub",
        Key::GitSignInFirst => "專案會透過 GitHub 在你的電腦之間傳遞。請先登入 GitHub。",
        Key::GitPanelUpToDate => "已與 GitHub 同步",
        Key::GitNotOnGitHub => "不在 GitHub 上：{left}",
        Key::GitLastChange => "{detail} · GitHub 上次變更：{when}",
        Key::GitSync => "同步",
        Key::GitPull => "拉取",
        Key::GitBackUpEllipsis => "備份⋯",
        Key::GitOpenOnGitHub => "在 GitHub 上開啟",
        Key::GitShared => "共用存放庫",
        Key::GitSharedBody => {
            "{name} 是公開的或有其他協作者，所以這個專案的聊天、待辦事項、PDF 筆記和研究工作階段只會留在你的電腦上。也要將它們備份到那裡嗎？"
        }
        Key::GitBackThemUp => "備份它們",
        Key::GitLeaveThemOut => "不要備份",
        Key::GitLinkBodyPanel => {
            "這個專案已從你的另一台電腦放上 GitHub，名稱為 {name}。連結後即可合併兩者：Spectrum 會先顯示將從 GitHub 取得的內容，再寫入任何檔案。"
        }
        Key::GitLinkEllipsis => "連結⋯",
        Key::GitCopyOf => "這是 GitHub 上 {repo} 專案的副本。",
        Key::GitBackUpToGitHub => "備份到 GitHub",
        Key::GitInitialiseOnly => "僅初始化",
        Key::GitCreateBody => {
            "{copy}Spectrum 會在你的 GitHub 上為這個專案建立私人存放庫並保持更新：開啟專案時拉取，停止輸入一分鐘後備份。"
        }
        Key::GitOrLocal => "或只在這台電腦上建立 Git 存放庫：",
        Key::GitInitialise => "初始化",
        Key::GitSyncing => "正在同步⋯",
        Key::GitPulling => "正在拉取⋯",
        Key::GitBackingUp => "正在備份⋯",
        Key::GitLinking => "正在連結⋯",
        Key::GitMoving => "正在移動⋯",
        Key::GitWorking => "正在處理⋯",
        Key::GitChecking => "正在檢查 GitHub⋯",
        Key::GitCheckAgain => "重新檢查",
        Key::GitReading => "正在讀取存放庫⋯",
        Key::GitWhatGoes => {
            "GitHub 會收到原始檔、圖片和 .bib，以及專案的設定、聊天、待辦事項、PDF 筆記和研究。檢查點、編譯出的 PDF、TeX 的建置檔、看起來像金鑰的檔案以及超過 100 MB 的檔案會留在這台電腦上。"
        }
        Key::GitConflictCopyOf => "「{file}」的衝突副本",
        Key::GitConflictCopyOfMore => "「{file}」的衝突副本（另有 {count} 個）",
        Key::GitCouldntUseCopy => "無法使用這份副本",
        Key::GitCouldntCheck => "無法檢查 GitHub，因此這可能不是最新版本。",
        Key::GitUseCopyTitle => "要使用「{name}」嗎？",
        Key::GitUseCopyBody => "它會取代「{file}」，副本隨即移除。會先儲存檢查點，所以可以復原。",
        Key::GitUseCopy => "使用這份副本",
        Key::GitCopyUsed => "「{name}」現在是副本的內容",
        Key::GitMovedToBin => "已將「{name}」移到垃圾桶。",
        Key::GitMovedToRecycleBin => "已將「{name}」移到資源回收筒。",
        Key::GitDeleteCopyTitle => "要刪除「{name}」嗎？",
        Key::GitBinFailed => "無法移到垃圾桶（{why}）。刪除後無法復原。",
        Key::GitRecycleBinFailed => "無法移到資源回收筒（{why}）。刪除後無法復原。",
        Key::GitCouldntDeleteCopy => "無法刪除副本：{error}",
        Key::GitCompare => "比較",
        Key::GitDeleteCopy => "刪除副本",
        Key::GitCompiling => "「{name}」正在編譯，請在完成後再試一次。",
        Key::GitLabelPlaceholder => "例如：已寄給指導教授",
        Key::GitLinesSame => "相同的 {lines}",
        Key::GitSameText => "副本與原始檔案的內容相同。",
        Key::GitLabelHelp => "你可以為這次備份加上標籤。",
        Key::GitCancel => "取消",
        Key::GitClose => "關閉",
        Key::GitCompareTitle => "「{file}」與其衝突副本",
        // ── end group D ──
        Key::JyutpingFontNotFound => "找不到字型",
        Key::JyutpingMissingCharacters => {
            "這個中文字型沒有 {characters}，預覽中不會顯示。請改用其他字型。"
        }
    })
}
