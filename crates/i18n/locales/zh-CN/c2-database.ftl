### 架构比较、ER 图和存储的值。
### needs native review

dbx-est-rows = 行数 { $n }
dbx-est-cost = 成本 { $n }
dbx-loops = 循环 { $n }
dbx-actual = 实际 { $what }
dbx-op-on = 对 { $object } 执行 { $operation }
dbx-estimated = 估计：{ $what }
dbx-measured = 实测：{ $what }
dbx-full-scan = 读取整张表
dbx-index = 索引 { $name } ({ $columns })
dbx-unique-index = 唯一索引 { $name } ({ $columns })
dbx-index-where = 条件 { $condition }
dbx-foreign-key = 外键 ({ $columns }) → { $table } ({ $referenced })
dbx-table = 表 { $name }
dbx-view = 视图 { $name }
dbx-view-definition = 视图 { $name }（定义）
dbx-column = 列 { $column }
dbx-column-change = 列 { $from } → { $to }
dbx-primary-key = 主键 ({ $from }) → ({ $to })
dbx-constraint = 约束 { $name } { $definition }
dbx-other-schema = { $name } · 其他架构
dbx-nothing-to-compare = 没有可与 `{ $name }` 比较的对象：没有其他 { $dialect } 连接，也没有其他架构
dbx-dependency-name = 依赖关系图
dbx-er-name = ER 图
dbx-exported = { $what }已导出到 { $file }
dbx-copied-exported = { $what }已复制并导出到 { $file }
dbx-export-failed = 导出失败：{ $error }
dbx-artifacts =
    { $n ->
       *[other] { $n } 个工件
    }
dbx-dependencies =
    { $n ->
       *[other] { $n } 个依赖项
    }
dbx-in-conflict = ，{ $n } 个冲突
dbx-tables =
    { $n ->
       *[other] { $n } 张表
    }
dbx-relationships =
    { $n ->
       *[other] { $n } 个关系
    }
dbx-not-shown = { $from } → { $to }（未显示）
dbx-fit = 适应窗口
dbx-layout = 布局
dbx-export = 导出 ▾
dbx-dependency-title = 依赖关系图
dbx-er-title = ER 图

dbx-reading = 正在读取…
dbx-not-read = 未读取
dbx-reading-page = 正在读取第 { $page } 页…
dbx-documents =
    { $n ->
       *[other] { $n } 个文档
    }
dbx-page-more = 第 { $page } 页 · { $count } 个文档，后面还有
dbx-page-last = 第 { $page } 页（最后一页） · { $count } 个文档
dbx-spans = 该更改涉及不同类型的项目窗口；请逐个窗口应用
dbx-no-settings-folder = 没有用于远程项目的设置文件夹
dbx-not-project-window = 该窗口不是项目窗口
dbx-not-this-computer = 该窗口没有本机项目
dbx-typing-late = 该窗口的输入未及时写入存储
dbx-key-not-text = 该键的名称不是文本；请在控制台中读取
dbx-connection-changed = 连接“{ $name }”已更改或移除；请从树中重新打开
dbx-session-ended-write = 该标签页的会话已结束；重新读取标签页后可知更改是否已写入
dbx-session-ended = 该标签页的会话已结束
dbx-no-documents = 该命令未返回文档
