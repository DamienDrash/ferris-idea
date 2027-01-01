### 调试工具窗口、其控制台行和调试会话的启动。
### needs native review

debug-attaching = 正在附加到 { $target }…
debug-eval-hint = 求值 ({ $eval }) · 监视 ({ $watch })
debug-evaluate-not-paused = 无法求值：程序未暂停
debug-set-not-paused = 无法设置：程序未暂停
debug-finished = 进程已结束，退出码 { $code }
debug-stopped = 调试已停止
debug-detached = 已断开；程序继续运行
debug-cannot-show = （无法显示：{ $error }）
debug-code-changed-line = 代码已更改：“重新加载已更改的类”会将其载入程序
debug-no-class-changed = 重新加载已更改的类：没有类发生更改
debug-reloaded =
    { $n ->
       *[other] 已重新加载 { $n } 个类：{ $names }
    }
debug-reload-failed = 重新加载已更改的类失败：{ $error }
debug-watchpoint-failed = 字段观察点：{ $error }
debug-cannot-debug = 无法调试：{ $error }
debug-file-errors =
    { $n ->
       *[other] { $name }（{ $n } 个错误）
    }
debug-fix-errors = 重新加载已更改的类：请先修复错误：{ $files }
debug-referring = 引用 { $name } 的对象
debug-inspect = 检查 { $name }
debug-run-not-paused = 无法运行：程序未暂停
debug-starting = 正在启动…
debug-running = 正在运行
debug-paused = 已暂停（{ $reason }）
debug-console-name = 调试控制台
debug-mark-as = 标记为
debug-set-to = 设置为
debug-show-as = 将 { $kind } 显示为
debug-no-frames = 没有帧
debug-frames-when-paused = 程序暂停时显示帧
debug-tab-variables = 线程和变量
debug-tab-console = 控制台
debug-code-changed = 代码已更改：{ $names }
debug-reload-classes = 重新加载已更改的类
debug-no-group = （无组）

debug-folder-failed = { $name }：文件夹 `{ $folder }` { $why }
debug-no-chrome = 无法在浏览器中调试：未安装 Chrome 或 Chromium（或设置 FERRIS_IDEA_CHROME）
debug-field-watchpoint-on = 已在 { $field } 上设置字段观察点
debug-not-in-workspace = { $file } 不在工作区中

debug-no-variables = 该帧没有变量
debug-resumed-by = 由 { $who } 恢复运行
