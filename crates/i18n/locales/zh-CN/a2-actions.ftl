### 键盘映射中各操作的说明：显示在状态栏中，以及作为其列表的标题。
### needs native review

act-font-largest = 编辑器字号：{ $size } 已是最大
act-font-smallest = 编辑器字号：{ $size } 已是最小
act-font-size = 编辑器字号：{ $size }
act-settings-not-saved = 设置未保存：{ $why }

act-no-file-to-show = 没有打开可显示的文件
act-select-to-split = 请在项目树中选择文件，以便在右侧拆分中打开
act-no-file-to-select = 没有打开可选择的文件
act-not-in-tree = { $path } 不在项目树中
act-reloaded = 已从磁盘重新加载
act-saved-as = 已另存为 { $path }
act-not-saved = 无法保存 { $path }：{ $why }
act-not-written = 无法写入 { $path }：{ $why }
act-one-to-copy = 请选择单个文件或文件夹以复制
act-compare-two = 请在项目树中选择两个文件进行比较
act-not-text = 无法将 { $path } 作为文本读取
act-took-left = 已接受左侧：{ $title } 已更改
act-took-right = 已接受右侧：{ $title } 已更改
act-took-left-unsaved = 已接受左侧：{ $title } 已更改，未保存
act-took-right-unsaved = 已接受右侧：{ $title } 已更改，未保存
act-tabs-of = { $window } 的标签页
act-no-last-window = 尚无工具窗口获得过焦点
act-no-mnemonic = 没有带助记符的书签

act-scratch = 新建草稿文件
act-scratch-text = 纯文本
act-scratch-http = HTTP 请求
act-scratch-shell = Shell 脚本
act-scratch-remote = 远程项目暂不支持草稿文件
act-scratch-no-folder = 没有可存放草稿文件的设置文件夹
act-scratch-failed = 无法创建草稿文件：{ $why }
act-scratch-created = 已创建草稿文件 { $path }

act-eof-sent = 已向程序发送输入结束标志
act-eof-closed = 程序的输入已关闭
act-eof-no-program = 所选运行标签页中没有正在运行的程序
act-stop-tasks = 停止后台进程
act-no-tasks = 没有正在运行且可停止的后台任务
act-task-clone = 正在克隆仓库
act-task-remote = 正在打开远程项目
act-task-usages = 正在查找用法
act-task-todo = 正在扫描项目中的 TODO 项
act-task-console = 正在执行控制台语句
act-task-assistant = AI 助手正在回答
act-task-detail = { $task }：{ $detail }
act-task-stopped = 已停止：{ $task }
act-recompile = 重新编译：{ $name }
act-nothing-to-compile = 没有可编译的内容：该文件不属于任何 Maven、Gradle、Cargo 或 Go 模块

act-nothing-excluded = 所选行中没有已排除的内容
act-nothing-to-exclude = 所选行中没有可排除的内容
act-no-usages-to-group = 没有可分组的查找用法结果
act-no-usages-to-export = 没有可导出的查找用法结果
act-exported =
    { $n ->
       *[other] 已将 { $n } 处用法导出到 { $path }
    }
act-nothing-to-show-source = 请选择文件或用法以显示其源代码
act-scope-project = 项目文件
act-scope-file = 此文件

act-looking-definition = 正在查找定义…
act-definition-remote = 快速定义不适用于远程文档
act-no-answer = 语言服务器没有响应：{ $why }
act-more-targets = 还有 { $n } 个未显示；“转到实现”会列出全部
act-no-definition = 找不到可显示的定义。
act-definition-in-library = 定义位于库类 { $classes } 中；快速定义只显示项目文件
act-remote-test = “转到测试”不适用于远程文档
act-remote-related = “转到相关文件”不适用于远程文档
act-remote-header = “头文件/源文件”不适用于远程文档
act-not-of-project = { $name } 不是此项目的文件
act-choose-test = 选择 { $file } 的测试（{ $n }）
act-choose-subject = 选择 { $file } 的测试对象（{ $n }）
act-no-test = 未找到 { $file } 的测试
act-no-subject = 未找到 { $file } 的测试对象
act-no-test-rule = “转到测试”没有适用于 { $file } 的命名规则
act-choose-related = 选择 { $file } 的相关文件（{ $n }）
act-no-related = 未找到 { $file } 的相关文件
act-related-unknown = 没有 { $file } 的已知相关文件
act-choose-source = 选择 { $file } 的源文件（{ $n }）
act-choose-header = 选择 { $file } 的头文件（{ $n }）
act-no-header = 未找到 { $file } 的头文件
act-no-source = 未找到 { $file } 的源文件
act-no-header-source = “头文件/源文件”适用于 C、C++ 和 Objective-C 文件；{ $file } 不属于其中任何一种
act-no-declaration = `{ $kind }` 没有可转到的声明
act-doc-failed = 获取文档失败：{ $why }
act-doc-opened = 已打开 { $url }
act-no-external-doc = 光标处的符号没有外部文档链接
act-type-failed = 获取类型信息失败：{ $why }

act-local-branch = 请选择本地分支以重命名
act-no-branch = HEAD 不在任何分支上
act-commit-empty = 所选提交没有更改任何文件
act-commit-files = { $commit } 的文件：{ $subject }

act-folding = 自定义折叠
act-no-folding = 此文件中没有自定义折叠区域
act-unwrap = 解包/移除
act-nothing-to-unwrap = 此处没有可解包的内容
act-no-gutter-icons = 此行没有边栏图标
act-inspect-needs-file = “检查当前文件”需要在编辑器中打开文件。
act-run-inspection = 按名称运行检查
act-no-class-names = 没有可建议的类名
act-surround = 使用实时模板包围
act-surround-region = region...endregion 注释
act-surround-fold = <editor-fold...> 注释
act-surrounded = 已包围：{ $template }
act-no-surround = 此文件中没有可用于包围的实时模板
act-no-lookup = “转储补全项权重”需要打开补全列表
act-weights = 已将 { $n } 个建议的权重复制到剪贴板
act-no-emoji = “表情与符号”是 macOS 的字符面板；此系统没有

act-format-needs-file = “重新格式化文件”需要在编辑器中打开文件
act-format-file = 重新格式化文件：{ $name }
act-format-selection = 仅所选文本
act-format-changed = 仅已更改的行 (Git)
act-format-imports = 优化导入
act-read-only = 文件为只读
act-formatting = 正在重新格式化…
act-formatted = 已重新格式化
act-formatted-ranges =
    { $n ->
       *[other] 已重新格式化 { $n } 个更改范围
    }
act-already-formatted = 已是格式化状态。
act-no-changed-lines = 没有需要格式化的更改行
act-format-failed = 重新格式化失败：{ $why }
act-format-own-failed = 重新格式化失败：Ferris IDEA 的 { $language } 格式化程序未做任何更改：{ $why }
act-changed-meanwhile = 文件在此期间已更改；未应用任何内容
act-imports-not = 未优化导入：{ $why }
act-refreshed-host = 强制刷新：已重新读取主机上的文件；其 Git 状态通过会话获取
act-refreshed =
    { $n ->
       *[other] 强制刷新：已将 { $n } 个打开的文件与磁盘比较，并重新读取 Git 状态和运行配置
    }
