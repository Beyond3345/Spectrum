//! 繁體中文（台灣）: `None` shows en-AU's words. Terms and style: GLOSSARY.md.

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
        Key::NoModel => "尚未設定 AI 模型。請到「設定 › 服務供應商」連接服務供應商。",
        Key::BadKey => "API 金鑰中有無法傳送的字元。請重新貼上。",
        Key::Timeout => "{host} 回應時間過長。請再試一次。",
        Key::Broken => "與 {host} 的連線在回答途中中斷。請再試一次。",
        Key::ProviderMidway => "模型服務供應商在回答途中回報錯誤：{error}。",
        Key::Unreadable => "模型服務供應商傳回了無法讀取的回應。",
        Key::CutOff => "回答在完成前就被截斷了。請試試較低的推理強度或較小的請求。",
        Key::OllamaSignIn => {
            "Ollama 需要你登入才能使用它的雲端模型。請從 Ollama App 登入，或執行 ollama signin。"
        }
        Key::DidntAnswer => "AI 模型沒有回應",
        Key::KeyRejected => "API 金鑰遭到拒絕。請到「設定 › 服務供應商」檢查。",
        Key::NotFound => {
            "找不到端點或模型。請到「設定 › 服務供應商」檢查端點，並到「設定 › 模型」檢查模型。"
        }
        Key::NoQuota => {
            "服務供應商表示這個帳號已沒有額度或點數。請向服務供應商確認你的方案與帳單。"
        }
        Key::RateLimited => "服務供應商正在限制請求。請稍後再試。",
        Key::ProviderHttp => "模型服務供應商傳回錯誤（HTTP {status}）。",
        Key::ProviderHttpDetail => "模型服務供應商傳回錯誤（HTTP {status}）：{detail}。",
        Key::NameNotFound => {
            "找不到名稱 {host}。請到「設定 › 服務供應商」檢查端點，並檢查你的網路或 VPN 連線。"
        }
        Key::Refused => {
            "{host} 拒絕了連線。請到「設定 › 服務供應商」檢查端點，並確認伺服器正在執行。"
        }
        Key::Reset => {
            "與 {host} 的連線在回應前就中斷了，VPN 或不穩定的網路可能造成這種情況。請再試一次。"
        }
        Key::ConnectTimeout => "連線到 {host} 逾時。請檢查你的網路或 VPN 連線，然後再試一次。",
        Key::NoRoute => "這台電腦無法連到 {host}。請檢查你的網路或 VPN 連線。",
        Key::Certificate => {
            "由於無法信任 {host} 的憑證，安全連線失敗。請檢查端點；會檢查流量的 VPN 或代理伺服器也可能造成這種情況。"
        }
        Key::CouldntReach => "無法連線到 {host}。請到「設定 › 服務供應商」檢查端點。",
        Key::Tried => "Spectrum 已嘗試 {count} 次。",
        Key::BusySeconds => "服務供應商忙碌中，要求約 {count} 秒後再傳送請求。請屆時再試。",
        Key::BusyMinutes => "服務供應商忙碌中，要求約 {count} 分鐘後再傳送請求。請屆時再試。",
        Key::OllamaUnreachableAt => {
            "無法連線到位於 {host} 的 Ollama。請啟動 Ollama，或從 ollama.com 安裝。"
        }
        Key::OllamaUnreachable => "無法連線到 Ollama。請啟動 Ollama，或從 ollama.com 安裝。",
        Key::OllamaComUnreachable => "無法連線到 ollama.com 取得模型。",
        Key::OllamaNoModels => {
            "Ollama 還沒有任何模型。請在 Ollama App 中下載，或使用 ollama pull。"
        }
        Key::InstructionsChanged => "「{file}」在顯示後已有變更。請重新閱讀。",
        Key::MemoryFull => "Spectrum 最多為每個專案記住 {count} 行。請先刪除一行。",
        Key::MemoryLineGone => "這一行已不在記憶中。",
        Key::MemoryLineEmpty => "這一行是空的。",
        Key::MemoryOneLine => "請只寫一行。",
        Key::MemoryTooLong => "請控制在 {count} 個字元以內。",
        Key::OllamaComNoModels => "ollama.com 沒有列出任何模型。",
        Key::TestTypeEndpoint => "請先輸入端點。",
        Key::TestNotAddress => "端點不是網址。請到「設定 › 服務供應商」檢查。",
        Key::TestPasteKey => "請先貼上 API 金鑰。",
        Key::TestKeyRefused => "{host} 拒絕了金鑰（HTTP {status}）。請確認金鑰已完整複製。",
        Key::TestKeyRefusedRegion => {
            "{host} 拒絕了金鑰（HTTP {status}）。請確認金鑰已完整複製，且是在這個區域建立的。"
        }
        Key::TestSlow => "{host} 超過 {seconds} 秒仍未回應。請再試一次。",
        Key::TestNoModels => "已連線到 {host}，但它沒有列出任何模型。",
        Key::TestModelOne => "已連線到 {host}，它提供 1 個模型。",
        Key::TestModels => "已連線到 {host}，它提供 {count} 個模型。",
        Key::TestUncheckedNoModels => {
            "已連線到 {host}，但它沒有列出任何模型。Spectrum 無法檢查金鑰（HTTP {status}）。"
        }
        Key::TestUncheckedOne => {
            "已連線到 {host}，它提供 1 個模型。Spectrum 無法檢查金鑰（HTTP {status}）。"
        }
        Key::TestUnchecked => {
            "已連線到 {host}，它提供 {count} 個模型。Spectrum 無法檢查金鑰（HTTP {status}）。"
        }
        Key::TestAcceptedNoModels => {
            "已連線到 {host}。它接受了金鑰，但 {provider} 沒有列出任何模型。"
        }
        Key::TestAcceptedOne => "已連線到 {host}。它接受了金鑰，{provider} 提供 1 個模型。",
        Key::TestAccepted => "已連線到 {host}。它接受了金鑰，{provider} 提供 {count} 個模型。",
        Key::TestAcceptedPlainNoModels => "已連線到 {host}。它接受了金鑰，但沒有列出任何模型。",
        Key::TestAcceptedPlainOne => "已連線到 {host}。它接受了金鑰，並提供 1 個模型。",
        Key::TestAcceptedPlain => "已連線到 {host}。它接受了金鑰，並提供 {count} 個模型。",
        Key::TestLimited => "{host} 有回應，但目前正在限制請求。請稍後再試。",
        Key::TestNoList => {
            "{host} 有回應，但這個位址沒有模型清單。已連上伺服器；Spectrum 必須傳送訊息才能進一步檢查金鑰或模型。"
        }
        Key::TestNoListHttp => {
            "{host} 有回應，但這個位址沒有模型清單（HTTP {status}）。已連上伺服器；Spectrum 必須傳送訊息才能進一步檢查金鑰或模型。"
        }
        Key::TestError => "{host} 回應了錯誤。{error}",
        Key::RegionChina => "中國",
        Key::RegionChinaBigModel => "中國（BigModel）",
        Key::RegionChinaBeijing => "中國（北京）",
        Key::RegionHongKong => "香港",
        Key::NoteOpenai => {
            "請求會經由 Responses API 傳送，因此助理編輯檔案時也會套用推理強度。OpenAI 的伺服器不會儲存任何內容。"
        }
        Key::NoteAnthropic => {
            "請求會經由 Anthropic 的 Messages API 傳送，這是設定 Claude 推理強度的唯一方式。"
        }
        Key::NoteGemini => {
            "請在 Google AI Studio 建立金鑰。Gemini 3 模型一定會稍作思考，因此不提供「關閉」。"
        }
        Key::NoteOpenrouter => {
            "一組金鑰即可使用各家服務供應商的模型。模型名稱以服務供應商開頭，例如 anthropic/claude-sonnet-5.5。"
        }
        Key::NoteDeepseek => {
            "除非推理強度設為「關閉」，否則會開啟思考。在北京營業時間以外，價格減半。"
        }
        Key::NoteMoonshot => "金鑰只能在建立它的區域使用。第一次請求前，Kimi 需要至少儲值 US$1。",
        Key::NoteGlm => {
            "請使用隨用隨付的金鑰；GLM Coding Plan 的金鑰只能用於 Z.ai 支援的工具。GLM-5.3 只能讀取文字。"
        }
        Key::NoteQwen => {
            "金鑰只能在建立它的區域使用。若要使用工作空間端點，請將它的位址貼到「端點」。"
        }
        Key::NoteMeta => {
            "Muse 模型一定會思考，因此不提供「關閉」。較便宜的 Contributor 模型會讓 Meta 以你傳送的內容訓練，因此不列出。"
        }
        Key::NoteOllama => {
            "執行安裝在 Ollama 中的模型，可在這台電腦或網路上的另一台電腦執行，不需要金鑰。請在 Ollama 的設定中將 Context length 設為 32k 以上，才能放得下整份文件。"
        }
        Key::NoteOllamaCloud => {
            "在 Ollama 伺服器上執行的開放模型，不會保留你傳送的內容，也不會用來訓練。"
        }
        Key::ModelNote1 => "全方位的強大模型，適合寫作與多檔案編輯",
        Key::ModelNote2 => "以 GPT-6 Sol 的價格提供接近 GPT-6 Astra 的品質",
        Key::ModelNote3 => "能力最強，也最昂貴",
        Key::ModelNote4 => "中等價位的上一代模型",
        Key::ModelNote5 => "快速又便宜，適合自動完成與參考文獻",
        Key::ModelNote6 => "最適合長篇文件與細心的編輯",
        Key::ModelNote7 => "在品質、速度與價格之間取得平衡",
        Key::ModelNote8 => "頂級模型，適合最困難的工作，價格昂貴",
        Key::ModelNote9 => "快速又便宜；唯一可以關閉思考的模型",
        Key::ModelNote10 => "Google 最強的 Flash 模型，提供免費方案",
        Key::ModelNote11 => "推理能力最強；沒有免費方案",
        Key::ModelNote12 => "上一代 Flash 模型",
        Key::ModelNote13 => "寫作與編輯的均衡之選",
        Key::ModelNote14 => "適合最困難的證明與大規模重構",
        Key::ModelNote15 => "OpenAI 的中高階模型",
        Key::ModelNote16 => "擅長處理圖片與 PDF",
        Key::ModelNote17 => "低成本",
        Key::ModelNote18 => "推理能力強；在 Max 時較慢",
        Key::ModelNote19 => "僅限文字",
        Key::ModelNote20 => "Qwen 最強的模型",
        Key::ModelNote21 => "Meta 目前的模型",
        Key::ModelNote22 => "Meta 能力最強的模型，價格約為四倍",
        Key::ModelNote23 => "快速、便宜，並可讀取圖片",
        Key::ModelNote24 => "推理能力較強，僅限文字",
        Key::ModelNote25 => "Moonshot 最強的模型",
        Key::ModelNote26 => "較快；可以關閉思考",
        Key::ModelNote27 => "Z.ai 的旗艦模型，僅限文字",
        Key::ModelNote28 => "快速，並可讀取圖片",
        Key::ModelNote29 => "可以關閉思考，僅限文字",
        Key::ModelNote30 => "能力相近，價格更低",
        Key::ModelNote31 => "均衡的上一代模型",
        Key::ModelNote32 => "最便宜",
        Key::ModelNote33 => "上一個版本",
        Key::ModelNote34 => "最舊的版本，價格相同",
        Key::ModelNote35 => "快速，並可讀取圖片；可以關閉思考",
        Key::ModelNote36 => "Meta 的開放權重 Muse Spark",
        Key::ModelNote37 => "Google 的開放模型；只在要求時思考",
        Key::ModelNote38 => "OpenAI 的開放權重模型，僅限文字",
        Key::SkillGone => "找不到這個技能。",
        Key::SkillBuiltIn => "內建技能不能更改。請先複製一份再編輯。",
        Key::SkillId => {
            "技能的 ID 最多 64 個字元，只能用小寫字母、數字和單個連字號，且不能是 Windows 保留的名稱。"
        }
        Key::SkillDescription => "技能需要一段不超過 1,024 個字元的說明。",
        Key::SkillTooLong => "技能的名稱最多 200 個字元，指示最多 1 MB。",
        Key::SkillExists => "已經有名為「{id}」的技能。",
        Key::SkillPickFolder => "請選擇技能的資料夾。",
        Key::SkillNotAFolder => "所選的不是資料夾。",
        Key::SkillNoFile => "技能的資料夾裡要有 SKILL.md，而這個資料夾沒有。",
        Key::SkillName => {
            "技能的名稱最多 64 個字元，只能用小寫字母、數字和單個連字號，而這個技能的名稱不符合。"
        }
        Key::SkillLink => "「{file}」是連結或不是一般檔案，因此沒有加入這個資料夾。",
        Key::SkillFolderTooLarge => "這個資料夾太大，不能作為技能（超過 500 個檔案或 20 MB）。",
        Key::SkillFileGone => "技能裡沒有這個檔案。",
        Key::SkillFileTooLarge => "這個檔案超過 {size} KB。",
        Key::SkillFileNotText => "這個檔案不是文字檔。",
        Key::SkillFileText => "技能的檔案是不超過 1 MB 的文字檔。",
        Key::SkillPath => "技能裡不能使用這個路徑。",
        Key::SkillTooManyFiles => "一個技能最多有 500 個檔案。",
        Key::SkillOff => "這個技能在此專案中已關閉。",
    })
}
