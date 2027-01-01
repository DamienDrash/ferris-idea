### “运行/调试配置”对话框（SPEC-0327）。
### needs native review

run-config-title = 运行/调试配置
run-config-select-first = 请选择要运行的配置
run-config-remote = 远程项目的配置保存在其主机上；此处仅以只读方式显示。

run-config-back = ‹ 配置
run-config-back-name = 配置
run-config-templates = 模板
run-config-add = 添加 ⌘N
run-config-remove = 移除 ⌫
run-config-copy = 复制 ⌘D
run-config-up = 上移 ⌥↑
run-config-down = 下移 ⌥↓
run-config-new-folder = 新建文件夹
run-config-edit-templates = 编辑各类型的模板…
run-config-edit-templates-name = 编辑各类型的模板
run-config-no-configurations = 没有运行配置
run-config-add-first = 添加配置…
run-config-add-new = 添加新配置
run-config-empty = 空
run-config-folder-of = 文件夹 { $name }
run-config-template-name = 模板 { $kind }

run-config-folder-empty = 此文件夹中还没有配置。它会随第一个配置写入 run.toml：请选择一个配置，并在“文件夹”中选择此文件夹。
run-config-folder-members = 此文件夹中：{ $names }
run-config-folder-remove = 移除文件夹
run-config-folder-remove-hint = 其中的配置会保留，并在列表中不再归入文件夹。
run-config-no-folder = 无文件夹

run-config-template-of = 模板：{ $kind }
run-config-template-about = 此类型的新配置以此模板的副本开始。已有的配置不会改变。保存在 .ferris-idea/run.toml 中。
run-config-interpreter-hint = 代替 `{ $program }`；留空则使用 `{ $program }`
run-config-options-hint = 紧跟在程序之后，引号规则与 shell 相同

run-config-choose = 请选择一个配置，或按 ⌘N 添加
run-config-detected = 从构建文件中检测到：复制 (⌘D) 可生成可编辑的配置。
run-config-temporary = 临时：仅在本次会话中保留。
run-config-save-temporary = 保存配置
run-config-kind = 种类
run-config-kind-run = 运行
run-config-kind-test = 测试
run-config-instances = 实例
run-config-single = 一次一个
run-config-multiple = 允许多个实例
run-config-name = 名称
run-config-command = 命令行
run-config-command-hint = 程序及其参数，引号规则与 shell 相同：node main.js "two words"
run-config-cwd = 工作目录
run-config-cwd-hint = 相对于工作区；允许使用 ${"{"}workspace{"}"}
run-config-environment = 环境变量
run-config-environment-hint = 每行一个 NAME=值
run-config-report = 报告格式
run-config-report-hint = libtest、tap 或 junit
run-config-report-file = 报告文件
run-config-report-file-hint = 由工具写入的 JUnit 文件，相对于工作区
run-config-timeout = 超时（秒）
run-config-timeout-hint = 留空则为 600
run-config-folder = 文件夹
run-config-folder-hint = 在列表中对配置分组；留空则不分组
run-config-tasks = 启动前任务
run-config-tasks-hint = 每行一个，在上面的配置之后按此顺序运行：build · tool [cwd=文件夹] 命令行 · browser [wait=端口] URL（启动后打开；使用 wait= 时，待该本地端口有响应后打开）
run-config-interpreter = 解释器
run-config-options = 选项
run-config-folder-name = 文件夹名称
run-config-before = 启动前
run-config-before-add = 添加启动前任务
run-config-task-build = 构建
run-config-task-tool = 运行外部工具…
run-config-task-browser = 打开浏览器…

run-config-problem = 运行配置：{ $why }
run-config-none-yet = 没有运行配置：请在 { $file } 中添加 [[run]] 条目
run-config-gone = 该配置已不存在
run-config-pin-not-kept = 无法保存固定状态：{ $why }
run-config-saved-file = 已保存 { $file }
run-config-deleted-temporary = 已删除临时配置 { $name }
run-config-deleted = 已从 { $file } 中删除 { $name }
run-config-not-deleted = 无法删除 { $name }：{ $why }
run-config-saved = 已将 { $name } 保存到 { $file }
run-config-not-saved = 无法保存 { $name }：{ $why }
run-config-copied = 已将 { $name } 复制到 { $file }
run-config-not-copied = 无法复制 { $name }：{ $why }
