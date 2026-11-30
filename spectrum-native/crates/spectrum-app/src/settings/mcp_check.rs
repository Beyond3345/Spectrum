//! What Check in Settings › Agents › MCP servers shows (AG47), and the words the section reads from what the user
//! types (AG48–AG50; 2.8's `McpServers.tsx`). The check itself is spectrum-ai's `McpServers::check`: it starts
//! the server isolated, behind the network gate, as the agent would (stdio or Streamable HTTP), lists its tools
//! and pins them, which switching the server on needs.

/// The most tools a row names before it says how many are left.
const NAMED: usize = 4;

/// One tool the server listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tool {
    pub name: String,
    pub description: String,
    /// The server marks it read-only; any other asks the user first.
    pub read_only: bool,
}

impl From<spectrum_ai::mcp::ToolInfo> for Tool {
    fn from(info: spectrum_ai::mcp::ToolInfo) -> Self {
        Self {
            name: info.name,
            description: info.description,
            read_only: info.read_only,
        }
    }
}

/// What a row shows of its server's check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckState {
    /// The server is being started and asked.
    Checking,
    /// The tools it listed.
    Found(Vec<Tool>),
    /// Why it gave none: its words, the hosts the gate refused it (offered to allow) and the program's own
    /// output (Details).
    Failed {
        message: String,
        refused: Vec<String>,
        details: String,
    },
}

/// A command line as words: spaces part them, and quotes keep a word with spaces whole.
pub fn command_words(line: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut chars = line.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
            continue;
        }
        let mut word = String::new();
        if c == '"' || c == '\'' {
            chars.next();
            word.extend(chars.by_ref().take_while(|&x| x != c));
        } else {
            while let Some(&x) = chars.peek().filter(|x| !x.is_whitespace()) {
                word.push(x);
                chars.next();
            }
        }
        words.push(word);
    }
    words
}

/// Hosts (or ports) as typed in one box: spaces or commas part them.
pub fn host_words(line: &str) -> Vec<String> {
    line.split(|c: char| c.is_whitespace() || c == ',')
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Ports as typed: a number is a number; anything else is `-1`, which the engine names in its refusal.
pub fn port_words(line: &str) -> Vec<i64> {
    host_words(line)
        .iter()
        .map(|w| {
            w.parse::<u32>()
                .ok()
                .filter(|_| w.len() <= 5)
                .map_or(-1, i64::from)
        })
        .collect()
}

const NPM: &[&str] = &["registry.npmjs.org"];
const PYPI: &[&str] = &["pypi.org", "files.pythonhosted.org"];

/// What a command that fetches its program before it runs it needs to reach: the tool's name and its
/// registry's hosts (npm's for `npx`, `npm`, `pnpm dlx` and `bunx`; `PyPI`'s for `uvx` and `pipx`), or `None`.
pub fn download_hosts(
    command: &str,
    args: &[String],
) -> Option<(&'static str, &'static [&'static str])> {
    let base = command
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .to_lowercase();
    let name = [".cmd", ".exe", ".ps1"]
        .iter()
        .find_map(|ext| base.strip_suffix(ext))
        .unwrap_or(&base);
    match name {
        "pnpm" => (args.first().map(String::as_str) == Some("dlx")).then_some(("pnpm dlx", NPM)),
        "npx" => Some(("npx", NPM)),
        "npm" => Some(("npm", NPM)),
        "bunx" => Some(("bunx", NPM)),
        "uvx" => Some(("uvx", PYPI)),
        "pipx" => Some(("pipx", PYPI)),
        _ => None,
    }
}

/// Hosts as a sentence: "a", "a and b", "a, b and c".
pub fn listed(hosts: &[String]) -> String {
    match hosts {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// The row's words for what a server listed: how many tools, and the first few names.
pub fn summary(tools: &[Tool]) -> String {
    match tools.len() {
        0 => "No tools.".to_owned(),
        1 => format!("1 tool: {}", tools[0].name),
        count => {
            let shown: Vec<&str> = tools
                .iter()
                .take(NAMED)
                .map(|tool| tool.name.as_str())
                .collect();
            let mut text = shown.join(", ");
            if count > shown.len() {
                text.push_str(", …");
            }
            format!("{count} tools: {text}")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tools(names: &[&str]) -> Vec<Tool> {
        names
            .iter()
            .map(|name| Tool {
                name: (*name).to_owned(),
                description: String::new(),
                read_only: false,
            })
            .collect()
    }

    #[test]
    fn the_row_counts_and_names_the_tools() {
        assert_eq!(summary(&[]), "No tools.");
        assert_eq!(summary(&tools(&["read_file"])), "1 tool: read_file");
        assert_eq!(
            summary(&tools(&["read_file", "search", "write"])),
            "3 tools: read_file, search, write"
        );
        assert_eq!(
            summary(&tools(&["a", "b", "c", "d", "e", "f"])),
            "6 tools: a, b, c, d, …"
        );
    }

    #[test]
    fn typed_commands_hosts_and_ports_are_read_as_2_8_read_them() {
        assert_eq!(
            command_words(r#"npx -y "my server" 'a b' c"#),
            ["npx", "-y", "my server", "a b", "c"]
        );
        assert_eq!(
            host_words(" api.example.com, b.org  c.net,"),
            ["api.example.com", "b.org", "c.net"]
        );
        assert_eq!(port_words("23119, 8080 x 999999"), [23119, 8080, -1, -1]);
    }

    #[test]
    fn a_downloading_command_is_offered_its_registry() {
        let none: Vec<String> = Vec::new();
        assert_eq!(download_hosts("npx", &none), Some(("npx", NPM)));
        assert_eq!(
            download_hosts("/opt/homebrew/bin/uvx", &none),
            Some(("uvx", PYPI))
        );
        assert_eq!(
            download_hosts(r"C:\nodejs\NPX.CMD", &none),
            Some(("npx", NPM))
        );
        assert_eq!(
            download_hosts("pnpm", &["dlx".to_owned()]),
            Some(("pnpm dlx", NPM))
        );
        assert_eq!(download_hosts("pnpm", &["run".to_owned()]), None);
        assert_eq!(download_hosts("node", &none), None);
        let hosts = |h: &[&str]| h.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(listed(&hosts(&["a"])), "a");
        assert_eq!(listed(&hosts(&["a", "b"])), "a and b");
        assert_eq!(listed(&hosts(&["a", "b", "c"])), "a, b and c");
    }
}
