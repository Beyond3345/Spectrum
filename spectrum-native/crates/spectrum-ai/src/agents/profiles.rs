//! Every local agent Spectrum knows, in picker order (2.8's `PROFILES`): how each is started, signed in,
//! installed and held to its hosts.

/// An ACP adapter Spectrum installs itself, pinned to its version, its npm checksum and its whole tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Adapter {
    pub package: &'static str,
    pub version: &'static str,
    /// The script inside the package that is the agent.
    pub bin: &'static str,
    pub integrity: &'static str,
    pub official: bool,
    pub publisher: &'static str,
    /// Its size on an Apple silicon Mac, as the confirmation says.
    pub size: &'static str,
    /// The `package-lock.json` that pins every package it installs.
    pub lock: &'static str,
}

/// A program the adapter starts, found on the search path or as a desktop app, passed to it in `env`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Needs {
    pub name: &'static str,
    pub command: &'static str,
    pub app: Option<&'static str>,
    pub install: &'static str,
    pub env: &'static str,
}

/// The agent's desktop app, by name, and the agent program inside the Mac app when it carries one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct App {
    pub name: &'static str,
    pub bin: Option<&'static str>,
}

/// One agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct Profile {
    pub id: &'static str,
    pub name: &'static str,
    /// The program, and its other names.
    pub command: &'static str,
    pub alt: &'static [&'static str],
    pub args: &'static [&'static str],
    /// Its setup guide.
    pub url: &'static str,
    /// The hosts its provider needs, which an agent held to a list reaches.
    pub hosts: &'static [&'static str],
    /// Its own documentation names those hosts and says it honours the proxy variables.
    pub documented: bool,
    /// What its ACP mode starts on a port of this computer it picks itself (`OpenCode` 2, Antigravity).
    pub loopback: Option<&'static str>,
    /// The variables a saved key may go in; the first is the default.
    pub keys: &'static [&'static str],
    /// Its login and configuration files under the home folder, which Copy existing login copies.
    pub login: &'static [&'static str],
    /// The command that signs in, and what to do in it.
    pub sign_in: Option<&'static str>,
    pub then: Option<&'static str>,
    /// The command that installs it, which Spectrum only shows.
    pub install: Option<&'static str>,
    /// The ACP authentication method that takes a saved key.
    pub key_auth: Option<&'static str>,
    /// The ACP authentication method always asked for.
    pub auth: Option<&'static str>,
    /// The capabilities of `JetBrains`' AIR extension Spectrum declares to it.
    pub air: &'static [&'static str],
    pub adapter: Option<Adapter>,
    pub needs: Option<Needs>,
    pub app: Option<App>,
    /// It signs in inside its own app.
    pub app_sign_in: bool,
    pub experimental: Option<&'static str>,
    /// Why it is off on Windows.
    pub windows: Option<&'static str>,
    /// Why it cannot be started yet.
    pub planned: Option<&'static str>,
}

const ACP_PROJECT: &str = "the Agent Client Protocol project";

const BASE: Profile = Profile {
    id: "",
    name: "",
    command: "",
    alt: &[],
    args: &[],
    url: "",
    hosts: &[],
    documented: false,
    loopback: None,
    keys: &[],
    login: &[],
    sign_in: None,
    then: None,
    install: None,
    key_auth: None,
    auth: None,
    air: &[],
    adapter: None,
    needs: None,
    app: None,
    app_sign_in: false,
    experimental: None,
    windows: None,
    planned: None,
};

/// Every agent, in picker order.
pub const PROFILES: &[Profile] = &[
    Profile {
        id: "opencode",
        name: "OpenCode",
        command: "opencode",
        args: &["acp"],
        url: "https://opencode.ai/docs/acp/",
        hosts: &[
            "api.openai.com",
            "api.anthropic.com",
            "openrouter.ai",
            "generativelanguage.googleapis.com",
            "api.deepseek.com",
            "opencode.ai",
            "models.dev",
            "models.opencode.ai",
        ],
        loopback: Some("local server"),
        keys: &[
            "OPENAI_API_KEY",
            "ANTHROPIC_API_KEY",
            "OPENROUTER_API_KEY",
            "GOOGLE_GENERATIVE_AI_API_KEY",
            "DEEPSEEK_API_KEY",
        ],
        login: &[
            ".local/share/opencode/auth.json",
            ".config/opencode/opencode.json",
            ".config/opencode/opencode.jsonc",
        ],
        sign_in: Some("opencode auth login"),
        then: Some("In OpenCode 2, type /connect inside opencode instead."),
        install: Some("brew install anomalyco/tap/opencode-v2"),
        windows: Some(
            "OpenCode 2 starts a local server on a port it chooses itself, which Windows isolation does not open. It works on a Mac.",
        ),
        ..BASE
    },
    Profile {
        id: "codex",
        name: "Codex",
        command: "codex-acp",
        url: "https://github.com/agentclientprotocol/codex-acp",
        hosts: &["api.openai.com", "chatgpt.com", "auth.openai.com"],
        keys: &["OPENAI_API_KEY"],
        login: &[".codex/auth.json"],
        sign_in: Some("codex login"),
        key_auth: Some("api-key"),
        air: &["sessionFailure"],
        adapter: Some(Adapter {
            package: "@agentclientprotocol/codex-acp",
            version: "2.7.0",
            bin: "dist/index.js",
            integrity: "sha512-fFFU/tV5DltBzN4cZIh5tJEWGTZFXbwHU7I5RxPkmrGraw3jhAIuvTeudYwK3wAbV311WgIi7qONl2I8uRV2jw==",
            official: true,
            publisher: ACP_PROJECT,
            size: "370 MB",
            lock: include_str!("../../assets/adapters/codex/package-lock.json"),
        }),
        ..BASE
    },
    // never “Claude Code”: an API key only, with the claude.ai sign-in hidden (Anthropic's Agent SDK terms)
    Profile {
        id: "claude",
        name: "Claude Agent",
        command: "claude-agent-acp",
        args: &["--hide-claude-auth"],
        url: "https://github.com/agentclientprotocol/claude-agent-acp",
        hosts: &["api.anthropic.com"],
        documented: true,
        air: &["sessionFailure"],
        keys: &["ANTHROPIC_API_KEY"],
        adapter: Some(Adapter {
            package: "@agentclientprotocol/claude-agent-acp",
            version: "0.108.1",
            bin: "dist/index.js",
            integrity: "sha512-Qn1EjtmqJtEhwvMLfeWPZXLv9++hfM5dkAiVOTJEp28TBcebLR7Gypm7KGWAf1g7/ei1R3w3teOlMIl9f3+j4Q==",
            official: true,
            publisher: ACP_PROJECT,
            size: "350 MB",
            lock: include_str!("../../assets/adapters/claude/package-lock.json"),
        }),
        ..BASE
    },
    Profile {
        id: "gemini",
        name: "Gemini CLI",
        command: "gemini",
        args: &["--acp"],
        url: "https://github.com/google-gemini/gemini-cli",
        hosts: &[
            "generativelanguage.googleapis.com",
            "cloudcode-pa.googleapis.com",
            "oauth2.googleapis.com",
            "www.googleapis.com",
        ],
        keys: &["GEMINI_API_KEY"],
        login: &[
            ".gemini/settings.json",
            ".gemini/oauth_creds.json",
            ".gemini/google_accounts.json",
        ],
        sign_in: Some("gemini"),
        then: Some("Choose Sign in with Google."),
        install: Some("npm install -g @google/gemini-cli"),
        ..BASE
    },
    // Google's sign-in lives in the system keychain, which isolation does not open, so a key goes through
    // ACP's own Gemini API key method; agy acp serves itself from a language server on 127.0.0.1:0
    Profile {
        id: "antigravity",
        name: "Antigravity",
        command: "agy",
        args: &["acp"],
        loopback: Some("language server"),
        url: "https://antigravity.google/docs/ide/extensions/acp",
        hosts: &[
            "generativelanguage.googleapis.com",
            "cloudcode-pa.googleapis.com",
            "businessaicode.googleapis.com",
            "aiplatform.googleapis.com",
            "oauth2.googleapis.com",
        ],
        keys: &["GEMINI_API_KEY"],
        key_auth: Some("gemini-api-key"),
        install: Some(if cfg!(windows) {
            "irm https://antigravity.google/cli/install.ps1 | iex"
        } else {
            "curl -fsSL https://antigravity.google/cli/install.sh | bash"
        }),
        app: Some(App {
            name: "Antigravity",
            bin: None,
        }),
        ..BASE
    },
    Profile {
        id: "copilot",
        name: "GitHub Copilot CLI",
        command: "copilot",
        args: &["--acp"],
        url: "https://github.com/github/copilot-cli",
        hosts: &[
            "api.github.com",
            "api.githubcopilot.com",
            "*.githubcopilot.com",
            "copilot-proxy.githubusercontent.com",
        ],
        keys: &["GH_TOKEN"],
        install: Some("npm install -g @github/copilot"),
        ..BASE
    },
    Profile {
        id: "cursor",
        name: "Cursor",
        command: "cursor-agent",
        alt: &["agent"],
        args: &["acp"],
        url: "https://cursor.com/docs/cli/acp",
        hosts: &["*.cursor.sh", "cursor.com", "*.cursor.com"],
        keys: &["CURSOR_API_KEY"],
        auth: Some("cursor_login"),
        install: Some("curl https://cursor.com/install -fsS | bash"),
        ..BASE
    },
    Profile {
        id: "kimi",
        name: "Kimi Code",
        command: "kimi",
        args: &["acp"],
        url: "https://www.kimi.com/code/docs/en/kimi-code-cli/reference/kimi-acp.html",
        hosts: &[
            "api.kimi.com",
            "www.kimi.com",
            "api.moonshot.cn",
            "api.moonshot.ai",
        ],
        keys: &["KIMI_API_KEY"],
        login: &[
            ".kimi-code/config.toml",
            ".kimi-code/credentials.json",
            ".kimi/config.toml",
            ".kimi/credentials.json",
        ],
        sign_in: Some("kimi"),
        then: Some("Type /login."),
        install: Some("npm install -g @moonshot-ai/kimi-code"),
        app: Some(App {
            name: "Kimi Code",
            bin: None,
        }),
        ..BASE
    },
    Profile {
        id: "hermes",
        name: "Hermes",
        command: "hermes",
        args: &["acp"],
        url: "https://hermes-agent.nousresearch.com/docs/user-guide/features/acp",
        hosts: &["openrouter.ai", "api.openai.com", "api.anthropic.com"],
        keys: &["OPENROUTER_API_KEY", "OPENAI_API_KEY", "ANTHROPIC_API_KEY"],
        login: &[".hermes/config.yaml", ".hermes/auth.json", ".hermes/.env"],
        sign_in: Some("hermes model"),
        install: Some("curl -fsSL https://hermes-agent.nousresearch.com/install.sh | bash"),
        ..BASE
    },
    Profile {
        id: "qoder",
        name: "Qoder",
        command: "qoder",
        alt: &["qodercli"],
        args: &["--acp"],
        url: "https://docs.qoder.com/cli/acp",
        hosts: &["*.qoder.sh", "*.qoder.com"],
        keys: &["QODER_PERSONAL_ACCESS_TOKEN"],
        install: Some("npm install -g @qoder-ai/qodercli"),
        app: Some(App {
            name: "Qoder",
            bin: None,
        }),
        experimental: Some(
            "The ACP registry has paused Qoder because its ACP start failed in some releases. Test checks the version you have.",
        ),
        ..BASE
    },
    Profile {
        id: "pi",
        name: "Pi",
        command: "pi-acp",
        url: "https://github.com/svkozak/pi-acp",
        hosts: &["api.openai.com", "api.anthropic.com", "openrouter.ai"],
        keys: &["OPENAI_API_KEY", "ANTHROPIC_API_KEY", "OPENROUTER_API_KEY"],
        login: &[
            ".pi/agent/auth.json",
            ".pi/agent/models.json",
            ".pi/agent/settings.json",
        ],
        sign_in: Some("pi"),
        then: Some("Type /login."),
        adapter: Some(Adapter {
            package: "pi-acp",
            version: "0.0.34",
            bin: "dist/index.js",
            integrity: "sha512-MrCp37UbpUzkTkzTIMJQf1RYrT+kr4fgGDGFoLmBN26UupuCZp0XxVIY+7XYsMo3yDnzDeZUJ0jPyM3Si6Bkkg==",
            official: false,
            publisher: "svkozak",
            size: "7 MB",
            lock: include_str!("../../assets/adapters/pi/package-lock.json"),
        }),
        needs: Some(Needs {
            name: "Pi",
            command: "pi",
            app: None,
            install: "npm install -g @earendil-works/pi-coding-agent",
            env: "PI_ACP_PI_COMMAND",
        }),
        experimental: Some(
            "Uses a community adapter. Pi edits files and runs commands itself, so Spectrum does not show them as they happen, and Spectrum’s tools do not reach it.",
        ),
        ..BASE
    },
    Profile {
        id: "deepseek",
        name: "DeepSeek Harness",
        command: "dsh",
        args: &["--profile", "acp"],
        url: "https://github.com/deepseek-ai/deepseek-harness/tree/master/packages/acp",
        hosts: &["api.deepseek.com"],
        keys: &["DEEPSEEK_API_KEY"],
        install: Some("npm install -g @deepseek-ai/dsh@next"),
        app: Some(App {
            name: "DeepSeek Harness",
            bin: Some("Contents/Resources/runtime/cli/bin/dsh"),
        }),
        ..BASE
    },
    // the adapter's own default lets ZCode act without asking, so it always starts in build mode
    Profile {
        id: "zcode",
        name: "ZCode",
        command: "zcode-acp-server",
        url: "https://github.com/william0wang/zcode-acp",
        hosts: &["api.z.ai", "open.bigmodel.cn"],
        login: &[".zcode/v2/config.json", ".zcode/v2/credentials.json"],
        app_sign_in: true,
        adapter: Some(Adapter {
            package: "zcode-acp-server",
            version: "0.76.3",
            bin: "dist/cli.js",
            integrity: "sha512-ClEiDU4z+TQLGM0RselWe7qw7m5WuRQoapoKng/L1Bkpbdkn/k5k5/BCU4INVHSyvF374Wvyny10GX56axuctQ==",
            official: false,
            publisher: "william0wang",
            size: "330 MB",
            lock: include_str!("../../assets/adapters/zcode/package-lock.json"),
        }),
        needs: Some(Needs {
            name: "ZCode",
            command: "zcode",
            app: Some("ZCode"),
            install: "Install the ZCode app from Z.ai.",
            env: "ZCODE_BIN",
        }),
        experimental: Some(
            "Uses a community adapter that drives ZCode’s internal app server. The adapter also installs about 330 MB of packages from other publishers, including a community DeepSeek harness. Spectrum always starts it in build mode, as its own default lets it act without asking.",
        ),
        ..BASE
    },
    Profile {
        id: "workbuddy",
        name: "WorkBuddy",
        url: "https://open.workbuddy.cn/en/docs/openapi",
        planned: Some(
            "Planned. WorkBuddy needs a registered application secret that cannot live in a desktop app, so it will connect through its official platform with remote support in a later release.",
        ),
        ..BASE
    },
];

/// Every variable a saved key may go in.
pub const PROVIDER_KEYS: &[&str] = &[
    "OPENAI_API_KEY",
    "ANTHROPIC_API_KEY",
    "OPENROUTER_API_KEY",
    "GOOGLE_GENERATIVE_AI_API_KEY",
    "GEMINI_API_KEY",
    "DEEPSEEK_API_KEY",
    "KIMI_API_KEY",
    "ZAI_API_KEY",
    "QODER_PERSONAL_ACCESS_TOKEN",
    "CURSOR_API_KEY",
    "GH_TOKEN",
];

/// How far Spectrum vouches for an agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Support {
    /// Used for real tasks inside Spectrum's isolation.
    Supported,
    /// Spectrum can start it, but it has not been used for real tasks in isolation.
    Untested,
}

impl Support {
    pub fn label(self, locale: spectrum_i18n::Locale) -> &'static str {
        use spectrum_i18n::Message as _;
        use spectrum_i18n::agents::Key as T;
        match self {
            Self::Supported => T::SupportSupported,
            Self::Untested => T::SupportUntested,
        }
        .text(locale)
    }

    pub fn meaning(self, locale: spectrum_i18n::Locale) -> &'static str {
        use spectrum_i18n::Message as _;
        use spectrum_i18n::agents::Key as T;
        match self {
            Self::Supported => T::SupportSupportedMeaning,
            Self::Untested => T::SupportUntestedMeaning,
        }
        .text(locale)
    }
}

impl Profile {
    pub fn support(&self) -> Support {
        if matches!(self.id, "deepseek" | "codex" | "opencode" | "antigravity") {
            Support::Supported
        } else {
            Support::Untested
        }
    }

    /// Why it cannot be started on this computer: planned, or off on this platform.
    pub fn unavailable(&self) -> Option<&'static str> {
        policy(Platform::current()).unavailable(self)
    }

    /// The variable a key goes in by default.
    pub fn key(&self) -> &'static str {
        self.keys.first().copied().unwrap_or_default()
    }

    /// "personal access token" for an agent whose only variable is a token, else "API key".
    pub fn key_word(&self) -> &'static str {
        if self.keys.iter().any(|k| k.contains("TOKEN"))
            && !self.keys.iter().any(|k| k.contains("API_KEY"))
        {
            "personal access token"
        } else {
            "API key"
        }
    }
}

/// The platform a [`policy`] is for: a parameter, so its tests run on any computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Mac,
    Windows,
}

impl Platform {
    /// This computer's.
    pub const fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else {
            Self::Mac
        }
    }
}

/// What a platform offers a local agent (AG53): the one place launch, the session, Settings › Agents and the
/// Local agents tab ask.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Policy {
    windows: bool,
    /// Direct editing is offered; on Windows a session always works on a copy.
    pub direct: bool,
    /// Spectrum's tools server is offered to local agents (macOS only, as 2.8 had it).
    pub tools: bool,
}

impl Policy {
    /// Why `profile` can't start here: planned, or a reason it is off on Windows (`OpenCode` 2). Codex, Claude
    /// Agent, Pi and `ZCode` have none, so they stay available on Windows, unconfined (decisions 306–307).
    pub const fn unavailable(&self, profile: &Profile) -> Option<&'static str> {
        match (profile.planned, profile.windows) {
            (Some(why), _) => Some(why),
            (None, Some(why)) if self.windows => Some(why),
            _ => None,
        }
    }

    /// Whether a program runs with the user's normal access: on Windows, a Node-based one (Codex, Claude
    /// Agent, Pi and `ZCode` adapters, an npm shim), as Windows' sandbox can't give Node its own pipes
    /// (decision 306). A native program stays in the AppContainer; the sandbox token is never weakened.
    pub const fn unconfined(&self, on_node: bool) -> bool {
        self.windows && on_node
    }
}

/// What `platform` offers local agents. On Windows: no Direct, no Spectrum tools, Node-based programs
/// unconfined with a notice.
pub fn policy(platform: Platform) -> Policy {
    let windows = platform == Platform::Windows;
    Policy {
        windows,
        direct: !windows,
        tools: !windows,
    }
}

/// The agent by its id.
pub fn profile(id: &str) -> Option<&'static Profile> {
    PROFILES.iter().find(|p| p.id == id)
}
