// 屏幕阅读器怎么念每个公式。PDF/UA-1（下载按钮的无障碍 PDF）要求每个公式都有替代文字，行内公式也一样。每一行
// 把一个公式（照正文原样写）或一个编号公式的标签，配上它的念法。改了公式就要一起改这里，否则 PDF/UA-1 会在记录中列出它。
#let spoken = (
  (<eq:mean>, "x 平均等于 n 分之 1 乘以 x i 从 i 等于 1 到 n 的总和"),
  ($n$, "n"),
)

// 把上面列出的念法，设为文件中内容或标签相符的每个公式的替代文字
#let alt-text(doc) = spoken.fold(doc, (doc, (key, words)) => {
  show (if type(key) == label { key } else { math.equation.where(body: key.body) }): set math.equation(alt: words)
  doc
})
