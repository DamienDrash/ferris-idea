### 断点（SPEC-0127、SPEC-0146）。
### needs native review

breakpoints-title = 断点
breakpoints-line = 行断点
breakpoints-method = 方法断点

breakpoints-enabled = 启用
breakpoints-suspend = 挂起
breakpoints-suspend-all = 全部
breakpoints-suspend-thread = 线程
breakpoints-watch = 监视
breakpoints-entry = 方法进入
breakpoints-exit = 方法退出
breakpoints-log-hit = 记录“命中断点”消息
breakpoints-log-stack = 记录堆栈跟踪
breakpoints-remove-once = 命中一次后移除

breakpoints-condition = 条件
breakpoints-condition-hint = 仅在为真时停止，例如 i == 3
breakpoints-condition-hint-kotlin = 仅在为真时停止，例如 i == 3 · Kotlin：每次命中时由 Ferris IDEA 求值（较慢）
breakpoints-pass-count = 命中次数
breakpoints-pass-count-hint = 仅在第几次命中时停止，例如 5
breakpoints-log-message = 日志消息
breakpoints-log-message-hint = 记录日志而不停止；{"{"}expr{"}"} 会被求值
breakpoints-instances = 实例过滤器
breakpoints-instances-hint = 仅针对这些对象：值中显示的 ID，例如 33
breakpoints-classes = 类过滤器
breakpoints-classes-hint = 仅在这些类中：dbg.*，-dbg.Main$Item 表示排除
breakpoints-callers = 调用方过滤器
breakpoints-callers-hint = 仅在由其调用时：Main.main，-Main.test 表示排除
breakpoints-depends = 在命中以下断点前禁用
breakpoints-after-hit = 命中后
breakpoints-after-hit-button = 命中后：{ $choice } ({ $key })
breakpoints-leave-enabled = 保持启用
breakpoints-disable-again = 再次禁用

breakpoints-exceptions-of = { $language } 异常断点
breakpoints-any-off = 任何异常：关
breakpoints-any-caught = 任何异常：已捕获
breakpoints-any-uncaught = 任何异常：未捕获
breakpoints-any-both = 任何异常：已捕获和未捕获
breakpoints-caught = 已捕获的异常
breakpoints-uncaught = 未捕获的异常
breakpoints-types = 异常类型
breakpoints-types-hint = 留空：任何异常；否则填写类型，例如 java.lang.NullPointerException
breakpoints-thrown-in = 异常类
breakpoints-thrown-in-hint = 仅当在这些类中抛出时（Java）：dbg.*，-dbg.Test 表示排除
breakpoints-method-group = 方法断点
breakpoints-method-new = （新方法断点）
breakpoints-method-name = 方法
breakpoints-method-name-hint = 函数或方法，例如 main、Shapes::area、com.acme.Shop.total
breakpoints-method-condition = 方法条件
breakpoints-field-group = 字段监视点
breakpoints-field-new = （新字段监视点）
breakpoints-field-name = 字段
breakpoints-field-name-hint = 字段，例如 dbg.Main.Counter.n 或 dbg.Main$Counter#n
breakpoints-field-condition = 字段条件
breakpoints-only-when-true = 仅在为真时停止
breakpoints-field-stop = 停止于：{ $access }

breakpoints-no-lines = 没有行断点。点击行号可添加。
breakpoints-line-group = 行断点
breakpoints-go-to-source = 转到源代码 (F4)
breakpoints-add-method = + 方法断点 (⌘N)
breakpoints-add-field = + 字段监视点 (⇧⌘N)

breakpoints-keys-expanded = ⇧↩ 收起 · ⌘↩ 完成
breakpoints-keys = ⇧↩ 展开 · ↑↓ 最近
breakpoints-more = 更多 ({ $key })
