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
        Key::CantConvert => "无法转换这个文档",
        Key::Stopped => "转换已停止",
        Key::FileTrouble => "无法读取或写入文件",
        Key::OnlyLatex => "只有 LaTeX 文档（.tex）可以转换成 Typst。",
        Key::OnlyTypst => "只有 Typst 文档（.typ）可以转换成 LaTeX。",
        Key::NoDocument => "该文档不存在。",
        Key::OutsideProject => "“{path}”不在项目内。",
        Key::PandocMissing => "转换需要 pandoc。请在“设置 › 编译引擎 › Markdown”中下载。",
        Key::PandocTooOld => {
            "这个 pandoc（{version}）太旧，无法用于转换。请在“设置 › 编译引擎 › Markdown”中下载 pandoc {wanted}。"
        }
        Key::PandocCouldntRead => "pandoc 无法读取这个文档。",
        Key::PandocCouldntReadWhy => "pandoc 无法读取这个文档：{why}",
        Key::PandocCouldntReadFile => "pandoc 无法读取“{file}”：{why}",
        Key::PandocTooSlow => {
            "pandoc 读取“{file}”超过一分钟仍未完成，已将它停止。请检查是否有层层嵌套的表格或公式。"
        }
        Key::TooDeep => "“{file}”的嵌套层数太多，无法转换。请检查层层相套的括号、列表或环境。",
        Key::TooBig => "“{file}”中有表格或网格太大，无法转换：最多 1,000 列或 100,000 个单元格。",
        Key::TypstMissing => "这份 Spectrum 中没有 Typst。",
        Key::NoBegin => "“{file}”没有 \\begin{document}，因此不是 Spectrum 可以转换的 LaTeX 文档。",
        Key::Beamer => {
            "这是 Beamer 演示文稿。Spectrum 没有 Typst 幻灯片模板，只能转换文档：请继续用 LaTeX 制作幻灯片。"
        }
        Key::RecordNotWritten => "无法写入转换记录：{why}",
        Key::CouldntRead => "无法读取“{file}”",
        Key::CouldntWrite => "无法写入“{file}”",
        Key::NoWorkFolder => "无法创建转换用的文件夹",
        Key::CouldntCopy => "无法复制新项目",
        Key::ModelTooSlow => "模型在两分钟内没有回应。",
    })
}
