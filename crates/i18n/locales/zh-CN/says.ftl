### 操作之后窗口在状态栏中显示的内容，以及光标处的操作列表。
### needs native review

says-explain-needs-file = “解释代码”需要一个打开的文件
says-copied = 已复制 { $value }
says-paste-empty = 尚未复制任何内容
says-paste-title = 从历史记录粘贴
says-empty-folder = （空文件夹）

says-index-loading = 正在下载索引的软件包名称（每周一次）…
says-index-not-searched = 无法搜索软件包索引：{ $why }
says-index-unknown = 软件包索引中没有 { $name }
says-index-not-loaded = 无法加载 { $name }：{ $why }

says-no-eslint = 此项目中没有 ESLint：请将 eslint 和配置文件 (eslint.config.js) 添加到软件包
says-no-prettier = 此项目中没有 Prettier：请将 prettier 添加到软件包的 devDependencies
says-eslint-fixing = 正在修复 ESLint 问题…
says-prettier-formatting = 正在用 Prettier 格式化…
says-file-changed-meanwhile = 文件在此期间已更改；未应用任何内容
says-eslint-nothing = 没有可修复的 ESLint 问题
says-eslint-fixed = 已修复 ESLint 问题
says-prettier-formatted = 已用 Prettier 重新格式化

says-formatting = 正在重新格式化…
says-already-formatted = 已经是格式化状态
says-format-text-changed = 重新格式化期间文本已更改；未作任何改动。
says-formatted =
    { $n ->
       *[other] 已重新格式化：{ $n } 处更改
    }
says-format-file-closed = 文件已关闭。
says-format-failed = 重新格式化失败：{ $why }
says-own-format-whole-files = Ferris IDEA 的 { $language } 格式化程序只能格式化整个文件，不能格式化选区：请取消选择后重新格式化
says-own-format-failed = 重新格式化失败：Ferris IDEA 的 { $language } 格式化程序未作任何更改：{ $why }
says-own-formatted = 已用 Ferris IDEA 的 { $language } 格式化程序重新格式化。

says-imports-languages = “优化导入”适用于 Java、Kotlin、Python、JavaScript、TypeScript、Vue、Svelte 和 Rust 文件
says-imports-already = 导入已经过优化
says-imports-sorted = 导入已排序
says-imports-removed =
    { $n ->
       *[other] 已移除 { $n } 个导入
    }

says-run-not-in-workspace = 只能运行工作区中的文件
says-run-nothing = 此文件中没有可运行的内容
says-run-needs-build-file = 这些测试通过 Maven 或 Gradle 运行：请连同构建文件一起打开项目
says-run-config = 运行“{ $name }”
says-debug-config = 调试“{ $name }”

says-generate-title = 生成
says-generate-in = 在 { $class } 中生成
says-generate-no-methods = 此结构体中没有可生成的方法
says-generate-languages = “生成”适用于 Java 和 Kotlin 类以及 Rust 结构体
says-generate-needs-class = 要生成代码，请将光标置于类中
says-generated = 已生成 { $what }

says-spring-no-model = 尚无 Spring bean 模型
says-spring-nothing = 此处没有 bean 或属性
says-spring-candidates = { $n } 个候选项：{ $places }

says-schema-read = 已重新读取架构；SQL 编辑器现在使用它
says-choose-connection = 请在“数据库”工具窗口中选择连接
says-http-environment = HTTP 环境：{ $name }
says-http-no-environment = 没有 HTTP 环境

says-no-merge-conflicts = 没有合并冲突
says-conflict-resolved = { $file } 已解决
says-history-none = 此文件尚无本地历史记录。
says-history-remote-folder = 对于另一台计算机上的项目，文件夹的本地历史记录尚不可用
says-history-not-in-project = 此文件夹不在项目中
says-history-no-deleted = { $name } 的本地历史记录中没有已删除的文件
says-history-restored = 已恢复 { $path }
says-history-reverted = 已还原到所选修订版本。
says-patch-empty = 没有可放入补丁的差异
says-patch-copied = 补丁已复制到剪贴板
says-not-saved-focus = 窗口失去焦点时未保存：{ $file }
says-not-saved-focus-more = 窗口失去焦点时未保存：{ $file } 以及另外 { $n } 个文件
says-database-file = { $name } 是数据库：按 Enter 或双击可将其添加为数据源
says-not-opened = 未打开 { $path }：{ $why }
says-cannot-open = 无法打开 { $path }：{ $why }
says-tab-not-saved = 无法保存 { $path }，它将保持打开

says-copyright-no-profile = 没有版权配置：请添加 .ferris-idea/copyright.txt 或 .idea/copyright/
says-copyright-current = 版权声明已是最新
says-copyright-updated = 版权声明已更新
says-copyright-files = 版权声明：已更新的文件 { $updated } 个，已是最新的 { $current } 个
says-copyright-files-failed = 版权声明：已更新的文件 { $updated } 个，已是最新的 { $current } 个；未写入：{ $failed }

says-occurrences-replaced =
    { $n ->
       *[other] 已替换 { $n } 个匹配项
    }
says-replace-remote = “在文件中替换”尚不可用于远程项目
says-replace-closed = { $file }（在此期间已关闭）
says-replace-changed = { $file }（在此期间已更改）
says-replace-not-written = { $file }（无法写入：{ $why }）
says-replace-gone = 未替换任何内容：匹配项已不存在，文件在搜索后已更改
says-replaced-one-file =
    { $n ->
       *[other] 已替换 1 个文件中的 { $n } 个匹配项
    }
says-replaced-files =
    { $n ->
       *[other] 已替换 { $files } 个文件中的 { $n } 个匹配项
    }
says-replace-not-changed = 未更改：{ $files }
says-calls-building = 正在构建调用层次结构…
says-calls-no-function = 光标处没有函数。
says-calls-failed = 调用层次结构失败：{ $why }

says-settings-not-saved = 设置未保存：{ $why }
says-theme-not-saved = 主题未保存：{ $why }
says-keymap-not-saved = 键盘映射未保存：{ $why }
says-claude-not-installed = 未安装 Claude Code；{ $hint }
says-claude-no-link = Claude Code 将看不到 Ferris IDEA：{ $why }
says-claude-no-folder = 不知道用于会话文件的设置文件夹
says-open-folder = 打开
says-about-version = 版本 { $version }
says-about-platform = { $os }，{ $arch }

says-keys-on = 键盘诊断已开启：请按键；记录写入 { $path }
says-keys-on-no-log = 键盘诊断已开启（没有日志文件夹：未设置 HOME）
says-keys-off = 键盘诊断已关闭
says-keys-not-written = 键盘诊断：无法写入 { $path }：{ $why }
says-keys-title = 键盘诊断 · { $layout } · 再次运行“键盘诊断”即可停止
says-keys-empty = 按下要检查的键；每个键占一行。

says-fix-selected-interpreter = 所选解释器
says-fix-install = pip install { $packages }，安装到 { $into }
says-fix-learn = 将该词保存到项目词典
says-fix-ignore = 在此项目中不再报告（{ $file }）
says-fix-disable = 在项目的检查配置中关闭此规则
says-fix-imports = 对该文件运行“优化导入”
says-fix-options = 按 → 查看选项
says-fix-host-file =
    { $n ->
       *[other] { $file }（{ $n } 处编辑）
    }
says-fix-host = 主机上的更改：{ $files }
says-refactoring-file-closed = { $title }：文件已不再打开。
says-refactoring-done = { $title }：完成。
says-refactoring-failed = { $title } 失败：{ $why }
says-rebase-from-log = 交互式变基：请从 Git 日志中的某个提交开始 (⌥I)
says-rebase-no-upstream = 该分支没有上游分支；请从 Git 日志中的某个提交开始 (⌥I)
says-rebase-nothing = 交互式变基：基准之后没有提交
says-rebase-failed = 交互式变基：{ $why }
