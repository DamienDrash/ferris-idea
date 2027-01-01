### 屏幕阅读器获知的“在文件中查找”内容（SPEC-0066 行为 21）。
### needs native review

find-query = 要查找的文本
find-replacement = 替换文本
find-mask = 文件掩码
find-folder = 文件夹
find-count = { $count ->
   *[other] { $count } 个匹配项
}
find-held-back = 未提供文本，该文件可能包含密钥或密码
