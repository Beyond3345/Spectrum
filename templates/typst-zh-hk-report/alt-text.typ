// 屏幕閱讀器怎樣讀出每個公式。PDF/UA-1（下載按鈕的無障礙 PDF）要求每個公式都有替代文字，行內公式也一樣。每一行
// 把一個公式（照內文原樣寫）或一個編號公式的標籤，配上它的讀法。改了公式就要一起改這裡，否則 PDF/UA-1 會在記錄中列出它。
#let spoken = (
  (<eq:mean>, "x 平均等於 n 分之 1 乘以 x i 從 i 等於 1 到 n 的總和"),
  ($n$, "n"),
)

// 把上面列出的讀法，設為文件中內容或標籤相符的每個公式的替代文字
#let alt-text(doc) = spoken.fold(doc, (doc, (key, words)) => {
  show (if type(key) == label { key } else { math.equation.where(body: key.body) }): set math.equation(alt: words)
  doc
})
