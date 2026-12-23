//! English (Australia): every key, the words the others fall back to.

use super::Key;

#[allow(clippy::match_same_arms, clippy::too_many_lines)] // a table; different strings read the same
pub(super) fn text(key: Key) -> &'static str {
    match key {
        Key::Stopped => "Stopped.",
        Key::NoModel => "No AI model is set up yet. Connect a provider in Settings › Providers.",
        Key::BadKey => "The API key has a character that can’t be sent. Paste it again.",
        Key::Timeout => "{host} took too long to answer. Try again.",
        Key::Broken => "The connection to {host} was lost part-way through the answer. Try again.",
        Key::ProviderMidway => {
            "The model provider reported an error part-way through the answer: {error}."
        }
        Key::Unreadable => "The model provider sent a reply that couldn’t be read.",
        Key::CutOff => {
            "The answer was cut off before it finished. Try a lower effort or a smaller request."
        }
        Key::OllamaSignIn => {
            "Ollama needs you to sign in to use its cloud models. Sign in from the Ollama app, or run ollama signin."
        }
        Key::DidntAnswer => "The AI model didn’t answer",
        Key::KeyRejected => "The API key was rejected. Check it in Settings › Providers.",
        Key::NotFound => {
            "The endpoint or model wasn’t found. Check the endpoint in Settings › Providers and the model in Settings › Models."
        }
        Key::NoQuota => {
            "The provider says this account has no quota or credit left. Check your plan and billing with the provider."
        }
        Key::RateLimited => "The provider is limiting requests. Try again shortly.",
        Key::ProviderHttp => "The model provider returned an error (HTTP {status}).",
        Key::ProviderHttpDetail => {
            "The model provider returned an error (HTTP {status}): {detail}."
        }
        Key::NameNotFound => {
            "The name {host} couldn’t be found. Check the endpoint in Settings › Providers, and your internet or VPN connection."
        }
        Key::Refused => {
            "{host} refused the connection. Check the endpoint in Settings › Providers, and that the server is running."
        }
        Key::Reset => {
            "The connection to {host} was dropped before it answered, which a VPN or an unsteady network can do. Try again."
        }
        Key::ConnectTimeout => {
            "Connecting to {host} timed out. Check your internet or VPN connection, then try again."
        }
        Key::NoRoute => {
            "This computer has no route to {host}. Check your internet or VPN connection."
        }
        Key::Certificate => {
            "The secure connection to {host} failed because its certificate couldn’t be trusted. Check the endpoint; a VPN or proxy that inspects traffic can also cause this."
        }
        Key::CouldntReach => "Couldn’t reach {host}. Check the endpoint in Settings › Providers.",
        Key::Tried => "Spectrum tried {count} times.",
        Key::BusySeconds => {
            "The provider is busy and asks for a wait of about {count} seconds before another request. Try again then."
        }
        Key::BusyMinutes => {
            "The provider is busy and asks for a wait of about {count} minutes before another request. Try again then."
        }
        Key::OllamaUnreachableAt => {
            "Couldn’t reach Ollama at {host}. Start Ollama, or install it from ollama.com."
        }
        Key::OllamaUnreachable => {
            "Couldn’t reach Ollama. Start Ollama, or install it from ollama.com."
        }
        Key::OllamaComUnreachable => "Couldn’t reach ollama.com for its models.",
        Key::OllamaNoModels => {
            "Ollama has no models yet. Download one in the Ollama app, or with ollama pull."
        }
        Key::InstructionsChanged => "“{file}” changed since it was shown. Read it again.",
        Key::MemoryFull => {
            "Spectrum remembers {count} lines at most for a project. Delete one first."
        }
        Key::MemoryLineGone => "That line is no longer remembered.",
        Key::MemoryLineEmpty => "The line is empty.",
        Key::MemoryOneLine => "Keep it to one line.",
        Key::MemoryTooLong => "Keep it to {count} characters.",
        Key::OllamaComNoModels => "ollama.com listed no models.",
        Key::TestTypeEndpoint => "Type the endpoint first.",
        Key::TestNotAddress => {
            "The endpoint isn’t a web address. Check it in Settings › Providers."
        }
        Key::TestPasteKey => "Paste the API key first.",
        Key::TestKeyRefused => {
            "{host} refused the key (HTTP {status}). Check that it was copied whole."
        }
        Key::TestKeyRefusedRegion => {
            "{host} refused the key (HTTP {status}). Check that it was copied whole and made in this region."
        }
        Key::TestSlow => "{host} took longer than {seconds} seconds to answer. Try again.",
        Key::TestNoModels => "Connected to {host}, which lists no models.",
        Key::TestModelOne => "Connected to {host}, which offers 1 model.",
        Key::TestModels => "Connected to {host}, which offers {count} models.",
        Key::TestUncheckedNoModels => {
            "Connected to {host}, which lists no models. Spectrum couldn’t check the key (HTTP {status})."
        }
        Key::TestUncheckedOne => {
            "Connected to {host}, which offers 1 model. Spectrum couldn’t check the key (HTTP {status})."
        }
        Key::TestUnchecked => {
            "Connected to {host}, which offers {count} models. Spectrum couldn’t check the key (HTTP {status})."
        }
        Key::TestAcceptedNoModels => {
            "Connected to {host}. It accepted the key, and {provider} lists no models."
        }
        Key::TestAcceptedOne => {
            "Connected to {host}. It accepted the key, and {provider} offers 1 model."
        }
        Key::TestAccepted => {
            "Connected to {host}. It accepted the key, and {provider} offers {count} models."
        }
        Key::TestAcceptedPlainNoModels => {
            "Connected to {host}. It accepted the key and lists no models."
        }
        Key::TestAcceptedPlainOne => "Connected to {host}. It accepted the key and offers 1 model.",
        Key::TestAcceptedPlain => {
            "Connected to {host}. It accepted the key and offers {count} models."
        }
        Key::TestLimited => {
            "{host} answered, but it is limiting requests just now. Try again shortly."
        }
        Key::TestNoList => {
            "{host} answered, but it has no model list at this address. The server was reached; Spectrum can’t check the key or the model further without sending a message."
        }
        Key::TestNoListHttp => {
            "{host} answered, but it has no model list at this address (HTTP {status}). The server was reached; Spectrum can’t check the key or the model further without sending a message."
        }
        Key::TestError => "{host} answered with an error. {error}",
        Key::RegionChina => "China",
        Key::RegionChinaBigModel => "China (BigModel)",
        Key::RegionChinaBeijing => "China (Beijing)",
        Key::RegionHongKong => "Hong Kong",
        Key::NoteOpenai => {
            "Requests go through the Responses API, so effort also applies when the assistant edits files. Nothing is stored on OpenAI’s servers."
        }
        Key::NoteAnthropic => {
            "Requests go through Anthropic’s Messages API, which is the only way to set Claude’s effort."
        }
        Key::NoteGemini => {
            "Create the key in Google AI Studio. Gemini 3 models always think a little, so Off isn’t offered."
        }
        Key::NoteOpenrouter => {
            "One key for models from every provider. Model names start with the provider, e.g. anthropic/claude-sonnet-5.5."
        }
        Key::NoteDeepseek => {
            "Thinking is on unless effort is Off. Prices halve outside Beijing business hours."
        }
        Key::NoteMoonshot => {
            "Keys only work in the region they were made in. Kimi needs a top-up of at least US$1 before the first request."
        }
        Key::NoteGlm => {
            "Use a pay-as-you-go key; GLM Coding Plan keys are limited to Z.ai’s supported tools. GLM-5.3 reads text only."
        }
        Key::NoteQwen => {
            "Keys only work in the region they were made in. For a workspace endpoint, paste its address into Endpoint."
        }
        Key::NoteMeta => {
            "Muse models always think, so Off isn’t offered. The cheaper Contributor models let Meta train on what you send, so they aren’t listed."
        }
        Key::NoteOllama => {
            "Runs the models installed in Ollama, on this computer or another on your network, without a key. Set Context length to 32k or more in Ollama’s settings so whole documents fit."
        }
        Key::NoteOllamaCloud => {
            "Open models on Ollama’s servers, which don’t keep what you send or train on it."
        }
        Key::ModelNote1 => "Strong all-rounder for writing and multi-file edits",
        Key::ModelNote2 => "Near GPT-6 Astra quality at the GPT-6 Sol price",
        Key::ModelNote3 => "Most capable and most expensive",
        Key::ModelNote4 => "Mid-priced previous generation",
        Key::ModelNote5 => "Fast and cheap, for autocomplete and references",
        Key::ModelNote6 => "Best for long documents and careful edits",
        Key::ModelNote7 => "Balanced quality, speed and price",
        Key::ModelNote8 => "Top tier for the hardest work, and expensive",
        Key::ModelNote9 => "Fast and cheap; the only one that can turn thinking off",
        Key::ModelNote10 => "Google’s strongest Flash model, with a free tier",
        Key::ModelNote11 => "Strongest reasoning; no free tier",
        Key::ModelNote12 => "Previous Flash generation",
        Key::ModelNote13 => "Balanced choice for writing and edits",
        Key::ModelNote14 => "For the hardest proofs and long refactors",
        Key::ModelNote15 => "OpenAI’s mid-high tier",
        Key::ModelNote16 => "Good with images and PDFs",
        Key::ModelNote17 => "Low cost",
        Key::ModelNote18 => "Strong reasoning; slow at Max",
        Key::ModelNote19 => "Text only",
        Key::ModelNote20 => "Qwen’s strongest model",
        Key::ModelNote21 => "Meta’s current model",
        Key::ModelNote22 => "Meta’s most capable model, at about four times the price",
        Key::ModelNote23 => "Fast, cheap and reads images",
        Key::ModelNote24 => "Stronger reasoning, text only",
        Key::ModelNote25 => "Moonshot’s strongest model",
        Key::ModelNote26 => "Faster; thinking can be turned off",
        Key::ModelNote27 => "Z.ai’s flagship, text only",
        Key::ModelNote28 => "Fast and reads images",
        Key::ModelNote29 => "Thinking can be turned off, text only",
        Key::ModelNote30 => "Similar ability at a lower price",
        Key::ModelNote31 => "Balanced previous generation",
        Key::ModelNote32 => "The cheapest",
        Key::ModelNote33 => "Previous version",
        Key::ModelNote34 => "Oldest version, at the same price",
        Key::ModelNote35 => "Fast and reads images; thinking can be turned off",
        Key::ModelNote36 => "Meta’s open-weight Muse Spark",
        Key::ModelNote37 => "Google’s open model; thinks only when asked",
        Key::ModelNote38 => "OpenAI’s open-weight model, text only",
        Key::SkillGone => "Skill not found.",
        Key::SkillBuiltIn => "Built-in skills can’t be changed. Duplicate one to edit it.",
        Key::SkillId => {
            "A skill’s id is up to 64 lowercase letters, digits and single hyphens, and not a name Windows keeps for itself."
        }
        Key::SkillDescription => "A skill needs a description of up to 1,024 characters.",
        Key::SkillTooLong => {
            "A skill’s name is up to 200 characters, and its instructions up to 1 MB."
        }
        Key::SkillExists => "A skill called “{id}” already exists.",
        Key::SkillPickFolder => "Choose a skill’s folder.",
        Key::SkillNotAFolder => "That isn’t a folder.",
        Key::SkillNoFile => "A skill’s folder has a SKILL.md in it, and this one doesn’t.",
        Key::SkillName => {
            "A skill’s name is up to 64 lowercase letters, digits and single hyphens, and this one’s isn’t."
        }
        Key::SkillLink => "“{file}” is a link or not an ordinary file, so the folder wasn’t added.",
        Key::SkillFolderTooLarge => {
            "This folder is too large for a skill (over 500 files or 20 MB)."
        }
        Key::SkillFileGone => "That file isn’t in the skill.",
        Key::SkillFileTooLarge => "That file is over {size} KB.",
        Key::SkillFileNotText => "That file isn’t text.",
        Key::SkillFileText => "A skill’s file is text of up to 1 MB.",
        Key::SkillPath => "That path can’t be used in a skill.",
        Key::SkillTooManyFiles => "A skill has at most 500 files.",
        Key::SkillOff => "That skill is off for this project.",
    }
}
