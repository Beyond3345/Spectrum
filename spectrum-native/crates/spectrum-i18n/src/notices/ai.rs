//! Notices from spectrum-ai (`LlmError`, provider errors, Test connection, presets, skills, memory, instructions, MCP, ACP); never `agents::words`.
//!
//! Add a string as `notices.rs` says.

mod en_au;
mod zh_cn;
mod zh_hk;
mod zh_tw;
crate::area! {
    zh_hk;
    /// A string of this area.
    pub enum Key {
        /// The assistant was stopped.
        Stopped,
        /// No provider connected.
        NoModel,
        /// A key with a character no header can carry.
        BadKey,
        /// A provider that took too long.
        Timeout,
        /// A connection lost part-way.
        Broken,
        /// The provider reported an error part-way.
        ProviderMidway,
        /// A reply that couldn't be read.
        Unreadable,
        /// An answer cut off.
        CutOff,
        /// Ollama's cloud models need a sign-in.
        OllamaSignIn,
        /// An AI error: the title.
        DidntAnswer,
        /// HTTP 401/403.
        KeyRejected,
        /// HTTP 404.
        NotFound,
        /// HTTP 429 for an empty account.
        NoQuota,
        /// HTTP 429.
        RateLimited,
        /// Another HTTP error.
        ProviderHttp,
        /// …with the provider's words.
        ProviderHttpDetail,
        /// DNS failed.
        NameNotFound,
        /// The connection was refused.
        Refused,
        /// The connection was dropped.
        Reset,
        /// Connecting timed out.
        ConnectTimeout,
        /// No route to the host.
        NoRoute,
        /// An untrusted certificate.
        Certificate,
        /// Any other failure to connect.
        CouldntReach,
        /// After a failure that was retried.
        Tried,
        /// The provider asks for a wait in seconds.
        BusySeconds,
        /// The provider asks for a wait in minutes.
        BusyMinutes,
        /// Ollama on this computer can't be reached.
        OllamaUnreachableAt,
        /// Ollama's model list can't be read.
        OllamaUnreachable,
        /// ollama.com's model list can't be read.
        OllamaComUnreachable,
        /// Ollama has no models.
        OllamaNoModels,
        /// Approving an instruction file that was changed meanwhile.
        InstructionsChanged,
        /// Memory: no more lines fit.
        MemoryFull,
        /// Memory: the line was deleted meanwhile.
        MemoryLineGone,
        /// Memory: nothing to keep.
        MemoryLineEmpty,
        /// Memory: a line break in it.
        MemoryOneLine,
        /// Memory: too many characters.
        MemoryTooLong,
        /// ollama.com listed none.
        OllamaComNoModels,
        /// Test connection with no endpoint.
        TestTypeEndpoint,
        /// Test connection: an endpoint that isn't a web address.
        TestNotAddress,
        /// Test connection with no key.
        TestPasteKey,
        /// Test connection: the key was refused.
        TestKeyRefused,
        /// …for a preset with regions.
        TestKeyRefusedRegion,
        /// Test connection timed out.
        TestSlow,
        /// Connected, no key, no models.
        TestNoModels,
        /// Connected, no key, one model.
        TestModelOne,
        /// Connected, no key, models.
        TestModels,
        /// Connected; the key check failed; no models.
        TestUncheckedNoModels,
        /// …one model.
        TestUncheckedOne,
        /// …models.
        TestUnchecked,
        /// Connected, key accepted, preset named, no models.
        TestAcceptedNoModels,
        /// …one model.
        TestAcceptedOne,
        /// …models.
        TestAccepted,
        /// Connected, key accepted, no preset, no models.
        TestAcceptedPlainNoModels,
        /// …one model.
        TestAcceptedPlainOne,
        /// …models.
        TestAcceptedPlain,
        /// Test connection: rate limited.
        TestLimited,
        /// Test connection: no model list at the address.
        TestNoList,
        /// …with its HTTP status.
        TestNoListHttp,
        /// Test connection: an error ({error} is the provider's error sentence).
        TestError,
        /// Region of a provider.
        RegionChina,
        /// Region of a provider.
        RegionChinaBigModel,
        /// Region of a provider.
        RegionChinaBeijing,
        /// Region of a provider.
        RegionHongKong,
        /// `OpenAI` preset's note.
        NoteOpenai,
        /// Anthropic preset's note.
        NoteAnthropic,
        /// Gemini preset's note.
        NoteGemini,
        /// `OpenRouter` preset's note.
        NoteOpenrouter,
        /// `DeepSeek` preset's note.
        NoteDeepseek,
        /// Moonshot preset's note.
        NoteMoonshot,
        /// Z.ai preset's note.
        NoteGlm,
        /// Qwen preset's note.
        NoteQwen,
        /// Meta preset's note.
        NoteMeta,
        /// Ollama preset's note.
        NoteOllama,
        /// Ollama Cloud preset's note.
        NoteOllamaCloud,
        /// A model's note in Settings › Models.
        ModelNote1,
        /// A model's note in Settings › Models.
        ModelNote2,
        /// A model's note in Settings › Models.
        ModelNote3,
        /// A model's note in Settings › Models.
        ModelNote4,
        /// A model's note in Settings › Models.
        ModelNote5,
        /// A model's note in Settings › Models.
        ModelNote6,
        /// A model's note in Settings › Models.
        ModelNote7,
        /// A model's note in Settings › Models.
        ModelNote8,
        /// A model's note in Settings › Models.
        ModelNote9,
        /// A model's note in Settings › Models.
        ModelNote10,
        /// A model's note in Settings › Models.
        ModelNote11,
        /// A model's note in Settings › Models.
        ModelNote12,
        /// A model's note in Settings › Models.
        ModelNote13,
        /// A model's note in Settings › Models.
        ModelNote14,
        /// A model's note in Settings › Models.
        ModelNote15,
        /// A model's note in Settings › Models.
        ModelNote16,
        /// A model's note in Settings › Models.
        ModelNote17,
        /// A model's note in Settings › Models.
        ModelNote18,
        /// A model's note in Settings › Models.
        ModelNote19,
        /// A model's note in Settings › Models.
        ModelNote20,
        /// A model's note in Settings › Models.
        ModelNote21,
        /// A model's note in Settings › Models.
        ModelNote22,
        /// A model's note in Settings › Models.
        ModelNote23,
        /// A model's note in Settings › Models.
        ModelNote24,
        /// A model's note in Settings › Models.
        ModelNote25,
        /// A model's note in Settings › Models.
        ModelNote26,
        /// A model's note in Settings › Models.
        ModelNote27,
        /// A model's note in Settings › Models.
        ModelNote28,
        /// A model's note in Settings › Models.
        ModelNote29,
        /// A model's note in Settings › Models.
        ModelNote30,
        /// A model's note in Settings › Models.
        ModelNote31,
        /// A model's note in Settings › Models.
        ModelNote32,
        /// A model's note in Settings › Models.
        ModelNote33,
        /// A model's note in Settings › Models.
        ModelNote34,
        /// A model's note in Settings › Models.
        ModelNote35,
        /// A model's note in Settings › Models.
        ModelNote36,
        /// A model's note in Settings › Models.
        ModelNote37,
        /// A model's note in Settings › Models.
        ModelNote38,
        /// A skill that is no longer there.
        SkillGone,
        /// A change to one of the skills that come with Spectrum.
        SkillBuiltIn,
        /// What a skill’s id may be.
        SkillId,
        /// A missing or too long description.
        SkillDescription,
        /// A name over 200 characters or instructions over 1 MB.
        SkillTooLong,
        /// `{id}` is taken.
        SkillExists,
        /// Add a skill, with no folder’s full path.
        SkillPickFolder,
        /// Add a skill, with something else.
        SkillNotAFolder,
        /// Add a skill, with a folder without a SKILL.md.
        SkillNoFile,
        /// Add a skill, with a name that can’t be its id.
        SkillName,
        /// Add a skill: `{file}` is a link.
        SkillLink,
        /// Add a skill, with a folder over the limits.
        SkillFolderTooLarge,
        /// A skill’s file that isn’t there.
        SkillFileGone,
        /// A skill’s file over `{size}` KB.
        SkillFileTooLarge,
        /// A skill’s file that isn’t text.
        SkillFileNotText,
        /// Saving over the limit.
        SkillFileText,
        /// A file’s path that can’t be used in a skill.
        SkillPath,
        /// Saving a file over the limit.
        SkillTooManyFiles,
        /// A skill picked with / that is off here.
        SkillOff,
    }
}
