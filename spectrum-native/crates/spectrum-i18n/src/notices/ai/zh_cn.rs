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
        Key::Stopped => "已停止。",
        Key::NoModel => "尚未设置 AI 模型。请到“设置 › 服务供应商”连接服务供应商。",
        Key::BadKey => "API 密钥中有无法发送的字符。请重新粘贴。",
        Key::Timeout => "{host} 响应时间过长。请再试一次。",
        Key::Broken => "与 {host} 的连接在回答途中中断。请再试一次。",
        Key::ProviderMidway => "模型服务供应商在回答途中报告错误：{error}。",
        Key::Unreadable => "模型服务供应商返回了无法读取的响应。",
        Key::CutOff => "回答在完成前就被截断了。请试试较低的推理强度或较小的请求。",
        Key::OllamaSignIn => {
            "Ollama 需要你登录才能使用它的云端模型。请从 Ollama App 登录，或运行 ollama signin。"
        }
        Key::DidntAnswer => "AI 模型没有响应",
        Key::KeyRejected => "API 密钥遭到拒绝。请到“设置 › 服务供应商”检查。",
        Key::NotFound => {
            "找不到端点或模型。请到“设置 › 服务供应商”检查端点，并到“设置 › 模型”检查模型。"
        }
        Key::NoQuota => {
            "服务供应商表示这个账号已没有额度或点数。请向服务供应商确认你的方案与账单。"
        }
        Key::RateLimited => "服务供应商正在限制请求。请稍后再试。",
        Key::ProviderHttp => "模型服务供应商返回错误（HTTP {status}）。",
        Key::ProviderHttpDetail => "模型服务供应商返回错误（HTTP {status}）：{detail}。",
        Key::NameNotFound => {
            "找不到名称 {host}。请到“设置 › 服务供应商”检查端点，并检查你的网络或 VPN 连接。"
        }
        Key::Refused => {
            "{host} 拒绝了连接。请到“设置 › 服务供应商”检查端点，并确认服务器正在运行。"
        }
        Key::Reset => {
            "与 {host} 的连接在响应前就中断了，VPN 或不稳定的网络可能造成这种情况。请再试一次。"
        }
        Key::ConnectTimeout => "连接到 {host} 超时。请检查你的网络或 VPN 连接，然后再试一次。",
        Key::NoRoute => "这台电脑无法连接到 {host}。请检查你的网络或 VPN 连接。",
        Key::Certificate => {
            "由于无法信任 {host} 的证书，安全连接失败。请检查端点；会检查流量的 VPN 或代理服务器也可能造成这种情况。"
        }
        Key::CouldntReach => "无法连接到 {host}。请到“设置 › 服务供应商”检查端点。",
        Key::Tried => "Spectrum 已尝试 {count} 次。",
        Key::BusySeconds => "服务供应商繁忙中，要求约 {count} 秒后再发送请求。请届时再试。",
        Key::BusyMinutes => "服务供应商繁忙中，要求约 {count} 分钟后再发送请求。请届时再试。",
        Key::OllamaUnreachableAt => {
            "无法连接到位于 {host} 的 Ollama。请启动 Ollama，或从 ollama.com 安装。"
        }
        Key::OllamaUnreachable => "无法连接到 Ollama。请启动 Ollama，或从 ollama.com 安装。",
        Key::OllamaComUnreachable => "无法连接到 ollama.com 获取模型。",
        Key::OllamaNoModels => {
            "Ollama 还没有任何模型。请在 Ollama App 中下载，或使用 ollama pull。"
        }
        Key::InstructionsChanged => "“{file}”在显示后已有更改。请重新阅读。",
        Key::MemoryFull => "Spectrum 最多为每个项目记住 {count} 行。请先删除一行。",
        Key::MemoryLineGone => "这一行已不在记忆中。",
        Key::MemoryLineEmpty => "这一行是空的。",
        Key::MemoryOneLine => "请只写一行。",
        Key::MemoryTooLong => "请控制在 {count} 个字符以内。",
        Key::OllamaComNoModels => "ollama.com 没有列出任何模型。",
        Key::TestTypeEndpoint => "请先输入端点。",
        Key::TestNotAddress => "端点不是网址。请到“设置 › 服务供应商”检查。",
        Key::TestPasteKey => "请先粘贴 API 密钥。",
        Key::TestKeyRefused => "{host} 拒绝了密钥（HTTP {status}）。请确认密钥已完整复制。",
        Key::TestKeyRefusedRegion => {
            "{host} 拒绝了密钥（HTTP {status}）。请确认密钥已完整复制，且是在这个区域创建的。"
        }
        Key::TestSlow => "{host} 超过 {seconds} 秒仍未响应。请再试一次。",
        Key::TestNoModels => "已连接到 {host}，但它没有列出任何模型。",
        Key::TestModelOne => "已连接到 {host}，它提供 1 个模型。",
        Key::TestModels => "已连接到 {host}，它提供 {count} 个模型。",
        Key::TestUncheckedNoModels => {
            "已连接到 {host}，但它没有列出任何模型。Spectrum 无法检查密钥（HTTP {status}）。"
        }
        Key::TestUncheckedOne => {
            "已连接到 {host}，它提供 1 个模型。Spectrum 无法检查密钥（HTTP {status}）。"
        }
        Key::TestUnchecked => {
            "已连接到 {host}，它提供 {count} 个模型。Spectrum 无法检查密钥（HTTP {status}）。"
        }
        Key::TestAcceptedNoModels => {
            "已连接到 {host}。它接受了密钥，但 {provider} 没有列出任何模型。"
        }
        Key::TestAcceptedOne => "已连接到 {host}。它接受了密钥，{provider} 提供 1 个模型。",
        Key::TestAccepted => "已连接到 {host}。它接受了密钥，{provider} 提供 {count} 个模型。",
        Key::TestAcceptedPlainNoModels => "已连接到 {host}。它接受了密钥，但没有列出任何模型。",
        Key::TestAcceptedPlainOne => "已连接到 {host}。它接受了密钥，并提供 1 个模型。",
        Key::TestAcceptedPlain => "已连接到 {host}。它接受了密钥，并提供 {count} 个模型。",
        Key::TestLimited => "{host} 有响应，但当前正在限制请求。请稍后再试。",
        Key::TestNoList => {
            "{host} 有响应，但这个地址没有模型列表。已连上服务器；Spectrum 必须发送消息才能进一步检查密钥或模型。"
        }
        Key::TestNoListHttp => {
            "{host} 有响应，但这个地址没有模型列表（HTTP {status}）。已连上服务器；Spectrum 必须发送消息才能进一步检查密钥或模型。"
        }
        Key::TestError => "{host} 返回了错误。{error}",
        Key::RegionChina => "中国",
        Key::RegionChinaBigModel => "中国（BigModel）",
        Key::RegionChinaBeijing => "中国（北京）",
        Key::RegionHongKong => "香港",
        Key::NoteOpenai => {
            "请求会经由 Responses API 发送，因此助理编辑文件时也会应用推理强度。OpenAI 的服务器不会保存任何内容。"
        }
        Key::NoteAnthropic => {
            "请求会经由 Anthropic 的 Messages API 发送，这是设置 Claude 推理强度的唯一方式。"
        }
        Key::NoteGemini => {
            "请在 Google AI Studio 创建密钥。Gemini 3 模型一定会稍作思考，因此不提供“关闭”。"
        }
        Key::NoteOpenrouter => {
            "一个密钥即可使用各家服务供应商的模型。模型名称以服务供应商开头，例如 anthropic/claude-sonnet-5.5。"
        }
        Key::NoteDeepseek => {
            "除非推理强度设为“关闭”，否则会打开思考。在北京营业时间以外，价格减半。"
        }
        Key::NoteMoonshot => "密钥只能在创建它的区域使用。第一次请求前，Kimi 需要至少充值 US$1。",
        Key::NoteGlm => {
            "请使用按量付费的密钥；GLM Coding Plan 的密钥只能用于 Z.ai 支持的工具。GLM-5.3 只能读取文字。"
        }
        Key::NoteQwen => {
            "密钥只能在创建它的区域使用。若要使用工作空间端点，请将它的地址粘贴到“端点”。"
        }
        Key::NoteMeta => {
            "Muse 模型一定会思考，因此不提供“关闭”。较便宜的 Contributor 模型会让 Meta 以你发送的内容训练，因此不列出。"
        }
        Key::NoteOllama => {
            "运行安装在 Ollama 中的模型，可在这台电脑或网络上的另一台电脑运行，不需要密钥。请在 Ollama 的设置中将 Context length 设为 32k 以上，才能放得下整份文件。"
        }
        Key::NoteOllamaCloud => {
            "在 Ollama 服务器上运行的开放模型，不会保留你发送的内容，也不会用来训练。"
        }
        Key::ModelNote1 => "全方位的强大模型，适合写作与多文件编辑",
        Key::ModelNote2 => "以 GPT-6 Sol 的价格提供接近 GPT-6 Astra 的质量",
        Key::ModelNote3 => "能力最强，也最昂贵",
        Key::ModelNote4 => "中等价位的上一代模型",
        Key::ModelNote5 => "快速又便宜，适合自动完成与参考文献",
        Key::ModelNote6 => "最适合长篇文件与细心的编辑",
        Key::ModelNote7 => "在质量、速度与价格之间达到平衡",
        Key::ModelNote8 => "顶级模型，适合最困难的工作，价格昂贵",
        Key::ModelNote9 => "快速又便宜；唯一可以关闭思考的模型",
        Key::ModelNote10 => "Google 最强的 Flash 模型，提供免费方案",
        Key::ModelNote11 => "推理能力最强；没有免费方案",
        Key::ModelNote12 => "上一代 Flash 模型",
        Key::ModelNote13 => "写作与编辑的均衡之选",
        Key::ModelNote14 => "适合最困难的证明与大规模重构",
        Key::ModelNote15 => "OpenAI 的中高端模型",
        Key::ModelNote16 => "擅长处理图片与 PDF",
        Key::ModelNote17 => "低成本",
        Key::ModelNote18 => "推理能力强；在 Max 时较慢",
        Key::ModelNote19 => "仅限文字",
        Key::ModelNote20 => "Qwen 最强的模型",
        Key::ModelNote21 => "Meta 当前的模型",
        Key::ModelNote22 => "Meta 能力最强的模型，价格约为四倍",
        Key::ModelNote23 => "快速、便宜，并可读取图片",
        Key::ModelNote24 => "推理能力较强，仅限文字",
        Key::ModelNote25 => "Moonshot 最强的模型",
        Key::ModelNote26 => "较快；可以关闭思考",
        Key::ModelNote27 => "Z.ai 的旗舰模型，仅限文字",
        Key::ModelNote28 => "快速，并可读取图片",
        Key::ModelNote29 => "可以关闭思考，仅限文字",
        Key::ModelNote30 => "能力相近，价格更低",
        Key::ModelNote31 => "均衡的上一代模型",
        Key::ModelNote32 => "最便宜",
        Key::ModelNote33 => "上一个版本",
        Key::ModelNote34 => "最旧的版本，价格相同",
        Key::ModelNote35 => "快速，并可读取图片；可以关闭思考",
        Key::ModelNote36 => "Meta 的开放权重 Muse Spark",
        Key::ModelNote37 => "Google 的开放模型；只在要求时思考",
        Key::ModelNote38 => "OpenAI 的开放权重模型，仅限文字",
        Key::SkillGone => "找不到这个技能。",
        Key::SkillBuiltIn => "内置技能不能更改。请先复制一份再编辑。",
        Key::SkillId => {
            "技能的 ID 最多 64 个字符，只能用小写字母、数字和单个连字符，且不能是 Windows 保留的名称。"
        }
        Key::SkillDescription => "技能需要一段不超过 1,024 个字符的说明。",
        Key::SkillTooLong => "技能的名称最多 200 个字符，指示最多 1 MB。",
        Key::SkillExists => "已经有名为“{id}”的技能。",
        Key::SkillPickFolder => "请选择技能的文件夹。",
        Key::SkillNotAFolder => "所选的不是文件夹。",
        Key::SkillNoFile => "技能的文件夹里要有 SKILL.md，而这个文件夹没有。",
        Key::SkillName => {
            "技能的名称最多 64 个字符，只能用小写字母、数字和单个连字符，而这个技能的名称不符合。"
        }
        Key::SkillLink => "“{file}”是链接或不是普通文件，因此没有添加这个文件夹。",
        Key::SkillFolderTooLarge => "这个文件夹太大，不能作为技能（超过 500 个文件或 20 MB）。",
        Key::SkillFileGone => "技能里没有这个文件。",
        Key::SkillFileTooLarge => "这个文件超过 {size} KB。",
        Key::SkillFileNotText => "这个文件不是文本文件。",
        Key::SkillFileText => "技能的文件是不超过 1 MB 的文本。",
        Key::SkillPath => "技能里不能使用这个路径。",
        Key::SkillTooManyFiles => "一个技能最多有 500 个文件。",
        Key::SkillOff => "这个技能在此项目中已关闭。",
    })
}
