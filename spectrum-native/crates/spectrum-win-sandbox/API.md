# spectrum-win-sandbox API

The public API other crates and sessions use. Keep it current when you change
the crate; the ledger links here.

## spectrum-win-sandbox (lib: Spectrum's side, every platform; bin `spectrum-win-sandbox.exe`: the worker)


- `spawn(worker_exe, &Request) -> Result<Session, ClientError>`: blocking; off Windows `ClientError::Unsupported`.
  `Session { control, events }`: `control.write_stdin / close_stdin / kill` (dropping it kills), `events` iterates
  `Event`s to `Exit` or `Error`, `wait() -> Output { code, reason, stdout, stderr, warnings, network_enforced }`.
- `Request::new(tier, command, cwd)` + pub `args`, `env` (the whole environment), `grants: Vec<Grant { path,
  access: Access::{Write, Read, Runtime}, include_secrets }>`, `forbidden`, `network: Network::{None, Gate { port },
  Open}`, `limits: Limits { max_processes, timeout_ms, memory_bytes }`. `validate(&Request, &protected)`: the rules.
- `Tier::AppContainer` (native programs: reads and writes only its grants; network `None` or `Open`, never this
  computer's ports, so no gate) and `Tier::RestrictedLowIntegrity` (Node agents: writes only its grants, reads them
  and what every user of the PC may read; `Gate` or `Open`; the gate is proxy variables only: `network_enforced`
  is false). Both: a job object (kill on close, process limit, no breakaway) and no window.
  Known gap in the restricted tier (Windows CI run 46323122393): Node's `spawn`/`execFile` with pipes and `net`
  pipes fail with EPERM (`stdio: 'inherit'` works, and so do pipes without a name: `CreatePipe`, cmd, Rust).
  libuv makes its pipes with `CreateNamedPipe` and no security; Windows then ignores the token's default access
  list and lets only SYSTEM, Administrators and the owner (the user) write. A restricting list with any of the
  three opens every file of the user's to reading, so no token mends it. What would: `CreateNamedPipe` patched
  inside each Node process, or an account of the sandbox's own. Undecided.
- The caller's part: a native `.exe` (an npm shim becomes `node.exe` + script, with `--preserve-symlinks
  --preserve-symlinks-main`); real paths (`std::fs::canonicalize`); no grant on a drive, the profile or Windows'
  folder, none overlapping; `cwd` in a grant; `TEMP`, `USERPROFILE` and the like in `env`, set to a `Write` grant.
  Not an `AppContainer`'s `LOCALAPPDATA`, `TEMP` and `TMP`: Windows sets them to the container's own folder
  (`%LOCALAPPDATA%\Packages\<run>\AC` and its `Temp`, gone with the run), and the worker passes its own
  `LOCALAPPDATA` for that whatever `env` says (without one Windows refuses the launch, error 203).
  `Write`/`Read` grants are revoked after the run (entries, and the low label Windows puts on what the program
  made) and refuse links and hardlinks; `Runtime` grants (engines, TeX trees) stay, stamped once for each tier.
  Scan a workspace for links again before Spectrum reads it back: the program may have made some.
- Wire format v1 (`protocol`): JSON lines on the worker's stdin/stdout. A `Request`, then `Control::{Stdin { data:
  base64 }, CloseStdin, Kill}`; back come `Event::{Started, Stdout, Stderr, Warning, Exit { code, reason },
  Error { kind, message }}`. The worker's stdin closing is a kill.
- `paths::{normalise, within, overlaps, is_secret_name}` (Windows path rules as text; 2.8's secret names). Test
  bin `spectrum-win-sandbox-probe` (never shipped); `tests/escape.rs` runs on Windows only.
