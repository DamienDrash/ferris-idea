### 在数据库中重命名：语句更改什么，撤销保留什么。
### needs native review

refactor-asks-undo = 撤销仅恢复了 { $file }：数据库中{ $keeps }
refactor-asks-keep = 保持数据库不变
refactor-asks-keeps-column = 该列仍为 { $name }
refactor-asks-keeps-table = 该表仍名为 { $name }
refactor-asks-keeps-view = 该视图仍名为 { $name }
refactor-asks-keeps-index = 该索引仍名为 { $name }
refactor-asks-keeps-routine = 该例程仍名为 { $name }
refactor-asks-keeps-sequence = 该序列仍名为 { $name }
refactor-asks-keeps-constraint = 该 { $kind } 仍名为 { $name }
refactor-asks-keeps-type = { $column } 仍为 { $kind }
refactor-asks-type-back = 在数据库中改回类型…
refactor-asks-name-back = 在数据库中改回名称…
refactor-asks-read-only = 连接 `{ $name }` 为只读；未重命名任何内容
refactor-asks-other-connection = · 绑定到 { $name }，未更改：其数据库保留旧名称
refactor-asks-runs = 先在连接上执行该语句，然后更改文件
refactor-asks-refused = 数据库拒绝执行；未做任何更改：{ $error }
refactor-asks-rolled-back = { $error }（位于 `{ $statement }`；整个重构已回滚）
