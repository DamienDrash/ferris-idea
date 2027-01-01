### Why there is no language server, and how the Python interpreter was chosen, as other crates say it (SPEC-0369 behaviour 14).
### needs native review

said-lang-none = 没有可用于 { $a } 的语言服务器
said-lang-none-of = 没有 { $a } 语言服务器：{ $b }
said-lang-missing-for = { $a }：未找到 { $b }（安装：{ $c }）
said-lang-missing = 未找到 { $a }（安装：{ $b }）
said-lang-no-start = 无法启动语言服务器 `{ $a }`：{ $b }
said-lang-silent = 语言服务器在 { $a } 秒内没有应答
said-lang-stopped = 语言服务器已停止
said-lang-stopped-why = 语言服务器已停止：{ $a }
said-python-settings = 在设置中选择
said-python-venv-active = 活动的虚拟环境（VIRTUAL_ENV）
said-python-venv-project = 项目中的虚拟环境
said-python-version-file = .python-version 要求 { $a }
said-python-conda = 活动的 conda 环境（CONDA_PREFIX）
said-python-path = PATH 中的第一个解释器
said-python-pyenv = 最新的 pyenv 版本
said-python-too-old = 所选解释器（{ $a }）不满足 requires-python { $b }
said-python-version-later = 所选解释器的版本在其启动后才能得知
said-python-no-env = 所选解释器不是环境；不会检查已安装的软件包
said-lang-install-ts = { $a }（TypeScript 7 自带语言服务器）
said-lang-install-clangd = 安装 clangd（Xcode 命令行工具、`brew install llvm` 或发行版的 clangd 软件包）
said-lang-install-groovy = 构建 { $a }，并在 PATH 中放置启动脚本 `groovy-language-server`
said-lang-install-jdtls = 安装 Eclipse JDT Language Server（`brew install jdtls` 或发行版的软件包；需要其构建所针对的 JDK）
said-lang-install-taplo = npm install -g @taplo/cli（或 cargo install taplo-cli --features lsp）
said-lang-install-swift = 安装 Xcode 或 Swift 工具链（swift.org），其中包含 sourcekit-lsp
said-lang-install-download = 从 { $b } 下载 { $a }
said-lang-install-lemminx = 从 vscode-xml 的发布页下载 lemminx 二进制文件（github.com/redhat-developer/vscode-xml）
said-lang-install-r = 安装 R 和 languageserver 包（install.packages("languageserver")）
