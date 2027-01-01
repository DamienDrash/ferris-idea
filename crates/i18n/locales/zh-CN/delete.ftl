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
delete-safe-needs = “安全删除”需要编辑器中的声明或项目树中的文件
delete-safe-no-language = “安全删除”需要语言服务器：Ferris IDEA 不知道 { $name } 的语言
delete-safe-remote = “安全删除”不适用于远程文档
delete-safe-looking = 安全删除：正在查找 `{ $name }` 的用法…
delete-safe-mentions = 安全删除：正在查找对 { $name } 的提及…
delete-safe-mentions-many = 安全删除：正在查找对 { $n } 个项目的提及…
delete-items = { $n } 个项目
delete-safe-changed = 文件自搜索后已更改；未删除任何内容，请重新运行“安全删除”
delete-safe-done = 已删除 `{ $name }`；按 { $key } 可恢复
delete-safe-done-in = 已删除 { $file } 中的 `{ $name }`；旧文本保留在本地历史记录中
delete-safe-left =
    { $n ->
       *[other] { $done }；仍有 { $n } 处用法
    }
