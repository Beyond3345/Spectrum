//! English (Australia): every key, the words the others fall back to.

use super::Key;

#[allow(clippy::match_same_arms, clippy::too_many_lines)] // a table; different strings read the same
pub(super) fn text(key: Key) -> &'static str {
    match key {
        Key::CompileIoTitle => "The compile couldn’t use a file",
        Key::EnginesDamaged => "Spectrum’s list of engines is damaged",
        Key::Reinstall => "Reinstall Spectrum.",
        Key::NotAvailable => "{name} isn’t available",
        Key::NotFound => "{name} wasn’t found on this computer.",
        Key::InstallOrChoose => "Install it, or choose another engine in the Compile menu.",
        Key::EngineCouldntInstall => "The engine couldn’t be installed",
        Key::EngineNotInstalled => "The engine wasn’t installed",
        Key::DlUnavailable => "{name} {version} isn’t available for this computer.",
        Key::DlBadVersion => "Choose a Typst version.",
        Key::DlBuiltIn => "The built-in Typst can’t be removed.",
        Key::DlFailed => {
            "Couldn’t download {name} {version}. Check the internet connection and try again."
        }
        Key::DlCancelled => "The download was stopped.",
        Key::DlChecksum => "The download didn’t match its checksum, so it wasn’t installed.",
        Key::DlUnreadable => "The {name} download couldn’t be read, so it wasn’t installed.",
        Key::DlNoProgram => "The {name} download didn’t hold {program}, so it wasn’t installed.",
        Key::DlNoSlice => "The {name} download has no build for this Mac, so it wasn’t installed.",
        Key::CompileStopped => "The compile was stopped.",
        Key::CompileTimedOut => "The compile took too long and was stopped.",
        Key::CompilePrintsTooMuch => {
            "The compile printed far too much output and was stopped. The document may be in a loop."
        }
        Key::TooLongToPreview => "This is too long to preview.",
        Key::NoPdf => "No PDF was produced.",
        Key::NoLatexEngine => "No LaTeX engine found. Install {tex}, TeX Live or Tectonic.",
        Key::TectonicBiberFile => {
            "This document’s folder has a file called tectonic-biber, which Tectonic would run as a program. Rename or remove it, or compile with another engine."
        }
        Key::TectonicOffline => {
            "Tectonic couldn’t reach its server to download the TeX packages this document needs. Check the internet connection and compile again, or install TeX Live (MacTeX on a Mac, MiKTeX on Windows)."
        }
        Key::BiblatexNote => {
            "biblatex with Biber needs the Biber that matches the built-in Tectonic, which Spectrum couldn’t download just now. Download Biber in Logs, or from Settings › Engines › LaTeX, or install TeX Live or MiKTeX."
        }
        Key::BiblatexVersionNote => {
            "This document uses biblatex, and Tectonic’s bundled biblatex needs a different biber version than the one installed. Compile it with Auto, pdfLaTeX or XeLaTeX instead."
        }
        Key::TypstNotInstalled => {
            "Typst {version} isn’t installed on this computer. Download it, or use the default version."
        }
        Key::TypstMissing => "Typst isn’t available in this copy of Spectrum.",
        Key::TypstFailed => "Typst isn’t available: {error}",
        Key::MainOutside => "The main file “{name}” isn’t in the project.",
        Key::MainDash => "The main file’s name can’t start with “-”.",
        Key::MainMissing => "The main file “{name}” doesn’t exist.",
        Key::TexRootMissing => {
            "The “% !TEX root” in “{file}” names “{named}”, which isn’t a file in the project."
        }
        Key::BuildNotCleared => "The build folder {path} couldn’t be cleared: {error}",
        Key::BuildNotMade => "The build folder {path} couldn’t be made: {error}",
        Key::PandocMissing => {
            "Markdown needs pandoc. Download it from Settings › Engines › Markdown."
        }
        Key::PandocUnreadable => "pandoc couldn’t read this Markdown.",
        Key::IncludeMissing => {
            "The front matter’s include: names {name}, which isn’t a file in the project."
        }
        Key::CitationMissing => "No entry in the bibliography for the citation @{key}.",
        Key::LinkedFirst => "Compiled {file} first for its cross-references.",
        Key::LinkedFailed => "{file} didn’t compile, so references to it may show as ??.",
        Key::StatusStarting => "Starting…",
        Key::StatusDownloadingOne => "Downloading {name}… (1 file so far)",
        Key::StatusDownloading => "Downloading {name}… ({count} files so far)",
        Key::StatusDownloadingFirst => {
            "Downloading {name}… ({count} files so far). The first compile downloads the packages it needs; later ones are quick."
        }
        Key::StatusTexAgain => "Running TeX again",
        Key::StatusTex => "Running TeX",
        Key::StatusRunning => "Running {tool}",
        Key::StatusRunningRun => "Running {tool} (run {run})",
        Key::StatusWriting => "Writing the PDF",
        Key::StatusMiktexInstalling => "MiKTeX is installing packages…",
        Key::StatusMiktexList => "MiKTeX is reading its package list…",
        Key::StatusMiktexPackage => "MiKTeX is installing {package}…",
        Key::PassStarting => "Running {engine}, pass {pass}: starting",
        Key::PassReading => "Running {engine}, pass {pass}: reading {file}",
        Key::PassReadingPage => "Running {engine}, pass {pass}: reading {file}, 1 page so far",
        Key::PassReadingPages => {
            "Running {engine}, pass {pass}: reading {file}, {pages} pages so far"
        }
        Key::PassPage => "Running {engine}, pass {pass}: 1 page so far",
        Key::PassPages => "Running {engine}, pass {pass}: {pages} pages so far",
        Key::CheckBroken => "Installed but not working: {line}",
        Key::CheckBrokenBare => "Installed but not working",
        Key::HintTexcountWindows => "Included with TeX Live",
        Key::HintTexcountMac => "Included with MacTeX (brew install --cask mactex-no-gui)",
        Key::HintTectonicWindows => "Install it from tectonic-typesetting.github.io",
        Key::HintTexWindows => "Install TeX Live or MiKTeX",
        Key::BiberForTectonic => "Biber for Tectonic",
        Key::BiberOther => {
            "Not downloaded. The Biber on this computer is {other}; the built-in Tectonic’s biblatex needs {wanted}."
        }
        Key::NotDownloaded => "Not downloaded",
        Key::DownloadBiber => {
            "Download Biber {wanted} in Settings › Engines › LaTeX, for biblatex documents compiled with the built-in Tectonic."
        }
        Key::NoDdgs => "ddgs isn’t installed for {python}.",
        Key::NoPython => "Python wasn’t found.",
        Key::InstallPython => "Install Python 3, then: python3 -m pip install ddgs",
        Key::SandboxUsing => {
            "Spectrum’s sandbox stopped this compile from using {things}. A compile can write only its own build files, run only TeX’s own programs and use no network."
        }
        Key::SandboxNetwork => {
            "Spectrum’s sandbox stopped this compile from using the network. A compile can write only its own build files, run only TeX’s own programs and use no network."
        }
        Key::SandboxBoth => {
            "Spectrum’s sandbox stopped this compile from using {things} and using the network. A compile can write only its own build files, run only TeX’s own programs and use no network."
        }
        Key::SandboxSomething => {
            "Spectrum’s sandbox stopped this compile from something it tried. A compile can write only its own build files, run only TeX’s own programs and use no network."
        }
        Key::ShellEscape => {
            "This document needs full shell escape. Spectrum compiles with TeX’s restricted shell escape, which runs only TeX’s own short list of programs; trusting the project turns on full shell escape."
        }
        Key::ShellEscapeRun => {
            "This document needs full shell escape to run {commands}. Spectrum compiles with TeX’s restricted shell escape, which runs only TeX’s own short list of programs; trusting the project turns on full shell escape."
        }
        Key::NotWritten => {
            "TeX didn’t write {files}, outside the document’s build folder; for a trusted project it does."
        }
        Key::TrustHint => {
            "If this project is yours, or you have checked what it does, turn on “Trust this project” in the Compile menu and compile again."
        }
        Key::ListItem => "“{item}”",
        Key::ListSeparator => ", ",
        Key::TypstPackageNote => {
            "Typst downloads a package the first time a document imports it. Connect to the internet and compile again; after that it works offline."
        }
        Key::TypstStoppedAfter => "typst was stopped after {seconds}s.",
        Key::PdfNotWritten => "The PDF couldn’t be written: {error}",
        Key::CjkEngine => {
            "This compile used {name}, as Chinese, Japanese or Korean text needs XeLaTeX or LuaLaTeX."
        }
    }
}
