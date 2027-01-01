### 关于丢失文本和让 Git 使用机密的询问
### protected: bundled texts only
### needs native review

git-vault-question =
    { $op ->
        [push] 是否将保险库条目“{ $name }”用于推送？
        [fetch] 是否将保险库条目“{ $name }”用于获取？
        [update] 是否将保险库条目“{ $name }”用于更新？
        [reset-upstream] 是否将保险库条目“{ $name }”用于重置？
        [clone] 是否将保险库条目“{ $name }”用于克隆？
       *[other] 是否将保险库条目“{ $name }”用于Git？
    }
git-vault-detail =
    { $op ->
        [push] Ferris IDEA 仅将其值提供给针对 { $destination } 的这一条 Git 命令：密码通过其凭据助手提供一次，SSH 密钥通过仅签名一次的专用代理提供。之后可能会尝试您的 SSH 设置为该主机指定的密钥文件。执行此命令期间不会询问您自己的凭据助手和 SSH 代理。选择“拒绝”则在不使用它的情况下执行推送。
        [fetch] Ferris IDEA 仅将其值提供给针对 { $destination } 的这一条 Git 命令：密码通过其凭据助手提供一次，SSH 密钥通过仅签名一次的专用代理提供。之后可能会尝试您的 SSH 设置为该主机指定的密钥文件。执行此命令期间不会询问您自己的凭据助手和 SSH 代理。选择“拒绝”则在不使用它的情况下执行获取。
        [update] Ferris IDEA 仅将其值提供给针对 { $destination } 的这一条 Git 命令：密码通过其凭据助手提供一次，SSH 密钥通过仅签名一次的专用代理提供。之后可能会尝试您的 SSH 设置为该主机指定的密钥文件。执行此命令期间不会询问您自己的凭据助手和 SSH 代理。选择“拒绝”则在不使用它的情况下执行更新。
        [reset-upstream] Ferris IDEA 仅将其值提供给针对 { $destination } 的这一条 Git 命令：密码通过其凭据助手提供一次，SSH 密钥通过仅签名一次的专用代理提供。之后可能会尝试您的 SSH 设置为该主机指定的密钥文件。执行此命令期间不会询问您自己的凭据助手和 SSH 代理。选择“拒绝”则在不使用它的情况下执行重置。
        [clone] Ferris IDEA 仅将其值提供给针对 { $destination } 的这一条 Git 命令：密码通过其凭据助手提供一次，SSH 密钥通过仅签名一次的专用代理提供。之后可能会尝试您的 SSH 设置为该主机指定的密钥文件。执行此命令期间不会询问您自己的凭据助手和 SSH 代理。选择“拒绝”则在不使用它的情况下执行克隆。
       *[other] Ferris IDEA 仅将其值提供给针对 { $destination } 的这一条 Git 命令：密码通过其凭据助手提供一次，SSH 密钥通过仅签名一次的专用代理提供。之后可能会尝试您的 SSH 设置为该主机指定的密钥文件。执行此命令期间不会询问您自己的凭据助手和 SSH 代理。选择“拒绝”则在不使用它的情况下执行Git。
    }
git-vault-deny = 拒绝
git-vault-once = 允许一次
git-vault-session = 本次会话内允许
git-switch-cancel = 取消
git-switch-aside = 搁置我的更改，切换，再恢复
git-switch-both = 显示两个版本
git-switch-question =
    { $count ->
       *[other] 未切换：{ $files } 在此处有更改，并且在“{ $branch }”上有另一个版本
    }
git-db-keeps-title = 数据库保留该更改
git-safe-configurations = 安全模式：此项目未受信任，因此其配置为只读，任何内容都不会启动（请点击横幅中的“信任项目…”）。
git-safe-trusted-already = 项目未处于安全模式：它已受信任
git-unsafe-ask-already = 不安全的更改在执行前已会询问
git-unsafe-ask-again = 不安全的更改在执行前将再次询问
git-run-not-kept = 已启动一次；无法保存该许可：{ $why }
git-run-asks-again = { $name } 启动前将再次询问
git-run-not-revoked = 无法撤销：{ $why }
git-plugin-starts = 插件无法启动程序。Ferris IDEA 将原样启动以下内容，不经过 shell：
git-plugin-press-yourself = 程序发送的按键不能决定此事：请亲自按键
git-plugin-run-keys = ↑↓ 或 Tab 选择 · Enter 确认 · Escape 取消
git-plugin-grants = 授权按插件和主机保存；可在“设置 › 插件”中撤销。
git-plugin-cancel = 取消
git-plugin-allow = 允许并连接
git-plugin-network-keys = Tab 或 ←→ 选择 · Enter 确认 · Escape 取消
