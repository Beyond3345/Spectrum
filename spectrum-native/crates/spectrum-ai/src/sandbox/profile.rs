//! The Seatbelt profile of an isolated agent (2.8's `sandboxProfile`): it reads the system and its runtime,
//! reads and writes its workspace and private home, never the names no agent may have, and reaches the network
//! only as the caller says.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// What every program reads to run at all.
pub const SYSTEM_READS: [&str; 9] = [
    "/System",
    "/usr",
    "/bin",
    "/sbin",
    "/Library",
    "/opt/homebrew",
    "/usr/local",
    "/private/etc",
    "/private/var/db",
];

/// The active developer folder's app (`xcode-select -p`), which `/usr/bin/git` and the other shims run from, or
/// none when it is under `/Library` already. Never the rest of `/Applications`.
pub fn developer_reads() -> &'static [PathBuf] {
    static FOUND: OnceLock<Vec<PathBuf>> = OnceLock::new();
    FOUND.get_or_init(|| {
        let dir = std::process::Command::new("/usr/bin/xcode-select")
            .arg("-p")
            .output()
            .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned())
            .unwrap_or_default();
        developer_app(&dir).into_iter().collect()
    })
}

/// `/Applications/Xcode.app/Contents/Developer` → `/Applications/Xcode.app`.
fn developer_app(dir: &str) -> Option<PathBuf> {
    let rest = dir.strip_prefix("/Applications/")?;
    let is_app = |name: &&str| {
        Path::new(name)
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("app"))
    };
    let app = rest.split('/').next().filter(is_app);
    Some(app.map_or_else(
        || PathBuf::from(dir),
        |app| Path::new("/Applications").join(app),
    ))
}

/// A path as the profile writes one: a quoted string.
fn q(path: &Path) -> String {
    serde_json::Value::String(path.to_string_lossy().into_owned()).to_string()
}

/// The names no agent may read or write, as a pattern for one file name with each letter in either case:
/// Spectrum's, git's and Claude's folders and the secret files of [`crate::workspace::agent_hidden_name`]'s list.
pub(crate) fn hidden_pattern() -> String {
    let pattern = r"\.spectrum|\.git|\.claude|\.env(\..*)?|\.netrc|\.npmrc|\.pypirc|id_rsa|id_dsa|id_ecdsa|id_ed25519|.*\.(pem|p12|pfx|keystore|jks|ppk|key)";
    pattern.chars().fold(String::new(), |mut out, c| {
        if c.is_ascii_lowercase() {
            let _ = write!(out, "[{c}{}]", c.to_ascii_uppercase());
        } else {
            out.push(c);
        }
        out
    })
}

fn regex_escaped(text: &str) -> String {
    text.chars().fold(String::new(), |mut out, c| {
        if r".*+?^${}()|[]\".contains(c) {
            out.push('\\');
        }
        out.push(c);
        out
    })
}

/// What a profile is written from. Paths are real paths (links followed).
#[derive(Debug, Clone, Default)]
pub struct ProfileOptions {
    pub workspace: PathBuf,
    pub home: PathBuf,
    /// The folder of the program started, which it reads.
    pub runtime_dir: PathBuf,
    pub runtime_paths: Vec<PathBuf>,
    /// Folders inside what it may read that it still may not (the project, for an agent working on a copy).
    pub forbidden_roots: Vec<PathBuf>,
    /// No network at all (a chart's script), where an agent has HTTPS.
    pub offline: bool,
    /// The one way out is this port on this computer, where Spectrum's gate checks each host against a list: no
    /// other address, and no name lookup, which would carry text out in the names asked for.
    pub gate_port: Option<u16>,
    /// Ports on this computer it may also reach (an MCP server's local service), checked by the caller.
    pub local_ports: Vec<u16>,
    /// The program serves itself from a port on this computer that it picks, which no rule can name, so it may
    /// bind, take connections on and reach every port here but `spectrum_ports`. Only with the user's switch.
    pub loopback: bool,
    /// Ports of Spectrum's own, which no agent reaches even with `loopback`.
    pub spectrum_ports: Vec<u16>,
}

/// The profile for `sandbox-exec -p`.
pub fn sandbox_profile(o: &ProfileOptions) -> String {
    let mut reads: Vec<PathBuf> = SYSTEM_READS.iter().map(PathBuf::from).collect();
    reads.extend(developer_reads().iter().cloned());
    reads.push(o.runtime_dir.clone());
    reads.extend(o.runtime_paths.iter().cloned());
    let mut seen = Vec::new();
    reads.retain(|p| {
        !seen.contains(p) && {
            seen.push(p.clone());
            true
        }
    });
    let subpaths = |paths: &[PathBuf]| -> String {
        paths
            .iter()
            .map(|p| format!("(subpath {})", q(p)))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let hidden = serde_json::Value::String(format!(
        "{}/(.*/)?({})(/.*)?$",
        regex_escaped(&o.workspace.to_string_lossy()),
        hidden_pattern()
    ));
    let mut p = String::new();
    let mut line = |text: &str| {
        p.push_str(text);
        p.push('\n');
    };
    line("(version 1)");
    line("(deny default)");
    line("(allow process-exec process-fork sysctl-read file-map-executable)");
    line("(allow process-info* (target same-sandbox))");
    line("(allow signal (target same-sandbox))");
    line("(allow file-read-metadata)");
    line(&format!(
        "(allow file-read* (literal \"/\") {})",
        subpaths(&reads)
    ));
    line(&format!(
        "(allow file-read* file-write* (subpath {}) (subpath {}))",
        q(&o.workspace),
        q(&o.home)
    ));
    for root in &o.forbidden_roots {
        line(&format!(
            "(deny file-read* file-write* (subpath {}))",
            q(root)
        ));
    }
    line(
        "(allow file-read* file-write-data (literal \"/dev/null\") (literal \"/dev/zero\") (subpath \"/dev/fd\"))",
    );
    line("(allow file-read* (literal \"/dev/random\") (literal \"/dev/urandom\"))");
    line(&format!("(deny file-read* file-write* (regex {hidden}))"));
    line("(allow mach-lookup");
    line("  (global-name \"com.apple.system.opendirectoryd.libinfo\")");
    line("  (global-name \"com.apple.system.opendirectoryd.membership\")");
    line("  (global-name \"com.apple.bsd.dirhelper\")");
    if o.offline {
        line("  (global-name \"com.apple.system.logger\"))");
        return p;
    }
    line("  (global-name \"com.apple.system.logger\")");
    line("  (global-name \"com.apple.networkd\")");
    line("  (global-name \"com.apple.trustd.agent\")");
    // the system's list of trusted roots, which a program that checks certificates itself reads (rustls with the
    // system's roots, Codex's): without it the list is empty and every HTTPS connection fails. Apple's own app
    // sandbox allows it to every app
    line("  (global-name \"com.apple.SecurityServer\")");
    line("  (global-name \"com.apple.TrustEvaluationAgent\")");
    line("  (global-name \"com.apple.SystemConfiguration.DNSConfiguration\")");
    line("  (global-name \"com.apple.SystemConfiguration.configd\"))");
    line("(allow system-socket (require-all (socket-domain AF_SYSTEM) (socket-protocol 2)))");
    if let Some(port) = o.gate_port {
        line("; the gate is the only way out");
        line(&format!(
            "(allow network-outbound (remote tcp \"localhost:{port}\"))"
        ));
    } else {
        line("; HTTPS is available; local HTTP APIs and Unix sockets are not.");
        line("(allow network-outbound (require-all (remote tcp \"*:443\")");
        line("  (require-not (remote ip \"localhost:*\"))))");
        line("(allow network-outbound (remote udp \"*:53\"))");
        line("; names go through the system's resolver, which is how most programs look one up");
        line("(allow network-outbound (literal \"/private/var/run/mDNSResponder\"))");
    }
    line("; the kernel's sockets that say which route and source address a connection takes");
    line(
        "(allow network-outbound (control-name \"com.apple.netsrc\") (control-name \"com.apple.network.statistics\"))",
    );
    for port in o.local_ports.iter().filter(|p| **p > 0) {
        line(&format!(
            "(allow network-outbound (remote tcp \"localhost:{port}\"))"
        ));
    }
    if o.loopback {
        line(
            "; its own server, on a port of its choosing: any port on this computer, then (the last rule that matches wins) never Spectrum's own",
        );
        line("(allow network-bind network-inbound (local tcp \"localhost:*\"))");
        line("(allow network-outbound (remote tcp \"localhost:*\"))");
        for port in &o.spectrum_ports {
            line(&format!(
                "(deny network-outbound (remote tcp \"localhost:{port}\"))"
            ));
        }
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> ProfileOptions {
        ProfileOptions {
            workspace: "/w".into(),
            home: "/h".into(),
            runtime_dir: "/usr/bin".into(),
            ..ProfileOptions::default()
        }
    }

    /// The profile's own rule for hidden names, as a Rust pattern (the two engines read this one alike).
    fn hidden_rule(profile: &str) -> regex::Regex {
        let line = profile
            .lines()
            .find(|l| l.contains("[sS][pP][eE][cC]"))
            .unwrap();
        let quoted = line
            .strip_prefix("(deny file-read* file-write* (regex ")
            .unwrap()
            .strip_suffix("))")
            .unwrap();
        let pattern: String = serde_json::from_str(quoted).unwrap();
        regex::Regex::new(&format!("^{pattern}")).unwrap()
    }

    #[test]
    fn the_sandboxs_own_rule_is_written_from_the_list_of_secret_names() {
        let rule = hidden_rule(&sandbox_profile(&base()));
        let secrets = [
            ".env",
            ".env.local",
            ".ENV",
            ".netrc",
            ".npmrc",
            ".pypirc",
            "id_rsa",
            "id_dsa",
            "id_ecdsa",
            "id_ed25519",
            "server.pem",
            "cert.p12",
            "cert.PFX",
            "release.keystore",
            "trust.jks",
            "putty.ppk",
            "slides.key",
            "ID_RSA",
            "Server.PEM",
            ".git",
            ".GIT",
            ".Spectrum",
            ".claude",
            ".Claude",
        ];
        let plain = [
            "main.tex",
            "environment.tex",
            "id_rsa.pub",
            "pem",
            "keynote.txt",
            "refs.bib",
            ".gitignore",
            "npmrc.md",
        ];
        for name in secrets {
            assert!(rule.is_match(&format!("/w/sub/{name}")), "{name}");
            assert!(rule.is_match(&format!("/w/{name}/inside/it")), "{name}");
            assert!(crate::workspace::agent_hidden_name(name), "{name}");
        }
        for name in plain {
            assert!(!rule.is_match(&format!("/w/sub/{name}")), "{name}");
            assert!(!crate::workspace::agent_hidden_name(name), "{name}");
        }
        // only below the workspace, whose own name is taken as text
        assert!(!rule.is_match("/elsewhere/.env"));
        let odd = sandbox_profile(&ProfileOptions {
            workspace: "/w (1)/a.b".into(),
            ..base()
        });
        assert!(hidden_rule(&odd).is_match("/w (1)/a.b/.env"));
        assert!(!hidden_rule(&odd).is_match("/w (1)/aXb/.env"));
    }

    #[test]
    fn a_profile_reads_its_runtime_writes_its_workspace_and_home_and_is_refused_the_project() {
        let profile = sandbox_profile(&ProfileOptions {
            runtime_paths: vec!["/opt/agent".into()],
            forbidden_roots: vec!["/Users/me/Paper \"A\"".into()],
            ..base()
        });
        assert!(profile.starts_with("(version 1)\n(deny default)\n"));
        assert!(
            profile.contains("(allow file-read* file-write* (subpath \"/w\") (subpath \"/h\"))")
        );
        assert!(profile.contains("(subpath \"/usr/bin\") (subpath \"/opt/agent\")"));
        let denied = profile
            .find(r#"(deny file-read* file-write* (subpath "/Users/me/Paper \"A\""))"#)
            .unwrap();
        assert!(denied > profile.find("(allow file-read* file-write*").unwrap());
        // the trusted roots, for a program that checks certificates itself
        for service in [
            "com.apple.SecurityServer",
            "com.apple.trustd.agent",
            "com.apple.TrustEvaluationAgent",
        ] {
            assert!(
                profile.contains(&format!("(global-name \"{service}\")")),
                "{service}"
            );
        }
        assert!(profile.contains("(remote tcp \"*:443\")"));
        assert!(profile.contains("/private/var/run/mDNSResponder"));
    }

    #[test]
    fn a_profile_with_a_gate_opens_that_port_and_nothing_else_of_the_network() {
        let profile = sandbox_profile(&ProfileOptions {
            gate_port: Some(45678),
            ..base()
        });
        assert!(profile.contains("(allow network-outbound (remote tcp \"localhost:45678\"))"));
        assert!(!profile.contains("*:443"));
        assert!(!profile.contains("*:53"));
        assert!(!profile.contains("mDNSResponder"));
        // a program with no network has neither, nor the services a connection needs
        let offline = sandbox_profile(&ProfileOptions {
            offline: true,
            gate_port: Some(45678),
            loopback: true,
            local_ports: vec![23119],
            ..base()
        });
        assert!(!offline.contains("network"));
        assert!(!offline.contains("localhost"));
        assert!(!offline.contains("SecurityServer"));
        assert!(
            offline
                .trim_end()
                .ends_with("(global-name \"com.apple.system.logger\"))")
        );
        // an MCP server's local service
        let local = sandbox_profile(&ProfileOptions {
            local_ports: vec![23119, 0],
            ..base()
        });
        assert!(local.contains("(allow network-outbound (remote tcp \"localhost:23119\"))"));
        assert!(!local.contains("localhost:0\""));
    }

    #[test]
    fn the_switch_for_an_agents_own_server_opens_every_local_port_then_refuses_spectrums_own() {
        assert!(!sandbox_profile(&base()).contains("tcp \"localhost:*\""));
        let profile = sandbox_profile(&ProfileOptions {
            loopback: true,
            spectrum_ports: vec![38787, 38796],
            ..base()
        });
        let open = profile
            .find("(allow network-outbound (remote tcp \"localhost:*\"))")
            .unwrap();
        assert!(
            profile.contains("(allow network-bind network-inbound (local tcp \"localhost:*\"))")
        );
        // the last rule that matches wins, so each refusal comes after the opening
        for port in [38787, 38796] {
            assert!(
                profile
                    .find(&format!(
                        "(deny network-outbound (remote tcp \"localhost:{port}\"))"
                    ))
                    .unwrap()
                    > open
            );
        }
    }

    #[test]
    fn the_developer_folder_is_its_app_and_never_the_rest_of_applications() {
        assert_eq!(
            developer_app("/Applications/Xcode.app/Contents/Developer"),
            Some("/Applications/Xcode.app".into())
        );
        assert_eq!(
            developer_app("/Applications/Tools"),
            Some("/Applications/Tools".into())
        );
        assert_eq!(developer_app("/Library/Developer/CommandLineTools"), None);
        assert_eq!(developer_app(""), None);
    }
}
