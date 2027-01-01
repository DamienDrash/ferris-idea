### 文件的编码、换行符和只读状态
### needs native review

e3-encoding-title = 文件编码
e3-separators-title = 换行符
e3-no-file = 没有文件：请打开一个文件或在项目树中选择
e3-properties-remote = 远程项目的文件不支持文件属性
e3-bom-add = 添加 BOM
e3-bom-remove = 移除 BOM
e3-why-outside = 它在项目之外
e3-why-missing = 无法读取（{ $why }）
e3-why-folder = 它是文件夹
e3-why-large = 它大于 { $size } MiB
e3-why-binary = 它不是文本文件
e3-why-read-only = 它是只读的
e3-why-unsaved = 未保存的更改无法保存，因此它保持可写
e3-encoding-not-changed = { $name } 的编码未更改：{ $why }
e3-encoding-already = { $name } 已经是 { $to }
e3-unreadable = 无法读取 { $name }：{ $why }
e3-encoding-set = 从现在起 { $name } 按 { $to } 读取和保存
e3-not-reloaded = 未按 { $to } 重新加载 { $name }：{ $why }
e3-reloaded = 已按 { $to } 重新加载 { $name }
e3-converted = { $name } 已转换为 { $to }
e3-not-converted = { $name } 未转换为 { $to }：{ $why }
e3-bom-not-added = 未向 { $name } 添加字节顺序标记：{ $why }
e3-bom-not-removed = 未从 { $name } 移除字节顺序标记：{ $why }
e3-separators-already = { $file } 已使用 { $name } 换行符
e3-separators-not-changed = { $file } 的换行符未更改：{ $why }
e3-separators-already-had = { $count } 个原本已是如此
e3-refused = { $count } 个被拒绝（{ $file }：{ $why }）
e3-now-read-only = { $file } 现在是只读的
e3-now-writable = { $file } 现在可写
e3-not-changed = { $file } 未更改：{ $why }
e3-count-read-only = { $count } 个现在只读
e3-count-writable = { $count } 个现在可写
e3-characters-written =
    { $n ->
       *[other] { $said }：{ $n } 个字符写成了 ?
    }
e3-separators-changed =
    { $n ->
       *[other] 换行符已改为 { $name }：{ $file } 中 { $n } 处换行
    }
e3-separators-changed-many = 已在 { $all } 个文件中的 { $changed } 个里将换行符改为 { $name }
e3-read-only-many = { $all } 个文件：{ $parts }
e3-folders-left-out =
    { $n ->
        [1] 已略过文件夹 { $first }：请选择文件
       *[other] 已略过 { $n } 个文件夹：请选择文件
    }
