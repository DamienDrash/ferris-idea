### 项目树中的文件和文件夹：名称输入框、粘贴、移动以及出错情况（SPEC-0275）。
### needs native review

files-new-file = 新建文件
files-new-directory = 新建目录
files-new-sql = 新建 SQL 文件
files-new-http = 新建 HTTP 请求
files-new-java = 新建 Java 类
files-new-kotlin = 新建 Kotlin 文件
files-new-python = 新建 Python 文件
files-new-typescript = 新建 TypeScript 文件
files-new-javascript = 新建 JavaScript 文件
files-interface = 提取接口
files-superclass = 提取超类
files-link = 链接构建文件
files-new-layout = 将当前布局另存为新布局
files-rename-layout = 重命名布局 { $name }
files-run-maven = 在 { $module } 中执行 Maven 目标
files-run-gradle = 在 { $module } 中执行 Gradle 任务
files-run-command = 在 { $module } 中执行命令
files-rename = 重命名 { $name }

files-enter-directory = 按 Enter 创建；a/b 会创建两个文件夹
files-enter-new = 按 Enter 创建并在编辑器中打开
files-enter-rename = 按 Enter 重命名
files-enter-copy = 按 Enter 复制；绝不会覆盖已有名称
files-enter-move = 按 Enter 移动；绝不会覆盖已有名称
files-enter-command = 按 Enter 在模块中使用该窗口的选项（离线、跳过测试、配置文件）运行；按 Tab 补全
files-enter-members = 按 Enter 选择成员
files-enter-layout = 按 Enter 保存工具窗口的排列
files-enter-rename-layout = 按 Enter 重命名布局
files-enter-link = 按 Enter 链接：pom.xml、build.gradle[.kts] 或 settings.gradle[.kts]，也可位于被忽略的文件夹中

files-on-host = { $path } 位于主机上，不在这台计算机上
files-project-on-host = 项目位于主机上，不在这台计算机上
files-no-manager = 无法打开文件管理器：{ $why }
files-save-first = 请先保存打开的文件；它有更改
files-fixed-node = 此节点不是项目中的文件或文件夹
files-not-the-root = 无法剪切或复制项目文件夹本身
files-nothing-to-paste = 没有可粘贴的内容：请先在项目树中剪切或复制文件
files-moving = 正在将 { $name } 移动到 { $folder }…
files-moving-to-root = 正在将 { $name } 移动到项目文件夹…
files-moving-many = 正在将 { $n } 个文件移动到 { $folder }…
files-moving-many-to-root = 正在将 { $n } 个文件移动到项目文件夹…
files-not-moved = 移动：{ $why }
files-moved = 已将 { $from } 移动到 { $to }
files-copied = 已将 { $from } 复制到 { $to }
files-deleted-but = 已删除 { $name }：{ $why }
files-deleted-many-but = 已删除 { $n } 个项目：{ $why }
files-deleted-on-host = 已在主机上删除 { $name }
files-deleted-many-on-host = 已在主机上删除 { $n } 个项目
files-one-to-rename = 请选择单个文件或文件夹以重命名
files-one-to-move = 请选择单个文件或文件夹以移动

files-no-name = 请输入名称
files-exists = { $name } 已存在
files-outside = { $path } 不在项目中
files-is-root = 无法重命名、移动或删除项目文件夹本身
files-missing = { $path } 不存在
files-into-itself = 无法将“{ $name }”粘贴到其自身或其中的文件夹
files-bad-name = 名称无效：{ $why }
files-bad-dots = 名称无效：`.` 和 `..` 不是名称
files-bad-space = 名称无效：以空格开头或结尾
files-bad-long = 名称无效：超过 255 字节
files-bad-slash = 名称无效：以 `/` 开头或结尾
files-bad-character = 名称无效：包含 { $character }
files-bad-class = 名称无效：{ $name } 不是类名
