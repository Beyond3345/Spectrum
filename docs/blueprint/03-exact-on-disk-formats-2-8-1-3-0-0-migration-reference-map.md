## Exact On-Disk Formats, 2.8.1 → 3.0.0 Migration & Reference Map

Spectrum 2.8.0 has dozens of battle-tested edge cases baked into its storage, security, and file formats.
**Opus 5.5 must preserve every contract below verbatim** so upgrading from 2.8.0 to 3.0.0 is zero-friction
and existing projects, API keys, diagrams, and SyncTeX caches work immediately.

Data / Subsystem |
Exact On-Disk Format & Path |
2.8.0 Reference File to Port From |
v3.0.0 Rust Implementation Detail |

**App Data Dir, Bundle ID & File Associations** |

Bundle ID: `com.beyond3345.spectrum`.

**macOS:** `~/Library/Application Support/com.beyond3345.spectrum` (logs in `~/Library/Logs/com.beyond3345.spectrum`).

**Windows:** `%APPDATA%\com.beyond3345.spectrum`.

Associations: Owner (`.tex`, `.ltx`, `.bib`); Alternate (`.sty`, `.cls`, `.clo`, `.dtx`, `.ins`, `.bst`, `.bbx`, `.cbx`, `.lbx`, `.dbx`, `.typ`, `.md`, `.markdown`).
|
`src-tauri/tauri.conf.json` & `apps/backend/src/config/constants.js` |
**Critical:** Keep the exact `com.beyond3345.spectrum` folder name (NOT `Spectrum`) so v3.0.0 seamlessly reads existing 2.8.x settings, `keys.dpapi`, templates, skills, and project registries! |

**API Keys & Secrets** |

**macOS:** Login Keychain service `com.beyond3345.spectrum.api-keys`, account `api-keys` (base64 JSON `{ salt, keys: { id: { value, at } }, held? }`).

**Windows:** `DATA_DIR/keys.dpapi` (base64 DPAPI `CurrentUser` blob of the same JSON).
|
`apps/backend/src/services/keyStore.js` |
Read existing keychain/DPAPI blobs directly in Rust (`security-framework` on macOS; `windows-sys` `CryptUnprotectData` on Windows — eliminating the PowerShell spawn!). Keep HMAC-SHA256 `spectrum-key:<32hex>` refs so synced settings stay valid. |

**Project Settings** |
`<project>/.spectrum/settings.json` (separate from `project.json` so GitHub sync doesn't drop keys). |
`apps/backend/src/services/projectSettings.js` |
Atomic write (temp file + rename) under per-project mutex. If unreadable/corrupt JSON, **never overwrite** — surface a conflict warning. |

**Cloud-Drive Safety** |
Default `~/Documents/Spectrum`, automatically redirected to `~/Spectrum` if `Documents` is inside OneDrive or iCloud Drive. |
`apps/backend/src/index.js` & `syncService.js` |
Port `placeOf(PROJECTS_DIR)` check at startup so GitHub-backed projects aren't corrupted by cloud-sync locks on `.git`. |

**SyncTeX Cache** |
`<cache>/synctex/<rel-doc>.gz` + `<rel-doc>.json` (`{ root, cwd, copy? }`). |
`apps/backend/src/services/synctex.js` |
Port exact `SP_PER_BP = 65781.76` conversion, per-line UTF-8 + Windows ANSI CodePage (`HKLM\...\CodePage\ACP`) fallback decoding, `copy` path remapping (for Jyutping auto-mode copies), and Windows `?` root-prefix repair. |

**Diagram Files** |
`diagrams/<name>.{tex,typ,mmd}` ending with magic trailer: `% spectrum-diagram v1 <b64-json> <sha256-16hex>` (`//` for Typst, `%%` for Mermaid). |
`apps/frontend/src/diagram/fileFormat.ts` |
Verify SHA-256 of body above trailer. If hash matches, load structured metadata; if user hand-edited the body, open cleanly in code mode without clobbering their edits. |

**App Settings & Editor Roles** |
`AppSettings` covering 4 model roles (`main`, `fast`, `vision`, `references`), 12 `EditorColourRole`s, `pdfPageLight` (`white|cream|sepia|grey`), `pdfPageDark` (`dark|black|dimmed|white`), `glass` + `glassClarity`, `snippets`, `personas`, `compileDefaults`, `liveOutput`, `checkpointOnCompile`, `compileAfterApply`. |
`apps/frontend/src/app/settings.ts` |
Deserialize with `#[serde(default)]` and unknown-field preservation (`#[serde(flatten)] extra: BTreeMap<String, Value>`) so downgrading or syncing across machines never loses fields. |

Section 03
