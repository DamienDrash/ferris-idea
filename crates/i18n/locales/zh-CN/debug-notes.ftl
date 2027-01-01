### 调试器无法启动时以及在状态栏中显示的内容（SPEC-0091、SPEC-0127）。
### needs native review

debug-note-cannot = 无法调试：{ $why }
debug-note-cannot-language = 无法调试 { $language }：{ $why }
debug-note-cannot-attach = 无法附加：{ $why }
debug-note-cannot-attach-language = 无法附加 { $language }：{ $why }
debug-note-no-lldb = 未安装 lldb-dap
debug-note-no-java = 未安装 java-debug 插件（com.microsoft.java.debug.plugin 的 JAR，位于 ~/.local/opt/java-debug）
debug-note-no-node = 缺少 node 或 js-debug（将 js-debug 发布包解压到 ~/.local/opt 或设置 FERRIS_IDEA_JS_DEBUG）
debug-note-no-kotlin = 缺少 kotlin-debug-adapter（将其发布包解压到 ~/.local/opt 或设置 FERRIS_IDEA_KOTLIN_DEBUG）
debug-note-no-go = 未安装 Delve（go install github.com/go-delve/delve/cmd/dlv@latest，或设置 FERRIS_IDEA_DLV）
debug-note-developer-mode = 此 Mac 需要开启开发者模式（`sudo DevToolsSecurity -enable`）

debug-note-attach-failed = 无法附加到 { $target }：{ $why }
debug-note-no-profile-folder = 没有用于浏览器配置文件的文件夹（没有主文件夹）
debug-note-browser-closing = 此项目上一个会话的浏览器仍在关闭
debug-note-profile-folder = 浏览器配置文件的文件夹：{ $why }
debug-note-build-failed = 构建失败；未进行任何调试
debug-note-build-not-started = 构建无法启动：{ $why }
debug-note-nothing-to-attach = 没有可附加的目标
debug-note-pages = 不支持附加到页面；请调试该页面的运行配置

debug-note-exception = 异常：{ $info }
debug-note-hidden-frames =
    { $n ->
       *[other] { $n } 个隐藏的栈帧
    }
debug-note-not-paused = 无法求值：程序未暂停
debug-note-nothing-to-evaluate = 光标处没有可求值的内容
debug-note-breakpoints-none = 没有可移除的断点
debug-note-breakpoints-none-file = 此文件中没有可移除的断点
debug-note-breakpoints-removed =
    { $n ->
       *[other] 已移除 { $n } 个断点
    }
debug-note-breakpoints-removed-file =
    { $n ->
       *[other] 已在此文件中移除 { $n } 个断点
    }
