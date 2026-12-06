//! 简体中文: `None` shows en-AU's words. Terms and style: GLOSSARY.md.

use super::Key;

// `None`: a key not translated here yet, shown in en-AU's words
#[allow(clippy::match_same_arms, clippy::unnecessary_wraps)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    Some(match key {
        Key::WindowTitle => "Spectrum 安装程序",
        // Segoe UI has no Chinese; Windows' Traditional Chinese UI face
        Key::Font => "Microsoft JhengHei UI",
        Key::InstallFolder => "安装文件夹",
        Key::Browse => "浏览…",
        Key::DesktopShortcut => "桌面捷径",
        Key::StartMenu => "开始功能表",
        Key::Associations => "关联 .tex / .typ 文件",
        Key::RemoveData => "一并移除 Spectrum 的设置与缓存",
        Key::Install => "安装",
        Key::UpdateTo => "更新至 {version}",
        Key::Repair => "修复",
        Key::Uninstall => "解除安装",
        Key::Back => "返回",
        Key::Close => "关闭",
        Key::SubtitleInstall => "安装 Spectrum v{version}（Native Rust + GPUI）",
        Key::SubtitleUpdateFrom => "侦测到更新：v{old} → v{new}（Native Rust + GPUI）",
        Key::SubtitleUpdate => "将 Spectrum 更新至 v{version}（Native Rust + GPUI）",
        Key::SubtitleRepair => "还原 Spectrum 已安装的文件",
        Key::SubtitleUninstall => "从这个 Windows 账号移除 Spectrum",
        Key::Installing => "正在安装 Spectrum…",
        Key::Updating => "正在更新 Spectrum…",
        Key::Repairing => "正在修复 Spectrum…",
        Key::Uninstalling => "正在解除安装 Spectrum…",
        Key::Ready => "Spectrum 已就绪。",
        Key::CouldNotStart => "安装程序无法启动。",
        Key::CouldNotFinish => "安装程序无法完成。",
        Key::StoppedUnexpectedly => "安装程序意外停止",
        Key::StillOpen => "Spectrum 仍在运行。请先结束它，再重新运行安装程序。",
        Key::Occupied => "请选择 Spectrum 专用的安装文件夹。“{path}”里已有其他文件。",
        Key::WrongDirectory => "Spectrum 已安装在“{path}”。请使用该文件夹进行修复或更新。",
        Key::Missing => "在“{path}”找不到已安装的 Spectrum。",
        Key::Incomplete => "安装包里没有 spectrum.exe。",
        Key::Reserved => "安装包含有安装程序保留的文件：{name}",
        Key::ProtectedData => {
            "无法移除“{path}”里的应用程序资料，因为其中有项目或重新导向的文件夹。"
        }
        Key::Busy => "另一个 Spectrum 安装程序正在运行。",
        Key::PayloadHeader => "安装程序的 Spectrum 安装包标头无效或遗失",
        Key::PayloadFormat => "安装程序使用不支持的安装包格式",
        Key::PayloadBounds => "Spectrum 安装包的范围无效",
        Key::PayloadChecksum => "Spectrum 安装包未通过 SHA-256 验证",
        Key::PayloadUnsafe => "Spectrum 安装包含有不安全的项目：{entry}",
    })
}
