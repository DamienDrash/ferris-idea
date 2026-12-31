<!-- translation-of: README.md blob: 21e114fb9717165a1e8b293ba9000b9d3d171666 review: needed -->
<!-- 本文件是 README.md 的简体中文译文。两者不一致时以英文版为准。上一行记录了翻译所依据的英文版本（git blob）。 -->
<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/design/assets/ferris-idea-banner.svg">
    <img src="docs/design/assets/ferris-idea-banner-light.svg" width="100%" alt="Ferris IDEA。Your IDE. Your database. Your model.（你的 IDE、你的数据库、你的模型）。Rust 原生 IDE，内置 SQL 客户端，自带你选择的 AI。文字旁边是 Ferris IDEA 的螃蟹标志，背后是一个示意性的编辑器窗口。">
  </picture>
</p>

<h1 align="center">Ferris IDEA</h1>

<p align="center">
  一款用 Rust 编写、内置 SQL 客户端的开源 IDE。<br>
  你接入的 AI 智能体使用同样的操作，受你授予的权限约束。
</p>

<p align="center">
  <b>目标：IntelliJ IDEA Ultimate 的功能范围。57 个功能领域中有 53 个做过并排对比。</b>
</p>

<p align="center">
  <a href="https://github.com/DamienDrash/ferris-idea/releases/latest"><img alt="最新发布版本" src="https://img.shields.io/github/v/release/DamienDrash/ferris-idea?style=flat-square&label=release&color=88C0D0"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/actions/workflows/ci.yml"><img alt="公开仓库的 CI" src="https://github.com/DamienDrash/ferris-idea/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="#license"><img alt="许可证：Apache-2.0" src="https://img.shields.io/badge/license-Apache--2.0-4C566A?style=flat-square"></a>
  <a href="#install"><img alt="桌面窗口已在 macOS（Apple Silicon）上验证" src="https://img.shields.io/badge/verified%20on-macOS%20(Apple%20Silicon)-4C566A?style=flat-square"></a>
  <a href="#connect-your-agent"><img alt="MCP 服务器" src="https://img.shields.io/badge/MCP-server-4C566A?style=flat-square"></a>
</p>

<p align="center">
  <a href="#try-it-in-the-browser">试用</a> ·
  <a href="#install"><b>安装</b></a> ·
  <a href="https://damiendrash.github.io/ferris-idea/zh-cn/"><b>文档</b></a> ·
  <a href="#status">状态</a> ·
  <a href="#connect-your-agent">接入智能体</a> ·
  <a href="#contributing">参与贡献</a> ·
  <a href="#support-ferris-idea">赞助</a>
</p>

<!-- language-switcher -->
<p align="center">
  <a href="README.md" lang="en">English</a> ·
  <a href="README.ar.md" lang="ar">العربية</a> ·
  <a href="README.bg.md" lang="bg">Български</a> ·
  <a href="README.de.md" lang="de">Deutsch</a> ·
  <a href="README.es.md" lang="es">Español</a> ·
  <a href="README.fr.md" lang="fr">Français</a> ·
  <a href="README.it.md" lang="it">Italiano</a> ·
  <a href="README.ru.md" lang="ru">Русский</a> ·
  <a href="README.tr.md" lang="tr">Türkçe</a> ·
  <b>简体中文</b>
</p>
<!-- /language-switcher -->

> [!NOTE]
> 这是英文 [README.md](README.md) 的简体中文译文，以英文版为准。译文可能落后于英文版。
> 本译文借助 AI 起草，尚未经过以中文为母语的审校者审阅；欢迎通过 pull request 提交修正（[CONTRIBUTING.md](CONTRIBUTING.md)，英文）。

> [!WARNING]
> **仅对两个工作流是稳定的（stable）：** 使用 Python、JavaScript、TypeScript、Java 或 SQL 的项目，以及 PostgreSQL 或 MySQL
> 上的 SQL 工作。窗口只在搭载 Apple Silicon 的 macOS 上验证过。代码几乎全部由 AI 智能体编写，没有任何人读过全部代码。没有经过外部安全审查。
> [哪些可用，哪些缺失](#status)

<p align="center">
  <img src="docs/images/hero-dark.webp" width="100%" alt="Ferris IDEA 窗口打开一个小型 Python 项目：左侧是 Project 树，编辑器停在 pricing.py 的一个断点上，代码旁显示 discount 和 goods 的值；右侧的 AI Chat 中是一个演示智能体要编辑一个文件的请求、它的 diff 以及按钮 Don't allow、Don't allow, tell why… 和 Allow once；下方是 Debug 工具窗口，显示三个栈帧以及变量 discount、goods 和 lines">
</p>

<p align="center"><sub>停在断点处的 Python 程序，以及一项等待你答复的智能体编辑。2026-12-27 使用 v1.16.0 源码的调试构建离屏绘制。项目和智能体均为虚构。</sub></p>

Ferris IDEA 是一款桌面 IDE：编辑器、代码智能、重构、调试器、Git、数据库工具、HTTP 客户端和终端都在同一个原生窗口里。
它没有价格、不需要账号，也没有许可证检查。

同样的操作也是 [MCP](https://modelcontextprotocol.io/) 工具。Claude Code 这样的智能体可以通过 IDE 而不是 shell 来重命名符号、
在断点处停下或执行 SQL。每个会修改内容的工具都会检查你授予的权限。

<sub>独立项目：与 JetBrains 没有隶属关系，也未获其认可或赞助。完整声明见<a href="#independent-project-notice">独立项目声明</a>。</sub>

<a id="try-it-in-the-browser"></a>

## 在浏览器中试用

[打开带示例项目的编辑器](https://damiendrash.github.io/ferris-idea/try/)（英文）：无需安装，无需账户。
可以编辑 Java、Python 等文件，搜索项目，并在页面内的 SQLite 数据库上运行 SQL。
这不是完整的 IDE：没有终端、构建、调试器、语言服务器、Git 和 AI 代理，也不能打开你自己的文件。
关闭页面后，你输入的内容就会丢失。

<a id="install-in-one-line"></a><a id="platforms-and-requirements"></a>
<a id="install"></a>

## 安装

搭载 Apple Silicon 或 Intel 处理器的 macOS，已签名并经过公证。面向 Intel Mac 的下载为实验性（Experimental）：一位贡献者在运行 macOS 15.8.5 的 MacBook Pro（15,1）上测试过它的测试版本；我们没有在自己的硬件上测试过。

```sh
brew install --cask damiendrash/tap/ferris-idea
```

| 系统 | 你得到什么 |
|---|---|
| 不使用 Homebrew 的 macOS | [最新发布](https://github.com/DamienDrash/ferris-idea/releases/latest)中的 DMG |
| Linux，x86_64 和 aarch64 | [最新发布](https://github.com/DamienDrash/ferris-idea/releases/latest)中的 AppImage、Debian 包或压缩包；未签名；窗口尚未在真实的 Linux 桌面上验证 |
| Windows 11，x64 | 一个未签名的 ZIP，[预览版](https://damiendrash.github.io/ferris-idea/start/windows-preview/)（英文），没有安装程序 |
| 容器，没有窗口 | `docker run -i --rm -v "$PWD:/workspace" ghcr.io/damiendrash/ferris-idea` 为该文件夹启动 MCP 服务器 |
| 手机和平板 | 连接到你电脑的应用，[实验性](https://damiendrash.github.io/ferris-idea/guides/remote/phone-and-tablet/)（英文）；[iPhone 测试版](https://damiendrash.github.io/ferris-idea/zh-cn/start/install/#iphone) |

各系统的命令，以及如何校验下载的文件：[安装 Ferris IDEA](https://damiendrash.github.io/ferris-idea/zh-cn/start/install/)。
然后看看[最初的十分钟](https://damiendrash.github.io/ferris-idea/start/first-ten-minutes/)（英文）。语言服务器和调试适配器不包含在内；
缺少时，Ferris IDEA 会给出安装命令。

<a id="whats-new"></a><a id="whats-new-in-15"></a>

## 1.20 的新内容

发布于 2026-12-30。

- 新的 Overview 标签页列出你的项目及其代理任务：状态、最后一条消息、更改、检查和费用。
- 概览以等待你处理的每个请求开头；可以直接在那里允许一条命令执行一次。
- Commit 窗口中的 Rollback 会列出文件，并先把它们的文本保存到 Local History。
- 已删除的文件在项目树中保留带删除线的一行，并有一个按钮可将其恢复。
- Commit 窗口、Git 日志、分支和容器现在支持德语、简体中文和保加利亚语。
- 设置中的快捷键、插件和受信任位置在各自的行上有按钮，可用鼠标或键盘操作。
- 单击一次即可打开 Search Everywhere 的结果。

通俗说明见[新功能](https://damiendrash.github.io/ferris-idea/whats-new/)（英文）。全部改动见 [CHANGELOG.md](CHANGELOG.md)（英文）。

<a id="development-status"></a>
<a id="status"></a>

## 状态

**可用**（Works）指已实现、有测试、今天就能用，但未经打磨。**实验性**（Experimental）指已实现，但不完整或不稳定。
**开发中**（In progress）指部分内容已经存在：请暂时不要依赖它们。

Linux 上的窗口、自托管服务器、项目房间以及手机和平板应用目前为**实验性**（Experimental）。凡是关系到你的数据或安全的地方，请暂时
不要依赖它们：Linux 上的窗口只在虚拟显示器和虚拟机中看过，服务器未经独立安全审查，应用的发布文件也没有在真机上安装过。

窗口只有部分内容能被屏幕阅读器读出。1.6 版之后新增的内容尚未做并排对比。所有已知的不足：
[状态与已知限制](https://damiendrash.github.io/ferris-idea/start/status-and-limits/)（英文）。

<a id="highlights"></a><a id="features"></a>
<a id="what-you-can-do"></a>

## 你能做什么

**编写代码。** 补全、检查、快速修复，以及跨文件的重命名或提取，支持 Python、JavaScript、TypeScript、Java、Kotlin、SQL、Go、Rust、C、C++、
PHP、Ruby、HTML 和 CSS。**可用。**
[重构与格式化代码](https://damiendrash.github.io/ferris-idea/guides/project/edit-and-refactor/)（英文）

**处理数据。** SQL 控制台、在结果表格中编辑、ER 图、查询计划，以及比较两个数据库结构并生成迁移脚本。在 PostgreSQL、MySQL、MariaDB 和 SQLite
上**可用**。
[把 Ferris IDEA 当作 SQL 客户端](https://damiendrash.github.io/ferris-idea/guides/databases/sql-client/)（英文） ·
[其他系统](https://damiendrash.github.io/ferris-idea/guides/databases/systems/)（英文）

<p align="center">
  <img src="docs/images/database.webp" width="100%" alt="Ferris IDEA 窗口中是一个连接 customers 和 orders 的 SQL 文件，下方的结果表格显示 customer、city、orders 和 spent 的五行数据，右侧的 Database 工具窗口显示一个 SQLite 模式树：四个表，orders 的列、键和索引，以及一个视图">
</p>

<p align="center"><sub>虚构的 SQLite 数据库上的 SQL、结果表格和模式树。2026-12-27 使用 v1.16.0 源码的调试构建离屏绘制。</sub></p>

**调试与测试。** 条件断点、代码旁的变量值、Java 的热替换，以及测试结果树。**可用。**
[调试程序](https://damiendrash.github.io/ferris-idea/guides/run-debug/debug/)（英文）

**使用 Git。** 从带 diff 的提交，到变基和三栏解决冲突：**可用。** 查看某一行由哪个智能体编写：**实验性。**
[提交改动](https://damiendrash.github.io/ferris-idea/guides/vcs/git/)（英文） ·
[查看智能体写了哪些行](https://damiendrash.github.io/ferris-idea/guides/vcs/line-authors/)（英文）

**走得更远。** HTTP 客户端和终端：**可用。** 容器、Kubernetes、通过 SSH 打开项目和性能分析器：**实验性。**
[通过 SSH 工作](https://damiendrash.github.io/ferris-idea/guides/remote/ssh/)（英文） ·
[容器](https://damiendrash.github.io/ferris-idea/guides/remote/containers/)（英文）

**与智能体协作。** 在 macOS 上，可以在窗口中运行 Claude Code 和其他智能体，按代码块审查它们写的内容。在同一套工单中与它们一起做规划。**实验性。**
[智能体](https://damiendrash.github.io/ferris-idea/guides/ai/agents/)（英文） ·
[审查改动](https://damiendrash.github.io/ferris-idea/guides/ai/review-changes/)（英文） ·
[工单](https://damiendrash.github.io/ferris-idea/guides/planning/tickets/)（英文）

<a id="what-an-agent-can-do-with-it"></a><a id="try-it-in-five-minutes"></a><a id="what-an-agent-can-use"></a>
<a id="connect-your-agent"></a>

## 接入你的智能体

在 macOS 上安装 Ferris IDEA 后，把它添加到 Claude Code。不需要打开任何窗口：

```sh
claude mcp add ferris-idea -- /Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea mcp /path/to/project
```

其他系统和 MCP 客户端见[接入 AI 智能体](https://damiendrash.github.io/ferris-idea/zh-cn/start/connect-an-agent/)。项目用 Claude Code
测试；其他客户端预期可以使用。

<a id="what-keeps-you-in-control"></a>

读取从一开始就允许，名称上通常含有密钥的文件除外。修改需要权限，拒绝时会说明缺少哪一项：

```console
$ ferris-idea call ~/shop copy_file '{"path":"app.py","target_dir":".","new_name":"copy.py","dry_run":false}'
error: not granted: this workspace does not grant agents the `write` right (create, change, move or
delete files of the workspace); nobody was asked. Only the user can grant it: …
```

权限在你自己的设置文件夹中授予。项目里的任何文件都永远不会给智能体授予权限。项目有 21 项权限，数据库连接有 4 项，每个修改内容的调用都会在本地日志中留下一行。
[向智能体授予权限](https://damiendrash.github.io/ferris-idea/guides/ai/rights/)（英文）

<a id="what-the-model-does-not-cover"></a><a id="what-leaves-your-machine"></a>

> [!CAUTION]
> **授予 `run` 之前请先阅读。** 在你信任的项目中，拥有 `run` 的智能体会以你的身份启动程序，没有沙箱。密钥只按文件名识别。
> 智能体读取的内容（包括数据库中的行）会发送给其模型的提供商。
> [所有已知限制](https://damiendrash.github.io/ferris-idea/explanation/security-and-privacy/#known-limits)（英文）

Ferris IDEA 提供 508 个 MCP 工具。于 2026-12-31 用 v1.20.1 统计。数量不说明深度：
[全部工具及其权限](https://damiendrash.github.io/ferris-idea/reference/mcp-tools/)（英文）。

<a id="use-it-or-not-yet"></a>

## 现在适合用吗

**如果符合以下情况，可以试试 Ferris IDEA**

- 你想在一个开源的原生窗口中，用 IntelliJ 的方式处理代码和数据库；
- 你用智能体开发，并希望它们使用调试器、数据库会话和重构，而不是 shell；
- 你想阅读一个由智能体根据规格说明写成的代码库；
- 你在搭载 Apple Silicon 的 macOS 上工作，或者在 Linux 上工作并能接受那里的窗口尚未验证。

**如果符合以下情况，暂时不要使用**

- 你需要经过多年日常使用验证的 IDE，或者需要在两个稳定工作流之外的语言上毫无毛刺；
- 你在 Windows 上，需要的不只是一个未签名的预览版；
- 你需要完整的屏幕阅读器支持；
- 你需要智能体与你的机器之间有经过审计的安全边界。

<a id="parity-and-beyond"></a><a id="ferris-idea-and-openidea"></a><a id="what-it-costs-compared"></a>
<a id="how-it-compares"></a>

## 与其他工具的比较

IntelliJ IDEA Ultimate 的功能范围被写成一份功能领域清单。本页顶部的数字，是把 Ferris IDEA 与原版并排操作并记录了差异的领域数：
[与 IntelliJ IDEA 的对齐情况](https://damiendrash.github.io/ferris-idea/explanation/parity/)（英文）。价格、条款和其他开源 IDE 见
[对比](https://damiendrash.github.io/ferris-idea/explanation/comparison/)（英文），全部来源在 [docs/COMPARISON.md](docs/COMPARISON.md)（英文）中。

<a id="configuration-and-files"></a><a id="faq"></a>
<a id="documentation"></a>

## 文档

- **入门：** [安装](https://damiendrash.github.io/ferris-idea/zh-cn/start/install/)、[最初的十分钟](https://damiendrash.github.io/ferris-idea/start/first-ten-minutes/)（英文）、[更新与卸载](https://damiendrash.github.io/ferris-idea/start/update-and-uninstall/)（英文）
- **数据库：** [连接](https://damiendrash.github.io/ferris-idea/guides/databases/connect/)（英文）、[查询与编辑](https://damiendrash.github.io/ferris-idea/guides/databases/query-and-edit/)（英文）
- **为团队托管：** [安装服务器](https://damiendrash.github.io/ferris-idea/guides/self-hosting/install-the-server/)（英文）
- **查阅：** [快捷键](https://damiendrash.github.io/ferris-idea/reference/keyboard-shortcuts/)、[命令行](https://damiendrash.github.io/ferris-idea/reference/cli/)、[配置文件](https://damiendrash.github.io/ferris-idea/reference/file-formats/)（均为英文）
- **提问：** [常见问题](https://damiendrash.github.io/ferris-idea/zh-cn/faq/)，或[提交 issue](https://github.com/DamienDrash/ferris-idea/issues)。没有聊天群，也不承诺支持。
- **面向开发者：** [ARCHITECTURE.md](ARCHITECTURE.md)、[全部文档](docs/README.md)、[路线图](ROADMAP.md)、[自 1.0 起保持稳定的内容](docs/STABILITY.md)（均为英文）

<a id="the-story"></a><a id="who-decides"></a>
<a id="how-it-is-built"></a>

## 如何构建

规格说明、代码和测试由 AI 智能体编写并审查。项目维护者（个人）决定范围、发布以及任何会削弱安全性的事项。
规则是：每个功能先有规格说明；专有功能只依据规格说明构建。这套做法如何运作、它的局限、历史和实测数字：
[Ferris IDEA 是如何做出来的](docs/HOW_IT_IS_MADE.md)（英文）。

开发在一个私有工作仓库中进行。本仓库接收它的导出内容，不含开发历史。不属于公开 issue 的事项请联系项目维护者
（邮箱地址见[英文 README](README.md#who-decides)）。安全问题报告：[SECURITY.md](SECURITY.md)（英文）。

<a id="build-from-source"></a>
<a id="contributing"></a>

## 参与贡献

欢迎提交 issue、复现步骤、翻译和安全报告。外部代码在你接受[贡献者许可协议](docs/legal/CLA.md)后才会合并。请先阅读
[CONTRIBUTING.md](CONTRIBUTING.md) 和[研究边界](docs/legal/RESEARCH_BOUNDARIES.md)。如何构建程序：
[从源码构建](CONTRIBUTING.md#build-from-source)（英文）。

<a id="support-ferris-idea"></a>

## 支持 Ferris IDEA

Ferris IDEA 对所有人保持开源和免费，**赞助不会在 IDE 中解锁任何东西**。
[GitHub Sponsors](https://github.com/sponsors/DamienDrash) 用于支付代码签名、测试机器，以及编写和审查大部分代码所用的 AI 额度。
点一个 star 或提交一份 bug 报告同样有帮助。

<a id="license"></a>

## 许可证

Ferris IDEA 是开源软件，采用 [Apache License 2.0](LICENSE.md)（SPDX `Apache-2.0`）。简而言之：你可以出于任何目的使用、构建、修改和传递它，
包括商业用途。从你这里获得副本的人必须同时得到许可证和 [NOTICE](NOTICE) 文件，修改过的文件必须注明已被修改。许可证包含每位贡献者授予的专利许可。
许可方见 [LICENSING.md](LICENSING.md)；联系方式：见[英文 README](README.md#license)。本段只是摘要，并非条款：以许可证文本为准。
2026-11-25 之前发布的版本采用 PolyForm Shield License 1.0.0。

在法律允许的范围内，Ferris IDEA 按原样提供，不附带任何担保（许可证第 7 和第 8 节）。请为你用它打开的内容保留备份。

名称和标志不在许可证范围内：[TRADEMARKS.md](TRADEMARKS.md) 说明项目希望它们如何被使用。“Ferris IDEA”不是注册商标。第三方部分保留各自的许可证：
[NOTICE](NOTICE)、[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md)、[LICENSES](docs/legal/THIRD_PARTY_LICENCES.md) 和
[PROVENANCE.md](docs/legal/PROVENANCE.md)。

<a id="independent-project-notice"></a>

## 独立项目声明

Ferris IDEA 是一个独立的研究项目。它与 JetBrains 或 ArtCraft 团队没有隶属关系，也未获其认可或赞助。JetBrains、IntelliJ IDEA 和 DataGrip 是
JetBrains s.r.o. 的商标；ArtCraft 是 ArtCraft Team 的商标。所有其他名称是其各自所有者的商标。

<a id="acknowledgements"></a>

## 致谢

开放部分的键位映射、主题文件和图标来自 IntelliJ Platform 社区版（Apache-2.0），编辑器字体是 JetBrains Mono，配色来自 Nord。完整列表：
[致谢](docs/HOW_IT_IS_MADE.md#acknowledgements)（英文）。
