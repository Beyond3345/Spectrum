#### Blueprint 13A — Insert Figure Tool (Drop/Paste, Tile Picker, Sub-Figures, Crop & Alt Text)

Figure

Table
LaTeX • auto-packages: `graphicx, float, subcaption`

Copy source
Insert at cursor

Drop, paste (⌘V), or choose image(s)

Saved in `figures/` without overwriting • HEIC / WebP / SVG auto-converted for pdfLaTeX

PROJECT FIGURES & DIAGRAMS (CLICK TO PICK / REORDER)
2 selected

(a)
TikZ

circuit.tex

cmos-stage

(b)
PDF

bode.pdf

bode-plot

PNG

scope

waveform.png

WebP

photo

die-shot.webp

Multi-image layout**
☑ Line up along tops

Single
Sub-figures (a)(b)
Grid (2–4 cols)
Separate figures

Caption

Common-source amplifier schematic and measured Bode response.

Label

fig:cmos-bode

Alt text (accessibility • Typst PDF/UA-1)
✓ Ready

Two-panel figure showing an NMOS common-source stage on the left and its magnitude/phase Bode plot on the right.

SIZE & CROP

Width ▾
0.48\linewidth

☐ Fit in box • ☐ Crop edges

PLACEMENT

H
h
t
b
p
!

☐ Span both columns (`figure*`)

▾ Generated source (editable)
What these options mean?

\begin{figure}[H] \centering

\begin{subfigure}[t]{0.48\linewidth} \includestandalone{diagrams/cmos-stage} \caption{Schematic} \end{subfigure}\hfill

\begin{subfigure}[t]{0.48\linewidth} \includegraphics[width=\linewidth]{figures/bode-plot} \caption{Bode} \end{subfigure}

\caption{Common-source amplifier...} \label{fig:cmos-bode} \end{figure}
