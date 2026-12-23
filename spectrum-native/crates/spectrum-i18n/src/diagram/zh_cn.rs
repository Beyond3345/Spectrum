//! 简体中文: `None` shows en-AU's words. Terms and style: GLOSSARY.md.

use super::Key;

// `None`: a key not translated here (a name, a symbol or code), shown in en-AU's words
#[allow(
    clippy::match_same_arms,
    clippy::too_many_lines,
    clippy::unnecessary_wraps
)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    Some(match key {
        Key::CompiledPreview => "编译预览",
        Key::PreviewEmpty => "编译后的图表会显示在这里。",
        Key::Grid => "网格线",
        Key::StudioCircuits => "电路",
        Key::StudioStructures => "结构与力学",
        Key::StudioMaths => "数学与几何",
        Key::StudioPlots => "绘图与数据",
        Key::StudioGraphs => "图形与流程",
        Key::NotSaved => "未保存",
        Key::Saving => "正在保存…",
        Key::Saved => "已保存",
        Key::Draw => "绘制",
        Key::Code => "代码",
        Key::Undo => "撤销",
        Key::Redo => "重做",
        Key::Style => "样式",
        Key::CompileNow => "▶ 编译",
        Key::CompileTip => "立即编译预览",
        Key::Save => "保存",
        Key::Insert => "插入",
        Key::MoreActions => "更多图表操作",
        Key::Compile => "编译",
        Key::ImportTable => "导入表格…",
        Key::Copy => "复制",
        Key::Paste => "粘贴",
        Key::Duplicate => "制作副本",
        Key::DeleteSelection => "删除所选项目",
        Key::ExportPdf => "导出为 PDF…",
        Key::ExportPng => "导出为 PNG 图像…",
        Key::ComposerSettings => "图表编辑器设置…",
        Key::NewDiagram => "新建图表…",
        Key::DeleteDiagram => "删除这个图表…",
        Key::DeletedOutside => "“{name}”已在图表编辑器以外被删除。",
        Key::SaveAgain => "重新保存",
        Key::ChangedOutside => "“{name}”已在图表编辑器以外被修改。",
        Key::KeepThisVersion => "保留这个版本",
        Key::OpenChanged => "打开修改后的文件",
        Key::Redraw => "从画布重新绘制（替换你的编辑）",
        Key::Paused => "画布正在等待代码：{message}",
        Key::PausedAtLine => "画布正在等待代码：{message}（第 {line} 行）",
        Key::EditedByHand => "已手动编辑：画布会跟着代码。",
        Key::EditedOneRawLine => "已手动编辑：另有 1 行源代码原样保留。",
        Key::EditedRawLines => "已手动编辑：另有 {n} 行源代码原样保留。",
        Key::KeepAsCode => "保留为代码",
        Key::MermaidAsText => "Mermaid 图表以文字编写，并渲染到预览。",
        Key::StudioPartial => {
            "{studio} 还无法绘制这个绘图的所有内容，所以会以代码打开。绘图会原样保留。"
        }
        Key::StudioMissing => "这个版本还没有 {studio}，所以这个绘图会以代码打开。绘图会原样保留。",
        Key::NoDrawing => "这个文件没有 Spectrum 能打开的绘图，所以会以代码打开。",
        Key::GridMajorDots => "圆点，每隔几格一个大圆点",
        Key::GridMajorLines => "圆点，每隔几格一条线",
        Key::GridLines => "实线网格线",
        Key::GridDots => "只有圆点",
        Key::Minimap => "小地图",
        Key::DarkCanvas => "深色画布",
        Key::ZoomOut => "缩小",
        Key::ZoomIn => "放大",
        Key::Fit => "全览",
        Key::FitHint => "缩放至符合窗口",
        Key::CouldntOpen => "无法打开 {rel}",
        Key::DrawNewDiagram => "绘制新图表",
        Key::CodeReadsBack => "代码能读回后，画布就会再次接受修改。",
        Key::SymbolSetsButton => "符号集…",
        Key::SymbolSetsFold => "符号集",
        Key::Delete => "删除",
        Key::FieldLabel => "{label}：",
        Key::DrawingStyle => "绘图样式",
        Key::SelectedHeading => "已选中：{name}",
        Key::NothingSelected => "未选中任何项目",
        Key::ClickAPart => "点击零件即可修改，或从左侧选一个零件，再点击画布放置。",
        Key::RawLinePreserved => "有 1 行保留为代码，画布上不会显示。",
        Key::RawLinesPreserved => "有 {n} 行保留为代码，画布上不会显示。",
        Key::Output => "输出：{output}",
        Key::FindAPart => "查找零件…",
        Key::LiveTypst => "实时，通过 Typst",
        Key::LiveMermaid => "实时，通过 Mermaid",
        Key::LiveTex => "实时，通过你文件的 TeX",
        Key::Hint => "（{hint}）",
        Key::HideLog => "隐藏记录 ▴",
        Key::ShowLog => "显示记录 ▾",
        Key::NoPdf => "没有产生 PDF。",
        Key::ErrorLine => "第 {line} 行",
        Key::Compiling => "正在编译…",
        Key::CouldntCompile => "无法编译",
        Key::CompiledWithError => "编译完成，有 1 个错误",
        Key::CompiledWithErrors => "编译完成，有 {n} 个错误",
        Key::SourceChanged => "源代码已变更",
        Key::SymbolsNeedTex => "符号需要 TeX，但这里没有可用的 TeX。",
        Key::NoPage => "预览没有页面。",
        Key::DrewNothing => "预览没有绘制任何内容。",
        Key::PreviewNotDrawn => "无法绘制预览。",
        Key::PageNotDrawn => "无法绘制页面。",
        Key::NoSymbolsPdf => "TeX 没有产生符号的 PDF。",
        Key::CouldntOpenComposer => "无法打开图表编辑器",
        Key::SymbolsNeedPdfLatex => {
            "符号需要 pdfLaTeX，但尚未安装。请安装 {tex} 或 TeX Live，或在“设置”›“引擎”›“LaTeX”中选择它的文件夹。"
        }
        Key::SymbolsNotWritten => "无法写入符号：{why}",
        Key::SymbolsTooLong => "绘制符号的时间太长，因此已停止。",
        Key::SymbolsStopped => "已停止绘制符号。",
        Key::EngineNoSymbolsPdf => "{engine} 没有产生符号的 PDF。",
        Key::NoEnginesFound => "Spectrum 找不到引擎。",
        Key::TexCouldntRun => "TeX 无法运行：{why}",
        Key::SymbolsPdfUnreadable => "无法读取符号的 PDF。{error}",
        Key::NoLongerInProject => "它已经不在项目中了。",
        Key::NotUtf8 => "这不是 Spectrum 能读取的文字（不是 UTF-8）。",
        Key::ListAnd => "{rest} 和 {last}",
        Key::ListComma => "、",
        Key::EmptiedFolder => "，以及已经没有其他内容的 {folder}/ 文件夹",
        Key::DeleteMoves => "这会将 {files}{folder} 移到 {bin}。",
        Key::StillIncludedOne => "{users} 仍然引入这个图表，在移除那一行之前都无法编译。",
        Key::StillIncludedMany => "{users} 仍然引入这个图表，在移除那一行之前都无法编译。",
        Key::Bin => "回收站",
        Key::RecycleBin => "回收站",
        Key::CouldntSave => "无法保存 {name}",
        Key::SaveMermaidFirst => "渲染前请先保存当前的 Mermaid 源代码。",
        Key::MermaidChangedOnDisk => "磁盘上的 Mermaid 源代码已变更。请重新加载后再渲染一次。",
        Key::CouldntWriteMermaid => "无法写入 Mermaid 图片",
        Key::CompileBeforeExport => "导出前请先成功编译当前的图表。",
        Key::Exported => "已导出 {name}。",
        Key::CouldntExport => "无法导出 {name}",
        Key::DeleteQuestion => "要删除“{name}”吗？",
        Key::Deleted => "已删除 {name}。",
        Key::CouldntDelete => "无法删除 {name}",
        Key::WaitMermaid => "请等待 Mermaid 预览完成。",
        Key::MermaidCouldntRender => "Mermaid 无法渲染这个图表。",
        Key::SaveAndWaitMermaid => "请保存当前的 Mermaid 源代码，并等待预览完成。",
        Key::RenderBeforeInserting => "插入前请先渲染当前的 Mermaid 图表。",
        Key::RenderBeforeExporting => "导出前请先渲染当前的 Mermaid 图表。",
        Key::FigureReady => "图片已在“插入图片”中准备好。",
        Key::NoCaption => "没有标题",
        Key::ColumnN => "第 {n} 列",
        Key::NotAColour => "这不是颜色。请输入 #1f4e9c、red 之类的名称，或 blue!15 之类的混色。",
        Key::AnyColour => "任意颜色",
        Key::NoColumn => "无",
        Key::NoDataFiles => "项目中没有 .csv、.tsv、.dat 或 .txt 文件。",
        Key::NoColumns => {
            "找不到列。.csv 按逗号或分号分隔读取，.tsv 按制表符分隔，其他文件按空格分隔。"
        }
        Key::ChooseTable => "请先选择一个表格。",
        Key::PlotWaitsForCode => "这个绘图在代码读回之前无法修改。",
        Key::PlotHandLines => {
            "这个绘图保留了手写的代码行。导入前请先运行“从画布重新绘制”，否则这些行会丢失。"
        }
        Key::ChooseSeries => "请至少选择一列作为数据系列。",
        Key::PlotNoChangesHere => "这个绘图无法在这里修改。",
        Key::PlotDataUnreadable => "无法读取这个绘图的数据：{error}",
        Key::PlotDataUnwritable => "无法写入这个绘图的数据：{error}",
        Key::ImportDidntReadBack => "导入表格的代码无法读回画布。",
        Key::PlotClosed => "这个绘图已经关闭。",
        Key::ImportATable => "导入表格",
        Key::LookingForTables => "正在查找表格…",
        Key::NoTables => "项目的文件中没有表格。",
        Key::TablesListed => "项目中 TeX、Typst、Markdown、CSV 和 TSV 文件里的表格会列在这里。",
        Key::EachBecomesSeries => {
            "每一列都会成为一个数据系列，可以像其他系列一样修改。由文字组成的 x 列会画在 1、2、3 的位置，并以这些文字作为刻度；只有一个系列时会画成长条。之后表格的变更不会同步到绘图。"
        }
        Key::HandLinesFirst => {
            "这个绘图保留了手写的代码行：请先运行“从画布重新绘制”，否则导入会丢失这些行。"
        }
        Key::OpenTag => "已打开",
        Key::OneRow => "1 行",
        Key::Rows => "{n} 行",
        Key::OneColumn => "1 列",
        Key::Columns => "{n} 列",
        Key::MoreRows => "还有 {n} 行",
        Key::FirstRowNames => "第一行是列名",
        Key::XFrom => "x 取自",
        Key::SeriesForEach => "为以下每一列创建系列",
        Key::XWords => "x：文字",
        Key::XNumbers => "x：数字",
        Key::PlottedAtTicks => "画在 1、2、3 的位置，并以文字作为刻度；只有一个系列时画成长条。",
        Key::EachRowAtX => "每一行都画在同一行的 x 值上。",
        Key::Cancel => "取消",
        Key::Import => "导入",
        Key::TikzOnly => "仅 TikZ",
        Key::LibraryLoads => "{name} 库",
        Key::TheLibrary => "{name} 库",
        Key::ClashStanli => "加载 stanli 时，弹簧会画错。",
        Key::ClashKinematikz => "kinematikz 会改变 circuitikz 的接地符号。",
        Key::ClashIec => {
            "circuits.ee.IEC 库会改变 circuitikz 的零件。请在 circuitikz 之前加载它，或将图片以图像插入。"
        }
        Key::ClashQuantikz => "quantikz 会改变所有 tikz-cd 图表的样式，包括这一个。",
        Key::ClashChronology => {
            "chronology 和 siunitx 无法同时加载。请写不含单位的数值，或将图片以图像插入。"
        }
        Key::ClashPhysics => {
            "physics 有自己的 \\qty，所以插入时会改用 siunitx 的 \\SI 写入图片中的数值。"
        }
        Key::SetInUse => "这个绘图正在使用",
        Key::CheckingPreamble => "正在检查你的导言区…",
        Key::ClashesWith => "与导言区中的 {with} 冲突",
        Key::SetReady => "就绪",
        Key::TexMissedSymbol => "TeX 没有绘制所有要求的符号。",
        Key::NeedsDocumentLines => {
            "文件需要将 \\begin{document} 与 \\end{document} 各自放在单独一行。"
        }
        Key::NotThisStudio => "这个绘图无法在这里读取。",
    })
}
