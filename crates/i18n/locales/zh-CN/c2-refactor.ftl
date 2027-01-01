### 数据库对象的重命名对话框和 SQL 重构。
### needs native review

refactor-type-new-type = 键入新类型
refactor-type-new-name = 键入新名称
refactor-db-renaming = 正在重命名…
refactor-new-type = 新类型
refactor-new-name = 新名称
refactor-places =
    { $n ->
       *[other] { $n } 处
    }
refactor-files-change =
    { $n ->
       *[other] 将更改 { $n } 个文件
    }
refactor-ambiguous-stay =
    { $n ->
       *[other] ；{ $n } 处有歧义，保持不变
    }
refactor-statement = 语句
refactor-changes =
    { $n ->
       *[other] { $n } 处更改
    }
refactor-include = ，单击以包含
refactor-line-reason = · 第 { $line } 行：{ $reason }
refactor-derived = 包含旧名称的名称
refactor-do = 重构
refactor-open-bundle = 请先打开资源包的 .properties 文件
refactor-not-bundle = 不是资源包的 .properties 文件
refactor-choose-connection = 请在数据库工具窗口中选择连接
refactor-schema-failed = 无法读取 { $name } 的架构
refactor-caret-on-column = 将插入符置于列上以更改其类型
refactor-expand-columns = 展开列列表
refactor-inlined = 已内联 `{ $name }`
refactor-inline-caret = 内联：请将插入符置于 WITH 查询的名称上
refactor-inline-why = 内联：{ $why }
refactor-type-now = { $column } 现在为 { $kind }
refactor-db-renamed =
    { $n ->
       *[other] 已将 { $old } 重命名为 { $new }：更改了 { $n } 处
    }
refactor-ambiguous-left =
    { $n ->
       *[other] ，{ $n } 处有歧义，保持原样
    }
refactor-skipped = ；期间已被更改，未编辑：{ $files }
refactor-derived-renamed =
    { $n ->
       *[other] ；重命名了 { $n } 个约束或索引名称
    }
refactor-undo-hint = ；在打开的文件中使用 { $undo } 可撤销其更改，其他文件的旧文本见历史记录
refactor-undo-word = 撤销
