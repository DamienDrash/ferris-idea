### SQL 控制台、SQL 文件以及其他存储的控制台（SPEC-0093、SPEC-0192）。
### needs native review

sql-no-export = 没有可导出的结果：请先运行查询
sql-running-on = 正在 { $connection } 上运行：文件看起来是 { $content }，数据源是 { $offered }（“选择数据源”可绑定其他数据源）
sql-no-statement = 光标处没有语句
sql-counting = 正在统计 `{ $table }` 的行数…
sql-not-run = 未运行
sql-session-ended = 控制台的会话已结束
sql-thread-ended = 该语句的线程已结束
sql-new-console-for = 新建控制台：
sql-no-console = 无法创建控制台：{ $error }
sql-open-to-choose = 打开一个 .sql 文件以选择其数据源
sql-data-source-reads = 数据源（文件看起来是 { $content }）
sql-data-source = 数据源
sql-choose-data-source = 选择数据源
sql-no-data-source = <无数据源>
sql-not-bound = 无法绑定文件：{ $error }
sql-runs-against = { $file } 将在 { $connection } 上运行
sql-tx-auto = 事务：自动
sql-tx-manual = 事务：手动
sql-tx-manual-count = 事务：手动 ({ $n })

sql-history = 历史记录
sql-query-history = 查询历史记录
sql-history-empty = 此连接上尚未运行任何语句
sql-cancel = 取消正在运行的语句
sql-cancelling = 正在取消运行中的语句…
sql-cancel-sent = 已发送取消请求
sql-cancel-failed-why = 取消失败：{ $error }
sql-cancel-failed = 取消失败

sql-rolled-back-source =
    { $n ->
       *[other] 手动事务已回滚（{ $n } 条语句）：数据源现在是 { $connection }
    }
sql-rolled-back-auto =
    { $n ->
       *[other] 手动事务已回滚（{ $n } 条语句）：控制台处于自动模式
    }
sql-committed =
    { $n ->
       *[other] 已提交 { $n } 条语句
    }
sql-rolled-back =
    { $n ->
       *[other] 已回滚 { $n } 条语句
    }
sql-failed = { $sql } 失败：{ $error }

sql-need-file = 打开一个 .sql 文件并将光标置于语句上
sql-need-connection = 请在数据库工具窗口中选择一个连接
sql-explain-one = Explain 需要恰好一条语句，所选内容有 { $n } 条
sql-explained-caret = 所选内容不是完整语句：已解释光标处的语句
sql-explained-nothing = 所选内容不是完整语句，光标也不在任何语句上
sql-at-caret = 光标处的语句：{ $statement }
sql-whole-script =
    { $n ->
       *[other] 整个脚本（{ $n } 条语句）
    }
sql-inline-cte = 内联公用表表达式 `{ $name }`
sql-not-offered = SQL 文件中不提供“{ $refactoring }”。可用：重命名{ $rename }、内联{ $inline }和上下文操作。
sql-not-offered-keys = SQL 文件中不提供“{ $refactoring }”。可用：重命名{ $rename }、内联{ $inline }和 { $keys } 的操作。

sql-note-rows =
    { $n ->
       *[other] { $time } · { $n } 行
    }
sql-note-affected =
    { $n ->
       *[other] { $time } · 影响 { $n } 行
    }
sql-note-failed = { $time } · 失败
sql-rows =
    { $n ->
       *[other] { $n } 行
    }
sql-rows-affected =
    { $n ->
       *[other] 影响 { $n } 行
    }
sql-first-rows = 前 { $shown } 行，共 { $n } 行 · { $time }
sql-at-line-column = 语句的第 { $line } 行第 { $column } 列
sql-at-column = 第 { $column } 列
sql-statements-not-run =
    { $n ->
       *[other] { $n } 条语句未运行
    }
sql-no-rows = 查询未返回任何行
sql-not-found = 未找到 `{ $name }`
sql-over = 范围：{ $scope }

sql-no-command = 光标处没有命令
sql-documents =
    { $n ->
       *[other] { $n } 个文档，用时 { $ms } ms
    }
sql-first-documents =
    { $n ->
       *[other] 前 { $n } 个文档，用时 { $ms } ms
    }
sql-more-not-run =
    { $n ->
       *[other] 未运行：另外 { $n } 条命令
    }
sql-commands-not-run =
    { $n ->
       *[other] 未运行：{ $n } 条命令
    }
sql-console-closed = 此结果的控制台已关闭；请重新运行命令
sql-no-documents = 该命令未返回任何文档
sql-no-store = 没有 { $system } 连接：请在数据库工具窗口中添加

compare-reading-schemas = 正在读取 `{ $connection }` 的架构…
compare-schema-of = 要比较的 `{ $connection }` 架构
compare-schema-with = 用来比较的 `{ $connection }` 架构
compare-not-listed = 无法列出 `{ $connection }` 的架构（{ $error }）：将比较其当前架构
compare-with = 将 `{ $source }` 与以下对象比较
compare-object-of = 将 `{ $source }` 与以下连接中的对象比较
compare-select-object = 请在数据库窗口中选择要比较的表或视图
compare-this-connection = { $connection } · 此连接
compare-reading-tables = 正在读取 `{ $target }` 的表…
compare-object-gone = `{ $object }` 已不在 `{ $source }` 中
compare-no-other = `{ $target }` 没有其他同类对象可供比较
compare-reading-schema = 正在读取 `{ $connection }` 的架构…（可取消架构读取）
compare-running = 正在比较 `{ $source }` 与 `{ $target }`…（可取消架构读取）
compare-first-action = 请先比较两个架构（比较架构）
compare-first = 请先比较两个架构
compare-script = 迁移脚本：{ $path }（打开迁移脚本）
compare-none-running = 没有正在进行的比较或架构读取
compare-diagram-cancelled = 已取消为图表读取架构
compare-cancelled = 已取消比较

copy-table-title = 将表 { $table } 复制到…
copy-table-schema = 目标架构
copy-table-table = 目标表
copy-table-schema-hint = 留空：使用表自身的架构
copy-table-keep = 保留
copy-table-primary-key = 主键
copy-table-unique = 唯一约束
copy-table-not-null = NOT NULL
copy-table-defaults = 默认值
copy-table-checks = CHECK 约束
copy-table-foreign-keys = 外键
copy-table-rows = 行
copy-table-reading = 正在读取表…
copy-table-type-name = 请输入新表的名称
copy-table-closed = 连接已关闭
copy-table-read-only = 连接 `{ $connection }` 为只读；未复制任何内容
copy-table-copying = 正在复制…
