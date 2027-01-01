### 信任询问以及窗口在安全模式下显示的内容（SPEC-0278 行为 2、3、5 和 7）。
### protected: bundled texts only
### needs native review

trust-question = 您信任项目“{ $name }”吗？
trust-why = 如果您信任它，Ferris IDEA 可以启动此文件夹中的程序，其中一些会自动启动且不再询问。语言服务器将以全部功能重新启动，并且可能运行构建文件以读取项目。所有这些程序都可以读取、更改和删除您的文件。请仅信任您知道来源的文件夹。
trust-found = 在此处找到：
trust-found-nothing = 尚未找到构建文件或运行配置；以后添加的也可能运行。
trust-safe-mode = 在安全模式下，您可以阅读、搜索、编辑和保存。Ferris IDEA 不启动项目的任何程序，Git 也不更改任何内容。您在终端中输入的命令仍会运行。您可以稍后再信任该项目。
trust-open-safe = 以安全模式打开
trust-stay-safe = 保持安全模式
trust-folder = 信任“{ $name }”中的所有项目
trust-project = 信任项目
trust-dont-open = 不打开
trust-done = { $path } 现已受信任。Ferris IDEA 可以启动其程序、语言工具和构建工具。之前被拒绝的操作未重复执行
trust-done-folder = { $path } 中的所有项目现已受信任，包括以后添加的项目。Ferris IDEA 可以启动它们的程序
trust-not-kept = 项目保持安全模式：无法保存您的回答（{ $why }）
trust-no-folder = 项目保持安全模式：Ferris IDEA 没有可保存您的回答的设置文件夹
trust-banner = 安全模式：您可以阅读、编辑和保存。在您信任此项目之前，Ferris IDEA 不启动其任何程序，Git 也不更改任何内容。
trust-banner-short = 安全模式：项目程序和 Git 更改均已关闭
# The title is the one Find Action lists.
trust-by-key = { $key }，然后选择“{ $title }”
trust-refused = 未启动：此项目处于安全模式，Ferris IDEA 不启动其任何程序
trust-refused-git = 未执行：此项目处于安全模式，Git 在此不更改任何内容。Git 可能启动项目指定的程序。您的文件保持原样
trust-held = 已暂停：此项目处于安全模式
trust-held-start = Ferris IDEA 不启动其任何程序
trust-held-git = Git 在此不更改任何内容
trust-held-commit = 安全模式：Git 在此不更改任何内容，因此提交和回滚均已暂停。

trust-runs-cargo = 构建或检查项目时运行的程序，包括项目自身及其依赖项的程序（构建脚本、宏）
trust-runs-build-rs = 构建或检查项目时运行的程序
trust-runs-cargo-config = Cargo 和 rust-analyzer 启动的程序
trust-runs-toolchain = 此处指定的 Rust 编译器，也可能来自某个文件夹
trust-runs-gradle = Gradle 读取项目时会将此文件作为程序运行
trust-runs-gradlew = 下载并启动 Gradle 的脚本
trust-runs-maven = Maven 查找库时可能启动此处指定的插件
trust-runs-mvnw = 下载并启动 Maven 的脚本
trust-runs-sbt = sbt 读取项目时会将此文件作为程序运行
trust-runs-swift = Swift 读取项目时会将此文件作为程序运行
trust-runs-bundler = Bundler 运行的 Ruby 程序
trust-runs-r = R 在项目中启动时会运行此文件
trust-runs-npm = npm 运行的脚本
trust-runs-svelte = Svelte 语言服务器运行的脚本
trust-runs-processors = Java 编译时运行的程序
trust-runs-node = 项目自带的 ESLint、Prettier 和 TypeScript
trust-runs-python = 项目自带的 Python
trust-runs-setup-py = 安装或打包项目时运行的程序
trust-runs-run = 运行配置
trust-runs-gates = 会启动程序的检查
trust-runs-lua = Lua 语言服务器运行的插件

## The button of an answer that only trust can change
answer-trust = 信任项目…
