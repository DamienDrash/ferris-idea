### 更改多个文件的重构：重命名、更改签名、移动、成组撤销（SPEC-0148、SPEC-0193）。
### needs native review

refactor-renaming = 正在重命名为 { $name }…
refactor-rename-nothing = 此处没有可重命名的内容。
refactor-rename-failed = 重命名失败：{ $why }
refactor-rename-cancelled = 已取消重命名。
refactor-renamed =
    { $n ->
       *[other] 已在 { $n } 个文件中将 { $old } 重命名为 { $new }。
    }
refactor-renamed-extra =
    { $n ->
       *[other] 其中 { $n } 个匹配项位于注释、字符串或文本文件中。
    }
refactor-renamed-file = 该文件现在名为 { $file }。
refactor-signature-reading = 正在读取签名…
refactor-signature-changing = 正在更改签名…
refactor-signature-refused = 更改签名：{ $why }
refactor-signature-failed = 更改签名失败：{ $why }
refactor-move-save-first = 移动文件前请先保存
refactor-moving = 正在移动到 { $folder }…
refactor-move-failed = 移动：{ $why }
refactor-move-no-target = 没有目标文件夹
refactor-move-outside = { $folder } 位于项目之外
refactor-moved = 已移动到 { $path }
refactor-schema-not-read = 无法读取 { $name } 的架构
refactor-cannot-undo = 无法撤销 { $name }：{ $file } 此后已更改。请先撤销该更改，或从本地历史记录中恢复。
refactor-cannot-redo = 无法重做 { $name }：{ $file } 此后已更改。请先重做该更改，或从本地历史记录中恢复。
refactor-undone = 已撤销：{ $name }（{ $n } 个文件）
refactor-redone = 已重做：{ $name }（{ $n } 个文件）
refactor-undo-failed = 撤销 { $name }：写入失败：{ $why }
refactor-redo-failed = 重做 { $name }：写入失败：{ $why }
