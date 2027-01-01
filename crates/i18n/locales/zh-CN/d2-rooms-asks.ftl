### 项目房间：链接、角色、成员、共享终端和调试会话（SPEC-0323）。
### needs native review

d2-join-account-note = 加入需要在主机上有账户：使用你自己的 SSH 密钥登录，与远程开发…相同
d2-join-trust-note = 指纹只能防范错误的主机，不能防范伪造的链接：请通过你信任的渠道获取链接。
d2-join-device-note = 你以本设备身份通过已配对的通道加入；主机授予本设备的权限会限制角色。
d2-join-pair-note = 链接绝不会将设备与主机配对：请通过你信任的渠道获取链接和配对码。
d2-join-unreachable = 无法连接到 { $host }:{ $port }：{ $why }。请检查地址、网络或 VPN，以及主机是否正在运行。
d2-join-unreachable-paired = 无法连接到房间的已配对主机：{ $why }。请检查网络或 VPN，以及那里是否正在运行 `ferris-idea serve --pair`。
d2-join-no-answer = { $seconds } 秒内没有应答
d2-join-expired = 此链接已于{ $ago }失效。请向房间管理员索取新链接。
d2-join-not-admitted = 主机未接受此链接：它已被撤销、已过期，或不属于此房间。请向房间管理员索取新链接。
d2-join-removed = 你已被移出此房间。请让管理员添加你。
d2-join-unknown-key = { $host } 的主机密钥还不在你的 known_hosts 中；Ferris IDEA 不会自行添加主机密钥。请按以下步骤操作，然后“重新检查”。
d2-join-not-paired = 本设备未与房间的主机配对，链接绝不会进行配对。请按以下步骤操作，然后“重新检查”。
d2-join-no-post-quantum = { $why }。Ferris IDEA 仅在具备后量子保护时加入；请让主机所有者更新 OpenSSH（9.0 或更高版本，ML-KEM 从 9.9 起），或更新你自己的。
d2-join-login-refused = 你到 { $host } 的 SSH 登录被拒绝。加入需要在主机上有使用你的 SSH 密钥的账户。
d2-join-no-room = 主机上的项目（已）没有房间。
d2-join-other-room = 项目的房间不是链接指定的房间；未加入任何房间。
d2-join-wrong-key = 链接中的主机密钥与你为此主机信任的密钥不一致。这可能意味着攻击或伪造的链接；请勿加入。请通过其他渠道向房间管理员核实。
d2-join-no-known-hosts = Ferris IDEA 在此无法读取你的 known_hosts，因此无法检查主机
d2-join-device-paired = 本设备已与房间的主机配对（{ $path }）
d2-join-key-matches = 主机密钥与你的 known_hosts 一致
d2-join-key-unknown = 主机密钥还不在你的 known_hosts 中
d2-join-step-ask = 请主机所有者运行 `ferris-idea serve --pair`，并告诉你地址和配对码。
d2-join-step-open = 用 paired://<host>:<port>#<code> 打开“远程开发…”，并与所有者核对六位数字。
d2-join-not-as-link = ，而不是链接所示的{ $role }

d2-role-viewer = 查看者

d2-role-editor = 编辑者
d2-role-commenter = 评论者
d2-role-runner = 运行者
d2-role-admin = 管理员
d2-role-commenter-title = 评论者

d2-room-mine-admin = 房间 { $name } · 你是管理员
d2-room-mine-role = 房间 { $name } · 你是{ $role }。只有房间管理员可以创建链接和移除成员。
d2-room-read-only = 你在此房间的角色是{ $role }{ $why }：文件为只读，你输入的内容不会被共享
d2-room-lacks-rights = （编辑者需要 { $rights }，而此连接没有）
d2-room-gone = 你已不在此房间（{ $why }）：文件为只读，你输入的内容不会被共享
d2-room-share-of = 共享 { $host } 上的 { $project }
d2-room-runner-warning = 之后 { $name } 可以用项目所有者的权限在 { $host } 上运行任何命令：终端、程序和调试器。
d2-room-link-fresh = { $role }链接，{ $ends }。仅现在显示。拿到链接的人还需要在 { $host } 上有账户，或有与它配对的设备。
d2-room-links-in-force = 有效链接
d2-room-no-link = 当前没有可用链接
d2-room-new-link = 新链接
d2-room-create-link = 创建链接
d2-room-revoke = 撤销
d2-room-remove = 移除
d2-room-remove-ask = 移除 { $name }？
d2-room-make-runner = 设为运行者
d2-room-keep = 保留
d2-room-cancel = 取消

d2-history-needs-role = 还原需要在此房间中具有编辑者或更高角色。
d2-history-restore-one-version = 将 1 个文件还原到版本“{ $version }”时的状态？
d2-history-restore-many-version = 将 { $n } 个文件还原到版本“{ $version }”时的状态？
d2-history-restore-one-change = 将 1 个文件还原到此更改之后的状态？
d2-history-restore-many-change = 将 { $n } 个文件还原到此更改之后的状态？
d2-comment-delete-thread = 删除此评论及其回复？
d2-comment-delete-one = 删除此评论？
d2-comment-delete = 删除
d2-comment-keep = 保留

d2-watch-off = 关闭
d2-watch-only = 观看
d2-watch-type = 观看并输入
d2-watch-control = 观看并控制
d2-others-may = 房间中的其他人可以
d2-may-watch-type = 观看并输入
d2-may-watch = 观看
d2-may-watch-only = 仅观看
d2-may-watch-control = 观看并控制
d2-term-title = { $name } 的终端 · { $may }
d2-term-shares = { $name } 共享了一个终端：你可以{ $may }

d2-avatar-role = 角色：{ $role }
d2-comment-needs-role = 评论需要在此房间中具有评论者或更高角色。
d2-debug-not-yours = 这是 { $name } 的调试会话；只有对方可以执行此操作
d2-debug-shares = { $name } 共享了一个调试会话（{ $adapter }）
d2-history-keep = 保留
d2-history-nothing-to-restore = 无需还原：文件内容已是如此。
d2-history-restore = 还原
d2-history-restore-version = 还原此版本
d2-history-restored-many = 已还原 { $n } 个文件。房间的撤销可以撤回。
d2-history-restored-one = 已还原 1 个文件。房间的撤销可以撤回。
d2-join-paste-hint = 粘贴从房间管理员处获得的房间链接（⌘V）。
d2-room-you-are = 你是{ $role }


d2-room-start = 创建房间
d2-room-copy = 复制
d2-room-history = 历史
d2-room-close = 关闭
d2-role-button-viewer = 查看者
d2-role-button-editor = 编辑者
d2-role-button-runner = 运行者
d2-life-hour = 1 小时
d2-life-day = 1 天
d2-life-week = 7 天
d2-life-month = 30 天
d2-room-copied = 链接已复制到剪贴板
d2-room-people = 成员
d2-room-role = 角色
d2-room-works-for = 有效期
