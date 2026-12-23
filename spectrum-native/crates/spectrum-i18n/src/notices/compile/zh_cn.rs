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
        Key::CompileIoTitle => "编译时无法使用文件",
        Key::EnginesDamaged => "Spectrum 的编译引擎列表已损毁",
        Key::Reinstall => "请重新安装 Spectrum。",
        Key::NotAvailable => "无法使用 {name}",
        Key::NotFound => "在这台电脑上找不到 {name}。",
        Key::InstallOrChoose => "请安装它，或在“编译”菜单中选择其他编译引擎。",
        Key::EngineCouldntInstall => "无法安装编译引擎",
        Key::EngineNotInstalled => "未安装编译引擎",
        Key::DlUnavailable => "{name} {version} 没有适用于这台电脑的版本。",
        Key::DlBadVersion => "请选择 Typst 版本。",
        Key::DlBuiltIn => "无法移除内置的 Typst。",
        Key::DlFailed => "无法下载 {name} {version}。请检查网络连接后再试一次。",
        Key::DlCancelled => "下载已停止。",
        Key::DlChecksum => "下载的文件与校验和不符，因此未安装。",
        Key::DlUnreadable => "无法读取下载的 {name}，因此未安装。",
        Key::DlNoProgram => "下载的 {name} 中没有 {program}，因此未安装。",
        Key::DlNoSlice => "下载的 {name} 没有适用于这台 Mac 的版本，因此未安装。",
        Key::CompileStopped => "编译已停止。",
        Key::CompileTimedOut => "编译时间过长，已停止。",
        Key::CompilePrintsTooMuch => "编译输出的内容过多，已停止。文档可能陷入了死循环。",
        Key::TooLongToPreview => "内容太长，无法预览。",
        Key::NoPdf => "没有产生 PDF。",
        Key::NoLatexEngine => "找不到 LaTeX 编译引擎。请安装 {tex}、TeX Live 或 Tectonic。",
        Key::TectonicBiberFile => {
            "这份文件的文件夹中有名为 tectonic-biber 的文件，Tectonic 会把它当成程序运行。请重命名或移除它，或改用其他编译引擎编译。"
        }
        Key::TectonicOffline => {
            "Tectonic 无法连接到它的服务器，下载这份文件需要的 TeX 包。请检查网络连接后再编译一次，或安装 TeX Live（Mac 上为 MacTeX，Windows 上为 MiKTeX）。"
        }
        Key::BiblatexNote => {
            "搭配 Biber 的 biblatex 需要与内置 Tectonic 匹配的 Biber，但 Spectrum 刚才无法下载。请在“记录”中下载 Biber，或到“设置 › 编译引擎 › LaTeX”下载，或安装 TeX Live 或 MiKTeX。"
        }
        Key::BiblatexVersionNote => {
            "这份文件使用 biblatex，而 Tectonic 内置的 biblatex 需要的 biber 版本与已安装的不同。请改用“自动”、pdfLaTeX 或 XeLaTeX 编译。"
        }
        Key::TypstNotInstalled => "这台电脑上没有安装 Typst {version}。请下载它，或使用默认版本。",
        Key::TypstMissing => "这份 Spectrum 中没有可用的 Typst。",
        Key::TypstFailed => "无法使用 Typst：{error}",
        Key::MainOutside => "主文件“{name}”不在项目中。",
        Key::MainDash => "主文件的名称不能以“-”开头。",
        Key::MainMissing => "主文件“{name}”不存在。",
        Key::TexRootMissing => "“{file}”中的“% !TEX root”指定了“{named}”，但它不是项目中的文件。",
        Key::BuildNotCleared => "无法清空构建文件夹 {path}：{error}",
        Key::BuildNotMade => "无法创建构建文件夹 {path}：{error}",
        Key::PandocMissing => "Markdown 需要 pandoc。请到“设置 › 编译引擎 › Markdown”下载。",
        Key::PandocUnreadable => "pandoc 无法读取这份 Markdown。",
        Key::IncludeMissing => "前置元数据的 include: 指定了 {name}，但它不是项目中的文件。",
        Key::CitationMissing => "参考书目中没有引用 @{key} 的项目。",
        Key::LinkedFirst => "已先编译 {file}，以获取它的交叉引用。",
        Key::LinkedFailed => "{file} 未能编译，因此指向它的引用可能显示为 ??。",
        Key::StatusStarting => "正在开始……",
        Key::StatusDownloadingOne => "正在下载 {name}……（当前 1 个文件）",
        Key::StatusDownloading => "正在下载 {name}……（当前 {count} 个文件）",
        Key::StatusDownloadingFirst => {
            "正在下载 {name}……（当前 {count} 个文件）。第一次编译会下载所需的包，之后就会很快。"
        }
        Key::StatusTexAgain => "正在再次运行 TeX",
        Key::StatusTex => "正在运行 TeX",
        Key::StatusRunning => "正在运行 {tool}",
        Key::StatusRunningRun => "正在运行 {tool}（第 {run} 次）",
        Key::StatusWriting => "正在写入 PDF",
        Key::StatusMiktexInstalling => "MiKTeX 正在安装包……",
        Key::StatusMiktexList => "MiKTeX 正在读取包列表……",
        Key::StatusMiktexPackage => "MiKTeX 正在安装 {package}……",
        Key::PassStarting => "正在运行 {engine}，第 {pass} 遍：开始",
        Key::PassReading => "正在运行 {engine}，第 {pass} 遍：读取 {file}",
        Key::PassReadingPage => "正在运行 {engine}，第 {pass} 遍：读取 {file}，当前 1 页",
        Key::PassReadingPages => "正在运行 {engine}，第 {pass} 遍：读取 {file}，当前 {pages} 页",
        Key::PassPage => "正在运行 {engine}，第 {pass} 遍：当前 1 页",
        Key::PassPages => "正在运行 {engine}，第 {pass} 遍：当前 {pages} 页",
        Key::CheckBroken => "已安装但无法运行：{line}",
        Key::CheckBrokenBare => "已安装但无法运行",
        Key::HintTexcountWindows => "随附于 TeX Live",
        Key::HintTexcountMac => "随附于 MacTeX（brew install --cask mactex-no-gui）",
        Key::HintTectonicWindows => "请从 tectonic-typesetting.github.io 安装",
        Key::HintTexWindows => "请安装 TeX Live 或 MiKTeX",
        Key::BiberForTectonic => "Tectonic 用的 Biber",
        Key::BiberOther => {
            "尚未下载。这台电脑上的 Biber 版本为 {other}，而内置 Tectonic 的 biblatex 需要 {wanted}。"
        }
        Key::NotDownloaded => "尚未下载",
        Key::DownloadBiber => {
            "请到“设置 › 编译引擎 › LaTeX”下载 Biber {wanted}，供以内置 Tectonic 编译的 biblatex 文件使用。"
        }
        Key::NoDdgs => "{python} 没有安装 ddgs。",
        Key::NoPython => "找不到 Python。",
        Key::InstallPython => "请安装 Python 3，然后运行：python3 -m pip install ddgs",
        Key::SandboxUsing => {
            "Spectrum 的沙箱已阻止这次编译使用 {things}。编译只能写入自己的构建文件、只能运行 TeX 本身的程序，而且不能使用网络。"
        }
        Key::SandboxNetwork => {
            "Spectrum 的沙箱已阻止这次编译使用网络。编译只能写入自己的构建文件、只能运行 TeX 本身的程序，而且不能使用网络。"
        }
        Key::SandboxBoth => {
            "Spectrum 的沙箱已阻止这次编译使用 {things} 及网络。编译只能写入自己的构建文件、只能运行 TeX 本身的程序，而且不能使用网络。"
        }
        Key::SandboxSomething => {
            "Spectrum 的沙箱已阻止这次编译尝试的某项操作。编译只能写入自己的构建文件、只能运行 TeX 本身的程序，而且不能使用网络。"
        }
        Key::ShellEscape => {
            "这份文件需要完整的 shell escape。Spectrum 以 TeX 的受限 shell escape 编译，只会运行 TeX 本身少数几个程序；信任这个项目即可打开完整的 shell escape。"
        }
        Key::ShellEscapeRun => {
            "这份文件需要完整的 shell escape 才能运行 {commands}。Spectrum 以 TeX 的受限 shell escape 编译，只会运行 TeX 本身少数几个程序；信任这个项目即可打开完整的 shell escape。"
        }
        Key::NotWritten => "TeX 没有写入构建文件夹以外的 {files}；若是受信任的项目则会写入。",
        Key::TrustHint => {
            "如果这是你的项目，或你已确认它会做什么，请在“编译”菜单中打开“信任这个项目”，然后再编译一次。"
        }
        Key::ListItem => "“{item}”",
        Key::ListSeparator => "、",
        Key::TypstPackageNote => {
            "Typst 会在文件第一次导入某个包时下载它。请连上网络后再编译一次；之后就能离线使用。"
        }
        Key::TypstStoppedAfter => "typst 已在 {seconds} 秒后停止。",
        Key::PdfNotWritten => "无法写入 PDF：{error}",
        Key::CjkEngine => "这次编译使用了 {name}，因为中文、日文或韩文需要 XeLaTeX 或 LuaLaTeX。",
    })
}
