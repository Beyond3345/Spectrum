//! What Check in Settings › Agents › MCP servers shows (AG47). The check itself is spectrum-ai's
//! `McpServers::check`: it starts the server isolated, behind the network gate, as the agent would (stdio or
//! Streamable HTTP), lists its tools and pins them, which switching the server on needs.

/// The most tools a row names before it says how many are left.
const NAMED: usize = 4;

/// One tool the server listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tool {
    pub name: String,
    pub description: String,
}

impl From<spectrum_ai::mcp::ToolInfo> for Tool {
    fn from(info: spectrum_ai::mcp::ToolInfo) -> Self {
        Self {
            name: info.name,
            description: info.description,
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
    /// Why it gave none.
    Failed(String),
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
}
