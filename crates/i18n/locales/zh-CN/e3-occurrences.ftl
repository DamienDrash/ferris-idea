### 文件中符号用法的高亮
### needs native review

e3-occ-no-other = 此文件中没有 { $symbol } 的其他用法
e3-occ-escape = （按 Escape 取消高亮）
e3-occ-first = { $symbol } 共 { $total } 处用法，已高亮前 { $drawn } 处{ $escape }
e3-occ-none = 在此文件中未找到 { $symbol } 的用法
e3-occ-not-offered = 未找到用法：{ $server } 不提供用法高亮
e3-occ-not-ready = 尚未找到用法：{ $server } 仍在加载项目
e3-occ-large = 未找到用法：文件大于 8 MiB
e3-occ-changed = 未找到用法：文本在此期间已更改
e3-occ-failed = 未找到用法：{ $why }
e3-occ-shown =
    { $total ->
       *[other] 已高亮 { $symbol } 的 { $total } 处用法{ $escape }
    }
