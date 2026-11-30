//! `DATA_DIR/mcp-servers.json` in 2.8's format, and what a server may be given: hosts, local ports and
//! environment variables.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use spectrum_core::keystore::{KeyStore, SecretStore};

use crate::network::{clean_host, clean_hosts};
use crate::workspace::write_atomic;

/// A server as the list keeps it. `tools` is the pinned hash of its tools from the last Check; `env` holds the
/// names of its variables only. `url` (new in 3.0) is a Streamable HTTP server's address, in place of a program.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpServer {
    pub name: String,
    #[serde(default)]
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub on: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tools: Option<String>,
    #[serde(default)]
    pub hosts: Vec<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub any_host: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub env: Vec<String>,
    /// Why the key store could not hold the variables, which are then in a file only this account reads.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env_why: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ports: Vec<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// What a later version keeps here.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A server as the user adds one: a program with its arguments, or an address.
#[derive(Debug, Clone, Default)]
pub struct NewServer {
    pub name: String,
    pub command: String,
    pub args: Vec<String>,
    pub hosts: Vec<String>,
    pub any_host: bool,
    pub url: Option<String>,
}

fn name_ok(name: &str) -> bool {
    (1..=24).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// The hosts as the user gave them, or the one that is no host name refused.
pub(crate) fn host_list(hosts: &[String]) -> Result<Vec<String>, String> {
    if hosts.len() > 100 {
        return Err("The hosts are a list of up to 100 names.".into());
    }
    if let Some(bad) = hosts.iter().find(|h| clean_host(h).is_none()) {
        let shown: String = bad.chars().take(80).collect();
        return Err(format!(
            "“{shown}” is not a host name. Give a name such as api.example.com, or *.example.com for every host below one."
        ));
    }
    Ok(clean_hosts(hosts))
}

impl NewServer {
    pub(crate) fn checked(self) -> Result<McpServer, String> {
        if !name_ok(&self.name) {
            return Err("A name is up to 24 lower-case letters, digits and hyphens.".into());
        }
        let url = match self.url.as_deref().map(str::trim).filter(|u| !u.is_empty()) {
            Some(url) => {
                let parsed = reqwest::Url::parse(url)
                    .ok()
                    .filter(|u| matches!(u.scheme(), "http" | "https") && u.host_str().is_some());
                Some(
                    parsed
                        .ok_or("Give the server’s address as https://host/path.")?
                        .to_string(),
                )
            }
            None => None,
        };
        let command = self.command.trim();
        if url.is_none() && (command.is_empty() || command.len() > 1000) {
            return Err("Give the command that starts the server.".into());
        }
        if self.args.len() > 50 || self.args.iter().any(|a| a.len() > 1000) {
            return Err("The arguments are a list of up to 50 words.".into());
        }
        Ok(McpServer {
            name: self.name,
            command: command.to_owned(),
            args: self.args,
            hosts: host_list(&self.hosts)?,
            any_host: self.any_host,
            url,
            ..McpServer::default()
        })
    }
}

// what Spectrum sets for isolation and the gate, what the starting shell and the system's loader and allocator
// read (they run before the sandbox does), the proxy variables, and Spectrum's own
const RESERVED: [&str; 23] = [
    "PATH",
    "PATHEXT",
    "HOME",
    "TMPDIR",
    "TEMP",
    "TMP",
    "LANG",
    "TERM",
    "USERPROFILE",
    "APPDATA",
    "LOCALAPPDATA",
    "SYSTEMROOT",
    "WINDIR",
    "COMSPEC",
    "NODE_OPTIONS",
    "NODE_PATH",
    "NODE_USE_ENV_PROXY",
    "ENV",
    "BASH_ENV",
    "SHELLOPTS",
    "BASHOPTS",
    "IFS",
    "PS4",
];
const RESERVED_PREFIXES: [&str; 5] = ["XDG_", "DYLD_", "LD_", "MALLOC", "SPECTRUM_"];

/// Why a variable's name is refused, or `None`.
pub fn variable_refused(name: &str) -> Option<String> {
    let mut bytes = name.bytes();
    let first = bytes
        .next()
        .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_');
    if !first || name.len() > 64 || !bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        let shown: String = name.chars().take(80).collect();
        return Some(format!(
            "“{shown}” is not a variable name: letters, digits and underscores, not starting with a digit."
        ));
    }
    let upper = name.to_ascii_uppercase();
    let reserved = RESERVED.contains(&upper.as_str())
        || upper == "CDPATH"
        || RESERVED_PREFIXES.iter().any(|p| upper.starts_with(p))
        || upper.ends_with("_PROXY");
    reserved.then(|| format!("{name} is set by Spectrum or changes how the server is isolated, so it cannot be given."))
}

/// Why a port on this computer is refused, or `None`: Spectrum's own, and the range the system hands out as
/// programs ask (each gate, a tools server).
pub fn port_refused(port: i64, own: &[u16]) -> Option<String> {
    let Some(port) = u16::try_from(port).ok().filter(|p| *p > 0) else {
        return Some(format!(
            "“{port}” is not a port: give a number from 1 to 65535."
        ));
    };
    if port >= 49152 {
        return Some(format!(
            "Ports from 49152 up are handed out by the system as programs ask, Spectrum’s own among them, so a server may not reach {port}."
        ));
    }
    own.contains(&port)
        .then(|| format!("Port {port} is Spectrum’s own, so no server may reach it."))
}

pub(crate) fn checked_ports(ports: &[i64], own: &[u16]) -> Result<Vec<u16>, String> {
    if cfg!(windows) {
        return Err("On Windows, isolation refuses every address of this computer, so a server cannot reach a local service there.".into());
    }
    if ports.len() > 20 {
        return Err("The ports are a list of up to 20 numbers.".into());
    }
    if let Some(why) = ports.iter().find_map(|p| port_refused(*p, own)) {
        return Err(why);
    }
    let mut unique: Vec<u16> = Vec::new();
    for port in ports.iter().filter_map(|p| u16::try_from(*p).ok()) {
        if !unique.contains(&port) {
            unique.push(port);
        }
    }
    Ok(unique)
}

#[derive(Serialize, Deserialize, Default)]
struct File {
    #[serde(default)]
    servers: Vec<Value>,
}

/// The servers of the file, each as it is used; one that is not a server is left out.
pub(crate) fn read(file: &Path, own_ports: &[u16]) -> Vec<McpServer> {
    let data: File = std::fs::read(file)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    let mut servers = Vec::new();
    for mut server in data
        .servers
        .into_iter()
        .filter_map(|v| serde_json::from_value::<McpServer>(v).ok())
    {
        if !name_ok(&server.name) || (server.command.is_empty() && server.url.is_none()) {
            continue;
        }
        server.hosts = clean_hosts(&server.hosts);
        server.env.retain(|name| variable_refused(name).is_none());
        let mut ports: Vec<u16> = Vec::new();
        for port in server
            .ports
            .iter()
            .copied()
            .filter(|p| port_refused(i64::from(*p), own_ports).is_none())
        {
            if !ports.contains(&port) && ports.len() < 20 {
                ports.push(port);
            }
        }
        server.ports = ports;
        servers.push(server);
    }
    servers
}

pub(crate) fn write(file: &Path, servers: &[McpServer]) -> std::io::Result<()> {
    let data = serde_json::json!({ "servers": servers });
    write_atomic(file, data.to_string().as_bytes())
}

/// Where the values of servers' variables are kept: the key store, which holds the API keys.
pub trait VariableStore: Send + Sync {
    fn held(&self, name: &str) -> Result<BTreeMap<String, String>, String>;
    fn hold(&self, name: &str, values: &BTreeMap<String, String>) -> Result<(), String>;
}

impl<S: SecretStore> VariableStore for KeyStore<S> {
    fn held(&self, name: &str) -> Result<BTreeMap<String, String>, String> {
        self.held_values(name).map_err(|e| e.to_string())
    }

    fn hold(&self, name: &str, values: &BTreeMap<String, String>) -> Result<(), String> {
        self.hold_values(name, values).map_err(|e| e.to_string())
    }
}

type Fallback = BTreeMap<String, BTreeMap<String, String>>;

// where the values go when the key store cannot hold them (a keychain that will not open): a file in the data
// folder only this account can read, said beside the server with the store's reason
fn fallback_file(data_dir: &Path) -> std::path::PathBuf {
    data_dir.join("mcp-variables.json")
}

fn read_fallback(data_dir: &Path) -> Fallback {
    std::fs::read(fallback_file(data_dir))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn write_fallback(data_dir: &Path, data: &Fallback) -> std::io::Result<()> {
    let file = fallback_file(data_dir);
    write_atomic(
        &file,
        &serde_json::to_vec(data).map_err(std::io::Error::other)?,
    )?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

/// A server's variables with their values, as its process is given them.
pub(crate) fn variables_of(
    data_dir: &Path,
    store: &dyn VariableStore,
    server: &McpServer,
) -> BTreeMap<String, String> {
    if server.env.is_empty() {
        return BTreeMap::new();
    }
    let values = if server.env_why.is_some() {
        read_fallback(data_dir)
            .remove(&server.name)
            .unwrap_or_default()
    } else {
        store
            .held(&format!("mcp:{}", server.name))
            .unwrap_or_default()
    };
    values
        .into_iter()
        .filter(|(name, _)| server.env.contains(name))
        .collect()
}

/// Keeps a server's values: `None` when the key store has them, or why it could not.
pub(crate) fn keep_variables(
    data_dir: &Path,
    store: &dyn VariableStore,
    name: &str,
    values: &BTreeMap<String, String>,
) -> std::io::Result<Option<String>> {
    let mut file = read_fallback(data_dir);
    match store.hold(&format!("mcp:{name}"), values) {
        Ok(()) => {
            if file.remove(name).is_some() {
                write_fallback(data_dir, &file)?;
            }
            Ok(None)
        }
        Err(why) => {
            if values.is_empty() {
                file.remove(name);
            } else {
                file.insert(name.to_owned(), values.clone());
            }
            write_fallback(data_dir, &file)?;
            Ok((!values.is_empty()).then_some(why))
        }
    }
}

pub(crate) fn change_variables(
    values: &mut BTreeMap<String, String>,
    changes: &BTreeMap<String, Option<String>>,
) -> Result<(), String> {
    for (name, value) in changes {
        let Some(value) = value else {
            values.remove(name);
            continue;
        };
        if let Some(why) = variable_refused(name) {
            return Err(why);
        }
        if value.is_empty() || value.len() > 32768 || value.contains('\0') {
            return Err(format!("Give {name} a value of up to 32,768 characters."));
        }
        values.insert(name.clone(), value.clone());
    }
    if values.len() > 50 {
        return Err("A server takes up to 50 variables.".into());
    }
    Ok(())
}
