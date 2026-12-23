//! 繁體中文（台灣）: `None` shows en-AU's words. Terms and style: GLOSSARY.md.

use super::Key;

// `None`: a key not translated here (a name, a symbol or code), shown in en-AU's words
#[allow(
    clippy::match_same_arms,
    clippy::too_many_lines,
    clippy::unnecessary_wraps
)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    Some(match key {
        Key::CompiledPreview => "編譯預覽",
        Key::PreviewEmpty => "編譯後的圖表會顯示在這裡。",
        Key::Grid => "格線",
        Key::StudioCircuits => "電路",
        Key::StudioStructures => "結構與力學",
        Key::StudioMaths => "數學與幾何",
        Key::StudioPlots => "繪圖與資料",
        Key::StudioGraphs => "圖形與流程",
        Key::NotSaved => "未儲存",
        Key::Saving => "正在儲存⋯",
        Key::Saved => "已儲存",
        Key::Draw => "繪製",
        Key::Code => "程式碼",
        Key::Undo => "復原",
        Key::Redo => "重做",
        Key::Style => "樣式",
        Key::CompileNow => "▶ 編譯",
        Key::CompileTip => "立即編譯預覽",
        Key::Save => "儲存",
        Key::Insert => "插入",
        Key::MoreActions => "更多圖表動作",
        Key::Compile => "編譯",
        Key::ImportTable => "匯入表格⋯",
        Key::Copy => "複製",
        Key::Paste => "貼上",
        Key::Duplicate => "製作副本",
        Key::DeleteSelection => "刪除所選項目",
        Key::ExportPdf => "匯出為 PDF⋯",
        Key::ExportPng => "匯出為 PNG 影像⋯",
        Key::ComposerSettings => "圖表編輯器設定⋯",
        Key::NewDiagram => "新增圖表⋯",
        Key::DeleteDiagram => "刪除這個圖表⋯",
        Key::DeletedOutside => "「{name}」已在圖表編輯器以外被刪除。",
        Key::SaveAgain => "重新儲存",
        Key::ChangedOutside => "「{name}」已在圖表編輯器以外被修改。",
        Key::KeepThisVersion => "保留這個版本",
        Key::OpenChanged => "開啟修改後的檔案",
        Key::Redraw => "從畫布重新繪製（取代你的編輯）",
        Key::Paused => "畫布正在等待程式碼：{message}",
        Key::PausedAtLine => "畫布正在等待程式碼：{message}（第 {line} 行）",
        Key::EditedByHand => "已手動編輯：畫布會跟著程式碼。",
        Key::EditedOneRawLine => "已手動編輯：另有 1 行原始程式碼原樣保留。",
        Key::EditedRawLines => "已手動編輯：另有 {n} 行原始程式碼原樣保留。",
        Key::KeepAsCode => "保留為程式碼",
        Key::MermaidAsText => "Mermaid 圖表以文字撰寫，並轉譯到預覽。",
        Key::StudioPartial => {
            "{studio} 還無法繪製這個繪圖的所有內容，所以會以程式碼開啟。繪圖會原樣保留。"
        }
        Key::StudioMissing => {
            "這個版本還沒有 {studio}，所以這個繪圖會以程式碼開啟。繪圖會原樣保留。"
        }
        Key::NoDrawing => "這個檔案沒有 Spectrum 能開啟的繪圖，所以會以程式碼開啟。",
        Key::GridMajorDots => "圓點，每隔幾格一個大圓點",
        Key::GridMajorLines => "圓點，每隔幾格一條線",
        Key::GridLines => "實線格線",
        Key::GridDots => "只有圓點",
        Key::Minimap => "小地圖",
        Key::DarkCanvas => "深色畫布",
        Key::ZoomOut => "縮小",
        Key::ZoomIn => "放大",
        Key::Fit => "全覽",
        Key::FitHint => "縮放至符合視窗",
        Key::CouldntOpen => "無法開啟 {rel}",
        Key::DrawNewDiagram => "繪製新圖表",
        Key::CodeReadsBack => "程式碼能讀回後，畫布就會再次接受修改。",
        Key::SymbolSetsButton => "符號集⋯",
        Key::SymbolSetsFold => "符號集",
        Key::Delete => "刪除",
        Key::FieldLabel => "{label}：",
        Key::DrawingStyle => "繪圖樣式",
        Key::SelectedHeading => "已選取：{name}",
        Key::NothingSelected => "未選取任何項目",
        Key::ClickAPartHere => "按一下零件即可修改。",
        Key::ClickAPart => "按一下零件即可修改，或從左側選一個零件，再按一下畫布放置。",
        Key::RawLinePreserved => "有 1 行保留為程式碼，畫布上不會顯示。",
        Key::RawLinesPreserved => "有 {n} 行保留為程式碼，畫布上不會顯示。",
        Key::Output => "輸出：{output}",
        Key::FindAPart => "尋找零件⋯",
        Key::LiveTypst => "即時，透過 Typst",
        Key::LiveMermaid => "即時，透過 Mermaid",
        Key::LiveTex => "即時，透過你文件的 TeX",
        Key::Hint => "（{hint}）",
        Key::HideLog => "隱藏記錄 ▴",
        Key::ShowLog => "顯示記錄 ▾",
        Key::NoPdf => "沒有產生 PDF。",
        Key::ErrorLine => "第 {line} 行",
        Key::Compiling => "正在編譯⋯",
        Key::CouldntCompile => "無法編譯",
        Key::CompiledWithError => "編譯完成，有 1 個錯誤",
        Key::CompiledWithErrors => "編譯完成，有 {n} 個錯誤",
        Key::SourceChanged => "原始碼已變更",
        Key::SymbolsNeedTex => "符號需要 TeX，但這裡沒有可用的 TeX。",
        Key::NoPage => "預覽沒有頁面。",
        Key::DrewNothing => "預覽沒有繪製任何內容。",
        Key::PreviewNotDrawn => "無法繪製預覽。",
        Key::PageNotDrawn => "無法繪製頁面。",
        Key::NoSymbolsPdf => "TeX 沒有產生符號的 PDF。",
        Key::CouldntOpenComposer => "無法打開圖表編輯器",
        Key::SymbolsNeedPdfLatex => {
            "符號需要 pdfLaTeX，但尚未安裝。請安裝 {tex} 或 TeX Live，或在「設定」›「引擎」›「LaTeX」選擇它的資料夾。"
        }
        Key::SymbolsNotWritten => "無法寫入符號：{why}",
        Key::SymbolsTooLong => "繪製符號的時間太久，因此已停止。",
        Key::SymbolsStopped => "已停止繪製符號。",
        Key::EngineNoSymbolsPdf => "{engine} 沒有產生符號的 PDF。",
        Key::NoEnginesFound => "Spectrum 找不到引擎。",
        Key::TexCouldntRun => "TeX 無法執行：{why}",
        Key::SymbolsPdfUnreadable => "無法讀取符號的 PDF。{error}",
        Key::NoLongerInProject => "它已經不在專案中了。",
        Key::NotUtf8 => "這不是 Spectrum 能讀取的文字（不是 UTF-8）。",
        Key::ListAnd => "{rest} 和 {last}",
        Key::ListComma => "、",
        Key::EmptiedFolder => "，以及已經沒有其他內容的 {folder}/ 資料夾",
        Key::DeleteMoves => "這會將 {files}{folder} 移到 {bin}。",
        Key::StillIncludedOne => "{users} 仍然引入這個圖表，在移除那一行之前都無法編譯。",
        Key::StillIncludedMany => "{users} 仍然引入這個圖表，在移除那一行之前都無法編譯。",
        Key::Bin => "垃圾桶",
        Key::RecycleBin => "資源回收筒",
        Key::CouldntSave => "無法儲存 {name}",
        Key::ClosingLosesChanges => "{reason}\n\n如果現在關閉視窗，上次儲存之後的變更將會遺失。",
        Key::CloseWithoutSaving => "關閉而不儲存",
        Key::SaveMermaidFirst => "轉譯前請先儲存目前的 Mermaid 原始碼。",
        Key::MermaidChangedOnDisk => "磁碟上的 Mermaid 原始碼已變更。請重新載入後再轉譯一次。",
        Key::CouldntWriteMermaid => "無法寫入 Mermaid 圖片",
        Key::CompileBeforeExport => "匯出前請先成功編譯目前的圖表。",
        Key::Exported => "已匯出 {name}。",
        Key::CouldntExport => "無法匯出 {name}",
        Key::DeleteQuestion => "要刪除「{name}」嗎？",
        Key::Deleted => "已刪除 {name}。",
        Key::CouldntDelete => "無法刪除 {name}",
        Key::WaitMermaid => "請等待 Mermaid 預覽完成。",
        Key::MermaidCouldntRender => "Mermaid 無法轉譯這個圖表。",
        Key::SaveAndWaitMermaid => "請儲存目前的 Mermaid 原始碼，並等待預覽完成。",
        Key::RenderBeforeInserting => "插入前請先轉譯目前的 Mermaid 圖表。",
        Key::RenderBeforeExporting => "匯出前請先轉譯目前的 Mermaid 圖表。",
        Key::FigureReady => "圖片已在「插入圖片」中準備好。",
        Key::NoCaption => "沒有標題",
        Key::ColumnN => "第 {n} 欄",
        Key::NotAColour => "這不是顏色。請輸入 #1f4e9c、red 之類的名稱，或 blue!15 之類的混色。",
        Key::AnyColour => "任何顏色",
        Key::NoColumn => "無",
        Key::DataFileGone => "專案中沒有 {file}，因此沒有畫在這裡",
        Key::DataFileTooBig => "{file} 太大，無法畫在這裡。請看預覽。",
        Key::NoDataFiles => "專案中沒有 .csv、.tsv、.dat 或 .txt 檔案。",
        Key::NoColumns => {
            "找不到欄位。.csv 以逗號或分號分隔讀取，.tsv 以定位字元分隔，其他檔案以空格分隔。"
        }
        Key::ChooseTable => "請先選擇一個表格。",
        Key::PlotWaitsForCode => "這個繪圖在程式碼讀回之前無法修改。",
        Key::PlotHandLines => {
            "這個繪圖保留了手寫的程式碼行。匯入前請先執行「從畫布重新繪製」，否則這些行會遺失。"
        }
        Key::ChooseSeries => "請至少選擇一個資料數列欄。",
        Key::PlotNoChangesHere => "這個繪圖無法在這裡修改。",
        Key::PlotDataUnreadable => "無法讀取這個繪圖的資料：{error}",
        Key::PlotDataUnwritable => "無法寫入這個繪圖的資料：{error}",
        Key::ImportDidntReadBack => "匯入表格的程式碼無法讀回畫布。",
        Key::PlotClosed => "這個繪圖已經關閉。",
        Key::ImportATable => "匯入表格",
        Key::LookingForTables => "正在尋找表格⋯",
        Key::NoTables => "專案的文件中沒有表格。",
        Key::TablesListed => "專案中 TeX、Typst、Markdown、CSV 和 TSV 檔案裡的表格會列在這裡。",
        Key::EachBecomesSeries => {
            "每一欄都會成為一個資料數列，可以像其他數列一樣修改。由文字組成的 x 欄會畫在 1、2、3 的位置，並以這些文字作為刻度；只有一個數列時會畫成長條。之後表格的變更不會同步到繪圖。"
        }
        Key::HandLinesFirst => {
            "這個繪圖保留了手寫的程式碼行：請先執行「從畫布重新繪製」，否則匯入會遺失這些行。"
        }
        Key::OpenTag => "已開啟",
        Key::OneRow => "1 列",
        Key::Rows => "{n} 列",
        Key::OneColumn => "1 欄",
        Key::Columns => "{n} 欄",
        Key::MoreRows => "還有 {n} 列",
        Key::FirstRowNames => "第一列是欄名",
        Key::XFrom => "x 取自",
        Key::SeriesForEach => "為以下每一欄建立數列",
        Key::XWords => "x：文字",
        Key::XNumbers => "x：數字",
        Key::PlottedAtTicks => "畫在 1、2、3 的位置，並以文字作為刻度；只有一個數列時畫成長條。",
        Key::EachRowAtX => "每一列都畫在同列的 x 值上。",
        Key::Cancel => "取消",
        Key::Import => "匯入",
        Key::TikzOnly => "僅 TikZ",
        Key::LibraryLoads => "{name} 程式庫",
        Key::TheLibrary => "{name} 程式庫",
        Key::ClashStanli => "載入 stanli 時，彈簧會畫錯。",
        Key::ClashKinematikz => "kinematikz 會改變 circuitikz 的接地符號。",
        Key::ClashIec => {
            "circuits.ee.IEC 程式庫會改變 circuitikz 的零件。請在 circuitikz 之前載入它，或將圖片以影像插入。"
        }
        Key::ClashQuantikz => "quantikz 會改變所有 tikz-cd 圖表的樣式，包括這一個。",
        Key::ClashChronology => {
            "chronology 和 siunitx 無法同時載入。請寫不含單位的數值，或將圖片以影像插入。"
        }
        Key::ClashPhysics => {
            "physics 有自己的 \\qty，所以插入時會改用 siunitx 的 \\SI 寫入圖片中的數值。"
        }
        Key::SetInUse => "這個繪圖正在使用",
        Key::CheckingPreamble => "正在檢查你的導言區⋯",
        Key::ClashesWith => "與導言區中的 {with} 衝突",
        Key::SetReady => "就緒",
        Key::SymbolsNotDrawn => "部分符號在此只顯示為虛線框。{why}",
        Key::TryAgain => "再試一次",
        Key::TexMissedSymbol => "TeX 沒有繪製所有要求的符號。",
        Key::NeedsDocumentLines => {
            "檔案需要將 \\begin{document} 與 \\end{document} 各自放在單獨一行。"
        }
        Key::NotThisStudio => "這個繪圖無法在這裡讀取。",
    })
}
