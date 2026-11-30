#### Blueprint 13B — Insert Table Tool (Editable Grid, Clickable Rules, `siunitx S` Alignment, Merges & CSV Paste)

Figure

-
-
-
Table

Paste CSV / Excel
Env: `tabularx` ▾
Preset: Booktabs
Grid
Minimal

Copy source
Insert at cursor

+ Row
+ Col
Merge (`\multicolumn`)
Short rule (`\cmidrule`)
Line break (`makecell`)
Click between rows/cols to toggle rules

**Col 1:** L C R X S

**Col 2:** L C R S (siunitx)

**Col 3:** L C R S (siunitx)

**Col 4:** L C R X (Fill)

Stage

Gain (`\unit{\decibel}`)

Power (`\unit{\milli\watt}`)

Notes

Common-Source

24.6

1.42

High output swing

Cascode

38.2

1.85

Reduced Miller effect

Source Follower

-0.4

0.90

Low output impedance

☑ Header row • ☑ Escape special chars (`% & _ #`)
LaTeX / Typst `#table` / Markdown pipe

Caption (placed above table per `LATEX_STYLE.md`)

Measured performance across single-transistor amplifier topologies.

Label

tab:amp-perf

Multi-page

`xltabular` repeats header

Table notes (`threeparttable`)

Measured at V_DD = 1.8 V, T = 25 °C in 65 nm CMOS.

▾ Generated source (editable)
Auto-adds `booktabs, siunitx, tabularx`

\begin{table}[H] \centering

\caption{Measured performance...} \label{tab:amp-perf}

\begin{tabularx}{\linewidth}{l S[table-format=2.1] S[table-format=1.2] X}

\toprule Stage & {Gain (\unit{\decibel})} & {Power (\unit{\milli\watt})} & Notes \\ \midrule

Common-Source & 24.6 & 1.42 & High output swing \\ \bottomrule

\end{tabularx} \end{table}
