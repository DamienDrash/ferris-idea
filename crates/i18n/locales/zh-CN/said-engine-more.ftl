### Errors of containers, remote and databases without a row before (SPEC-0369 behaviour 14)
### needs native review

said-engine-login-refused = { $a }：登录被拒绝。Ferris IDEA 只使用您的 SSH 密钥和代理；请添加密钥（`ssh-add`）或在 ~/.ssh/config 中添加 IdentityFile
said-engine-ssh = ssh: { $a }
said-engine-kubectl = kubectl: { $a }
said-engine-through-plugin = { $a } 通过 WebAssembly 插件 `{ $b }` 连接；请使用“测试连接”或 MCP 工具 test_connection
said-engine-devcontainer-start = 开发容器无法启动：{ $a }
said-engine-image-build = 镜像构建失败：{ $a }
said-engine-feature = 无法安装某个 feature：{ $a }
said-engine-workspace-start = 工作区无法启动：{ $a }
said-engine-not-this-workspace = { $a } 已存在，但不属于此工作区；请删除或重命名它
said-engine-exit-code = { $a } 失败，退出代码 { $b }
said-engine-port-silent = 工作区的端口 { $a } 没有响应：{ $b }
said-engine-connections-open = 工作区已经打开了 { $a } 个连接
said-engine-context-large = 构建上下文大于 512 MiB；请将大文件夹列入 .dockerignore
said-engine-path-long = 路径 { $a } 对构建上下文来说过长
said-engine-file-large = { $a } 大于 1 MiB
said-engine-no-object = { $a } 中不是一个对象
said-engine-tunnel = SSH 隧道：{ $a }
said-engine-no-port = 没有空闲的本地端口：{ $a }
said-engine-disconnected = 已由您断开；点击“重新连接”可重新连接
said-engine-reattach-over = 主机在重新连接期限内保留了会话；“重新连接”会启动新的后端并保留所有未保存的修改
said-engine-reconnecting = 正在重新连接 { $a }
said-engine-busy = { $a } 正在重新连接；请稍后再试
