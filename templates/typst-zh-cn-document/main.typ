// Document
#set document(title: [文件标题], author: "你的名字") // 标题与作者，也会显示在 PDF 的文件信息中

// References
#set bibliography(title: [参考文献])            // APA 的文献列表标题

// Page
#set page(paper: "a4", margin: 25mm, numbering: "1") // A4 纸，四边各留 25 mm，页码在页脚
// 英文与数字用 Libertinus Serif，中文用思源宋体（Noto Serif SC）：Spectrum 内附这套字体，
// macOS 和 Windows 都不必另外安装。想改用电脑上的字体，可以在它前面加上 "PingFang SC"（macOS）
// 或 "Microsoft YaHei"（Windows）；列表里有这台电脑没有的字体时，每次编译都会出现警告。
#set text(size: 11pt, lang: "zh", region: "CN", font: ("Libertinus Serif", "Noto Serif SC")) // 11 pt；简体中文，PDF 也标为 zh-CN
#set par(justify: true, first-line-indent: (amount: 2em, all: true)) // 左右对齐，每段首行缩进两个字
#set heading(numbering: "1.1")                  // 标题编号：1、1.1、1.1.1

// Maths
#set math.equation(numbering: "(1)")            // 独立公式编号：(1)、(2)……

// Alt text: 每个公式给屏幕阅读器念的文字列在 alt-text.typ，PDF/UA-1 需要
#import "alt-text.typ": alt-text
#show: alt-text

// Figures and tables
#show figure.where(kind: table): set figure.caption(position: top) // 表的标题在上，图的说明在下

#align(center)[
  #title()
  你的名字 \
  #datetime.today().display("[year] 年 [month padding:none] 月 [day padding:none] 日")
]

= 前言 <sec:intro>

从这里开始写。这份文件用 A4 纸、四边 25 mm 的边距与单行间距，没有独立的封面和目录。中文标点请用全角，例如逗号、句号和顿号；引号用“”，引号里再用‘’。中文和英文或数字之间，Typst 会自动留一点空隙，不必自己加空格。

= 引用与公式 <sec:cite>

引用来源时，括号引用写 `@Knuth1984`，例如 TeX 的排版方式 @Knuth1984；句中引用写 `#cite(<MOE2008>, form: "prose")`，例如#cite(<MOE2008>, form: "prose") 说明了标点符号的用法。在 Spectrum 的“参考文献”标签页可以新增更多来源。

公式会自动编号，例如@eq:mean，是 $n$ 笔资料的平均数：
$ overline(x) = 1 / n sum_(i=1)^n x_i . $ <eq:mean>

= 表格

@tab:schedule 是一个表格范例，换成你自己的内容即可。

#figure(
  table(
    columns: 2,
    align: left,
    stroke: none,
    table.hline(stroke: 0.08em),
    table.header([阶段], [时间]),
    table.hline(stroke: 0.05em),
    [搜集文献], [1 月至 2 月],
    [分析资料], [3 月至 5 月],
    [撰写报告], [6 月],
    table.hline(stroke: 0.08em),
  ),
  caption: [研究进度],
) <tab:schedule>

#bibliography("refs.bib", style: "apa")
