### 构建工具窗口、依赖分析器、Spring 和层次结构。
### needs native review

build-missing = 找不到 { $missing }（{ $module }）
build-not-resolved = { $module } 尚未解析：请先重新加载构建工具窗口
build-not-found-mark = （未找到）
build-not-found-part = · 未找到
build-before-sync = 同步前
build-after-sync = 同步后
build-before-build = 构建前
build-after-build = 构建后
build-before-run = 运行前
build-trigger-on = { $task }：将在{ $when }运行
build-trigger-off = { $task }：不再在{ $when }运行
build-press-shortcut = 请按下 { $task } 的快捷键（Escape 取消）
build-shortcut-runs = { $keys } 运行 { $task }
build-shortcut-runs-also = { $keys } 运行 { $task }；也被 { $others } 使用
build-no-shortcut = 未分配快捷键
build-analyzer-needs = 依赖分析器需要 Maven 或 Gradle 模块
build-resolving-before = 分析前正在解析 { $module }…
build-unresolved = 无法解析 { $module }；请查看问题
build-diagram-needs = 依赖关系图需要 Maven 或 Gradle 模块
build-linked = 已链接 { $file }
build-select-module = 请选择要取消链接的模块
build-unlinked = 已取消链接 { $module }（{ $folder }）；“+”可重新链接其构建文件
build-downloading-sources = 正在下载源码…
build-resolving = 正在解析依赖项…
build-reading = 正在读取…
build-no-files = 此项目中没有构建文件
build-analyzer = 依赖分析器
build-conflicts =
    { $n ->
       *[other] { $module } · { $n } 个冲突
    }
build-no-conflicts = 没有版本冲突
build-versions = { $chosen } · { $count } 个版本
build-all-dependencies = 所有依赖项
build-artifacts =
    { $n ->
       *[other] { $n } 个工件
    }
build-paths =
    { $n ->
       *[other] { $chosen } · { $n } 条路径
    }
build-conflict-part = · 冲突
build-profiles = 配置文件
build-dependencies = 依赖项

spring-needs = 依赖（{ $count }）
spring-needed-by = 被依赖（{ $count }）
spring-no-bean = 项目中没有 Bean
spring-missing = { $kind }：没有 Bean
spring-beans =
    { $n ->
       *[other] { $n } 个 Bean
    }
spring-beans-of = { $all } 个 Bean 中的 { $listed } 个
spring-tests-hidden = · 测试中的 { $count } 个未列出
spring-type-to-filter = 键入以过滤
spring-filter = 过滤：{ $text }
spring-kind = 种类：{ $kind }
spring-kind-all = 全部
spring-reading = 正在读取 Bean…
spring-tests = 测试
spring-no-match = 没有匹配过滤条件的 Bean
spring-none = 项目的 Java 源码中未找到 Spring Bean
spring-test-mark = 测试

hierarchy-callers-of = { $name } 的调用方
hierarchy-callees-of = { $name } 的被调用方
hierarchy-class-of = 类 { $name }
hierarchy-supertypes-of = { $name } 的超类型
hierarchy-subtypes-of = { $name } 的子类型
hierarchy-method-of = 方法 { $name }
hierarchy-callers = 调用方
hierarchy-callees = 被调用方
hierarchy-class = 类
hierarchy-supertypes = 超类型
hierarchy-subtypes = 子类型
hierarchy-legend = + 定义该方法 · - 继承该方法 · ! 必须定义
hierarchy-calls =
    { $n ->
       *[other] { $place }  （{ $n } 次调用）
    }
