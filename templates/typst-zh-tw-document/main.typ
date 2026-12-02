// Document
#set document(title: [文件標題], author: "你的名字") // 標題與作者，也會顯示在 PDF 的文件資訊中

// References
#set bibliography(title: [參考文獻])            // APA 的文獻清單標題

// Page
#set page(paper: "a4", margin: 25mm, numbering: "1") // A4 紙，四邊各留 25 mm，頁碼在頁尾
// 英文與數字用 Libertinus Serif，中文用思源宋體（Noto Serif TC）：Spectrum 內附這套字型，
// macOS 和 Windows 都不必另外安裝。想改用電腦上的字型，可以在它前面加上 "PingFang TC"（macOS）
// 或 "Microsoft JhengHei"（Windows）；清單裡有這台電腦沒有的字型時，每次編譯都會出現警告。
#set text(size: 11pt, lang: "zh", region: "TW", font: ("Libertinus Serif", "Noto Serif TC")) // 11 pt；台灣繁體中文，PDF 也標為 zh-TW
#set par(justify: true, first-line-indent: (amount: 2em, all: true)) // 左右對齊，每段首行縮排兩個字
#set heading(numbering: "1.1")                  // 標題編號：1、1.1、1.1.1

// Maths
#set math.equation(numbering: "(1)")            // 獨立公式編號：(1)、(2)⋯⋯

// Alt text: 每個公式給螢幕閱讀器念的文字列在 alt-text.typ，PDF/UA-1 需要
#import "alt-text.typ": alt-text
#show: alt-text

// Figures and tables
#show figure.where(kind: table): set figure.caption(position: top) // 表的標題在上，圖的說明在下

#align(center)[
  #title()
  你的名字 \
  #datetime.today().display("[year] 年 [month padding:none] 月 [day padding:none] 日")
]

= 前言 <sec:intro>

從這裡開始寫。這份文件用 A4 紙、四邊 25 mm 的邊界與單行間距，沒有獨立的封面和目錄。中文標點請用全形，例如逗號、句號和頓號；引號用「」，引號裡再用『』。中文和英文或數字之間，Typst 會自動留一點空隙，不必自己加空格。

= 引用與公式 <sec:cite>

引用來源時，括號引用寫 `@Knuth1984`，例如 TeX 的排版方式 @Knuth1984；句中引用寫 `#cite(<MOE2008>, form: "prose")`，例如#cite(<MOE2008>, form: "prose") 說明了標點符號的用法。在 Spectrum 的「參考文獻」分頁可以新增更多來源。

公式會自動編號，例如@eq:mean，是 $n$ 筆資料的平均數：
$ overline(x) = 1 / n sum_(i=1)^n x_i . $ <eq:mean>

= 表格

@tab:schedule 是一個表格範例，換成你自己的內容即可。

#figure(
  table(
    columns: 2,
    align: left,
    stroke: none,
    table.hline(stroke: 0.08em),
    table.header([階段], [時間]),
    table.hline(stroke: 0.05em),
    [蒐集文獻], [1 月至 2 月],
    [分析資料], [3 月至 5 月],
    [撰寫報告], [6 月],
    table.hline(stroke: 0.08em),
  ),
  caption: [研究進度],
) <tab:schedule>

#bibliography("refs.bib", style: "apa")
