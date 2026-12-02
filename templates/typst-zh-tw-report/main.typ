// Document
#set document(title: [論文題目], author: "你的名字") // 標題與作者，也會顯示在 PDF 的文件資訊中

// References
#set bibliography(title: [參考文獻])            // APA 的文獻清單標題

// Page
#set page(paper: "a4", margin: 25mm, numbering: "1") // A4 紙，四邊各留 25 mm，頁碼在頁尾
// 英文與數字用 Libertinus Serif，中文用思源宋體（Noto Serif TC）：Spectrum 內附這套字型，
// macOS 和 Windows 都不必另外安裝。想改用電腦上的字型，可以在它前面加上 "PingFang TC"（macOS）
// 或 "Microsoft JhengHei"（Windows）；清單裡有這台電腦沒有的字型時，每次編譯都會出現警告。
#set text(size: 11pt, lang: "zh", region: "TW", font: ("Libertinus Serif", "Noto Serif TC")) // 11 pt；台灣繁體中文，PDF 也標為 zh-TW
#set par(justify: true, first-line-indent: (amount: 2em, all: true)) // 左右對齊，每段首行縮排兩個字
#set heading(numbering: (..n) => numbering(if n.pos().len() == 1 { "第一章" } else { "1.1" }, ..n)) // 章寫成「第一章」，節寫成 1.1、1.1.1
#show heading.where(level: 1): set heading(supplement: none) // 參照一章時直接寫出「第二章」
#show heading.where(level: 1): set align(center) // 章名置中
#show heading.where(level: 1): it => pagebreak(weak: true) + it // 每一章從新的一頁開始

// Maths
// 公式、圖與表依章編號：(3.1)、圖 4.1⋯⋯
#let by-chapter(pattern) = n => numbering(pattern, counter(heading).get().first(), n)
#set math.equation(numbering: by-chapter("(1.1)")) // 公式：(3.1)、(3.2)⋯⋯
#set figure(numbering: by-chapter("1.1"))       // 圖與表：4.1、4.2⋯⋯
#show heading.where(level: 1): it => {          // 每一章重新從 1 開始算
  counter(math.equation).update(0)
  counter(figure.where(kind: image)).update(0)
  counter(figure.where(kind: table)).update(0)
  it
}

// Alt text: 每個公式給螢幕閱讀器念的文字列在 alt-text.typ，PDF/UA-1 需要
#import "alt-text.typ": alt-text
#show: alt-text

// Figures and tables
#show figure.where(kind: table): set figure.caption(position: top) // 表的標題在上，圖的說明在下
#show table: set text(number-width: "tabular")  // 數字等寬，欄位才對得齊

#set page(numbering: none)                      // 封面不編頁碼
#align(center)[
  #v(20mm)
  #text(size: 15pt)[國立〇〇大學〇〇學系]
  #v(6mm)
  #text(size: 13pt)[碩士論文]
  #v(30mm)
  #text(size: 20pt, weight: "bold", title())
  #v(30mm)
  #text(size: 13pt)[研究生：你的名字]
  #v(4mm)
  #text(size: 13pt)[指導教授：〇〇〇 博士]
  #v(1fr)
  #text(size: 13pt)[中華民國 115 年 10 月]
]

#set page(numbering: "i")                       // 前置頁：i、ii、iii
#counter(page).update(1)
#heading(numbering: none)[摘要]
用三百到五百字說明研究的問題、方法、主要結果與結論，讓讀者不必翻開全文就知道這份論文做了什麼。摘要通常不放引用、圖表或公式。

*關鍵詞：*關鍵詞一、關鍵詞二、關鍵詞三

#heading(numbering: none)[Abstract]
#text(lang: "en")[
  State the question, the method, the main findings and the conclusion in English, matching the Chinese
  abstract.

  *Keywords:* keyword one, keyword two, keyword three
]

#outline(title: [目錄])
#outline(title: [圖目錄], target: figure.where(kind: image))
#outline(title: [表目錄], target: figure.where(kind: table))

#set page(numbering: "1")                       // 第一章從 1 重新開始
#counter(page).update(1)

// 長的章節可以放在自己的檔案裡：#include "chapters/introduction.typ"
= 緒論 <ch:intro>

== 研究背景與動機

說明這個題目為什麼重要，以及你為什麼想研究它。中文標點請用全形，例如逗號、句號和頓號；引號用「」，引號裡再用『』。中文和英文或數字之間，Typst 會自動留一點空隙，不必自己加空格。

== 研究目的

條列這份研究要回答的問題。接下來，#ref(<ch:review>)整理相關文獻，#ref(<ch:method>)說明研究方法，#ref(<ch:results>)呈現結果，#ref(<ch:conclusion>)提出結論與建議。

= 文獻探討 <ch:review>

整理和你的題目有關的研究，並說明你的研究和它們的不同。括號引用寫 `@Knuth1984`，例如 TeX 的排版方式 @Knuth1984；句中引用寫 `#cite(<MOE2008>, form: "prose")`，例如#cite(<MOE2008>, form: "prose") 說明了標點符號的用法。在 Spectrum 的「參考文獻」分頁可以新增更多來源。

= 研究方法 <ch:method>

說明研究對象、資料來源與分析方法。公式會依章編號，例如@eq:mean，是 $n$ 筆資料的平均數：
$ overline(x) = 1 / n sum_(i=1)^n x_i . $ <eq:mean>

@tab:sample 是一個表格範例，換成你自己的資料即可。

#figure(
  table(
    columns: 3,
    align: (left, right, right),
    stroke: none,
    table.hline(stroke: 0.08em),
    table.header([組別], [人數], [平均年齡]),
    table.hline(stroke: 0.05em),
    [實驗組], [30], [21.4],
    [對照組], [30], [21.7],
    table.hline(stroke: 0.05em),
    [合計], [60], [21.6],
    table.hline(stroke: 0.08em),
  ),
  caption: [研究對象],
) <tab:sample>

= 研究結果 <ch:results>

依研究目的的順序呈現結果，例如@fig:result。

#figure(
  // 換成你的圖：image("/figures/result.png", width: 80%)
  rect(width: 60%, height: 40mm, stroke: 0.5pt)[#align(center + horizon)[把圖放在這裡]],
  caption: [主要結果],
  alt: "一個空白方框，代表之後要放進來的圖。", // 這張圖畫了什麼，給螢幕閱讀器念；PDF/UA 需要
) <fig:result>

= 結論與建議 <ch:conclusion>

回答研究目的提出的問題，說明研究的限制，並提出後續研究的建議。

// 參考文獻來自 refs.bib，只列出文中引用的條目
#bibliography("refs.bib", style: "apa")
