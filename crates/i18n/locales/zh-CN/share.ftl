### 与访客共享本机上的项目（SPEC-0323 行为 107 至 113）。
### needs native review

share-title = 共享此项目
share-reach-computer = 共享期间，只有这台电脑能连接到该项目，并且只有您允许进入的访客才能打开它。
share-reach-network = 共享期间，您网络中的任何电脑都能连接到 { $address }，但只有您允许进入的访客才能打开该项目。
share-access-goes-off = 您自己设备的远程访问已开启。开始共享时会将其关闭。
share-network = 可从网络访问（{ $address }）
share-network-none = 可从网络访问（没有网络地址）
share-qr = 显示二维码而不是短代码
share-start = 开始共享
share-cancel = 取消
share-invite-code = 把此地址和代码交给您的访客。对方在 文件 › 远程开发…（File › Remote Development…） 中输入两者；代码只能使用一次，5 分钟内有效。
share-invite-qr = 请访客在 5 分钟内扫描此二维码；它只能使用一次。
share-digits-ask = “{ $name }”（{ $fingerprint }）想要进入。
share-digits-compare = 请访客告诉您其屏幕上的六位数字，并与下面的数字比较：
share-declined = 已拒绝。没有人进入。
share-role-ask = “{ $name }”在此项目中可以做什么？
share-role-viewer = 查看者
share-role-editor = 编辑者
share-role-runner = 运行者
share-role-viewer-allows = 查看：读取此项目的所有文件，不能更改任何内容。
share-role-editor-allows = 编辑：还可以更改、创建和删除文件，并提交到 Git。
share-role-runner-allows = 运行：还可以在这台电脑上启动程序、终端和调试器。
share-runner-warning = { $name } 随后可以在这台电脑上以项目所有者的权限运行任何命令：终端、程序和调试器。
share-let-in-button = 允许进入
share-letting-in = 正在让“{ $name }”进入…
share-let-in = “{ $name }”现在可以打开此项目，角色为{ $role }。
share-not-let-in = 已取消。“{ $name }”未获准进入。
share-over = 共享已结束。此项目中没有其他人。
share-of = 共享 { $project }
share-nobody = 此项目中没有其他人，外部也无法访问其中任何内容。
share-guest-can = 访客可以读取此项目的所有文件，包括 Git 忽略的文件。编辑者可以更改和删除它们。运行者可以在这台电脑上以您的身份运行任何命令。访客读过的内容会留在对方那里。
share-saves = 项目共享期间，更改会自动保存。当您停止共享或关闭此窗口时，共享结束。
share-this-project = 共享此项目…
share-on-computer = 已在 { $address } 共享。只有这台电脑能连接，并且只有您允许进入的访客才能打开。
share-on-network = 已在 { $address } 共享。您的网络能连接，并且只有您允许进入的访客才能打开。
share-waiting = 有人输入了代码。请比较数字以让对方进入。
share-compare = 比较数字…
share-invite = 邀请他人…
share-stop = 停止共享
share-empty = 还没有访客。
share-status = { $guests ->
    [0] 已共享：还没有人
   *[other] 已共享：{ $guests } 位访客
}
share-status-waiting = 已共享：有人想要进入
share-status-tip = 此项目已在 { $address } 共享。点击可查看谁在这里、邀请他人或停止共享。
share-needs-project = 此窗口没有可共享的本机项目；请用 文件 › 打开… 打开文件夹。
