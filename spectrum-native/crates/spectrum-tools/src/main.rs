//! Spectrum's tools for a local agent, run inside the agent's isolation: an MCP server over stdio
//! (`--root <copy> --state <run folder>`), one compile of a draft (`--compile`), and the file helper
//! (`file <read|write|delete> <path>`). See `spectrum_ai::tools_main`; this program adds the reference tools.

mod host;

use std::sync::Arc;

fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::ExitCode::from(spectrum_ai::tools_main(&args, |server| {
        Arc::new(host::References::new(server.state.clone()))
    }))
}
