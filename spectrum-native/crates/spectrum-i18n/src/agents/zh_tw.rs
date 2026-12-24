//! 繁體中文（台灣）: `None` shows en-AU's words. Terms and style: GLOSSARY.md.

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
        Key::WorksOnCopy => "在副本上工作",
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
        Key::TaskVerifyClaims => "查核主張",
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
        // The agent's usage row
        Key::DurationSeconds => "{s} 秒",
        Key::DurationMinutes => "{m} 分 {s} 秒",
        Key::DurationHours => "{h} 小時 {m} 分",
        Key::Under => "少於 {price}",
        Key::Tokens => "{n} tok",
        Key::OneTurn => "{n} 輪",
        Key::Turns => "{n} 輪",
        Key::OneStep => "{n} 個步驟",
        Key::Steps => "{n} 個步驟",
        Key::TurnsRow => "輪數",
        Key::StepsRow => "步驟（工具呼叫）",
        Key::TimeWorking => "工作時間",
        Key::AveragePerTurn => "每輪平均",
        Key::LastTurn => "上一輪",
        Key::ThreadStats => "對話串統計",
        Key::CachePercent => "快取 {percent}%",
        Key::CacheHit => "快取命中率",
        Key::UncachedInput => "未快取的輸入",
        Key::CachedInput => "已快取的輸入",
        Key::Output => "輸出",
        Key::Estimated => "約 {amount}",
        Key::CostReported => "服務供應商回報的費用",
        Key::EstimatedCost => "估計費用（{currency}）",
        Key::EstimateNote => {
            "依你在「設定 › 模型」中設定的價格估計；未設定的則以 models.dev 的美元價格估計。服務供應商的帳單可能不同。"
        }
        Key::EstimateNoteCurrencies => {
            "依你在「設定 › 模型」中設定的價格估計；未設定的則以 models.dev 的美元價格估計。各以其價格的幣別計算，不會相加。服務供應商的帳單可能不同。"
        }
        Key::NoCost => "未顯示費用：請在「設定 › 模型」中為 {model} 設定價格，即可看到估計。",
        Key::NoCostThisModel => {
            "未顯示費用：請在「設定 › 模型」中為這個模型設定價格，即可看到估計。"
        }
        Key::TokenUsage => "Token 用量",
        Key::ContextUsed => "已使用 {percent}% 的上下文",
        Key::InTheContext => "上下文中",
        Key::FreeSpace => "剩餘空間",
        Key::ContextNearlyFull => "快滿了：下一項任務請開始新的對話串。",
        Key::ContextNote => {
            "以上一輪最後一次呼叫模型時為準，占 models.dev 提供的該模型上下文長度。"
        }
        // The Spectrum agent's transcript and cards
        Key::StepReadFile => "讀取檔案",
        Key::StepRead => "讀取「{about}」",
        Key::StepListFiles => "列出專案的檔案",
        Key::StepListFilesIn => "列出「{about}」中的檔案",
        Key::StepEditFile => "編輯檔案",
        Key::StepEdit => "編輯「{about}」",
        Key::StepProposeChange => "提議變更",
        Key::StepProposeChangeTo => "提議變更「{about}」",
        Key::StepProposeDeleteFile => "提議刪除檔案",
        Key::StepProposeDelete => "提議刪除「{about}」",
        Key::StepCompile => "編譯草稿",
        Key::StepCompiled => "已編譯草稿：{line}",
        Key::StepReadLog => "讀取編譯記錄",
        Key::StepSearchProject => "搜尋專案",
        Key::StepSearchProjectFor => "在專案中搜尋「{about}」",
        Key::StepProjectMap => "讀取專案概覽",
        Key::StepBibEntries => "列出書目",
        Key::StepSearchBib => "搜尋書目",
        Key::StepSearchBibFor => "在書目中搜尋「{about}」",
        Key::StepSearchWeb => "搜尋網路",
        Key::StepSearchWebFor => "在網路上搜尋「{about}」",
        Key::StepSearchLiterature => "搜尋文獻",
        Key::StepSearchLiteratureFor => "在文獻中搜尋「{about}」",
        Key::StepGetBibtex => "取得 BibTeX",
        Key::StepGetBibtexFor => "取得「{about}」的 BibTeX",
        Key::StepCheckReferences => "對照來源檢查參考文獻",
        Key::StepReadPaper => "閱讀論文",
        Key::StepRecordClaim => "記錄已查核的主張",
        Key::StepRecordClaimAt => "記錄「{about}」處的主張",
        Key::StepLoadSkill => "載入技能",
        Key::StepLoadSkillNamed => "載入技能「{about}」",
        Key::StepReadSkillFile => "讀取技能的檔案",
        Key::StepReadSkillFileNamed => "讀取技能檔案「{about}」",
        Key::StepListTodos => "列出待辦事項",
        Key::StepSuggestTodo => "建議待辦事項",
        Key::StepSuggestTodoNamed => "建議待辦事項「{about}」",
        Key::StepLookAtPage => "查看頁面",
        Key::StepLookAtFigure => "查看圖表",
        Key::StepLookAt => "查看「{about}」",
        Key::YouStoppedHere => "你在這裡停止了代理程式。",
        Key::RetryIn => "服務供應商忙碌中。{s} 秒後重試，第 {attempt} 次，共 {of} 次⋯",
        Key::RetryNow => "服務供應商忙碌中。正在重試，第 {attempt} 次，共 {of} 次⋯",
        Key::StoppedBeforeFinished => "代理程式完成前就已停止。",
        Key::RequestFailed => "請求失敗：{error}",
        Key::AiRequestFailed => "AI 請求失敗。",
        Key::NoSettings => "Spectrum 找不到它的設定。",
        Key::ChooseModel => "請在「設定 › AI 服務供應商」中為代理程式選擇模型。",
        Key::ReviewPlan => "審閱代理程式的計畫",
        Key::ApproveAndRun => "核准並執行",
        Key::ApproveEachFile => "核准，每個檔案前先詢問",
        Key::EditAsText => "以文字編輯",
        Key::KeepPlanning => "繼續規劃",
        Key::Answer => "回答",
        Key::Cancel => "取消",
        Key::NextFileReady => "{path} 的變更已準備好。請審閱，然後繼續下一個檔案。",
        Key::GoOn => "繼續",
        Key::StopHere => "到此為止",
        Key::DidNotCompile => "無法編譯。",
        Key::NoCompilersYet => "尚未找到編譯器。",
        Key::Before => "之前",
        Key::After => "之後",
        Key::CompilingAsIs => "正在編譯目前的專案⋯",
        Key::AsIsFailed => "目前的專案無法編譯。",
        Key::CompilingWithChanges => "正在編譯套用變更後的專案⋯",
        Key::WithChangesFailed => "套用變更後的專案無法編譯。",
        Key::SteerNow => "立即引導",
        Key::Steering => "引導中",
        Key::Queued => "已排入佇列",
        Key::Remove => "移除",
        // Assistant chats
        Key::ChatNotDeleted => "無法刪除對話：{error}",
        Key::History => "歷史記錄",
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
        // Use from another agent
        Key::CouldNotOffer => "無法提供工具：{error}",
        Key::AnotherAgent => "其他代理程式",
        Key::AnotherAgentOn => "其他代理程式 · 開啟",
        Key::ToolsOffered => "這個專案的工具已提供給其他代理程式",
        Key::UseToolsElsewhere => "從其他代理程式使用 Spectrum 的工具",
        Key::UseFromAnotherAgent => "從其他代理程式使用",
        Key::OutsideHelp => {
            "你自己執行的代理程式（例如在終端機中執行的 Claude Code 或 Codex，或是 Cursor）可以在這個專案上使用 Spectrum 的工具：編譯專案、讀取它的大綱、標籤和書目，以及搜尋它的內文和文獻。那個代理程式會直接在專案資料夾中工作，不在 Spectrum 的隔離環境內。"
        }
        Key::OfferTools => "提供這個專案的工具",
        Key::Offering => "正在提供⋯",
        Key::OfferHint => {
            "只提供給這台電腦上持有下方密碼的程式。每次開啟時都會產生新的密碼，關閉或結束 Spectrum 時即失效。"
        }
        Key::CopyCommand => "複製指令",
        Key::CursorAndOthers => "Cursor 和其他代理程式",
        Key::McpEntryHint => "要加入代理程式 MCP 設定檔的伺服器項目。",
        Key::CopyConfiguration => "複製設定",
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
        // Local agents' cards (spectrum-ai's agents::words, shown in Settings › Agents and the Local agents tab)
        Key::Unconfined => {
            "在 Windows 上，這個代理程式會以你平常的存取權限執行，因為 Windows 的沙箱無法在不開放你的檔案的情況下，為 Node 程式提供專屬的管道。Spectrum 自己的代理程式和編譯器仍維持隔離。"
        }
        Key::DirectFellBack => {
            "Windows 不提供直接編輯，所以這個工作階段會在副本上工作。再由你套用想要的變更。"
        }
        Key::TerminalApp => "終端機",
        Key::AgoSomeTime => "一段時間前",
        Key::AgoJustNow => "剛才",
        Key::AgoMinute => "{n} 分鐘前",
        Key::AgoMinutes => "{n} 分鐘前",
        Key::AgoHour => "{n} 小時前",
        Key::AgoHours => "{n} 小時前",
        Key::AgoDay => "{n} 天前",
        Key::AgoDays => "{n} 天前",
        Key::KeyWordApiKey => "API 金鑰",
        Key::KeyWordToken => "個人存取權杖",
        Key::FoundReady => "它已在隔離環境中啟動並開啟工作階段。",
        Key::FoundRefusedKey => "它拒絕了已儲存的 {key}。",
        Key::FoundRefusedLogin => "它拒絕了複製的登入資料。",
        Key::FoundSignInMethods => "它已啟動並要求登入（{methods}）。",
        Key::FoundSignIn => "它已啟動並要求登入。",
        Key::FoundError => "它回覆了錯誤。",
        Key::FoundTimeout => "它在 30 秒內沒有回應。",
        Key::FoundExited => "它在回應前就停止了。",
        Key::FoundNotAcp => "它沒有以 ACP 代理程式的方式回應。",
        Key::FoundFailed => "測試失敗。",
        Key::LastTest => "上次測試（{ago}）：{found}",
        Key::AppWithoutAgent => "已安裝 {app}，但它的代理程式模式需要 {name} CLI。",
        Key::NoIsolation => "這台電腦無法使用代理程式隔離。",
        Key::ChosenNotFound => "找不到你選擇的程式。",
        Key::NeedsNotFound => "需要 {name}，但找不到。",
        Key::NotFoundHere => "在這台電腦上找不到。",
        Key::InstalledNeeds => "已安裝 {installed}，需要 {needed}。",
        Key::InstallAdapterLine => "安裝 ACP 配接器，即可在這裡使用 {name}。",
        Key::VersionTested => "版本 {version}，測試時間：{ago}",
        Key::TestedAgo => "測試時間：{ago}",
        Key::SessionOpenedTested => "已開啟工作階段，測試時間：{ago}。尚未設定金鑰或登入資料。",
        Key::SetUpNotTested => "已設定，尚未測試。",
        Key::RefusedKey => "它拒絕了已儲存的 {key}。",
        Key::RefusedLogin => "它拒絕了複製的登入資料。",
        Key::AskedSignIn => "它要求登入。",
        Key::FoundSignInCopyOrKey => "已找到。請登入、複製登入資料或加入金鑰。",
        Key::FoundAddKey => "已找到。請加入它的 {key}。",
        Key::StepPlanned => "{name} 會在之後的版本透過它的官方平台連線。",
        Key::StepNativeExe => {
            "Windows 隔離只會啟動原生 .exe 程式。請選擇代理程式的 .exe，或用它的 Windows 安裝程式安裝。"
        }
        Key::StepChosenGone => "找不到 {command}。請重新選擇 {name} 的程式，或按「自動尋找」。",
        Key::StepInstallFirst => "請先安裝 {name}。",
        Key::StepInstallFirstThenAdapter => "請先安裝 {name}，再安裝配接器。",
        Key::StepAppInstallIt => "{line} 請安裝後按「再次檢查」。",
        Key::StepInstallCheck => "請安裝 {name}，然後按「再次檢查」。",
        Key::StepUpdateAdapter => {
            "這個版本的 Spectrum 使用 {name} 的配接器 {needed}，而目前安裝的是 {installed}。請更新它，才能在這裡使用 {name}。Spectrum 之後會再測試一次。"
        }
        Key::StepRefusedKey => "{name} 拒絕了已儲存的 {key}。請貼上新的，然後按「儲存金鑰」。",
        Key::StepRefusedLoginCommand => {
            "{name} 拒絕了複製的登入資料：它可能已過期或已登出。請在 {terminal} 中再次執行登入指令，然後按「複製現有的登入資料」。"
        }
        Key::StepRefusedLogin => {
            "{name} 拒絕了複製的登入資料：它可能已過期或已登出。請重新登入，然後按「複製現有的登入資料」。"
        }
        Key::StepLoginFound => "在這台電腦上找到 {name} 的登入資料。請將它複製到 Spectrum。",
        Key::StepSignInThenTest => {
            "請登入、複製登入資料或加入金鑰，然後按「測試」。有些代理程式不需要這些也能運作。"
        }
        Key::StepSignInApp => "請在 {name} App 中登入，然後按「複製現有的登入資料」。",
        Key::StepRunSignInOrKey => {
            "請在 {terminal} 中執行登入指令，然後按「複製現有的登入資料」，或加入你的 {key}。"
        }
        Key::StepRunSignIn => "請在 {terminal} 中執行登入指令，然後按「複製現有的登入資料」。",
        Key::StepAddKey => "請加入你的 {name} {key}，然後按「儲存金鑰」。",
        Key::StepOpenedKeyOrLogin => {
            "{name} 已啟動並開啟工作階段，但 Spectrum 沒有它的金鑰或登入資料，所以任務可能會要求登入。請加入你的 {key} 或複製它的登入資料。"
        }
        Key::StepOpenedKey => {
            "{name} 已啟動並開啟工作階段，但 Spectrum 沒有它的金鑰或登入資料，所以任務可能會要求登入。請加入你的 {key}。"
        }
        Key::StepPressTest => "按「測試」以確認 {name} 能在隔離環境中啟動。",
        Key::StepPressTestStarts => "按「測試」以確認 {name} 能啟動。",
        Key::StepTimeout => {
            "{name} 在 30 秒內沒有回應。請確認它能在 {terminal} 中啟動，然後再按一次「測試」。"
        }
        Key::StepExited => {
            "{name} 在回應前就停止了。請查看「詳細資訊」。如果它需要其他資料夾，請在「進階」中加入。"
        }
        Key::NoMessage => "沒有訊息",
        Key::StepAnsweredError => "{name} 回覆了錯誤：{detail}",
        Key::FullStop => "。",
        Key::StepNotAcp => {
            "這個程式沒有以 ACP 代理程式的方式回應。請選擇正確的程式，或檢查啟動器的引數。"
        }
        Key::StepKimiArchived => {
            "這是已封存的 Kimi CLI。請安裝 Kimi Code，執行 kimi migrate，然後按「測試」。"
        }
        Key::SourceNotFound => "找不到",
        Key::SourceChosen => "由你選擇",
        Key::SourceSpectrum => "由 Spectrum 安裝",
        Key::SourceApp => "在 {app} App 中找到",
        Key::SourceFoundAuto => "自動找到",
        Key::SourceFoundIn => "在 {place} 中找到",
        Key::PlannedWorkBuddy => {
            "WorkBuddy 需要已註冊的應用程式金鑰，但桌面應用程式不能存放這種金鑰，因此會在之後的版本透過它的官方平台連線，並支援遠端使用。"
        }
        Key::WindowsOpenCode => {
            "OpenCode 2 會在自行選擇的連接埠上啟動本機伺服器，而 Windows 的隔離不會開放這個連接埠。它在 Mac 上可以使用。"
        }
        Key::ExperimentalQoder => {
            "ACP 登錄庫已暫停收錄 Qoder，因為它的某些版本無法以 ACP 啟動。「測試」會檢查你安裝的版本。"
        }
        Key::ExperimentalPi => {
            "使用社群製作的配接器。Pi 會自行編輯檔案和執行指令，因此 Spectrum 無法即時顯示這些動作，Pi 也用不到 Spectrum 的工具。"
        }
        Key::ExperimentalZCode => {
            "使用社群製作的配接器，它透過 ZCode 內部的應用程式伺服器運作。這個配接器還會安裝約 330 MB 由其他發行者提供的套件，包括一個社群製作的 DeepSeek 代理程式框架。ZCode 的預設模式會不經詢問就動作，因此 Spectrum 一律以 build 模式啟動它。"
        }
        Key::ChipPlanned => "規劃中",
        Key::ChipUnavailable => "無法使用",
        Key::ChipNotInstalled => "未安裝",
        Key::ChipUpdateNeeded => "需要更新",
        Key::ChipAdapterNeeded => "需要配接器",
        Key::ChipReady => "就緒",
        Key::ChipSessionOpened => "已開啟工作階段",
        Key::ChipSignInNeeded => "需要登入",
        Key::ChipTestFailed => "測試失敗",
        Key::ChipNotTested => "尚未測試",
        Key::GroupSetUp => "已設定",
        Key::GroupFinish => "完成設定",
        Key::GroupUnavailableWindows => "在 Windows 上無法使用",
        Key::SupportSupported => "支援",
        Key::SupportUntested => "未經測試",
        Key::SupportSupportedMeaning => "已在 Spectrum 的隔離環境中用於實際任務。",
        Key::SupportUntestedMeaning => "Spectrum 可以啟動它，但尚未在隔離環境中用於實際任務。",
        // The workspace's agent and Assistant, the Assistant panel, instructions
        Key::SelectedLine => "已選取 {lines} 行",
        Key::SelectedLines => "已選取 {lines} 行",
        Key::SelectedNameLine => "{name} · 已選取 {lines} 行",
        Key::SelectedNameLines => "{name} · 已選取 {lines} 行",
        Key::AddedTodo => "已新增待辦事項",
        Key::AddedTodos => "已新增 {n} 個待辦事項",
        Key::RestoreAsk => "要將專案還原到這些 AI 變更之前嗎？",
        Key::RestoreDetail => {
            "你的檔案會回到這個檢查點時的樣子。目前的內容會先儲存為檢查點，讓你之後可以回來。"
        }
        Key::RestoredCheckpoint => "已還原檢查點",
        Key::CouldNotWrite => "無法寫入 {path}",
        Key::AgentIsWorking => "代理程式正在處理",
        Key::ReviewWhenFinished => "請等它完成後再審閱這些變更。",
        Key::PartChanged => "這部分在建議之後已有變更",
        Key::AskAgain => "請再請助理針對目前的文字提出變更。",
        Key::EffortDefault => "預設",
        Key::EffortMed => "中",
        Key::ReferencesHelper => "參考文獻助手",
        Key::Close => "關閉",
        Key::Latest => "最新內容",
        Key::EndSessionTitle => "要結束這個工作階段嗎？",
        Key::EndSessionBody => "代理程式所做、你尚未套用的變更會捨棄。你的專案維持不變。",
        Key::EndSession => "結束工作階段",
        Key::CompareStale => "變更或檔案已和編譯時不同。",
        Key::CompileAgain => "重新編譯",
        Key::FieldRequired => "必填",
        Key::FieldNumber => "數字",
        Key::FieldWholeNumber => "整數",
        Key::FieldOneOf => "請從選項中選擇",
        Key::Translate => "翻譯",
        Key::Scope => "範圍",
        Key::ScopeSelection => "選取範圍或目前檔案",
        Key::ScopeProject => "整個專案（Spectrum 代理程式）",
        Key::Polish => "潤飾",
        Key::Rewrite => "改寫",
        Key::Restructure => "調整結構",
        Key::ExplainErrors => "解釋錯誤",
        Key::ThinkingNow => "正在思考⋯",
        Key::PreparingChanges => "正在準備變更⋯",
        Key::CutOff => "回答因輸出上限而被截斷。",
        Key::ContinueInAgent => "在 Spectrum 代理程式中繼續",
        Key::DoesNotBuild => "套用變更後，文件無法編譯。",
        Key::AssistantEmpty => {
            "詢問開啟中的檔案、選取範圍或編譯記錄。變更會顯示在編輯器中，由你接受或拒絕。"
        }
        Key::ReviewSideBySide => "並排審閱",
        Key::AssistantPlaceholder => "詢問這個檔案，或選擇上方的快速動作",
        Key::SearchChats => "搜尋對話",
        Key::OpenFileFirst => "請先開啟檔案。",
        Key::NoCompileLog => "還沒有編譯記錄。請先編譯。",
        Key::Stopped => "已停止。",
        Key::NoChangesOffered => "這個回答沒有提供任何變更。",
        Key::EmptyAnswer => "模型傳回了空白的回答。",
        Key::PlacedOne => "「{file}」中有 1 項變更，已顯示在編輯器中，由你接受或拒絕。",
        Key::PlacedMany => "「{file}」中有 {n} 項變更，已顯示在編輯器中，由你接受或拒絕。",
        Key::UnplacedOne => "有 1 項變更無法放入：它要變更的文字已不在目前的「{file}」中。",
        Key::UnplacedMany => "有 {n} 項變更無法放入：它們要變更的文字已不在目前的「{file}」中。",
        Key::TwoSentences => "{first}{second}",
        Key::AlreadySettled => "這些變更都已處理完畢。",
        Key::MovedOne => "1 項變更已移到 PDF 旁的代理程式審閱中。",
        Key::MovedMany => "{n} 項變更已移到 PDF 旁的代理程式審閱中。",
        Key::CreateFileAsk => "要建立 {file} 嗎？",
        Key::CreateFileDetail => {
            "放在專案最上層的簡短檔案，寫下你給代理程式的長期指示：拼字、風格、絕對不能動的地方。每次請求時都會提供給助理和 Spectrum 代理程式，大多數本機代理程式也會自行讀取。你可以自由編輯。"
        }
        Key::Create => "建立",
        Key::DefaultInstructions => "預設指示",
        Key::EditPersonas => "編輯角色⋯",
        Key::CreateAgentsMdTip => "建立 AGENTS.md：你在這個專案中給代理程式的長期指示",
        Key::AgentsMdInUseAssistant => "AGENTS.md 使用中：每次請求都會提供給助理",
        Key::AgentsMdInUseAgent => "AGENTS.md 使用中：每次請求都會提供給代理程式",
        Key::AgentsMdUnusedAssistant => {
            "AGENTS.md 是隨專案而來，或在 Spectrum 之外被修改過：在你使用它之前，不會提供給助理"
        }
        Key::AgentsMdUnusedAgent => {
            "AGENTS.md 是隨專案而來，或在 Spectrum 之外被修改過：在你使用它之前，不會提供給代理程式"
        }
        Key::UseIt => "使用",
        Key::SkillChipTip => "這個技能會隨下一則訊息送出；按一下即可移除",
        Key::MemoryTip => "專案指示與記憶：AGENTS.md、記住的內容、其他代理程式的檔案",
        Key::Memory => "記憶",
        Key::NoSkillsOn => "這個專案沒有開啟任何技能。請到「設定 › 技能」中開啟。",
        Key::NoSkillNamed => "沒有這個名稱的技能。",
        Key::ReviewBarLabel => {
            "審閱助理的變更：J 和 K 移動，A 接受，R 拒絕，E 編輯，Escape 回到文字。顯示 {n} 項。"
        }
        Key::OneChangeToReview => "1 項變更待審閱",
        Key::ChangesToReview => "{n} 項變更待審閱",
        Key::KeyMove => "移動",
        Key::KeyAccept => "接受",
        Key::KeyReject => "拒絕",
        Key::KeyEdit => "編輯",
        Key::TheSpectrumAgent => "Spectrum 代理程式",
        Key::ListAnd => "{rest} 和 {last}",
        Key::MemoryPlaceholder => "一行要讓助理和代理程式記住的內容",
        Key::NoneYet => "尚無",
        Key::InUse => "使用中",
        Key::NotInUse => "未使用",
        Key::AgentsMdNoneHelp => {
            "放在專案最上層的簡短檔案，寫下你給代理程式的長期指示：拼字、風格、絕對不能動的地方。"
        }
        Key::AgentsMdInUseHelp => {
            "每次請求時都會提供給助理和 Spectrum 代理程式；大多數本機代理程式也會自行讀取。"
        }
        Key::AgentsMdUnusedHelp => {
            "它是隨專案而來，或在 Spectrum 之外被修改過，所以在你讀過並選擇「使用」之前，不會提供給助理。"
        }
        Key::Open => "開啟",
        Key::OnlyFirstChars => "只會提供前 {n} 個字元。",
        Key::RememberedHeading => "為這個專案記住的內容 · {n} / {max}",
        Key::MemoryHelp => {
            "只儲存在這台電腦上，每行最多 {max} 個字元。代理程式建議的內容，只有在你加入後才會保留。"
        }
        Key::Save => "儲存",
        Key::OtherFilesHeading => "其他代理程式的指示檔案",
        Key::NoOtherFiles => {
            "這個專案沒有這類檔案（CLAUDE.md、GEMINI.md、Copilot 和 Cursor 的規則、.agents、.pi、.qoder 等）。"
        }
        Key::OtherFilesHelp => {
            "本機代理程式會把這些檔案當作指示讀取。它們是隨專案而來，或在 Spectrum 之外被修改過，所以在你允許目前的內容之前，隔離工作階段不會把它們放進代理程式的副本；內容變更時會再次詢問。"
        }
        Key::OtherFilesHelpWaiting => {
            "本機代理程式會把這些檔案當作指示讀取。它們是隨專案而來，或在 Spectrum 之外被修改過，所以在你允許目前的內容之前，隔離工作階段不會把它們放進代理程式的副本；內容變更時會再次詢問。有 {n} 個檔案等你決定。"
        }
        Key::LeaveAllOut => "全部排除",
        Key::AllowAll => "全部允許",
        Key::FileAllowed => "已允許",
        Key::FileLeftOut => "已排除",
        Key::FileNew => "新的",
        Key::ReadBy => "讀取者：{names}",
        Key::LeaveOut => "排除",
        Key::Reading => "正在讀取⋯",
        Key::ProjectInstructions => "專案指示",
        Key::ThreadTooLarge => "這個對話串太大，無法儲存（超過 5 MB）。請開始新的對話串。",
        Key::PictureLeftOut => "有圖片沒有加入",
        Key::PictureUnreadable => "圖片必須是不超過 5 MB 的 PNG、JPEG、WebP 或 GIF。",
        Key::PicturesTooMany => "一則訊息最多可附 4 張圖片。",
        Key::Added => "已加入",
        Key::EffortOnly => "推理強度：{effort}",
        Key::RepeatedOne => "有 1 項變更的文字在「{file}」中出現不止一次：請確認它放在正確的位置。",
        Key::RepeatedMany => {
            "有 {n} 項變更的文字在「{file}」中出現不止一次：請確認它們放在正確的位置。"
        }
    })
}
