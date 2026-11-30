//! What the `spectrum-tools` program does with its arguments (the program itself is the `spectrum-tools`
//! crate, which adds the tools of spectrum-references).

use std::io::Write;
use std::path::Path;
use std::sync::Arc;

use crate::agent::ToolHost;
use crate::mcp::ToolsServer;

const USAGE: &str = "Usage: spectrum-tools --root <working copy> --state <run folder> [--compile --main <file> --engine <engine>]\n       spectrum-tools file <read|write|delete> <path>";

/// Runs `spectrum-tools`; the result is its exit code. `host` gives the server the rest of Spectrum's tools.
pub fn tools_main(args: &[String], host: impl FnOnce(&ToolsServer) -> Arc<dyn ToolHost>) -> u8 {
    match args {
        [command, op, file] if command == "file" => {
            u8::try_from(crate::sandbox::file_op_main(op, Path::new(file))).unwrap_or(1)
        }
        _ => {
            let code = crate::mcp::serve_main(args, host);
            if code == 2 {
                let _ = writeln!(std::io::stderr(), "{USAGE}");
            }
            code
        }
    }
}
