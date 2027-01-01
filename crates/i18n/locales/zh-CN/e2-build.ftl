### 构建工具：同步、运行配置和构建项目（SPEC-0369）。
### needs native review

build-say-keymap = 键盘映射未保存：{ $why }
build-say-waiting = 同步正在等待 Before Sync 任务…
build-say-stopped = 同步已停止：某个 Before Sync 任务失败（见其运行标签页）
build-say-read-again = 已重新读取构建文件；安全模式下不解析依赖项
build-say-syncing = 正在同步构建更改…
build-say-exists = 名为“{ $name }”的运行配置已存在
build-say-saved = 已保存运行配置“{ $name }”
build-say-not-saved = 无法保存运行配置：{ $why }
build-say-copied = 已复制：{ $line }
build-say-no-port = 调试器没有可用端口：{ $why }
build-say-jvm-port = { $name }：正在等待 JVM 监听端口 { $port }…
build-say-no-jvm = { $name }：该任务没有启动可调试的 JVM
build-say-nothing = 没有可构建的内容：没有 Maven、Gradle、Cargo 或 Go 模块
build-say-steps = 构建项目：{ $steps }
build-say-no-task = { $id }：此项目中没有这个任务
build-say-type-goal = 请输入目标或任务，例如 clean install
