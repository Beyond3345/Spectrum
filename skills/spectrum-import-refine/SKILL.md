---
name: spectrum-import-refine
description: Tidies a project Spectrum has just imported (an Overleaf or other .zip, an arXiv source, or a new project made by Convert) so it compiles cleanly and reads like it was written here, without changing what it says. Choose it straight after an import, or when a project is full of leftovers from another editor or a converter.
license: MIT
compatibility: Works with the Spectrum agent and with local agents. project_map, compile and get_log come from Spectrum's own tools; without them, read the files and ask the user to compile.
metadata:
  version: "1.0"
  skill-author: Spectrum
---

# Tidy an imported project

The project came from somewhere else. The words, maths, figures and references are the author's and
stay exactly as they are. Your job is the build and the source around them: get it compiling, then
clear out what the other editor or the converter left behind.

## 1. Look before you change anything

- Use `project_map` to find the main file, the files it reads, its bibliography and any citations or
  references that don't resolve.
- Compile (`compile`) and read the errors and warnings (`get_log`). Note them; they're your list.
- Note how the project already writes things (citation commands, label names, spelling) and keep to it.

## 2. Make it compile

- Fix one error at a time, the first one first, and compile again after each change. Later errors are
  often the first one's echo.
- A missing file: look for it under another name or folder before anything else. An arXiv source often
  keeps figures beside the main file, or ships a `.bbl` without the `.bib`.
- A missing package or class: say which, and only swap it for a standard one if the document reads the
  same afterwards.
- Never delete content to make an error go away. If you can't fix something, leave it and add a to-do
  (`suggest_todo`) saying where it is and what's wrong.

## 3. Tidy what was left behind

Only once it compiles, and only where it's clearly a leftover:

- Converter wrappers and anchors (`\hypertarget`, `longtable` set up for a one-page table, empty
  `\phantomsection`s, `TODO` comments from Convert) become the plain form the rest of the project uses.
- Citations that arrived as plain text, such as "(Smith 2020)", become real citations only when the
  key is already in the bibliography. Otherwise add a to-do; never invent a key or an entry.
- Labels and references that point nowhere: fix the name where the match is obvious; otherwise a to-do.
- Files nothing reads (a second copy of the main file, `.aux`, `.log`, editor settings) may go, but
  list them and ask first.

## 4. Check before you finish

- It compiles, with no undefined references or citations you could have fixed.
- Every word, equation, figure, table, label and citation is still there.
- Summarise what you changed, file by file, and what's left for the author.
