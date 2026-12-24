//! 简体中文: `None` shows en-AU's words. Terms and style: GLOSSARY.md.

use super::Key;

// `None`: a key not translated here yet, or words that stay as they are (a product name)
#[allow(
    clippy::match_same_arms,
    clippy::unnecessary_wraps,
    clippy::too_many_lines
)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    Some(match key {
        // The panels and words they share
        Key::Assistant => "助理",
        Key::Agent => "智能体",
        Key::LocalAgents => "本地智能体",
        Key::Review => "审阅",
        Key::ApplyAll => "全部应用",
        Key::Apply => "应用",
        Key::Reject => "拒绝",
        Key::Done => "完成",
        Key::NotNow => "稍后再说",
        Key::Stop => "停止",
        Key::Send => "发送",
        Key::Working => "正在处理…",
        Key::Starting => "正在启动…",
        Key::Stopping => "正在停止…",
        Key::ListSeparator => "、",
        Key::ListMore => "…",
        Key::Yes => "是",
        Key::No => "否",
        Key::ChooseShort => "选择",
        Key::SettingsAgents => "设置 › 智能体",
        // Local agents tab
        Key::LocalRan => "已运行 {command}",
        Key::ATool => "工具",
        Key::Direct => "直接",
        Key::Isolated => "隔离",
        Key::WorksOnCopy => "在副本上工作",
        Key::LocalModeTip => {
            "隔离：智能体在副本上工作，由你审阅它的变更；你尚未允许的指示文件（AGENTS.md、CLAUDE.md 等）不会放进副本。直接：智能体直接编辑你的项目，每项任务前都会保存检查点，并在项目中读取这些文件。"
        }
        Key::WindowsLimits => {
            "在 Windows 上，本地智能体会在项目的副本上工作，再由你应用想要的变更：直接编辑和 Spectrum 的工具（编译、大纲、书目）只适用于 Mac。"
        }
        Key::CouldNotStart => "无法启动智能体。",
        Key::HostAllowed => "已允许。智能体从现在起可以连接到这个主机。",
        Key::AskAgentForTask => {
            "请智能体处理一项任务。它会在项目的隔离副本上工作，再由你应用想要的变更。"
        }
        Key::AskNamedForTask => {
            "请 {name} 处理一项任务。它会在项目的隔离副本上工作，再由你应用想要的变更。"
        }
        Key::AgentNeedsInput => "智能体需要你的回复。",
        Key::NoLocalAgent => "尚未设置本地智能体",
        Key::NoLocalAgentHelp => {
            "Claude Code、Codex、Gemini CLI 和这台电脑上的其他智能体会在这里，于项目的隔离副本中工作。请到“设置 › 智能体”设置一个。"
        }
        Key::SetUpAgents => "设置智能体…",
        Key::NewSession => "新建会话",
        Key::AllowStep => "要允许“{step}”吗？",
        Key::AllowThisStep => "要允许这个步骤吗？",
        Key::Allow => "允许",
        Key::ApprovePlanAsk => "智能体请你批准它的计划。",
        Key::Approve => "批准",
        Key::HostRefused => "智能体无法连接到 {host}：它不在允许的主机列表上。",
        Key::AllowIt => "允许",
        Key::AgentAsksQuestion => "智能体提出了一个问题。",
        Key::Skip => "跳过",
        Key::AgentAsksDetails => "智能体需要更多信息。",
        Key::Decline => "婉拒",
        Key::OneFileChanged => "已变更 1 个文件：{files}",
        Key::OneFileChangedInProject => "已在你的项目中变更 1 个文件：{files}",
        Key::FilesChanged => "已变更 {n} 个文件：{files}",
        Key::FilesChangedInProject => "已在你的项目中变更 {n} 个文件：{files}",
        Key::Mode => "模式",
        Key::DirectHelp => {
            "智能体可以直接修改你的项目，每项任务前都会保存检查点。它会读取项目中的 AGENTS.md 和其他指示文件，隔离模式则不会放入这些文件。"
        }
        // Local agents' forms
        Key::YourAnswer => "你的回答",
        Key::ChooseOrType => "选择，或输入你自己的回答",
        Key::ContinueAtUrl => "前往 {url} 继续。只有在你信任这个智能体和网站时才继续。",
        Key::ContinuedOnWebsite => "我已在网站上继续",
        Key::Submit => "提交",
        // Threads and chats
        Key::ThreadNameBad => "这个对话的名称不是 Spectrum 产生的。",
        Key::ThreadGone => "这个对话已不存在。",
        Key::ThreadUnreadable => "无法读取这个对话的文件。",
        Key::UntitledThread => "未命名对话",
        Key::UntitledChat => "未命名聊天",
        Key::ResumeSteps => "智能体已达 25 个步骤的上限而停止。",
        Key::ResumeCut => "回答因模型的输出上限而中断。",
        Key::ResumeStopped => "你已停止智能体。它已完成的部分会保留。",
        Key::ResumeBudget => "智能体已达这个对话的 token 预算而停止。它已完成的部分会保留。",
        Key::ResumeFailed => "运行因请求失败而停止。它已完成的部分会保留。",
        // Agent workspace
        Key::TaskLiteratureSweep => "文献搜索",
        Key::TaskRelatedWork => "相关研究",
        Key::TaskCitationAudit => "引用检查",
        Key::TaskManuscriptReview => "稿件审阅",
        Key::TaskVerifyClaims => "核查主张",
        Key::EffortStatus => "推理强度：{effort} • ${cost}",
        Key::Threads => "对话",
        Key::NewThread => "新建对话",
        Key::EditChatTitle => "{title}（编辑对话）",
        Key::SpectrumAgentTab => "Spectrum 智能体",
        Key::LocalAgentsTab => "本地智能体",
        Key::ProposesChanges => "Spectrum 智能体只会提出变更：在你应用之前不会写入任何内容",
        Key::BackToPdf => "回到 PDF",
        Key::StartHeading => "今天想做些什么？",
        Key::WorkingOn => "正在处理“{name}”",
        Key::YouSaid => "你：{text}",
        Key::OnePicture => "1 张图片",
        Key::Pictures => "{n} 张图片",
        Key::Thinking => "思考过程",
        Key::SuggestedTodo => "建议的待办事项：{text}",
        Key::Add => "加入",
        Key::RememberLine => "为这个项目记住：{line}",
        Key::CheckpointRow => "检查点 {number} · {label}",
        Key::Restore => "还原",
        Key::Continue => "继续",
        Key::Plan => "计划",
        Key::PlanToTodos => "将未完成的步骤存为待办事项",
        Key::BuildBroken => "应用变更后，文件无法编译。",
        Key::FixWithAi => "用 AI 修正",
        Key::AskPlaceholder => "询问智能体，或输入 /",
        Key::AnswerPlaceholder => "或用你自己的话回答",
        Key::EffortRecommended => "建议",
        Key::EffortFast => "快速",
        Key::EffortNone => "无",
        Key::EffortMinimal => "最少",
        Key::EffortLow => "低",
        Key::EffortMedium => "中",
        Key::EffortHigh => "高",
        Key::EffortXhigh => "极高",
        Key::EffortMax => "最高",
        Key::OverlapsEdits => "与你的编辑重叠",
        Key::CompileLog => "编译记录",
        Key::OpenTodos => "{n} 个未完成的待办事项",
        Key::Picture => "图片",
        Key::RemovePicture => "移除图片",
        Key::ModelAndEffort => "模型与推理强度",
        Key::ModelHeading => "模型",
        Key::EffortHeading => "推理强度",
        Key::ManageModels => "管理模型…",
        Key::PlanTip => "先规划再编辑：智能体会先阅读，再请你批准计划",
        Key::AddPictures => "加入图片",
        Key::AddPicturesTip => "加入图片（最多 4 张），或在这里粘贴或拖放",
        // The agent's usage row
        Key::DurationSeconds => "{s} 秒",
        Key::DurationMinutes => "{m} 分 {s} 秒",
        Key::DurationHours => "{h} 小时 {m} 分",
        Key::Under => "少于 {price}",
        Key::Tokens => "{n} tok",
        Key::OneTurn => "{n} 轮",
        Key::Turns => "{n} 轮",
        Key::OneStep => "{n} 个步骤",
        Key::Steps => "{n} 个步骤",
        Key::TurnsRow => "轮数",
        Key::StepsRow => "步骤（工具调用）",
        Key::TimeWorking => "工作时间",
        Key::AveragePerTurn => "每轮平均",
        Key::LastTurn => "上一轮",
        Key::ThreadStats => "对话统计",
        Key::CachePercent => "缓存 {percent}%",
        Key::CacheHit => "缓存命中率",
        Key::UncachedInput => "未缓存的输入",
        Key::CachedInput => "已缓存的输入",
        Key::Output => "输出",
        Key::Estimated => "约 {amount}",
        Key::CostReported => "服务供应商报告的费用",
        Key::EstimatedCost => "估计费用（{currency}）",
        Key::EstimateNote => {
            "按你在“设置 › 模型”中设置的价格估计；未设置的则以 models.dev 的美元价格估计。服务供应商的账单可能不同。"
        }
        Key::EstimateNoteCurrencies => {
            "按你在“设置 › 模型”中设置的价格估计；未设置的则以 models.dev 的美元价格估计。各以其价格的币种计算，不会相加。服务供应商的账单可能不同。"
        }
        Key::NoCost => "未显示费用：请在“设置 › 模型”中为 {model} 设置价格，即可看到估计。",
        Key::NoCostThisModel => "未显示费用：请在“设置 › 模型”中为这个模型设置价格，即可看到估计。",
        Key::TokenUsage => "Token 用量",
        Key::ContextUsed => "已使用 {percent}% 的上下文",
        Key::InTheContext => "上下文中",
        Key::FreeSpace => "剩余空间",
        Key::ContextNearlyFull => "快满了：下一项任务请开始新的对话。",
        Key::ContextNote => {
            "以上一轮最后一次调用模型时为准，占 models.dev 提供的该模型上下文长度。"
        }
        // The Spectrum agent's transcript and cards
        Key::StepReadFile => "读取文件",
        Key::StepRead => "读取“{about}”",
        Key::StepListFiles => "列出项目的文件",
        Key::StepListFilesIn => "列出“{about}”中的文件",
        Key::StepEditFile => "编辑文件",
        Key::StepEdit => "编辑“{about}”",
        Key::StepProposeChange => "提议变更",
        Key::StepProposeChangeTo => "提议变更“{about}”",
        Key::StepProposeDeleteFile => "提议删除文件",
        Key::StepProposeDelete => "提议删除“{about}”",
        Key::StepCompile => "编译草稿",
        Key::StepCompiled => "已编译草稿：{line}",
        Key::StepReadLog => "读取编译记录",
        Key::StepSearchProject => "搜索项目",
        Key::StepSearchProjectFor => "在项目中搜索“{about}”",
        Key::StepProjectMap => "读取项目概览",
        Key::StepBibEntries => "列出书目",
        Key::StepSearchBib => "搜索书目",
        Key::StepSearchBibFor => "在书目中搜索“{about}”",
        Key::StepSearchWeb => "搜索网络",
        Key::StepSearchWebFor => "在网络上搜索“{about}”",
        Key::StepSearchLiterature => "搜索文献",
        Key::StepSearchLiteratureFor => "在文献中搜索“{about}”",
        Key::StepGetBibtex => "获取 BibTeX",
        Key::StepGetBibtexFor => "获取“{about}”的 BibTeX",
        Key::StepCheckReferences => "对照来源检查参考文献",
        Key::StepReadPaper => "阅读论文",
        Key::StepRecordClaim => "记录已核查的主张",
        Key::StepRecordClaimAt => "记录“{about}”处的主张",
        Key::StepLoadSkill => "加载技能",
        Key::StepLoadSkillNamed => "加载技能“{about}”",
        Key::StepReadSkillFile => "读取技能的文件",
        Key::StepReadSkillFileNamed => "读取技能文件“{about}”",
        Key::StepListTodos => "列出待办事项",
        Key::StepSuggestTodo => "建议待办事项",
        Key::StepSuggestTodoNamed => "建议待办事项“{about}”",
        Key::StepLookAtPage => "查看页面",
        Key::StepLookAtFigure => "查看图表",
        Key::StepLookAt => "查看“{about}”",
        Key::YouStoppedHere => "你在这里停止了智能体。",
        Key::RetryIn => "服务供应商繁忙中。{s} 秒后重试，第 {attempt} 次，共 {of} 次…",
        Key::RetryNow => "服务供应商繁忙中。正在重试，第 {attempt} 次，共 {of} 次…",
        Key::StoppedBeforeFinished => "智能体完成前就已停止。",
        Key::RequestFailed => "请求失败：{error}",
        Key::AiRequestFailed => "AI 请求失败。",
        Key::NoSettings => "Spectrum 找不到它的设置。",
        Key::ChooseModel => "请在“设置 › AI 服务供应商”中为智能体选择模型。",
        Key::ReviewPlan => "审阅智能体的计划",
        Key::ApproveAndRun => "批准并运行",
        Key::ApproveEachFile => "批准，每个文件前先询问",
        Key::EditAsText => "以文字编辑",
        Key::KeepPlanning => "继续规划",
        Key::Answer => "回答",
        Key::Cancel => "取消",
        Key::NextFileReady => "{path} 的变更已准备好。请审阅，然后继续下一个文件。",
        Key::GoOn => "继续",
        Key::StopHere => "到此为止",
        Key::DidNotCompile => "无法编译。",
        Key::NoCompilersYet => "尚未找到编译器。",
        Key::Before => "之前",
        Key::After => "之后",
        Key::CompilingAsIs => "正在编译当前的项目…",
        Key::AsIsFailed => "当前的项目无法编译。",
        Key::CompilingWithChanges => "正在编译应用变更后的项目…",
        Key::WithChangesFailed => "应用变更后的项目无法编译。",
        Key::SteerNow => "立即引导",
        Key::Steering => "引导中",
        Key::Queued => "已排入队列",
        Key::Remove => "移除",
        // Assistant chats
        Key::ChatNotDeleted => "无法删除对话：{error}",
        Key::History => "历史记录",
        Key::NoMatchingChats => "没有匹配的对话",
        Key::NoChatsYet => "尚无对话",
        Key::NewChat => "新建对话",
        Key::DeleteChat => "删除对话",
        Key::DeleteChatAsk => "要删除“{title}”吗？",
        Key::DeleteChatDetail => {
            "这段对话会从这个项目移除。项目在 GitHub 上时，那里的历史记录会保留先前的副本。"
        }
        Key::Delete => "删除",
        // Local sessions and their unfinished applies
        Key::Sessions => "会话",
        Key::PutBackOne => "已将 1 个文件还原为中断的应用之前的状态。",
        Key::PutBackMany => "已将 {n} 个文件还原为中断的应用之前的状态。",
        Key::ApplyInterruptedOne => {
            "应用 1 个文件时中断了（{names}）。要撤销它先前的内容，且不覆盖较新的编辑吗？"
        }
        Key::ApplyInterruptedMany => {
            "应用 {n} 个文件时中断了（{names}）。要撤销它们先前的内容，且不覆盖较新的编辑吗？"
        }
        Key::RecoverOne => "撤销 1 个文件",
        Key::RecoverMany => "撤销 {n} 个文件",
        Key::KeepAsTheyAre => "保持现状",
        Key::NamesAndMore => "{names} 及另外 {n} 个",
        // Use from another agent
        Key::CouldNotOffer => "无法提供工具：{error}",
        Key::AnotherAgent => "其他智能体",
        Key::AnotherAgentOn => "其他智能体 · 打开",
        Key::ToolsOffered => "这个项目的工具已提供给其他智能体",
        Key::UseToolsElsewhere => "从其他智能体使用 Spectrum 的工具",
        Key::UseFromAnotherAgent => "从其他智能体使用",
        Key::OutsideHelp => {
            "你自己运行的智能体（例如在终端中运行的 Claude Code 或 Codex，或是 Cursor）可以在这个项目上使用 Spectrum 的工具：编译项目、读取它的大纲、标签和书目，以及搜索它的正文和文献。那个智能体会直接在项目文件夹中工作，不在 Spectrum 的隔离环境内。"
        }
        Key::OfferTools => "提供这个项目的工具",
        Key::Offering => "正在提供…",
        Key::OfferHint => {
            "只提供给这台电脑上持有下方密码的程序。每次打开时都会产生新的密码，关闭或退出 Spectrum 时即失效。"
        }
        Key::CopyCommand => "复制命令",
        Key::CursorAndOthers => "Cursor 和其他智能体",
        Key::McpEntryHint => "要加入智能体 MCP 配置文件的服务器项目。",
        Key::CopyConfiguration => "复制设置",
        // Reviewing changes
        Key::AtTheTop => "文件开头",
        Key::AfterLine => "第 {line} 行之后",
        Key::OneLine => "第 {line} 行",
        Key::LinesFromTo => "第 {from} 至 {to} 行",
        Key::TrayOneFile => "1 个文件，",
        Key::TrayFiles => "{n} 个文件，",
        Key::LocalReviewKeys => "J K 移动 · A 应用 · R 拒绝",
        Key::ReviewKeys => "J K 移动 · A 应用 · R 拒绝 · E 编辑 · Esc 关闭",
        Key::KindMoved => "已移动",
        Key::KindNew => "新增",
        Key::KindChanged => "已变更",
        Key::KindDelete => "删除",
        Key::Binary => "二进制文件 · {size}",
        Key::Bytes => "{n} 字节",
        Key::WouldDeleteBin => "智能体会删除这个文件。文件会移到回收站，所以你可以再找回来。",
        Key::WouldDeleteRecycleBin => {
            "智能体会删除这个文件。文件会移到回收站，所以你可以再找回来。"
        }
        Key::MoveToBin => "移到回收站",
        Key::MoveToRecycleBin => "移到回收站",
        Key::KeepTheFile => "保留文件",
        Key::LineEndings => "行尾：{from} → {to}",
        Key::ReviewChanges => "审阅变更",
        Key::Changes => "变更",
        Key::PdfBeforeAfter => "PDF 变更前后",
        Key::RejectAll => "全部拒绝",
        Key::ApplyEdit => "应用编辑",
        Key::KeepMine => "保留我的",
        Key::UseTheAgents => "使用智能体的",
        Key::TakeBoth => "两者都保留",
        Key::Edit => "编辑",
        Key::Accept => "接受",
        Key::YouChangedToo => "智能体读取这几行之后，你也修改过它们。",
        // Local agents' cards (spectrum-ai's agents::words, shown in Settings › Agents and the Local agents tab)
        Key::Unconfined => {
            "在 Windows 上，这个智能体会以你平常的访问权限运行，因为 Windows 的沙箱无法在不开放你的文件的情况下，为 Node 程序提供专属的管道。Spectrum 自己的智能体和编译器仍维持隔离。"
        }
        Key::DirectFellBack => {
            "Windows 不提供直接编辑，所以这个会话会在副本上工作。再由你应用想要的变更。"
        }
        Key::TerminalApp => "终端",
        Key::AgoSomeTime => "一段时间前",
        Key::AgoJustNow => "刚才",
        Key::AgoMinute => "{n} 分钟前",
        Key::AgoMinutes => "{n} 分钟前",
        Key::AgoHour => "{n} 小时前",
        Key::AgoHours => "{n} 小时前",
        Key::AgoDay => "{n} 天前",
        Key::AgoDays => "{n} 天前",
        Key::KeyWordApiKey => "API 密钥",
        Key::KeyWordToken => "个人访问令牌",
        Key::FoundReady => "它已在隔离环境中启动并打开会话。",
        Key::FoundRefusedKey => "它拒绝了已保存的 {key}。",
        Key::FoundRefusedLogin => "它拒绝了复制的登录凭据。",
        Key::FoundSignInMethods => "它已启动并要求登录（{methods}）。",
        Key::FoundSignIn => "它已启动并要求登录。",
        Key::FoundError => "它回复了错误。",
        Key::FoundTimeout => "它在 30 秒内没有响应。",
        Key::FoundExited => "它在响应前就停止了。",
        Key::FoundNotAcp => "它没有以 ACP 智能体的方式响应。",
        Key::FoundFailed => "测试失败。",
        Key::LastTest => "上次测试（{ago}）：{found}",
        Key::AppWithoutAgent => "已安装 {app}，但它的智能体模式需要 {name} CLI。",
        Key::NoIsolation => "这台电脑无法使用智能体隔离。",
        Key::ChosenNotFound => "找不到你选择的程序。",
        Key::NeedsNotFound => "需要 {name}，但找不到。",
        Key::NotFoundHere => "在这台电脑上找不到。",
        Key::InstalledNeeds => "已安装 {installed}，需要 {needed}。",
        Key::InstallAdapterLine => "安装 ACP 适配器，即可在这里使用 {name}。",
        Key::VersionTested => "版本 {version}，测试时间：{ago}",
        Key::TestedAgo => "测试时间：{ago}",
        Key::SessionOpenedTested => "已打开会话，测试时间：{ago}。尚未设置密钥或登录凭据。",
        Key::SetUpNotTested => "已设置，尚未测试。",
        Key::RefusedKey => "它拒绝了已保存的 {key}。",
        Key::RefusedLogin => "它拒绝了复制的登录凭据。",
        Key::AskedSignIn => "它要求登录。",
        Key::FoundSignInCopyOrKey => "已找到。请登录、复制登录凭据或加入密钥。",
        Key::FoundAddKey => "已找到。请加入它的 {key}。",
        Key::StepPlanned => "{name} 会在之后的版本通过它的官方平台连接。",
        Key::StepNativeExe => {
            "Windows 隔离只会启动原生 .exe 程序。请选择智能体的 .exe，或用它的 Windows 安装程序安装。"
        }
        Key::StepChosenGone => "找不到 {command}。请重新选择 {name} 的程序，或按“自动查找”。",
        Key::StepInstallFirst => "请先安装 {name}。",
        Key::StepInstallFirstThenAdapter => "请先安装 {name}，再安装适配器。",
        Key::StepAppInstallIt => "{line} 请安装后按“再次检查”。",
        Key::StepInstallCheck => "请安装 {name}，然后按“再次检查”。",
        Key::StepUpdateAdapter => {
            "这个版本的 Spectrum 使用 {name} 的适配器 {needed}，而当前安装的是 {installed}。请更新它，才能在这里使用 {name}。Spectrum 之后会再测试一次。"
        }
        Key::StepRefusedKey => "{name} 拒绝了已保存的 {key}。请粘贴新的，然后按“保存密钥”。",
        Key::StepRefusedLoginCommand => {
            "{name} 拒绝了复制的登录凭据：它可能已过期或已退出登录。请在 {terminal} 中再次运行登录命令，然后按“复制现有的登录凭据”。"
        }
        Key::StepRefusedLogin => {
            "{name} 拒绝了复制的登录凭据：它可能已过期或已退出登录。请重新登录，然后按“复制现有的登录凭据”。"
        }
        Key::StepLoginFound => "在这台电脑上找到 {name} 的登录凭据。请将它复制到 Spectrum。",
        Key::StepSignInThenTest => {
            "请登录、复制登录凭据或加入密钥，然后按“测试”。有些智能体不需要这些也能使用。"
        }
        Key::StepSignInApp => "请在 {name} App 中登录，然后按“复制现有的登录凭据”。",
        Key::StepRunSignInOrKey => {
            "请在 {terminal} 中运行登录命令，然后按“复制现有的登录凭据”，或加入你的 {key}。"
        }
        Key::StepRunSignIn => "请在 {terminal} 中运行登录命令，然后按“复制现有的登录凭据”。",
        Key::StepAddKey => "请加入你的 {name} {key}，然后按“保存密钥”。",
        Key::StepOpenedKeyOrLogin => {
            "{name} 已启动并打开会话，但 Spectrum 没有它的密钥或登录凭据，所以任务可能会要求登录。请加入你的 {key} 或复制它的登录凭据。"
        }
        Key::StepOpenedKey => {
            "{name} 已启动并打开会话，但 Spectrum 没有它的密钥或登录凭据，所以任务可能会要求登录。请加入你的 {key}。"
        }
        Key::StepPressTest => "按“测试”以确认 {name} 能在隔离环境中启动。",
        Key::StepPressTestStarts => "按“测试”以确认 {name} 能启动。",
        Key::StepTimeout => {
            "{name} 在 30 秒内没有响应。请确认它能在 {terminal} 中启动，然后再按一次“测试”。"
        }
        Key::StepExited => {
            "{name} 在响应前就停止了。请查看“详细信息”。如果它需要其他文件夹，请在“高级”中加入。"
        }
        Key::NoMessage => "没有消息",
        Key::StepAnsweredError => "{name} 回复了错误：{detail}",
        Key::FullStop => "。",
        Key::StepNotAcp => {
            "这个程序没有以 ACP 智能体的方式响应。请选择正确的程序，或检查启动器的参数。"
        }
        Key::StepKimiArchived => {
            "这是已归档的 Kimi CLI。请安装 Kimi Code，运行 kimi migrate，然后按“测试”。"
        }
        Key::SourceNotFound => "找不到",
        Key::SourceChosen => "由你选择",
        Key::SourceSpectrum => "由 Spectrum 安装",
        Key::SourceApp => "在 {app} App 中找到",
        Key::SourceFoundAuto => "自动找到",
        Key::SourceFoundIn => "在 {place} 中找到",
        Key::PlannedWorkBuddy => {
            "WorkBuddy 需要已注册的应用密钥，但桌面应用不能存放这种密钥，因此会在之后的版本通过它的官方平台连接，并支持远程使用。"
        }
        Key::WindowsOpenCode => {
            "OpenCode 2 会在自行选择的端口上启动本地服务器，而 Windows 的隔离不会开放这个端口。它在 Mac 上可以使用。"
        }
        Key::ExperimentalQoder => {
            "ACP 注册表已暂停收录 Qoder，因为它的某些版本无法以 ACP 启动。“测试”会检查你安装的版本。"
        }
        Key::ExperimentalPi => {
            "使用社区制作的适配器。Pi 会自行编辑文件和运行命令，因此 Spectrum 无法实时显示这些操作，Pi 也用不到 Spectrum 的工具。"
        }
        Key::ExperimentalZCode => {
            "使用社区制作的适配器，它通过 ZCode 内部的应用服务器运行。这个适配器还会安装约 330 MB 由其他发布者提供的软件包，包括一个社区制作的 DeepSeek 代理框架。ZCode 的默认模式会不经询问就操作，因此 Spectrum 始终以 build 模式启动它。"
        }
        Key::ChipPlanned => "规划中",
        Key::ChipUnavailable => "无法使用",
        Key::ChipNotInstalled => "未安装",
        Key::ChipUpdateNeeded => "需要更新",
        Key::ChipAdapterNeeded => "需要适配器",
        Key::ChipReady => "就绪",
        Key::ChipSessionOpened => "已打开会话",
        Key::ChipSignInNeeded => "需要登录",
        Key::ChipTestFailed => "测试失败",
        Key::ChipNotTested => "尚未测试",
        Key::GroupSetUp => "已设置",
        Key::GroupFinish => "完成设置",
        Key::GroupUnavailableWindows => "在 Windows 上无法使用",
        Key::SupportSupported => "支持",
        Key::SupportUntested => "未经测试",
        Key::SupportSupportedMeaning => "已在 Spectrum 的隔离环境中用于实际任务。",
        Key::SupportUntestedMeaning => "Spectrum 可以启动它，但尚未在隔离环境中用于实际任务。",
        // The workspace's agent and Assistant, the Assistant panel, instructions
        Key::SelectedLine => "已选中 {lines} 行",
        Key::SelectedLines => "已选中 {lines} 行",
        Key::SelectedNameLine => "{name} · 已选中 {lines} 行",
        Key::SelectedNameLines => "{name} · 已选中 {lines} 行",
        Key::AddedTodo => "已新增待办事项",
        Key::AddedTodos => "已新增 {n} 个待办事项",
        Key::RestoreAsk => "要将项目还原到这些 AI 变更之前吗？",
        Key::RestoreDetail => {
            "你的文件会回到这个检查点时的样子。当前的内容会先保存为检查点，让你之后可以回来。"
        }
        Key::RestoredCheckpoint => "已还原检查点",
        Key::CouldNotWrite => "无法写入 {path}",
        Key::AgentIsWorking => "智能体正在处理",
        Key::ReviewWhenFinished => "请等它完成后再审阅这些变更。",
        Key::PartChanged => "这部分在建议之后已有变更",
        Key::AskAgain => "请再请助理针对当前的文字提出变更。",
        Key::EffortDefault => "默认",
        Key::EffortMed => "中",
        Key::ReferencesHelper => "参考文献助手",
        Key::Close => "关闭",
        Key::Latest => "最新内容",
        Key::EndSessionTitle => "要结束这个会话吗？",
        Key::EndSessionBody => "智能体所做、你尚未应用的变更会丢弃。你的项目保持不变。",
        Key::EndSession => "结束会话",
        Key::CompareStale => "变更或文件已和编译时不同。",
        Key::CompileAgain => "重新编译",
        Key::FieldRequired => "必填",
        Key::FieldNumber => "数字",
        Key::FieldWholeNumber => "整数",
        Key::FieldOneOf => "请从选项中选择",
        Key::Translate => "翻译",
        Key::Scope => "范围",
        Key::ScopeSelection => "选区或当前文件",
        Key::ScopeProject => "整个项目（Spectrum 智能体）",
        Key::Polish => "润饰",
        Key::Rewrite => "改写",
        Key::Restructure => "调整结构",
        Key::ExplainErrors => "解释错误",
        Key::ThinkingNow => "正在思考…",
        Key::PreparingChanges => "正在准备变更…",
        Key::CutOff => "回答因输出上限而被截断。",
        Key::ContinueInAgent => "在 Spectrum 智能体中继续",
        Key::DoesNotBuild => "应用变更后，文件无法编译。",
        Key::AssistantEmpty => {
            "询问打开中的文件、选区或编译记录。变更会显示在编辑器中，由你接受或拒绝。"
        }
        Key::ReviewSideBySide => "并排审阅",
        Key::AssistantPlaceholder => "询问这个文件，或选择上方的快捷操作",
        Key::SearchChats => "搜索对话",
        Key::OpenFileFirst => "请先打开文件。",
        Key::NoCompileLog => "还没有编译记录。请先编译。",
        Key::Stopped => "已停止。",
        Key::NoChangesOffered => "这个回答没有提供任何变更。",
        Key::EmptyAnswer => "模型返回了空白的回答。",
        Key::PlacedOne => "“{file}”中有 1 项变更，已显示在编辑器中，由你接受或拒绝。",
        Key::PlacedMany => "“{file}”中有 {n} 项变更，已显示在编辑器中，由你接受或拒绝。",
        Key::UnplacedOne => "有 1 项变更无法放入：它要变更的文字已不在当前的“{file}”中。",
        Key::UnplacedMany => "有 {n} 项变更无法放入：它们要变更的文字已不在当前的“{file}”中。",
        Key::TwoSentences => "{first}{second}",
        Key::AlreadySettled => "这些变更都已处理完毕。",
        Key::MovedOne => "1 项变更已移到 PDF 旁的智能体审阅中。",
        Key::MovedMany => "{n} 项变更已移到 PDF 旁的智能体审阅中。",
        Key::CreateFileAsk => "要创建 {file} 吗？",
        Key::CreateFileDetail => {
            "放在项目最上层的简短文件，写下你给智能体的长期指示：拼写、风格、绝对不能动的地方。每次请求时都会提供给助理和 Spectrum 智能体，大多数本地智能体也会自行读取。你可以自由编辑。"
        }
        Key::Create => "创建",
        Key::DefaultInstructions => "默认指示",
        Key::EditPersonas => "编辑角色…",
        Key::CreateAgentsMdTip => "创建 AGENTS.md：你在这个项目中给智能体的长期指示",
        Key::AgentsMdInUseAssistant => "AGENTS.md 使用中：每次请求都会提供给助理",
        Key::AgentsMdInUseAgent => "AGENTS.md 使用中：每次请求都会提供给智能体",
        Key::AgentsMdUnusedAssistant => {
            "AGENTS.md 是随项目而来，或在 Spectrum 之外被修改过：在你使用它之前，不会提供给助理"
        }
        Key::AgentsMdUnusedAgent => {
            "AGENTS.md 是随项目而来，或在 Spectrum 之外被修改过：在你使用它之前，不会提供给智能体"
        }
        Key::UseIt => "使用",
        Key::SkillChipTip => "这个技能会随下一条消息发送；点击即可移除",
        Key::MemoryTip => "项目指示与记忆：AGENTS.md、记住的内容、其他智能体的文件",
        Key::Memory => "记忆",
        Key::NoSkillsOn => "这个项目没有打开任何技能。请到“设置 › 技能”中打开。",
        Key::NoSkillNamed => "没有这个名称的技能。",
        Key::ReviewBarLabel => {
            "审阅助理的变更：J 和 K 移动，A 接受，R 拒绝，E 编辑，Escape 回到文字。显示 {n} 项。"
        }
        Key::OneChangeToReview => "1 项变更待审阅",
        Key::ChangesToReview => "{n} 项变更待审阅",
        Key::KeyMove => "移动",
        Key::KeyAccept => "接受",
        Key::KeyReject => "拒绝",
        Key::KeyEdit => "编辑",
        Key::TheSpectrumAgent => "Spectrum 智能体",
        Key::ListAnd => "{rest} 和 {last}",
        Key::MemoryPlaceholder => "一行要让助理和智能体记住的内容",
        Key::NoneYet => "尚无",
        Key::InUse => "使用中",
        Key::NotInUse => "未使用",
        Key::AgentsMdNoneHelp => {
            "放在项目最上层的简短文件，写下你给智能体的长期指示：拼写、风格、绝对不能动的地方。"
        }
        Key::AgentsMdInUseHelp => {
            "每次请求时都会提供给助理和 Spectrum 智能体；大多数本地智能体也会自行读取。"
        }
        Key::AgentsMdUnusedHelp => {
            "它是随项目而来，或在 Spectrum 之外被修改过，所以在你读过并选择“使用”之前，不会提供给助理。"
        }
        Key::Open => "打开",
        Key::OnlyFirstChars => "只会提供前 {n} 个字符。",
        Key::RememberedHeading => "为这个项目记住的内容 · {n} / {max}",
        Key::MemoryHelp => {
            "只保存在这台电脑上，每行最多 {max} 个字符。智能体建议的内容，只有在你加入后才会保留。"
        }
        Key::Save => "保存",
        Key::OtherFilesHeading => "其他智能体的指示文件",
        Key::NoOtherFiles => {
            "这个项目没有这类文件（CLAUDE.md、GEMINI.md、Copilot 和 Cursor 的规则、.agents、.pi、.qoder 等）。"
        }
        Key::OtherFilesHelp => {
            "本地智能体会把这些文件当作指示读取。它们是随项目而来，或在 Spectrum 之外被修改过，所以在你允许当前的内容之前，隔离会话不会把它们放进智能体的副本；内容变更时会再次询问。"
        }
        Key::OtherFilesHelpWaiting => {
            "本地智能体会把这些文件当作指示读取。它们是随项目而来，或在 Spectrum 之外被修改过，所以在你允许当前的内容之前，隔离会话不会把它们放进智能体的副本；内容变更时会再次询问。有 {n} 个文件等你决定。"
        }
        Key::LeaveAllOut => "全部排除",
        Key::AllowAll => "全部允许",
        Key::FileAllowed => "已允许",
        Key::FileLeftOut => "已排除",
        Key::FileNew => "新的",
        Key::ReadBy => "读取者：{names}",
        Key::LeaveOut => "排除",
        Key::Reading => "正在读取…",
        Key::ProjectInstructions => "项目指示",
        Key::ThreadTooLarge => "这个对话太大，无法保存（超过 5 MB）。请开始新的对话。",
        Key::PictureLeftOut => "有图片未加入",
        Key::PictureUnreadable => "图片必须是不超过 5 MB 的 PNG、JPEG、WebP 或 GIF。",
        Key::PicturesTooMany => "一条消息最多可附 4 张图片。",
        Key::Added => "已加入",
        Key::EffortOnly => "推理强度：{effort}",
        Key::RepeatedOne => "有 1 项变更的文字在“{file}”中出现不止一次：请确认它放在正确的位置。",
        Key::RepeatedMany => {
            "有 {n} 项变更的文字在“{file}”中出现不止一次：请确认它们放在正确的位置。"
        }
    })
}
