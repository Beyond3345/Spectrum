### Blueprint 6B — Reference Helper & Citation Assistant (Quick `references` Model — `7b`)

Assistant

References Helper

Quick model: `gpt-6-luna` • Auto-insert `\cite`: On

STANDARD:**
APA 7 (Default) ▾
Harvard
IEEE
Chicago
MLA
Vancouver
Nature
Springer
✓ Auto-rewrites `\usepackage` & removes stale bib code

RESOLVE DOI, ARXIV ID, URL OR TEXT

10.1109/JSSC.2024.3389102

Resolve to BibTeX
Find citations for selection

Checks Crossref, arXiv & Semantic Scholar first; uses the fast `references` model to clean titles, keys & missing fields and detect duplicates in `refs.bib`.

ON STANDARD CHANGE (E.G. APA 7 → IEEE):

− \usepackage[backend=biber,style=apa]{biblatex} (+ stale APA mapping removed)

+ \usepackage[backend=biber,style=ieee]{biblatex}

@article ▾
chen2024cmos

BibLaTeX (Biber)
BibTeX
✓ New

author       = {Chen, L. and Patel, R.},

title        = {Low-Power Subthreshold CMOS Biasing},

journaltitle = {IEEE JSSC}, date = {2024}, doi = {10.1109/JSSC.2024.3389102}

Type: @article · @inproceedings · @book · @online · @misc

Copy
Add to refs.bib & \cite
