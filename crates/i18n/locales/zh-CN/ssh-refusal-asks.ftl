### SSH 连接或配对被拒绝的原因（SPEC-0369 behaviours 14, 33）。
### needs native review

ssh-refusal-unknown-key = { $host }：主机密钥尚未知。请先在终端中连接一次（`{ $command }`），核对指纹并在那里接受该密钥
ssh-refusal-changed-key = { $host }：自上次连接以来，主机密钥已更改！未发送任何内容。更新 known_hosts 之前，请向主机所有者核实
ssh-refusal-no-pq = { $host }：该主机不提供后量子密钥交换（该主机需要 OpenSSH 9.0 或更高版本，ML-KEM 从 9.9 起）。Ferris IDEA 仅在具备后量子保护时连接（ADR-0025）；未发送任何内容
ssh-refusal-client-without-pq = 本地 ssh 客户端不提供后量子密钥交换；请更新 OpenSSH（{ $needs }）。Ferris IDEA 不会回退到传统密钥交换（ADR-0025）
ssh-refusal-needs-hybrid = OpenSSH 9.0 或更高版本；ML-KEM 从 9.9 起
ssh-refusal-needs-ml-kem = OpenSSH 9.9 或更高版本（ML-KEM）
ssh-refusal-hop-without-pq = { $host }：跳板主机 { $hop } 不提供后量子密钥交换（该主机需要 OpenSSH 9.0 或更高版本，ML-KEM 从 9.9 起）。Ferris IDEA 要求每一跳都具备后量子保护（ADR-0025）；未向 { $host } 发送任何内容
ssh-refusal-proxy-command = { $host }：SSH 配置运行了自定义的 ProxyCommand，Ferris IDEA 无法强制它使用后量子密钥交换（ADR-0025）；未启动任何内容。请改用 ProxyJump（Ferris IDEA 保护每一跳），或在“设置 > 版本控制”中允许它（ssh.allowOwnProxyCommand）
ssh-refusal-pair-not-local = 配对设备需要通过进程内后端打开的本地项目（设置 › 外观与行为 › 系统设置）；{ $project } 不是这样的项目
ssh-refusal-the-remote = 远程仓库
ssh-refusal-tunnel-no-pq = SSH 主机 `{ $host }` 不提供后量子密钥交换。Ferris IDEA 仅在有后量子保护时打开 SSH 隧道（ADR-0025）：请将 SSH 主机上的 OpenSSH 更新到 9.0 或更高版本（ML-KEM 需 9.9 起）。没有向数据库发送任何内容。
ssh-refusal-tunnel-client-without-pq = 本机的 ssh 客户端不提供后量子密钥交换。请在本机更新 OpenSSH（{ $needs }）；Ferris IDEA 不会退回到传统密钥交换（ADR-0025）。未发送任何内容。
ssh-refusal-tunnel-port-taken = { $host }：本地隧道端口已被其他程序占用；未发送任何内容
ssh-refusal-git-classic-kex = 经 SSH 连接 { $hosts } 的 Git 使用了传统密钥交换 { $kex }，而不是后量子密钥交换：Azure DevOps 不提供后量子密钥交换（ADR-0025 例外，设置 { $setting }）。被记录的通信将来可能被量子计算机解密；请使用带令牌的 HTTPS，或在 Azure DevOps 提供后量子密钥交换后使用 SSH
