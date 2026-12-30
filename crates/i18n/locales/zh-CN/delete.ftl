### 在项目树中删除后的回答及撤回方式（SPEC-0275 行为 51）。
### needs native review

delete-done = 已删除 { $name }。
delete-done-items = 已删除 { $count } 项。
delete-bring-back = 恢复
delete-back = { $name } 已恢复。
delete-back-items = { $count } 项已恢复。
delete-gone = 未恢复任何内容：最近一次文件操作不是可以撤回的删除。
delete-row = 已删除
delete-row-name = { $name }，已删除
delete-row-bring-back = 恢复 { $name }
delete-not-back = 未恢复 { $name }：{ $why }。
delete-not-back-occupied = 未恢复任何内容：{ $path } 处现在有其他内容，已保持原样。
delete-not-back-folder = 未恢复 { $name }：其文件夹 { $folder } 已不存在。
