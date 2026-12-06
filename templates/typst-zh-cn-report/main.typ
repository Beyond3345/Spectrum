// Document
#set document(title: [论文题目], author: "你的名字") // 标题与作者，也会显示在 PDF 的文件信息中

// References
#set bibliography(title: [参考文献])            // APA 的文献列表标题

// Page
#set page(paper: "a4", margin: 25mm, numbering: "1") // A4 纸，四边各留 25 mm，页码在页脚
// 英文与数字用 Libertinus Serif，中文用思源宋体（Noto Serif SC）：Spectrum 内附这套字体，
// macOS 和 Windows 都不必另外安装。想改用电脑上的字体，可以在它前面加上 "PingFang SC"（macOS）
// 或 "Microsoft YaHei"（Windows）；列表里有这台电脑没有的字体时，每次编译都会出现警告。
#set text(size: 11pt, lang: "zh", region: "CN", font: ("Libertinus Serif", "Noto Serif SC")) // 11 pt；简体中文，PDF 也标为 zh-CN
#set par(justify: true, first-line-indent: (amount: 2em, all: true)) // 左右对齐，每段首行缩进两个字
#set heading(numbering: (..n) => numbering(if n.pos().len() == 1 { "第一章" } else { "1.1" }, ..n)) // 章写成“第一章”，节写成 1.1、1.1.1
#show heading.where(level: 1): set heading(supplement: none) // 参照一章时直接写出“第二章”
#show heading.where(level: 1): set align(center) // 章名居中
#show heading.where(level: 1): it => pagebreak(weak: true) + it // 每一章从新的一页开始

// Maths
// 公式、图与表依章编号：(3.1)、图 4.1……
#let by-chapter(pattern) = n => numbering(pattern, counter(heading).get().first(), n)
#set math.equation(numbering: by-chapter("(1.1)")) // 公式：(3.1)、(3.2)……
#set figure(numbering: by-chapter("1.1"))       // 图与表：4.1、4.2……
#show heading.where(level: 1): it => {          // 每一章重新从 1 开始算
  counter(math.equation).update(0)
  counter(figure.where(kind: image)).update(0)
  counter(figure.where(kind: table)).update(0)
  it
}

// Alt text: 每个公式给屏幕阅读器念的文字列在 alt-text.typ，PDF/UA-1 需要
#import "alt-text.typ": alt-text
#show: alt-text

// Figures and tables
#show figure.where(kind: table): set figure.caption(position: top) // 表的标题在上，图的说明在下
#show table: set text(number-width: "tabular")  // 数字等宽，栏位才对得齐

#set page(numbering: none)                      // 封面不编页码
#align(center)[
  #v(20mm)
  #text(size: 15pt)[国立〇〇大学〇〇学系]
  #v(6mm)
  #text(size: 13pt)[硕士论文]
  #v(30mm)
  #text(size: 20pt, weight: "bold", title())
  #v(30mm)
  #text(size: 13pt)[研究生：你的名字]
  #v(4mm)
  #text(size: 13pt)[指导教授：〇〇〇 博士]
  #v(1fr)
  #text(size: 13pt)[中华民国 115 年 10 月]
]

#set page(numbering: "i")                       // 前置页：i、ii、iii
#counter(page).update(1)
#heading(numbering: none)[摘要]
用三百到五百字说明研究的问题、方法、主要结果与结论，让读者不必翻开全文就知道这份论文做了什么。摘要通常不放引用、图表或公式。

*关键词：*关键词一、关键词二、关键词三

#heading(numbering: none)[Abstract]
#text(lang: "en")[
  State the question, the method, the main findings and the conclusion in English, matching the Chinese
  abstract.

  *Keywords:* keyword one, keyword two, keyword three
]

#outline(title: [目录])
#outline(title: [图目录], target: figure.where(kind: image))
#outline(title: [表目录], target: figure.where(kind: table))

#set page(numbering: "1")                       // 第一章从 1 重新开始
#counter(page).update(1)

// 长的章节可以放在自己的文件里：#include "chapters/introduction.typ"
= 绪论 <ch:intro>

== 研究背景与动机

说明这个题目为什么重要，以及你为什么想研究它。中文标点请用全角，例如逗号、句号和顿号；引号用“”，引号里再用‘’。中文和英文或数字之间，Typst 会自动留一点空隙，不必自己加空格。

== 研究目的

条列这份研究要回答的问题。接下来，#ref(<ch:review>)整理相关文献，#ref(<ch:method>)说明研究方法，#ref(<ch:results>)呈现结果，#ref(<ch:conclusion>)提出结论与建议。

= 文献探讨 <ch:review>

整理和你的题目有关的研究，并说明你的研究和它们的不同。括号引用写 `@Knuth1984`，例如 TeX 的排版方式 @Knuth1984；句中引用写 `#cite(<MOE2008>, form: "prose")`，例如#cite(<MOE2008>, form: "prose") 说明了标点符号的用法。在 Spectrum 的“参考文献”标签页可以新增更多来源。

= 研究方法 <ch:method>

说明研究对象、资料来源与分析方法。公式会依章编号，例如@eq:mean，是 $n$ 笔资料的平均数：
$ overline(x) = 1 / n sum_(i=1)^n x_i . $ <eq:mean>

@tab:sample 是一个表格范例，换成你自己的资料即可。

#figure(
  table(
    columns: 3,
    align: (left, right, right),
    stroke: none,
    table.hline(stroke: 0.08em),
    table.header([组别], [人数], [平均年龄]),
    table.hline(stroke: 0.05em),
    [实验组], [30], [21.4],
    [对照组], [30], [21.7],
    table.hline(stroke: 0.05em),
    [合计], [60], [21.6],
    table.hline(stroke: 0.08em),
  ),
  caption: [研究对象],
) <tab:sample>

= 研究结果 <ch:results>

依研究目的的顺序呈现结果，例如@fig:result。

#figure(
  // 换成你的图：image("/figures/result.png", width: 80%)
  rect(width: 60%, height: 40mm, stroke: 0.5pt)[#align(center + horizon)[把图放在这里]],
  caption: [主要结果],
  alt: "一个空白方框，代表之后要放进来的图。", // 这张图画了什么，给屏幕阅读器念；PDF/UA 需要
) <fig:result>

= 结论与建议 <ch:conclusion>

回答研究目的提出的问题，说明研究的限制，并提出后续研究的建议。

// 参考文献来自 refs.bib，只列出文中引用的条目
#bibliography("refs.bib", style: "apa")
