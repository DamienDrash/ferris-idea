### What containers, Kubernetes and remote hosts refuse (crates/containers, crates/remote), by their English sentence.
### needs native review

said-engine-no-channel = 没有通往工作区的通道：{ $a }
said-engine-docker-unreachable = 无法连接 { $a } 处的 Docker：{ $b }
said-engine-docker-status = Docker 返回 { $a }：{ $b }
said-engine-docker-answer = Docker 的意外回复：{ $a }
said-engine-kubectl-missing = 未安装 kubectl（https://kubernetes.io/docs/tasks/tools/）
said-engine-kubectl-output = kubectl 的意外输出：{ $a }
said-engine-already-accepts = 此项目已在 { $a } 上接受设备
said-engine-shared-first = 此项目正在共享；配对自己的设备前请先停止共享
said-engine-not-address = { $a } 不是本机地址；请选择本机的一个地址
said-engine-host-exists = { $a } 已是 { $b } 中的主机；请选择其他别名
said-engine-host-config = { $a } 来自 ~/.ssh/config，Ferris IDEA 从不修改该文件；请自行编辑
said-engine-host-unknown = { $a } 不是 Ferris IDEA 的主机
said-engine-host-no-list = Ferris IDEA 的主机列表不可用：没有设置文件夹（请设置 HOME 或 FERRIS_IDEA_CONFIG_DIR）
said-engine-host-unwritten = 无法写入 Ferris IDEA 的主机列表：{ $a }
said-engine-share-local = 只能从窗口共享本机项目；{ $a } 不是本机项目
said-engine-share-not = 此项目未共享
said-engine-share-busy = 正在放行某人；请先完成
said-engine-unreachable = { $a }：无法连接主机：{ $b }
said-engine-timeout = { $a }：{ $b } 秒内无响应
said-engine-conflict = 冲突：{ $a } 在读取后已在主机上更改（预期标记 { $b }，主机标记 { $c }）；未写入任何内容
