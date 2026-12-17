# Windows hand-test checklist for 3.0.0

Things that only a real Windows machine can confirm. CI (`native-v3.yml`, Windows x64) builds
everything and runs the unit tests, but it can't sign in, see the screen, type with an IME or use a
real 2.8 install. Every session adds its Windows-only items here; the user runs the list at the end.

Set up: a Windows 10 or 11 x64 PC with Spectrum 2.8.x installed and used (projects, an API key,
GitHub signed in), so the upgrade path is real. Tick each box; note anything odd beside it.

## Install and upgrade

- [ ] The 3.0.0 installer detects the 2.8.x install and offers Update.
- [ ] After updating, projects, settings and stored API keys are all still there.

## Startup and window

- [ ] Spectrum opens without a console window flashing.
- [ ] Light, Dark and System themes switch live; System follows Windows' own setting when it changes.
- [ ] Spectrum and Simple colour styles switch live.
- [ ] UI text is Segoe UI and code text Consolas, crisp at 100%, 125%, 150% and 200% display scaling.
- [ ] Moving the window between monitors with different scaling keeps text sharp.

## Shell and file actions

- [ ] Ctrl+Shift+P, Ctrl+P, Ctrl+N, Ctrl+Shift+N, Ctrl+\, F2 and Delete do what they say.
- [ ] Moving a file to the Recycle Bin works, it can be restored from there, and the wording says
      "Recycle Bin".
- [ ] The title bar's minimise/maximise/close buttons and window dragging work.
- [ ] A file name containing `:` is refused with a clear message.
- [ ] Renaming `main.tex` to `Main.tex` (case only) works.
- [ ] The header pill reads Ctrl+Shift+P and opens the palette, in the workspace and on Home.
- [ ] Arrow keys, Home/End and Enter move through and open items in the Files tree.
- [ ] The line icons are crisp at 125% and 150% scaling.

## Data from 2.8 (spectrum-core)

- [ ] Updating from 2.8 brings its settings over (read from WebView2's Local Storage) and doesn't
      show the setup page.
- [ ] A fresh install shows the setup page, and it comes back if Spectrum is quit while it's open.
- [ ] The setup page's engine cards show MiKTeX or TeX Live correctly.
- [ ] A typed proxy and the Windows system proxy are both used.
- [ ] The aux-file sweep skips a `.log` that TeXworks has open.
- [ ] Build files are swept into `.spectrum\tex-build`; a project with an old `.spectrum\aux` (made by an earlier beta on a Mac) syncs in OneDrive after one sweep.
- [ ] Naming a file or folder `aux`, `CON.tex`, `desktop.ini` or `notes.` is refused with a clear message.

- [ ] API keys saved by 2.8 (`%APPDATA%\com.beyond3345.spectrum\keys.dpapi`) are read without
      re-entering them, and no PowerShell window appears.
- [ ] A key added in 3.0.0 is still there after quitting and reopening.
- [ ] App and project settings from 2.8 load; unknown fields survive a save (open a project's
      `.spectrum\settings.json` before and after).
- [ ] With Documents inside OneDrive, new projects go to `%USERPROFILE%\Spectrum`, not OneDrive.
- [ ] The same with Dropbox (found through `%APPDATA%\Dropbox\info.json`) and Synology Drive.
- [ ] Saving a file while antivirus or OneDrive is scanning the folder doesn't fail (atomic save retry).
- [ ] Importing an Overleaf .zip and an arXiv source tarball works; a zip with `..` paths is refused.
- [ ] Editing a project file in another app (e.g. Notepad) refreshes Spectrum's file tree.

## Spelling and grammar (spectrum-checkers)

- [ ] Spelling underlines appear in en-AU and en-US documents (Hunspell built with MSVC).
- [ ] Grammar (Harper) works and inline Chinese doesn't get flagged.

## Compile and SyncTeX (spectrum-compile)

- [ ] SyncTeX jumps work for a project whose path has non-English characters (ANSI code page
      fallback), and for one on a different drive letter.
- [ ] SyncTeX works in a project compiled by MiKTeX and by TeX Live.
- [ ] MiKTeX (per-user and all-users) and `C:\texlive\<year>` are found when Spectrum is started
      from the Start menu or Explorer, not only from a terminal.
- [ ] No console window flashes for any engine, Biber, makeindex or pandoc.
- [ ] Recompiling mid-latexmk or mid-Tectonic leaves no TeX process in Task Manager.
- [ ] A project path with spaces compiles; a project in a Chinese-named folder compiles with Biber.
- [ ] With the PDF open in Acrobat, compiling warns that it's open in another program.
- [ ] A `.bat` latexmk runs.
- [ ] MiKTeX installs a missing package without a prompt.
- [ ] Stop ends a compile and the Typst watcher, with no console windows.
- [ ] Jyutping documents compile with MiKTeX's XeLaTeX.
- [ ] Biber downloads when a compile needs it.
- [ ] Maths and figure previews render.
- [ ] Biber finds `.bib` files under a project path with non-English characters.
- [ ] Tectonic finds Windows fonts (e.g. a document using `\setmainfont{Segoe UI}`).

## Engine downloads and system check

- [ ] Windows' own `tar.exe` (System32) unpacks the Typst, pandoc, Biber and Tinymist downloads.
- [ ] No console window flashes during an install or the system check.
- [ ] `vcruntime140.dll` sits beside a downloaded `typst.exe`.
- [ ] Removing Typst or Tinymist while it's running retries, then fails cleanly with a message.
- [ ] A 2.8 `engines` folder in `%APPDATA%\com.beyond3345.spectrum` is reused.
- [ ] The system check finds MiKTeX and TeX Live, and its hint for Python without ddgs is right.

## Update notice (also check on the Mac)

- [ ] With an older 3.0.0 build installed, the update pill and Home card appear within a minute of
      starting, without waiting a day.
- [ ] "Open the release page" opens the exact GitHub release in the default browser (Edge, Chrome or
      Firefox as set in Windows).
- [ ] "Check for updates" in the Command Palette answers straight away.
- [ ] Offline at startup, then back online: the notice still appears within about 30 minutes.

## Language servers (spectrum-lsp)

- [ ] texlab.exe and tinymist.exe start with no console window.
- [ ] Killing texlab.exe in Task Manager restarts it and diagnostics come back.
- [ ] Killing it four times quickly stops the retries (and says so).
- [ ] A project under `C:\Users\…`, and one whose path has spaces or non-English characters, gets
      diagnostics and an outline.
- [ ] The project folder can be moved or put in the Recycle Bin while a server runs.
- [ ] Quitting Spectrum leaves no texlab.exe or tinymist.exe running.

## AI providers (spectrum-ai)

- [ ] A streamed answer arrives piece by piece through a corporate or system proxy.
- [ ] Anthropic and OpenAI work behind a TLS-inspecting proxy whose root certificate is only in the
      Windows certificate store (or a clear certificate error appears).
- [ ] Ollama on `localhost:11434`: models are listed, a model answers with no key, and thinking shows
      as reasoning.
- [ ] Ollama on another computer on the network (`http://<ip>:11434`) lists models and answers.
- [ ] Stopping an answer mid-stream stops it within a second.
- [ ] `models-dev.json` (prices) is written to `%APPDATA%\com.beyond3345.spectrum` and replaced
      cleanly when it refreshes.

## Editor (spectrum-editor)

- [ ] Scope bars are crisp at 100%, 125% and 150% scaling.
- [ ] Code text is Consolas, Chinese falls back to a CJK font, and long lines wrap cleanly.
- [ ] Mouse wheel, touchpad and dragging the scrollbar all scroll smoothly.
- [ ] Ctrl+Left/Right word moves, Ctrl+Y redo, Shift+Insert paste; Alt-click adds a cursor but AltGr
      typing (e.g. on a German keyboard) still types characters.

- [ ] Open a CRLF .tex, edit and save: it stays CRLF throughout, and git shows only the edited lines.
- [ ] Paste CRLF text from Notepad into an LF file: the saved file stays LF.
- [ ] Microsoft Pinyin and Cantonese input: the candidate window sits at the cursor, and one
      composition is one undo step.
- [ ] An emoji from Win+. : the cursor and selection land after it, never inside it.
- [ ] Typing in a 20,000-line file feels instant; holding Ctrl+Z doesn't stall.

## Windows sandbox worker (spectrum-win-sandbox)

- [ ] `cargo test -p spectrum-win-sandbox` passes, unelevated and elevated; `-- --ignored node` prints 42.
- [ ] No console window flashes in either sandbox tier.
- [ ] After a run, `icacls` on the draft folder shows no `S-1-15-2-…` entry or Low label, and
      `%LOCALAPPDATA%\Packages` has no `Spectrum.Sandbox.*` folder.
- [ ] The first confined compile with MiKTeX or TeX Live is slower (granting), the second instant.
- [ ] The restricted tier cannot read `Documents` or `.ssh`; a sandboxed program cannot read the clipboard.
- [ ] Killing Spectrum mid-run kills the sandboxed program.

## Checkpoints and GitHub (spectrum-git)

- [ ] Sign in with the GitHub device code; back up a new project to a private repo.
- [ ] Push and pull against real GitHub; a rejected push pulls, then pushes again.
- [ ] A Git for Windows CRLF checkout commits nothing, and an edit goes up as LF.
- [ ] A file name from a Mac that Windows can't hold is named and kept on GitHub.
- [ ] A 2.8 `github.json` token moves into DPAPI and the sign-in survives a restart.
- [ ] Restore a 2.8 checkpoint on a 2.8-era project.
- [ ] Settings-repo personas and skills go across Mac ↔ Windows.

## Editor syntax (spectrum-editor)

- [ ] The vendored BibTeX grammar (`parser.c`) builds with MSVC (`cargo xtask check` on Windows).

## PDF viewer (spectrum-pdf)

- [ ] `cargo xtask fetch-pdfium` works on Windows, and the PDF engine tests run instead of skipping.
- [ ] Recompiling while the PDF is shown: no "file in use" error and no white flash.
- [ ] Ctrl+= / Ctrl+- / Ctrl+0 / Ctrl+9 and touchpad pinch (Ctrl+wheel) zoom.
- [ ] Wheel and touchpad scrolling are smooth, and pages are sharp at 125% and 150% scaling.

## References and Zotero (spectrum-references)

- [ ] "Cite from Zotero" brings Zotero to the front with no console window.
- [ ] After allowing Spectrum in Zotero, collection sync works with the real Zotero app.
- [ ] A `zotero.json` from a 2.8 data folder is still accepted.

## Agent engine (spectrum-ai; type-checked only, never run on Windows)

- [ ] A junction/reparse point and a hardlink in the project are refused.
- [ ] An agent in the sandbox worker can read and write the workspace and nothing else.
- [ ] The host gate works through the restricted tier.
- [ ] The `spectrum-tools` MCP server and the file helper run inside the isolation.
- [ ] A Direct-mode session takes its before-AI checkpoint first.
- [ ] Checking an MCP stdio server works.
- [ ] An ACP agent's terminal is confined and is killed when the session ends.

## Writing loop (open, compile, PDF, SyncTeX)

- [ ] Ctrl+S keeps a CRLF file CRLF; Ctrl+Enter compiles; Ctrl+1/2/3 switch Editor/Split/PDF.
- [ ] Double-clicking the PDF jumps to the source; double-click or Ctrl-click in the source pulses the PDF.
- [ ] SyncTeX works in a project whose path has non-English characters.
- [ ] Editing a file in another program reloads it; deleting it marks it as deleted.
- [ ] The PDF reloads after a compile while it's also open in another viewer.
- [ ] TexLab and Tinymist start with no console window; images open as a preview; the engine menu works.

## IME, find and typing

- [ ] Microsoft Pinyin: compose, pick a candidate, Esc cancels; one composition is one undo step.
- [ ] Microsoft Cantonese/Jyutping, including Extension B characters (e.g. 𨋢); the candidate window sits at the caret.
- [ ] Composing with two cursors types at both.
- [ ] AltGr characters (`{`, `\`, `$` on German or Polish layouts) type and auto-pair, and don't trigger shortcuts.
- [ ] Shift+Alt+P previews the figure at the cursor; Ctrl+F, F3 and Shift+F3 find.

## Converter and Jyutping

- [ ] The Jyutping copy strips the `\\?\` path prefix.
- [ ] Log paths in Jyutping compiles are matched regardless of case.
- [ ] A CRLF document converts both ways.

## Projects Home and templates

- [ ] Move to Recycle Bin, Show in File Explorer and Locate… work.
- [ ] Customise Folder accepts an emoji from Win+.
- [ ] Project thumbnails render.
- [ ] 2.8's folders, tags and thumbnails show up after updating.
- [ ] The template tests run with no console flash.
- [ ] Creating, finishing and deleting a template working copy works while its files are open elsewhere.
- [ ] Importing a zip with `:` or `CON` in file names is handled cleanly.
- [ ] Typst Universe and arXiv imports work through a proxy.

## Editor themes, fonts, shortcuts, Vim

- [ ] Each bundled font shows; "System" falls back to Consolas on Windows 10.
- [ ] Shift+Alt+P previews; Ctrl+Shift+[ / ] fold; Ctrl+/ comments; Alt+Up/Down move lines.
- [ ] A `shortcuts` override in settings.json works after a restart, and the old key stops.
- [ ] Vim Normal with an input method on: `j` moves and doesn't start a composition; `:w` and Ctrl+S both save.
- [ ] Emacs mode: Ctrl+F/K/Y and Ctrl+X Ctrl+S work instead of Find and Save.
- [ ] On a Dvorak layout, Ctrl+<letter> follows the letter printed on the key.

## Home grid and switcher

- [ ] Folder and project tiles line up at small and large icon sizes; a folder tile's … opens its menu.
- [ ] In the switcher, Back to <folder>, Go to Home and Up to <parent> › <folder> all work.

## Assistant

- [ ] Ctrl+L toggles the panel; its composer takes typing and IME input.
- [ ] Alt+/ shows ghost text; Tab takes it.
- [ ] Accept and Reject work by click; Ctrl+Z undoes an Accept.
- [ ] Display maths in answers renders with the bundled typst.exe, with no console window.
- [ ] A streamed answer arrives from a real provider using a key stored with DPAPI.

## Completion, hover, rename and quick fixes

- [ ] Ctrl+Space, type `\sec`, then Enter / Tab / Escape behave; a Pinyin composition doesn't open the list.
- [ ] Ctrl+click and F12 on a `\ref` jump to its label.
- [ ] F2 renames a label across .tex and .bib files and keeps CRLF line endings.
- [ ] Right-click or Ctrl+. on a squiggle offers fixes; "Add to dictionary" writes `dictionary.txt`.
- [ ] Hovering a `\cite` shows the entry.
- [ ] Shift+Alt+F formats a Typst file.

## Insert figure and table

- [ ] Pasting a screenshot into the editor opens Insert figure.
- [ ] Dropping a PNG from Explorer places the cursor where it lands.
- [ ] Dropping a HEIC image shows a clear message.
- [ ] Insert writes `figures\x.png` and adds the `\usepackage` to main.tex as one undo step.
- [ ] Rows pasted from Excel fill table cells; IME typing works in table cells.
- [ ] Esc closes the panel; Ctrl+V inside it takes an image.
- [ ] An SVG with text converts with its fonts.

## Research and references

- [ ] A source key saves to DPAPI and that source's search returns results.
- [ ] Zotero: Allow, Disconnect and the library picker.
- [ ] Switching the citation standard, then Ctrl+Z, undoes the whole switch.
- [ ] Insert puts `\cite{…}` at the cursor.
- [ ] A 2.8 `zotero.json` key migrates into the keystore.

## Settings window

- [ ] Ctrl+, opens Settings; Escape closes it.
- [ ] A provider key saves to DPAPI and the assistant then uses it.
- [ ] Mica shows with Window vibrancy, and Clarity changes it.
- [ ] Shortcut recording works, and the Windows key is refused.
- [ ] Typst, Pandoc and Tinymist download and remove.
- [ ] A proxy saves and is used.
- [ ] GitHub device sign-in.
- [ ] Choose… folder works, and a OneDrive folder is refused where the plan says so.
- [ ] At the narrowest window nothing in Settings clips.

## Agents and paths

- [ ] An ACP agent (Claude Code, Gemini CLI) in Isolated mode reads and writes files in its copy, and the changes come back for review.
- [ ] The agent's file links open the right file.

## Document insights

- [ ] texcount counts a project in a non-ASCII folder (e.g. 大學).
- [ ] With MiKTeX and no Perl, the note says why the count is estimated.
- [ ] Tinymist's word count appears after a Typst compile.

## Narrow windows (audit)

- [ ] Workspace and Home title bars at the smallest window: nothing clipped, window buttons clear.
- [ ] Research's "Pin in Settings" opens Settings › Search & Web.
- [ ] The find bar wraps in a narrow editor.

## PDF extras

- [ ] Presentation goes full screen; Escape returns to the page reached.
- [ ] Download lands in Downloads and Explorer shows it.
- [ ] Typst Live works with the downloaded Tinymist.
- [ ] Web links in the PDF open the browser.
- [ ] Page Up/Down, Home, End and Ctrl+F work in the PDF.

## Personas, skills and memory

- [ ] Sharing creates junctions in `~/.agents/skills` only where `~/.agents` exists; turning it off removes them.
- [ ] Add folder refuses a skill folder containing a junction.
- [ ] 2.8's skills, memory and AGENTS.md approvals still show after upgrading.
- [ ] A skill named `con` is refused.

## Review and preflight

- [ ] Run all on a LaTeX project compiles first, then the PDF checks fill in.
- [ ] Copy report pastes Markdown.
- [ ] The screen reader view opens.
- [ ] AI review with a real model, and Stop part-way keeps finished parts.

## Languages and grammar

- [ ] Shift+Ctrl+; opens Check grammar.
- [ ] The LanguageTool download (about 310 MB) shows progress, and Cancel works.
- [ ] LanguageTool starts (Java with no console window) and checks a German paragraph.
- [ ] A dictionary downloads and spell-checks.
- [ ] A project's own language list survives a reopen.

## To-dos, PDF notes and selection

- [ ] Ctrl+C copies text selected in the PDF.
- [ ] Alt-double-click selects a word in the PDF.
- [ ] Deleting a to-do shows the Undo toast, and Undo brings it back.
- [ ] Dragging a to-do into a group works.

## Diagram Composer

- [ ] The Composer opens from all four entry points; reopening a diagram focuses its window.
- [ ] Title bar drag and window controls work.
- [ ] Ctrl+S, Ctrl+Enter and the canvas-only tool keys work.
- [ ] TikZ and Typst previews compile; an error line jumps to Code.
- [ ] Delete sends the diagram to the Recycle Bin.
- [ ] Export to PDF and PNG.
- [ ] A 2.8 diagram with CRLF line endings keeps its bytes.
- [ ] Closing the window or quitting saves.

## OS integration and update notice

- [ ] A second launch, or double-clicking a .tex in Explorer, goes to the running window.
- [ ] Spectrum shows under Open with for .tex, .bib, .typ and .md.
- [ ] Settings › Opening files shows the status chips.
- [ ] Alt+F4 and the close button save open files first.
- [ ] The window's place and size are restored.
- [ ] F11 toggles full screen.
- [ ] The release page opens in the browser.

## Agent workspace

- [ ] Applying an agent's deletion puts the file in the Recycle Bin.
- [ ] Applying changes to CRLF files keeps CRLF.
- [ ] Send page to agent attaches the page image.
- [ ] Restore from a "Before AI changes" checkpoint works with files open.

## Windows sandbox

- [ ] An isolated program (AppContainer) starts, can't reach the network, and can't read outside its grants.
- [ ] Running Spectrum as an administrator, a restricted-tier program starts (no 0xC0000142).
- [ ] After a run, files the program wrote open normally in other apps (no low-integrity label left).
- [ ] A Node-based local agent (e.g. Claude Code) can run shell commands in the restricted tier.

## GitHub sync

- [ ] Device sign-in, Back up a new project (a private repo appears), and Pull on another computer.
- [ ] A clash makes "(GitHub's conflicted copy <date>)" beside the file, and Compare / Use this copy / Delete copy work.
- [ ] A project in a OneDrive folder is warned about, and Move to this computer… copies and checks every file.
- [ ] Renaming a file by case only (main.tex → Main.tex) syncs.
- [ ] Quitting commits; the next start pushes.

## Local agents

- [ ] Gemini CLI (npm) starts, and the "runs with your normal access" notice shows on its card, in the Local agents tab and at its first start.
- [ ] Antigravity (agy.exe) runs isolated.
- [ ] A Codex adapter installs and later updates.
- [ ] Stop ends the agent's whole process tree.

## Self-updater

- [ ] The update pill opens the Update sheet, and the download shows progress.
- [ ] Cancel, then retry: the download resumes where it stopped.
- [ ] Restart to Update: Spectrum quits, setup updates without a UAC prompt, and Spectrum relaunches on the new version.
- [ ] The downloaded setup has no Zone.Identifier (no Mark of the Web).
- [ ] A tampered manifest falls back to the Release page.

## Installer and packaging

- [ ] Spectrum_3.0.0_x64-setup.exe installs per user with no UAC prompt; the Start menu entry and uninstaller appear.
- [ ] Installing over 2.8.x keeps projects, settings and keys.dpapi, and 2.8's leftovers are cleaned up.
- [ ] Repair and Uninstall work; uninstall removes only Spectrum's own files.
- [ ] .tex/.bib become Spectrum's only where no other app had claimed them; Open with lists Spectrum for every listed type.
- [ ] The installer looks right at 150% and 200% scaling on Windows 10 and 11.
- [ ] Updating while Spectrum is open waits for it to close (locked-process timeout), then relaunches.
- [ ] A failed install rolls back to the previous version.

## Trust and uninstall (CI fixes)

- [ ] Trust a project, delete its folder and put a different folder with the same name in its place within a few seconds: Spectrum asks for trust again.
- [ ] Uninstall removes the Start Menu and desktop shortcuts.

## Parity sweep 11g-3

- [ ] Ctrl-click toggles a Home tile; Shift-click selects a run; Move to folder… moves them all.
- [ ] Ctrl+A selects all on Home; Escape clears.
- [ ] The Files box lists "In text" matches, and clicking one selects the match in the editor.
- [ ] Convert sheet: "Download pandoc in Settings…" opens Settings › Engines.
- [ ] Jyutping: Add to preamble, then Wrap selection in \xjyutping*.

## Parity sweep 11g-1

- [ ] With `mmdc.cmd` on PATH, compiling a .md with a mermaid block puts the picture and its numbered caption in the PDF.
- [ ] Without mmdc, the preview and Logs both show the "Install Mermaid CLI" warning at the block.
- [ ] Inline `$x^2$` in the Markdown preview shows as a picture in the sentence, light and dark.

## Parity sweep 11g-2

- [ ] Local agents: the Isolated/Direct chips are hidden, and Isolated sessions run.
- [ ] Settings › Providers › Edit › Test connection gives a plain answer.
- [ ] Assistant chats are saved, reopen from History, and the model menu works.
- [ ] Research › Get PDF and Open note work.
- [ ] DDGS web search works with Python and `ddgs` installed.
- [ ] Logs › Fix with AI opens the agent.

## Files tree drag and drop, templates

- [ ] Dragging Explorer files and folders onto a Files folder row copies them in; existing names are kept.
- [ ] Dragging a row onto a folder moves it, onto a file reorders it, and references update.
- [ ] Project menu › Save as template… saves a template.

## Zotero completion and the syntax check

- [ ] With Zotero running, `\cite{vas` lists Zotero items; picking one adds its .bib entry.
- [ ] A pull under way on the second computer shows "Waiting for Zotero to sync".
- [ ] The syntax check sheet: clicking a row, Cancel and Compile anyway.

## Proxy, AI tidying, History, MCP and other agents

- [ ] With a proxy typed in Settings, a model call, an MCP server by URL and a DOI lookup all go through it.
- [ ] Convert with AI tidying on: Review shows the edits; Accept writes the file and saves a "Before AI tidying" checkpoint.
- [ ] MCP variables are kept with DPAPI, and the Set up help says "encrypted for your Windows account".
- [ ] The MCP Hosts, Ports and download offer are hidden on Windows, and the Windows footer text shows.
- [ ] "Use from another agent": Claude Code on Windows connects with the copied command and can compile the project.

## Accessibility and keyboard

- [ ] Narrator reads the icon buttons' names.
- [ ] Tab reaches the "changes to review" bar; J, K, A, R, E and Esc work there.
- [ ] The agent's review says "Recycle Bin".
- [ ] Home's arrow keys and Enter work with a PC keyboard.

## Remaining parity rows

- [ ] A local agent's binary figure applies from its review.
- [ ] A 2.8 interrupted apply recovers from its recovery row.
- [ ] A Search & Web switch turns a connection on and off.

## Import offer

- [ ] Importing a .zip shows the banner; "Tidy with the agent" opens the agent with /spectrum-import-refine attached and the message unsent.
- [ ] Importing from arXiv does the same.
- [ ] Convert, then Open new project, does the same.
- [ ] Not now hides the banner, and reopening the project doesn't bring it back.

## Local agents on Windows (AG53)

- [ ] The Local agents tab shows only "Isolated" (no Direct chips), and its tooltip says why.
- [ ] Settings › Agents › Sandbox includes the sentence saying Direct and Spectrum's tools are Mac-only.
- [ ] Codex, Claude Agent, Pi and ZCode are listed and start, each with the "normal access" notice.
- [ ] A native agent (Antigravity) shows no notice and runs in the AppContainer.
- [ ] OpenCode 2 is listed under "Unavailable on Windows".
- [ ] A local agent session offers no `spectrum` tools server.

## Maths preview

- [ ] On a fresh install, Settings › Editor › Show the maths at the cursor is off; turned on, an `align*` preview hugs the maths with no left gap.
- [ ] A very wide equation scales down inside the card.
- [ ] Near the bottom of the window, the popover shows above the line.

## 3.1.0: official GPUI and motion

- [ ] The app starts, opens a project, and the Diagram Composer and presentation windows open and close as before.
- [ ] Text, CJK included, draws as sharp as in 3.0 at 100%, 125% and 150%.
- [ ] Typing with a Chinese IME, then clicking elsewhere mid-composition, keeps what was typed.
- [ ] With Settings › Accessibility › Visual effects › Animation effects off, spinners stand still and sheets appear at once.

## Traditional Chinese UI (zh-TW)

Set Windows' display language to 中文（台灣）, or pick 介面語言 › 中文（台灣） in Settings › Appearance.

- [ ] Language Auto follows the Windows display language; switching in Settings changes the window at once, with no restart.
- [ ] Chinese draws in Microsoft JhengHei UI with nothing clipped top or bottom in 20–28 px controls (chips, tabs, buttons) at 100%, 125% and 150%.
- [ ] Installer on zh-TW Windows: the Install, Update, Repair and Uninstall pages read in Chinese with nothing clipped at 100–150%; the "still open" (`--update --pid`) and "folder in use" errors read in Chinese. On en-US Windows the installer is unchanged English in Segoe UI.
- [ ] 資源回收筒 and 檔案總管 appear wherever the Bin and File Explorer are named, including "Move to the Recycle Bin" in an agent review.
- [ ] The Win + . emoji hint and the not-saved dialog's OK button read in Chinese.
- [ ] Settings: the Opening files instructions, DPAPI key labels, MCP footer, and the agents' Windows sandbox and network rows.
- [ ] Local agents: the Windows notice, the Direct fallback notice, and a Node agent's open-access notice.
- [ ] Notices: record Alt+F4 as a shortcut (clash message), Test connection with a bad key, move a project into OneDrive, a Typst timeout, and Settings › System check rows.
- [ ] A Traditional Chinese template (中文報告／論文) compiles with Microsoft JhengHei and shows no missing-glyph boxes.
