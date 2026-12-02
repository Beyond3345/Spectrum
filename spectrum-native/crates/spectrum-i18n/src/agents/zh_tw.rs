//! 繁體中文（台灣）: `None` shows en-AU's words. Terms and style: GLOSSARY.md.

use super::Key;

// `None`: a key not translated here yet, or words that stay as they are (a product name)
#[allow(clippy::match_same_arms, clippy::unnecessary_wraps)]
pub(super) fn text(key: Key) -> Option<&'static str> {
    Some(match key {
        // The panels and words they share
        Key::Assistant => "助理",
        Key::Agent => "代理程式",
        Key::LocalAgents => "本機代理程式",
        Key::Review => "審閱",
        Key::ApplyAll => "全部套用",
        Key::Apply => "套用",
        Key::Reject => "拒絕",
        Key::Done => "完成",
        Key::NotNow => "稍後再說",
        Key::Stop => "停止",
        Key::Send => "傳送",
        Key::Working => "正在處理⋯",
        Key::Starting => "正在啟動⋯",
        Key::Stopping => "正在停止⋯",
        Key::ListSeparator => "、",
        Key::ListMore => "⋯",
        Key::Yes => "是",
        Key::No => "否",
        Key::ChooseShort => "選擇",
        Key::SettingsAgents => "設定 › 代理程式",
        // Local agents tab
        Key::LocalRan => "已執行 {command}",
        Key::ATool => "工具",
        Key::Direct => "直接",
        Key::Isolated => "隔離",
        Key::LocalModeTip => {
            "隔離：代理程式在副本上工作，由你審閱它的變更；你尚未允許的指示檔案（AGENTS.md、CLAUDE.md 等）不會放進副本。直接：代理程式直接編輯你的專案，每項任務前都會儲存檢查點，並在專案中讀取這些檔案。"
        }
        Key::WindowsLimits => {
            "在 Windows 上，本機代理程式會在專案的副本上工作，再由你套用想要的變更：直接編輯和 Spectrum 的工具（編譯、大綱、書目）只適用於 Mac。"
        }
        Key::CouldNotStart => "無法啟動代理程式。",
        Key::HostAllowed => "已允許。代理程式從現在起可以連線到這個主機。",
        Key::AskAgentForTask => {
            "請代理程式處理一項任務。它會在專案的隔離副本上工作，再由你套用想要的變更。"
        }
        Key::AskNamedForTask => {
            "請 {name} 處理一項任務。它會在專案的隔離副本上工作，再由你套用想要的變更。"
        }
        Key::AgentNeedsInput => "代理程式需要你的回覆。",
        Key::NoLocalAgent => "尚未設定本機代理程式",
        Key::NoLocalAgentHelp => {
            "Claude Code、Codex、Gemini CLI 和這台電腦上的其他代理程式會在這裡，於專案的隔離副本中工作。請到「設定 › 代理程式」設定一個。"
        }
        Key::SetUpAgents => "設定代理程式⋯",
        Key::NewSession => "新增工作階段",
        Key::AllowStep => "要允許「{step}」嗎？",
        Key::AllowThisStep => "要允許這個步驟嗎？",
        Key::Allow => "允許",
        Key::ApprovePlanAsk => "代理程式請你核准它的計畫。",
        Key::Approve => "核准",
        Key::HostRefused => "代理程式無法連線到 {host}：它不在允許的主機清單上。",
        Key::AllowIt => "允許",
        Key::AgentAsksQuestion => "代理程式提出了一個問題。",
        Key::Skip => "略過",
        Key::AgentAsksDetails => "代理程式需要更多資訊。",
        Key::Decline => "婉拒",
        Key::OneFileChanged => "已變更 1 個檔案：{files}",
        Key::OneFileChangedInProject => "已在你的專案中變更 1 個檔案：{files}",
        Key::FilesChanged => "已變更 {n} 個檔案：{files}",
        Key::FilesChangedInProject => "已在你的專案中變更 {n} 個檔案：{files}",
        Key::Mode => "模式",
        Key::DirectHelp => {
            "代理程式可以直接修改你的專案，每項任務前都會儲存檢查點。它會讀取專案中的 AGENTS.md 和其他指示檔案，隔離模式則不會放入這些檔案。"
        }
        // Local agents' forms
        Key::YourAnswer => "你的回答",
        Key::ChooseOrType => "選擇，或輸入你自己的回答",
        Key::ContinueAtUrl => "前往 {url} 繼續。只有在你信任這個代理程式和網站時才繼續。",
        Key::ContinuedOnWebsite => "我已在網站上繼續",
        Key::Submit => "送出",
        // Threads and chats
        Key::ThreadNameBad => "這個對話串的名稱不是 Spectrum 產生的。",
        Key::ThreadGone => "這個對話串已不存在。",
        Key::ThreadUnreadable => "無法讀取這個對話串的檔案。",
        Key::UntitledThread => "未命名對話串",
        Key::UntitledChat => "未命名聊天",
        Key::ResumeSteps => "代理程式已達 25 個步驟的上限而停止。",
        Key::ResumeCut => "回答因模型的輸出上限而中斷。",
        Key::ResumeStopped => "你已停止代理程式。它已完成的部分會保留。",
        Key::ResumeBudget => "代理程式已達這個對話串的 token 預算而停止。它已完成的部分會保留。",
        Key::ResumeFailed => "執行因請求失敗而停止。它已完成的部分會保留。",
        // Agent workspace
        Key::TaskLiteratureSweep => "文獻搜尋",
        Key::TaskRelatedWork => "相關研究",
        Key::TaskCitationAudit => "引用檢查",
        Key::TaskManuscriptReview => "稿件審閱",
        Key::TaskVerifyClaims => "查證論點",
        Key::EffortStatus => "推理強度：{effort} • ${cost}",
        Key::Threads => "對話串",
        Key::NewThread => "新增對話串",
        Key::EditChatTitle => "{title}（編輯對話）",
        Key::SpectrumAgentTab => "Spectrum 代理程式",
        Key::LocalAgentsTab => "本機代理程式",
        Key::ProposesChanges => "Spectrum 代理程式只會提出變更：在你套用之前不會寫入任何內容",
        Key::BackToPdf => "回到 PDF",
        Key::StartHeading => "今天想做些什麼？",
        Key::WorkingOn => "正在處理「{name}」",
        Key::YouSaid => "你：{text}",
        Key::OnePicture => "1 張圖片",
        Key::Pictures => "{n} 張圖片",
        Key::Thinking => "思考過程",
        Key::SuggestedTodo => "建議的待辦事項：{text}",
        Key::Add => "加入",
        Key::RememberLine => "為這個專案記住：{line}",
        Key::CheckpointRow => "檢查點 {number} · {label}",
        Key::Restore => "還原",
        Key::Continue => "繼續",
        Key::Plan => "計畫",
        Key::PlanToTodos => "將未完成的步驟存為待辦事項",
        Key::BuildBroken => "套用變更後，文件無法編譯。",
        Key::FixWithAi => "用 AI 修正",
        Key::AskPlaceholder => "詢問代理程式，或輸入 /",
        Key::AnswerPlaceholder => "或用你自己的話回答",
        Key::EffortRecommended => "建議",
        Key::EffortFast => "快速",
        Key::EffortNone => "無",
        Key::EffortMinimal => "最少",
        Key::EffortLow => "低",
        Key::EffortMedium => "中",
        Key::EffortHigh => "高",
        Key::EffortXhigh => "極高",
        Key::EffortMax => "最高",
        Key::OverlapsEdits => "與你的編輯重疊",
        Key::CompileLog => "編譯記錄",
        Key::OpenTodos => "{n} 個未完成的待辦事項",
        Key::Picture => "圖片",
        Key::RemovePicture => "移除圖片",
        Key::ModelAndEffort => "模型與推理強度",
        Key::ModelHeading => "模型",
        Key::EffortHeading => "推理強度",
        Key::ManageModels => "管理模型⋯",
        Key::PlanTip => "先規劃再編輯：代理程式會先閱讀，再請你核准計畫",
        Key::AddPictures => "加入圖片",
        Key::AddPicturesTip => "加入圖片（最多 4 張），或在這裡貼上或拖放",
        // Assistant chats
        Key::ChatNotDeleted => "無法刪除對話：{error}",
        Key::History => "記錄",
        Key::NoMatchingChats => "沒有相符的對話",
        Key::NoChatsYet => "尚無對話",
        Key::NewChat => "新增對話",
        Key::DeleteChat => "刪除對話",
        Key::DeleteChatAsk => "要刪除「{title}」嗎？",
        Key::DeleteChatDetail => {
            "這段對話會從這個專案移除。專案在 GitHub 上時，那裡的歷史記錄會保留先前的副本。"
        }
        Key::Delete => "刪除",
        // Local sessions and their unfinished applies
        Key::Sessions => "工作階段",
        Key::PutBackOne => "已將 1 個檔案還原為中斷的套用之前的狀態。",
        Key::PutBackMany => "已將 {n} 個檔案還原為中斷的套用之前的狀態。",
        Key::ApplyInterruptedOne => {
            "套用 1 個檔案時中斷了（{names}）。要復原它先前的內容，且不覆寫較新的編輯嗎？"
        }
        Key::ApplyInterruptedMany => {
            "套用 {n} 個檔案時中斷了（{names}）。要復原它們先前的內容，且不覆寫較新的編輯嗎？"
        }
        Key::RecoverOne => "復原 1 個檔案",
        Key::RecoverMany => "復原 {n} 個檔案",
        Key::KeepAsTheyAre => "保持現狀",
        Key::NamesAndMore => "{names} 及另外 {n} 個",
        // Reviewing changes
        Key::AtTheTop => "檔案開頭",
        Key::AfterLine => "第 {line} 行之後",
        Key::OneLine => "第 {line} 行",
        Key::LinesFromTo => "第 {from} 至 {to} 行",
        Key::TrayOneFile => "1 個檔案，",
        Key::TrayFiles => "{n} 個檔案，",
        Key::LocalReviewKeys => "J K 移動 · A 套用 · R 拒絕",
        Key::ReviewKeys => "J K 移動 · A 套用 · R 拒絕 · E 編輯 · Esc 關閉",
        Key::KindMoved => "已移動",
        Key::KindNew => "新增",
        Key::KindChanged => "已變更",
        Key::KindDelete => "刪除",
        Key::Binary => "二進位檔 · {size}",
        Key::Bytes => "{n} 位元組",
        Key::WouldDeleteBin => "代理程式會刪除這個檔案。檔案會移到垃圾桶，所以你可以再找回來。",
        Key::WouldDeleteRecycleBin => {
            "代理程式會刪除這個檔案。檔案會移到資源回收筒，所以你可以再找回來。"
        }
        Key::MoveToBin => "移到垃圾桶",
        Key::MoveToRecycleBin => "移到資源回收筒",
        Key::KeepTheFile => "保留檔案",
        Key::LineEndings => "行尾：{from} → {to}",
        Key::ReviewChanges => "審閱變更",
        Key::Changes => "變更",
        Key::PdfBeforeAfter => "PDF 變更前後",
        Key::RejectAll => "全部拒絕",
        Key::ApplyEdit => "套用編輯",
        Key::KeepMine => "保留我的",
        Key::UseTheAgents => "使用代理程式的",
        Key::TakeBoth => "兩者都保留",
        Key::Edit => "編輯",
        Key::Accept => "接受",
        Key::YouChangedToo => "代理程式讀取這幾行之後，你也修改過它們。",
    })
}
