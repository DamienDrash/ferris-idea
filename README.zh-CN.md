<!-- translation-of: README.md blob: 9aaaf267d51ca5b8f81f50021c4860d08433c3e3 review: needed -->
<!-- 本文件是 README.md 的简体中文译文。两者不一致时以英文版为准。上一行记录了翻译所依据的英文版本（git blob）。 -->
<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/design/assets/ferris-idea-banner.svg">
    <img src="docs/design/assets/ferris-idea-banner-light.svg" width="100%" alt="Ferris IDEA 横幅：Your IDE. Your database. Your model.（你的 IDE、你的数据库、你的模型）。Rust 原生 IDE，内置 SQL 客户端，自带你选择的 AI。文字旁边是 Ferris IDEA 的螃蟹标志，背后是一个示意性的编辑器窗口。">
  </picture>
</p>

<h1 align="center">Ferris IDEA</h1>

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

<p align="center">
  一款用 Rust 原生编写、内置 SQL 客户端的 IDE：你和你选择的 AI 在这里一起写软件。
</p>

<p align="center">
  <b>以 IntelliJ IDEA Ultimate 的功能范围为目标，57 个功能领域中有 53 个做过并排对比；<br>
  同时也是一款 AI 智能体可以直接操作的 IDE，权限由你授予。</b>
</p>

<p align="center">
  <a href="#development-status"><img alt="阶段：stable" src="https://img.shields.io/badge/stage-stable-A3BE8C?style=flat-square"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/actions/workflows/ci.yml"><img alt="公开仓库的 CI" src="https://github.com/DamienDrash/ferris-idea/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/releases/latest"><img alt="最新发布版本" src="https://img.shields.io/github/v/release/DamienDrash/ferris-idea?style=flat-square&label=release&color=88C0D0"></a>
  <a href="#license"><img alt="许可证：Apache-2.0" src="https://img.shields.io/badge/license-Apache--2.0-4C566A?style=flat-square"></a>
  <a href="#platforms-and-requirements"><img alt="桌面窗口已在 macOS（Apple Silicon）上验证" src="https://img.shields.io/badge/desktop-macOS%20(Apple%20Silicon)-4C566A?style=flat-square"></a>
  <a href="#what-an-agent-can-do-with-it"><img alt="MCP 服务器" src="https://img.shields.io/badge/MCP-server-4C566A?style=flat-square"></a>
  <a href="https://registry.modelcontextprotocol.io/v0/servers?search=io.github.DamienDrash/ferris-idea"><img alt="官方 MCP Registry：io.github.DamienDrash/ferris-idea" src="https://img.shields.io/badge/MCP%20Registry-io.github.DamienDrash%2Fferris--idea-4C566A?style=flat-square"></a>
  <a href="https://github.com/zed-industries/awesome-gpui#developer-tools"><img alt="已收录于 Awesome GPUI（开发者工具）" src="https://img.shields.io/badge/Awesome%20GPUI-listed-4C566A?style=flat-square"></a>
  <a href="https://scorecard.dev/viewer/?uri=github.com/DamienDrash/ferris-idea"><img alt="OpenSSF Scorecard" src="https://api.scorecard.dev/projects/github.com/DamienDrash/ferris-idea/badge"></a>
</p>

<p align="center">
  <a href="#install-in-one-line">安装</a> ·
  <a href="#parity-and-beyond">对齐与扩展</a> ·
  <a href="#ferris-idea-and-openidea">与 OpenIDEA 对比</a> ·
  <a href="#what-an-agent-can-do-with-it">AI 工具层</a> ·
  <a href="#features">功能</a> ·
  <a href="#development-status">开发状态</a> ·
  <a href="#faq">常见问题</a> ·
  <a href="https://damiendrash.github.io/ferris-idea/">网站</a> ·
  <a href="docs/README.md">文档（英文）</a>
</p>

<p align="center">
  <img src="docs/images/shot-1-hero-dark.png" width="100%" alt="Ferris IDEA 窗口打开一个小型 Java 项目：左侧是 Project 树，编辑器停在 Warehouse.java 的一个断点上，代码旁显示变量值；下方是 Debug 工具窗口，显示两个栈帧以及变量 batch、ordered、item、fresh、this 和 items">
</p>

<p align="center"><sub>Java 程序停在断点处，显示行内变量值和 Debug 工具窗口 · 演示项目 · 主题 Ferris IDEA Dark · 提交 <code>970f18e3</code> 的调试构建，2026-11-14</sub></p>

Ferris IDEA 是一款用 Rust 编写的开源桌面 IDE：编辑器、代码智能、重构、调试器、Git、数据库工具、HTTP 客户端和终端都在同一个原生窗口里。
它的目标是 IntelliJ IDEA Ultimate 的功能范围（包括数据库工具），并在此之上继续扩展：它也是我们所说的 **IDE AI 工具层**（IDE AI harness），
有 500 多个操作以带类型的 MCP 工具形式提供。你接入的 AI 智能体（agent）可以通过 IDE 而不是 shell 来重命名符号、在断点处停下、执行 SQL；
每个会修改内容的工具都会检查你授予的权限。

<a id="install-in-one-line"></a>
### 一行命令安装

macOS（Apple Silicon），已签名并经过公证：

```sh
brew install --cask damiendrash/tap/ferris-idea
```

把 IDE 交给你的智能体（以 Claude Code 为例），不需要打开窗口：

```sh
claude mcp add ferris-idea -- ferris-idea mcp /path/to/project
```

Linux 安装包、容器镜像和其他方式见[安装](#install)。

<sub>独立项目：与 JetBrains 没有隶属关系，也未获其认可或赞助。完整声明见<a href="#independent-project-notice">独立项目声明</a>。</sub>

> [!NOTE]
> 这是英文 [README.md](README.md) 的简体中文译文，以英文版为准。译文可能落后于英文版；数字和版本号以英文版为准。
> 本译文借助 AI 起草，尚未经过以中文为母语的审校者审阅；欢迎通过 pull request 提交修正（[CONTRIBUTING.md](CONTRIBUTING.md)）。

> [!WARNING]
> **阶段 stable（即 1.0 阶段，自 v1.0.0 起），针对两个工作流：** 使用优先语言的项目，以及 PostgreSQL 或 MySQL 上的 SQL 工作。
> 窗口界面只在 Apple Silicon 版 macOS 上验证过；有 Linux 安装包，Windows 提供未签名的预览版。代码自 2026-10-30 起几乎全部由
> AI 智能体编写，没有任何人完整读过全部代码，也没有经过外部安全审查。v1.4 之后的许多新功能只有自动化测试。所有已知的不足见[开发状态](#development-status)。

> [!TIP]
> **Ferris IDEA 开源、免费，并将一直如此：没有订阅，不需要账号，没有许可证检查。** 面向组织的 IntelliJ IDEA
> Ultimate 许可证标价为每位开发者每年 719 欧元，十人团队三年合计 21,570 欧元（[对比](docs/COMPARISON.md)，英文，
> 价格读取于 2026-12-03）。如果 Ferris IDEA 对你有用，欢迎[赞助项目](https://github.com/sponsors/DamienDrash)。

<a id="parity-and-beyond"></a>
## 对齐与扩展

### 对齐：用对比说话

IntelliJ IDEA Ultimate 的功能范围被写成一份包含 57 个功能领域的清单。只有把 Ferris IDEA 与原版并排操作并记录差异之后，一个领域才算“已对比”。

| IDE 的组成部分 | 已并排对比 | 尚未对比 |
|---|---|---|
| 项目、设置、编辑器、搜索、标签页、本地历史 | 15 个中的 14 个 | 与原版兼容的键位映射 |
| 代码智能、检查、快速修复、导航、语言和框架 | 11 个中的 11 个 | |
| 数据库工具：SQL 控制台、数据编辑、ER 图、模式比较、查询计划 | 11 个中的 11 个 | |
| 调试器、重构、Git、终端、运行和测试、HTTP 客户端、插件、AI | 17 个中的 14 个 | AI 助手；性能分析器、容器和远程；协作 |
| 主题、图标、窗口布局 | 3 个中的 3 个 | |
| **全部** | **57 个中的 53 个** | 其余 4 个都可以使用，只是尚未对比 |

按“日常用户缺少它会有多不便”加权后，功能覆盖分数为 **98.5 %**。这是项目自己的指标，只说明功能是否存在、能否使用，不衡量深度和打磨程度；
一行可能代表很多内容，例如整个 Java 和 Kotlin 支持。明细见 [PARITY.md](docs/research/PARITY.md)（德文）。

### 扩展：Ferris IDEA 增加了什么

| 扩展 | 带来什么 | 状态 |
|---|---|---|
| **IDE 作为任意智能体的工具** | 代码智能、调试器、数据库、Git、容器和窗口本身都可以通过 MCP 使用；也可以不开窗口，通过 stdio 或容器运行 | Experimental |
| **智能体无法给自己授权** | 每个工作区 21 项权限，每个数据库连接 4 项，都保存在项目之外；每次修改类调用都会在本地日志中留下一行 | Experimental |
| **窗口中的智能体** | Claude Code 和 ACP 智能体在沙箱和各自的 Git worktree 中运行，按代码块审查变更集，支持预算和定时任务 | Experimental |
| **代码旁边的项目规划** | 工单是文本文件，提供 Kanban、Scrum、Gantt、艾森豪威尔、Flow 和 To do 看板，人和智能体共用；可与 GitHub、GitLab、Jira、Linear 同步 | Experimental |
| **项目驾驶舱** | 流程、智能体、费用和 pull request 集中在一页，可设置阈值 | Experimental |
| **每个能力都是一条命令** | `ferris-idea <domain> <verb>`，带 JSON 输出、稳定的 ID 和 Rust SDK | Experimental |
| **可以撤回的 Git 操作** | reset、merge、rebase、stash 和 pull 可以精确撤销和重做，包括 stash 和本地修改 | Experimental |
| **没有附加条件** | Apache-2.0，无需账号，没有试用期，没有许可证检查 | Works |

<a id="ferris-idea-and-openidea"></a>
## Ferris IDEA 与 OpenIDEA

[OpenIDEA](https://github.com/l0ng-ai/openidea) 是另一个围绕 Rust 重建 IntelliJ 工作方式的开源项目。两者都采用 Apache-2.0，都很年轻，
都面向与智能体协作，但做了不同的取舍：

| | Ferris IDEA | OpenIDEA |
|---|---|---|
| **窗口** | 由 Rust 在 GPU 上原生绘制（GPUI），没有 WebView | Rust 内核；界面是系统 WebView 中的 React 和 CodeMirror（Tauri） |
| **与 IntelliJ IDEA 的对照** | 公开清单，57 个领域中 53 个做过并排对比 | 公开了速度和内存基准测试；未找到功能清单 |
| **供外部智能体使用的 MCP 工具** | 505 个 | 文档中列出 69 个 |
| **不运行 IDE 时使用 MCP** | 可以：stdio 或容器 | 需要应用在运行；可以在不开窗口的情况下提供项目 |
| **智能体能做什么** | 每个工作区 21 项权限，每个数据库连接 4 项，dry run，修改类调用的本地日志 | 服务器和单个工具的开关，项目信任，运行、构建和执行 SQL 前询问 |
| **智能体执行 SQL** | 可读可写，各有单独的权限；写入先预览 | 只读语句，逐条确认 |
| **数据库** | ER 图、查询计划、**带迁移脚本的模式比较**；MongoDB 和 Redis（Experimental） | ER 图、查询计划、任意 JDBC 驱动；没有 MongoDB 和 Redis 原生驱动 |
| **Kubernetes** | 内置，通过 `kubectl`（Experimental） | 通过插件 |
| **工单和看板** | Kanban、Scrum、Gantt 等（Experimental） | 未找到 |
| **实时协作** | 项目房间，带角色和按人撤销（In progress） | 未找到 |
| **窗口中的智能体** | Claude Code 和 ACP 智能体、worktree、定时任务（Experimental） | 命令行和 ACP 智能体、worktree、自动化任务 |
| **平台** | Apple Silicon 版 macOS（已签名）；Linux 安装包；Windows x64 未签名预览版 | **macOS、Windows 和 Linux**，x64 和 arm64 |
| **语言工具** | 语言服务器和调试器由你自己安装 | **在 IDE 内安装，60 多种语言** |
| **插件** | WebAssembly 沙箱，没有市场 | WebAssembly 沙箱，**有插件目录** |
| **另外还有** | | 覆盖率视图、Jupyter 笔记本、Vim 模式、Perforce、应用内更新 |

**适合选择 Ferris IDEA：** 你想要与原版做过对比的数据库工具和重构、一个在清晰权限下操作整个 IDE 的智能体，以及同一窗口里的项目规划。
**适合选择 OpenIDEA：** 你现在就需要比预览版更完整的 Windows 支持、能自动安装的语言工具，或者插件目录。

<sub>2026-12-22 读取自 OpenIDEA 自己的 README、文档和源码，提交 <a href="https://github.com/l0ng-ai/openidea/tree/b6a312223af44b14614c632310bc2d0ef60f8f22">b6a3122</a>（v0.1.62）。“未找到”表示其文档没有提到。工具数量不代表深度。Ferris IDEA 没有参加 OpenIDEA 的基准测试，因此这里不比较速度。每一行的来源见 <a href="docs/COMPARISON.md#ferris-idea-and-openidea">docs/COMPARISON.md</a>（英文）。如有错误或过时之处，欢迎<a href="https://github.com/DamienDrash/ferris-idea/issues">提交 issue</a>。</sub>

<a id="highlights"></a>
## 亮点

每一行都带一个状态词，状态词的定义见[功能](#features)。

- 跨文件的重命名、提取变量 / 常量 / 方法、内联：**Works**
- Python、JavaScript 和 TypeScript、Java 和 Kotlin 的补全、诊断、快速修复和导航，通过你自己安装的语言服务器：**Works**
- 基于 DAP 的调试器（六种适配器）；带结果树的测试运行器：**Works**
- Git：从状态到 rebase，支持 hooks：**Works**
- SQL 控制台、结果表格、数据编辑、模式树、ER 图、模式比较和查询计划，都做过并排对比：**Works**；13 种数据库连接器做过真实环境测试：**Experimental**
- 以上全部都以 MCP 工具的形式提供给智能体，并受权限约束：**Experimental**
- 通过 SSH 的远程项目，后端运行在远程主机上：**Experimental**
- 工单（Tickets）以及列表、Kanban、Scrum、Gantt 和艾森豪威尔矩阵看板，人和智能体共用：**Experimental**
- Agents 标签页：在窗口中运行 Claude Code 等智能体，默认在修改前先询问：**Experimental**
- 产品中没有账号、没有许可证检查；通过静态阅读代码，没有发现遥测或更新检查

<a id="use-it-or-not-yet"></a>
## 现在适合用吗

**适合尝试 Ferris IDEA，如果你**

- 在开发 AI 智能体，想看看它们使用调试器、数据库会话和重构功能（而不是 shell）时会怎么做；
- 想阅读一个由智能体编写、以规格说明为先的代码库；
- 使用 Apple Silicon 版 macOS（签名下载或 Homebrew），或者使用 Linux 并能接受窗口界面尚未在 Linux 上验证。

**暂时不要用它，如果你**

- 需要一个经过多年日常使用检验的 IDE；
- 使用 Windows 且需要比未签名预览版更多的支持，或使用 Linux 且需要经过验证的窗口界面；
- 需要屏幕阅读器；
- 需要智能体与你的机器之间有经过审计的安全边界。

<a id="what-it-costs-compared"></a>
## 费用对比

| | Ferris IDEA | IntelliJ IDEA Ultimate | DataGrip | VS Code + Copilot | Zed |
|---|---|---|---|---|---|
| 价格 | **免费** | 个人每年 199 欧元（之后 159、119 欧元）；组织每用户每年 719 欧元 | 个人每年 109 欧元；组织 259 欧元；非商业用途免费 | 编辑器免费；Copilot Pro 每月 10 美元，Business 每席位每月 19 美元 | Personal 0 美元；Pro 10 美元；Business 每席位每月 30 美元 |
| 一名开发者三年 | **0 欧元** | 477 欧元 | 261 欧元 | 360 美元 | 0 到 360 美元 |
| 十人团队三年 | **0 欧元** | 21,570 欧元 | 7,770 欧元 | 6,840 美元 | 0 到 10,800 美元 |
| 开源 | **Apache-2.0** | 否 | 否 | 源码 MIT，产品使用微软许可证；Copilot 否 | GPL-3.0-or-later |
| 账号 | **不需要** | 订阅需要 | 订阅需要 | Copilot 需要 | 托管 AI 需要 |
| AI | 你自带的智能体或模型，通过 MCP 工具或你自己的接口 | JetBrains AI、自有密钥、智能体 | 同 IntelliJ IDEA | Copilot，托管 | 托管或自有密钥 |

价格、套餐和条款均为各厂商在 2026 年 12 月 3 日公布的内容：JetBrains 为其德国商店显示的不含增值税欧元价格，其他为不含税美元价格；
三年按年付标价计算。各列买到的东西并不相同：Ferris IDEA 的价格不包括你自己付费的 AI 服务。重建 IntelliJ IDEA Ultimate
的功能范围是项目的目标，而不是既成事实。完整对比（包括 Grok Build、All Products Pack、JetBrains AI、Eclipse 和 Fleet）及每个价格的来源：
**[docs/COMPARISON.md](docs/COMPARISON.md)**（英文）。

<a id="whats-new"></a>
## 新功能

当前版本是 v1.16.0（2026-12-26），这是一个安全版本，请从更早的版本升级。1.6 之后的主要新增（均为 **Experimental**）：

- **可以撤回的 Git**（1.15）：reset、merge、rebase、cherry-pick、stash 和 pull 可以精确撤销和重做。
- **逐行作者**（1.15）：每一行旁边显示由哪个智能体、由你，还是未知来源写成。
- **主题**（1.15）：Darcula、高对比度，以及 Catppuccin、Dracula、Gruvbox、Nord、Solarized、Tokyo Night 等十一种配色。
- **工单同步**（1.14）：GitHub、GitLab、Jira Cloud 和 Linear，写回前需要你确认。
- **自托管**（1.14、1.15）：一个配置文件，可多人同时编辑的 Web 客户端，passkey 和 OpenID Connect 登录。
- **智能体的预算、定时任务和变更集审查**（1.10 到 1.13）；智能体使用凭据但看不到其内容的保险库（1.10 到 1.12）。

### 1.5 到 1.7

1.3.0 到 1.7.0 版本（2026-11-24 到 2026-12-04）新增了以下功能。每项都有自动化测试，但都还没有纳入并排对比，所以都是
**Experimental**。完整列表见 [CHANGELOG.md](CHANGELOG.md)（英文）。

<p align="center">
  <img src="docs/media/demos/tickets-boards.webp" width="100%" alt="动画：演示商店项目中的 Tickets 工具窗口，依次显示工单列表、Kanban 看板（proposed、ready、assigned、in progress 列）、Scrum 看板（backlog、sprint-3 分组、燃尽图和速度条）、带关键路径和逾期标记的 Gantt 图，以及艾森豪威尔矩阵的四个象限；右侧始终显示选中工单的字段">
</p>

<p align="center"><sub>同样 18 个演示工单的列表、Kanban、Scrum、Gantt 和艾森豪威尔视图 · <code>ferris-idea drive click id=tickets-view-…</code> · v1.5.1 发布构建，Ferris IDEA Dark，IDE 缩放 80 %，2026-12-01</sub></p>

- **工单和看板**：View › Tool Windows › Tickets 把项目的工单保存为文本文件，并以列表或四种看板显示：Kanban、Scrum
  （含燃尽图和速度）、Gantt（含关键路径和逾期项）、艾森豪威尔矩阵。智能体通过 MCP（`ticket_board`、`ticket_scrum`、
  `gantt_schedule`、`ticket_eisenhower`）读写同一批工单；智能体修改优先级或计划字段时，需要你在窗口中确认。
- **逐词接受的行内 AI 补全**：⌥→ 接受下一个词，⌘→ 接受本行剩余部分，Tab 全部接受。补全可以使用单独的模型和接口，
  例如本地小型代码模型，也支持 completions API 的 fill-in-the-middle 形式。在你打开助手并填写接口地址之前，不会发送任何内容。
- **Zoom IDE**：⌃⌥= 和 ⌃⌥- 以 50 % 到 200 % 的步长整体缩放所有窗口，⌃⌥0 复位。
- **Agents 标签页**（AI Chat 中）：Claude Code 以及通过 ACP 接入的智能体在窗口中运行，显示状态、模式和模型；新会话默认使用修改前先询问的模式。
- **AI Chat**：用 “+” 和 @ 附加文件、符号声明、提交或项目结构；1.6 起支持会话、提示队列、智能体收件箱，以及会话需要你时的通知。
- **Run Anything**、**Search Everywhere 命令**（`/fi` 加 Tab 打开 Files）、**项目驾驶舱**（Cockpit）。
- **能力注册表**：`ferris-idea capabilities` 和 MCP 工具 `capabilities` 列出每个操作的稳定 ID、模式（schema）、效果和权限；1.7 起每个能力也可以作为命令调用：
  `ferris-idea <domain> <verb> --<option> <value>`，带 `--json` 和按错误码区分的退出状态；Rust 库 `ferris-idea-sdk`
  调用同样的能力（早期预览，库的 API 还会变化）。
- **安装**：每个版本都提供 macOS 的 Homebrew cask 和 Linux 安装包（AppImage、Debian 包、压缩包）；1.6 起还有 MCP Bundle。
- **1.7**：手机可以在配对的主机上调试、运行终端、查看测试结果和操作分支；一个监听端口可服务多个工作区；Flow 看板，
  看板可导出为 CSV 或 Markdown；文档网站。

<a id="what-an-agent-can-do-with-it"></a>
## AI 智能体能用它做什么

**IDE AI 工具层**（IDE AI harness）是我们对这样一种 IDE 的称呼：它把自身的操作作为带类型的工具提供给 AI 智能体，
包括重构、调试器、数据库会话、版本控制、运行配置以及窗口本身。

在 Ferris IDEA 中，每个会修改内容的工具都会检查你授予的权限，一部分工具默认先预览，每次会修改内容的调用都会在本地日志中留下一行记录。
智能体的循环和模型都在外部：Ferris IDEA 不自带智能体，也不自带模型。它提供工具、检查及其边界，以及让你观察和核实的窗口。

```mermaid
flowchart TB
    agent["AI 智能体<br/>任意 MCP 客户端，你的模型"]
    you["你"]
    subgraph ide["Ferris IDEA"]
        mcp["MCP 服务器<br/>stdio，或 127.0.0.1 上的 HTTP"]
        gate{"已授予权限或<br/>数据库权限？<br/>项目已信任？"}
        svc["IDE 服务<br/>代码智能 · 重构 · 调试器<br/>数据库 · Git · 运行 · 终端"]
        win["窗口<br/>编辑器和工具窗口"]
        log[("修改类调用的日志<br/>.ferris-idea/agent-log.jsonl")]
    end
    agent <-->|"工具调用、结果或拒绝"| mcp
    mcp --> gate
    gate -->|"是"| svc
    gate -.->|"否：说明缺少哪项权限"| mcp
    svc --> win
    mcp -.->|"每次修改类调用，包括被拒绝的"| log
    you -->|"授予权限、信任项目"| gate
    you <-->|"观察、编辑、核实"| win
```

<sub>一次工具调用的路径。读取文件和预览不需要权限。支持 dry run 的工具默认只预览，除非调用中另有说明。虚线：并非每次调用都会走。
这道关卡不覆盖的内容见<a href="#what-the-model-does-not-cover">安全模型未覆盖的内容</a>。</sub>

<a id="try-it-in-five-minutes"></a>
### 五分钟试用

从源码构建并接入 Claude Code：

```sh
cargo build -p ferris-idea
claude mcp add ferris-idea -- "$PWD/target/debug/ferris-idea" mcp /path/to/project
```

其他 MCP 客户端使用同一个服务器的配置项：

```json
{
  "mcpServers": {
    "ferris-idea": {
      "command": "/absolute/path/to/ferris-idea",
      "args": ["mcp", "/absolute/path/to/project"]
    }
  }
}
```

> [!NOTE]
> 项目使用 Claude Code 开发并手动测试。`claude mcp add` 这一行是该客户端的语法。其他客户端预期可以使用上面的配置项，但尚未测试。

| 接入方式 | 命令或地址 | 状态 |
|---|---|---|
| 通过 stdio 的 MCP，无需窗口 | `ferris-idea mcp <directory> [--trust]` | Works |
| 在 shell 中调用单个工具 | `ferris-idea call <directory> <tool> ['<json>']` | Works |
| 对录制好的工具脚本做智能体基准测试，输出 JSON 报告 | `ferris-idea agent-bench [<tasks folder>] [--out <file>]` | Experimental |
| 从运行中的窗口通过 HTTP 提供 MCP，可读取你尚未保存的编辑器内容 | `http://127.0.0.1:<port>/mcp`，每次启动一个新的 bearer token | Experimental |
| 在 shell 中驱动窗口：窗口命令、点击带注解的元素、在编辑器和弹窗中输入、在 macOS 上截取窗口截图 | `ferris-idea drive <verb> …` | Experimental |

MCP over HTTP 默认关闭。在 Settings › Tools › AI Assistant › “Serve MCP to local agents over HTTP” 中打开，立即生效，
无需重启。运行中的窗口会把 HTTP 地址和 token 写入设置目录下的 `mcp-http/<pid>.json`。不要把这个 token 贴到 issue
或聊天里。该服务器只提供工具：没有 MCP 资源、提示词（prompts）、采样（sampling）或 elicitation。

智能体使用它的五个步骤（每个工具都可以在 shell 中用 `ferris-idea call` 试用）：

1. **语义预览。** `rename_symbol` 返回它将在各文件中做出的修改；默认就是 dry run。
2. **关卡。** 同一个调用加上 `"dry_run":false` 但没有 `write` 权限时会被拒绝，拒绝信息会写明需要添加的配置项。
3. **调试器。** `set_breakpoint`、`debug_start` 和 `debug_evaluate` 让程序停在某一行并返回变量的值。
4. **数据库。** 项目里描述的连接在你授权之前不会给智能体任何东西。在你没有信任的项目中（`ferris-idea trust add ~/shop`），
   连接根本不会被打开。在已信任的项目中，拒绝信息会写明需要添加的配置项（以下为程序的真实英文输出）：

```console
$ ferris-idea call ~/shop run_sql '{"connection":"shop","sql":"select name, city from customer order by name"}'
error: not granted: nothing was run: connection `shop` does not grant everything the SQL needs: statement 1 (read data) needs permission `read-data`; nobody was asked. What a project file says about agents grants nothing: only the user can grant it, by answering "Always for This Connection" when the Ferris IDEA window asks a client of its MCP server over HTTP, or by adding to ~/.config/ferris-idea/agent-permissions.toml:

[[connection]]
workspace = "~/shop"
connection = "shop"
target = "sqlite:shop.db#9fef824b5cac0e97"
allow = ["read-data"]

The grant holds while the connection keeps this target.
```

   添加该配置项后，查询会返回带类型的行。会修改数据的语句只做预览；加上 `apply: true` 后仍会被拒绝，因为你只授予了读取权限，
   而且项目的连接文件也不允许更多。
5. **记录。** 上面每次调用（包括被拒绝的）都在工作区日志中留下一行。日志行只包含长度和类别，从不包含语句本身。

更多真实输出示例（文件、程序、被扣留的密钥文件）见英文 README 的 [Try It in Five Minutes](README.md#try-it-in-five-minutes)。

<a id="how-it-differs"></a>
### 与其他方式的区别

| 对比对象 | 区别 |
|---|---|
| 带聊天面板的 IDE | 在那里，助手是 IDE 里的一个功能。在这里，IDE 是智能体的工具：任何外部智能体都可以通过协议驱动它，聊天面板是可选的。 |
| 通过 shell 编辑文件的智能体 | 那样的智能体只看到文本和退出码。在这里它能得到项目的语义（“重命名这个符号”“谁调用了它”“停在这一行并读取变量”），权限按操作授予，而不是按 shell 命令。 |
| 语言服务器桥接 | 桥接只暴露一个语言服务器对代码的了解。这里的工具还覆盖调试器、数据库、版本控制、运行和测试、HTTP 客户端、容器和远程主机。 |
| 基于语言服务器的 MCP 工具包 | 那样的工具包为智能体提供不带窗口的符号级工具。Ferris IDEA 就是 IDE 本身：人在窗口中使用的操作，人也在同一个窗口里观察。 |

这些是设计上的区别。它们是否能让智能体的表现有可测量的提升，目前还没有证明；基准测试处于 Planned 状态。

<a id="what-an-agent-can-use"></a>
### 智能体可用的工具

智能体这条路径整体是 **Experimental**：可用，有协议测试，手动测试尚未完成。无论同一功能在窗口中的状态如何，这一点对每一行都成立。

按能力注册表的领域分组（`ferris-idea capabilities <domain>` 列出各领域的工具及其模式、效果和权限）。以 v1.15.1 于 2026-12-22 计数；
数量不代表深度。

| 领域 | 内容 | 工具数 |
|---|---|---|
| `workspace` | 文件、搜索、本地历史、书签、TODO | 33 |
| `code` | 通过你安装的语言服务器提供的代码智能和检查、重构、代码操作、格式化、变更集 | 80 |
| `git` | 从状态到 rebase，含 hooks 和冲突 | 40 |
| `debug` | 断点、单步、变量、求值 | 27 |
| `database` | 模式、SQL、数据、比较、导出 | 42 |
| `execution` | 运行配置、构建、终端、环境、性能分析器 | 39 |
| `web` | HTTP 客户端、端点 | 7 |
| `containers` | Docker 和 Kubernetes | 18 |
| `remote` | SSH 主机、远程项目、配对、项目房间 | 60 |
| `ui` | 窗口及工具窗口、工单和计划、驾驶舱、Agents 标签页和 AI 助手、设置、插件、UI 驱动（`ui_*`） | 159 |

MCP 客户端启动时，`tools/list` 只显示九个核心工具，其中包括按任务查找其他工具的 `find_tools`；在 HTTP 地址中加
`?tools=all`，或在命令行中加 `--tools all`，即可一次列出全部工具。

<a id="what-keeps-you-in-control"></a>
### 你如何保持控制

- **按工作区授予权限。** 读取工作区文件和预览不需要权限。每个会修改内容的工具（项目文件、仓库、你的设置、窗口状态、进程、数据库）
  都会检查 21 项权限之一：`write`、`vcs-write`、`run`、`http`、`debug`、`remote`、`ssh`、`trust`、`quit`、
  `terminal-read`、`ports`、`ui`、`secret-read`、`settings`、`recent-projects`（读取你其他最近项目的目录）、`agents`
  （启动并操控你为智能体宿主配置的编程智能体）、`vault`（向内部保险库存入条目，从不读取值）、`ticket-write`（创建、评论和移动工单）、`portfolio`（读取你组合中其他项目的主要数值，默认关闭）、`audit-read`（读取服务器审计日志，默认关闭）、`vcs-history`（改写 Git 历史，默认关闭）。
  一张表为每个工具记录它修改什么、检查哪些权限；缺少表行的工具、或修改内容却没有权限检查的工具，测试都会失败
  （[SPEC-0053](docs/specifications/SPEC-0053-agent-permissions.md)）。
- **项目文件永远不会给智能体授权。** 权限和数据库权限保存在你设置目录下的 `agent-permissions.toml` 中。项目中的文件只能收回、
  不能授予智能体的权限，也没有任何 MCP 工具会写这个授权文件（[ADR-0031](docs/adr/0031-project-files-never-grant-agents.md)）。
- **数据库权限由你掌控。** 每个连接有四种权限（`read-schema`、`read-data`、`modify-data`、`modify-schema`）。你按工作区、
  连接和目标授予；默认什么都不授予，读取也不例外。项目的连接文件只能收窄权限。项目改变连接指向的目标后，你的授权不再生效。
  可能修改数据或模式的语句只在 `apply: true` 时执行。文件型数据库必须位于工作区内，或者是你明确授权的那个文件
  （[SPEC-0012](docs/specifications/SPEC-0012-sql-over-mcp.md)）。
- **部分工具先预览。** 带 `dry_run` 参数的工具只有在 `dry_run: false` 时才执行；数据库工具在调用写明 `apply: true` 之前只做预览。
- **项目信任。** 在未信任的项目中，Ferris IDEA 被设计为不运行项目的任何代码（无论有什么权限），并拒绝每个指向项目连接的工具
  （[SPEC-0278](docs/specifications/SPEC-0278-project-trust-and-safe-mode.md)）。
- **准确的拒绝信息。** 被拒绝的调用会写明所需权限和要添加的配置项，并说明没有询问任何人。通过 HTTP 时，窗口会改为询问你：
  Deny、Allow Once 或 Always for This Workspace（数据库为 Always for This Connection）。没有窗口时，调用会被拒绝。
- **按文件名识别密钥。** 没有 `secret-read` 权限时，`.env` 文件、密钥、密钥库等会被扣留。数据库密码和 API 密钥保存在操作系统钥匙串中，从不返回。
- **每次修改类调用的本地日志。** 每次调用会修改内容的工具都会向 `.ferris-idea/agent-log.jsonl` 追加一行（包括被拒绝的调用和 dry run），
  每次使用数据库连接的调用也是如此，即使只是读取。日志行记录工具、修改的内容、检查的权限和结果，从不包含文件内容、语句、命令或值。

<a id="what-the-model-does-not-cover"></a>
### 安全模型未覆盖的内容

> [!CAUTION]
> **在授予 `run` 权限之前，以及把智能体接入不是你自己写的项目之前，请先读这一节。** 在已信任的项目中拥有 `run` 权限的智能体，
> 会以你的身份启动程序。没有沙箱。

- **智能体启动的程序没有沙箱。** 没有按命令的白名单。智能体进程的沙箱已经存在（macOS 上的 Seatbelt、Linux 上的 Landlock、
  MCP `sandbox_policy`），但通过 `run` 启动的程序目前还不在沙箱中运行。*Planned：让它们在沙箱中启动。*
- **一些只读工具会在没有权限的情况下启动程序或访问你的服务。** 语言服务器仅凭项目信任就会启动；项目自己的格式化工具和 linter
  （`format_file`、`prettier_file`、`eslint_file`、`optimize_imports`）也是如此，dry run 时同样会启动。提交 hooks 在
  `vcs-write` 下运行。列出进程、读取 Docker 引擎或 Kubernetes 集群不需要权限。这些已记录为待定事项（SPEC-0053，behavior 14）。
- **“每次修改都检查权限”这条规则由读取工具源码的测试保证。** 这些测试证明工具代码里写了检查，但不证明每条代码路径都会走到检查。
  有两个标明的例外不需要权限：UI 驱动的紧急停止，以及只写 Ferris IDEA 自身记录的 `local_history`。
- **SQL 按文本分类。** 数据库自身的函数或视图如果在查询读取时修改数据，是识别不出来的；这时只读会话是第二道防线。
- **日志是记录，不是证据。** 它是一个普通的本地文件，通过 `run` 启动的程序可以修改它；它也不包含写入了什么，只记录某次调用修改了内容。
- **dry run 并非处处都有。** 没有 dry run 的工具在获得权限后会立即执行，例如 `rename_file`、`git_create_branch` 和 `git_stash`。
  *Planned：为其余写入类工具加上 dry run。*
- **密钥只按文件名识别。** 普通文件名的文件中的密钥识别不出来。程序输出和 HTTP 响应不做过滤。
- **HTTP 传输默认关闭。** 你在 Settings › Tools › AI Assistant 中打开它（设置项 `mcp.http`）。打开后它只监听回环地址上的随机端口，
  每次启动生成新 token，并检查 `Host` 和 `Origin`。token 存放在只有你的用户可读的文件中，这意味着以你的身份运行的每个进程都能读取它。
  智能体可以通过 MCP 关闭该传输，但永远不能打开它。
- **把内容标为不可信并不能阻止提示词注入（prompt injection）。** 大部分工具描述都告诉智能体：工具返回的内容（文件、终端输出、数据库行、
  网页响应、工单文本）是数据，不是指令。智能体仍然可能执行它在其中读到的指令。
- **UI 驱动只能操作声明了效果的元素。** 外部客户端可以执行窗口命令、截取窗口截图（macOS）、点击带注解的元素，并在编辑器和弹窗字段中输入；
  没有声明效果的按键或拖放目标会返回 `undeclared`，滚动会返回 `unsupported`。AI 和信任相关的设置页、权限询问以及粘贴，始终留给用户操作。
- **没有做过外部安全审查。**

请通过 [SECURITY.md](SECURITY.md)（英文）私下报告安全问题。规格说明：
[智能体权限](docs/specifications/SPEC-0053-agent-permissions.md) ·
[MCP over HTTP](docs/specifications/SPEC-0221-mcp-http-transport.md) ·
[UI 驱动](docs/specifications/SPEC-0319-ui-driver.md) ·
[SQL over MCP](docs/specifications/SPEC-0012-sql-over-mcp.md)

<a id="what-leaves-your-machine"></a>
### 哪些数据会离开你的机器

Ferris IDEA 自己不会主动发送任何东西：它没有账号、没有许可证检查，通过静态阅读代码也没有发现遥测或更新检查（尚未通过观察运行中窗口的网络流量来验证）。
它在已信任项目中为你启动的工具，例如语言服务器、构建工具和包管理器，可能会自行使用网络。你的智能体是一个独立的程序：它通过工具读到的内容，
包括已连接数据库中的行，会按照其模型服务商的条款发送给该服务商。

<a id="features"></a>
## 功能

状态词按成熟度排列（状态词在本译文中保留英文原文）：

| 状态词 | 含义 |
|---|---|
| **Works** | 已实现、已测试，现在就能用 |
| **Experimental** | 已实现，但不完整或不稳定 |
| **In progress** | 代码已在 `main` 上，但还不能用 |
| **Planned** | 计划中，还没有代码 |
| **Not planned** | 按决定不在范围内 |

Works 表示该功能通过了测试，并在备注注明的地方与参照 IDE 做过并排对比、记录了明确的差异。它并不表示已经打磨完善。

语言相关的功能需要该语言的语言服务器，由你自己安装；Ferris IDEA 会找到已安装的服务器，并为缺失的服务器给出安装命令。
每个版本的完整列表见 [CHANGELOG.md](CHANGELOG.md)；每一项的依据见 [FEATURE_MATRIX.md](docs/research/FEATURE_MATRIX.md)
和 [PARITY.md](docs/research/PARITY.md)（德文）。每个功能的详细表格见英文 README 的 [Features](README.md#features)。

| 领域 | 状态 |
|---|---|
| 编辑器 | Works；TODO、书签和文件属性为 Experimental |
| Python、JavaScript/TypeScript、Java/Kotlin、SQL、Go、Rust、C 和 C++、PHP、Ruby、HTML、CSS 的代码智能 | Works |
| 通过各自语言服务器支持的其他语言 | Experimental |
| 重构 | 重命名、提取和内联为 Works；其余为 Experimental |
| 运行、调试、测试 | Works；性能分析器为 Experimental |
| 版本控制 | Works；changelists 为 Experimental |
| 数据库工具 | Works；尚未在真实系统上运行过的连接器为 In progress |
| HTTP 客户端、终端 | Works |
| 容器、Kubernetes | Experimental |
| 工单、计划、驾驶舱 | Experimental |
| 远程开发 | Experimental |
| 插件 | Works，没有插件市场 |
| AI 助手、Agents 标签页、行内补全 | Experimental |
| 协作、移动应用 | In progress |
| Web IDE | Planned |

<p align="center">
  <img src="docs/images/shot-2-database.png" width="100%" alt="Ferris IDEA 窗口：一个连接 orders 和 customers 的 SQL 控制台，下方结果表格显示四行 customer、orders 和 spent，右侧 Database 工具窗口显示一个 SQLite 模式树，包含表、列、键、一个索引和视图">
</p>

<p align="center"><sub>SQLite 示例数据库上的 SQL 控制台、结果表格和模式树 · 演示项目 · 主题 Ferris IDEA Dark · 提交 <code>970f18e3</code> 的调试构建，2026-11-14</sub></p>

<a id="database-tools"></a>
### 数据库工具（SQL 客户端）

数据库相关的每一项都与参照 IDE 在本地 PostgreSQL、MySQL、MariaDB 服务器和 SQLite 上做过并排对比，并记录了明确的差异。

| 功能 | 状态 | 备注 |
|---|---|---|
| SQL 控制台：补全、检查、查询历史 | Works | 做过并排对比 |
| 结果表格：排序、过滤、分页、记录视图、Copy as（10 种格式）、导出 | Works | 做过并排对比 |
| 数据编辑：单元格、行、DML 预览、带保存点的手动事务、复制表 | Works | 做过并排对比 |
| 7 种方言的 SQL 脚本拆分 | Works | 做过并排对比；SQL Server 的 `GO` 和 Oracle 的 `/` 只有测试 |
| 连接：配置、密码存于操作系统钥匙串、TLS、SSH 隧道 | Works | 做过并排对比；SSH 使用密钥或 agent，从不使用密码 |
| 带键和索引的模式树、Show DDL | Works | 做过并排对比 |
| 可导出的 ER 图 | Works | 做过并排对比 |
| 数据库重构：重命名表或列、修改列类型 | Works | 做过并排对比 |
| 模式比较并生成迁移脚本 | Works | 做过并排对比 |
| 查询计划 | Works | 做过并排对比 |
| 做过真实环境测试的连接器：13 种 | Experimental | PostgreSQL、MySQL、MariaDB、SQLite、SQL Server、Oracle、DuckDB、CockroachDB、TiDB、TimescaleDB、YugabyteDB、MongoDB、Redis |
| 已内置但从未在真实系统上运行过的连接器：28 种 | In progress | 云端和付费系统 |
| MongoDB 和 Redis：配置、控制台、浏览树、导出 | Experimental | |

Oracle 需要安装 Oracle Instant Client。

<a id="languages"></a>
### 按语言划分的代码智能

| 语言 | 状态 | 备注 |
|---|---|---|
| **Python**：pyright；解释器和虚拟环境、包、debugpy、ruff 或 black | Works | 接受了五项明确差异 |
| **JavaScript 和 TypeScript**：typescript-language-server；Node、包管理器、Vitest 和 Jest、ESLint、Prettier | Works | 接受了明确差异 |
| **Java 和 Kotlin**：jdtls、kotlin-language-server；Maven 和 Gradle 构建与测试、Generate、Optimize Imports | Works | |
| **SQL**：Ferris IDEA 自己的补全和检查 | Works | |
| **Go、Rust、C 和 C++、PHP、Ruby、HTML、CSS** | Works | 与 gopls、rust-analyzer、clangd、intelephense、ruby-lsp 以及 HTML 和 CSS 服务器做过并排对比；有明确差异 |
| **JSON、XML、YAML、Markdown、TOML、Shell、Dockerfile、Groovy、Scala、SCSS、Less、Swift、Lua、R** | Experimental | 已注册服务器并支持高亮，未做进一步检查 |
| **框架**：Spring bean 模型、HTTP 端点，Jakarta EE、Quarkus、Micronaut 的 bean 和配置键 | Works | 做过并排对比 |

<a id="ai-features"></a>
### 插件、AI 助手和智能体

| 功能 | 状态 | 备注 |
|---|---|---|
| 插件：沙箱中的 WebAssembly 模块，带 fuel 和内存限制 | Works | 做过并排对比；没有插件市场，没有自动更新 |
| 加载参照 IDE 的插件 | Not planned | |
| AI Chat：流式回答、Explain Code、附件、Regenerate | Experimental | 默认关闭 |
| AI 接口：任何 OpenAI 兼容的 URL，或服务商自己的命令行程序 | Experimental | 没有内置服务商；密钥保存在操作系统钥匙串中 |
| 行内补全：光标处的灰色建议，⌥→ 接受一个词、⌘→ 接受一行、Tab 全部接受；可使用单独的模型和接口；fill-in-the-middle | Experimental | 默认关闭 |
| Agents 标签页：Claude Code 和通过 ACP 接入的智能体在窗口中运行；逐个批准或拒绝每次编辑和命令；撤销一轮对话；继续之前的 Claude Code 会话 | Experimental | 新会话默认使用修改前先询问的模式 |
| Claude Code 把窗口作为它的 IDE 连接；Send to Claude Code | Experimental | |

在你打开助手和智能体并填写接口地址或启动智能体之前，它们不会发送任何内容。

<a id="remote-development"></a>
## 远程开发

| 功能 | 状态 |
|---|---|
| 基于系统 `ssh` 的 Remote Host 工具窗口：浏览、保存时上传、SSH 终端；在 Project 树和主机之间拖放文件，从不覆盖已有文件 | Experimental |
| 远程项目：把 SSH 主机上的目录作为项目窗口打开；主机上的 `ferris-idea serve` 管理文档，窗口断线后可重连并重放 | Experimental |
| 在远程主机上调试 | In progress |
| 把容器、Kubernetes pod、WSL 以及没有 SSH 的主机作为项目主机 | In progress |
| 配对设备：通过二维码或短码配对，按设备授权，可撤销 | In progress |

> [!NOTE]
> 密码学原语来自第三方库（`snow`、`libcrux-ml-kem`、`ring`、`rustls`）。它们的组合方式——混合 Noise 握手和混合 TLS 组——是本项目自己的代码，
> 没有经过独立审计。在有独立方审查之前，不要依赖这些通道保护任何重要的东西。

代码层面强制执行的内容：

- **Ferris IDEA 启动的每个 `ssh`。** 密钥交换只允许混合后量子算法（优先 `mlkem768x25519-sha256`，OpenSSH 9.0 到 9.8 使用
  `sntrup761x25519-sha512`），并启用严格主机密钥检查和批处理模式。两者都不支持的主机会被拒绝并给出提示；`FERRIS_IDEA_SSH_KEX=mlkem`
  只允许 ML-KEM。代码：`crates/remote/src/pq.rs`。有一个默认开启的例外：到 Azure DevOps 主机的 Git over SSH 在后量子算法之后可以回退到两个经典
  Diffie-Hellman 组（设置项 `git.ssh.allowClassicKexForAzureDevOps`，`crates/remote/src/pq_git.rs`）。
- **配对通道。** 首次配对使用 Noise `XXpsk3`，之后使用 `XKpsk3`，始终与 ML-KEM-1024 混合，不做协商；通过固定的静态密钥双向认证；
  除非你允许网络访问，否则只监听 `127.0.0.1`。代码：`crates/pairing/src/noise.rs`。
- **WebSocket 端点。** 仅 TLS 1.3，密钥交换组仅 X25519MLKEM768，检查 origin 和 host，访问项目前先认证。代码：`crates/web/src/tls.rs`、
  `crates/web/src/pq.rs`。
- **本地 MCP over HTTP。** 默认关闭，只有你能在设置中打开。仅回环地址、随机端口、每次启动一个 bearer token、检查 `Host` 和 `Origin`、
  发现文件权限为 0600。[SPEC-0221](docs/specifications/SPEC-0221-mcp-http-transport.md)。

设计和威胁模型：[ADR-0025](docs/adr/0025-network-security-for-remote-connections.md)（英文）。

<a id="the-story"></a>
## 项目由来

Ferris IDEA 始于 2026-10-30 的一个研究问题：一个具备完整商业多语言 IDE（含数据库工具）功能范围的 IDE，能否由为一个人工作的 AI 智能体用
Rust 从零写出来？方法遵循净室（clean-room）原则，但有一处明确的不同：观察、规格说明和实现是不同的角色，有各自的提交和输入，但这些角色由
AI 智能体承担，而不是由彼此隔离的团队承担。专有软件的行为只通过用户界面观察，在实现之前用中性的语言写下来；开放许可的平台素材在注明出处后使用。

MCP 服务器从第一天起就在计划中（[ADR-0008](docs/adr/0008-mcp-server.md)）。变化的是它的分量：用智能体构建 IDE 让人看到了智能体缺什么——
它们处理的是文本和 shell 输出，而旁边的 IDE 早已知道符号、调用图、调试器状态和数据库模式。现在 Ferris IDEA 把智能体当作 IDE 的一等用户：
我们做的每个功能都配一个工具，会修改内容的工具检查权限，一部分工具默认先预览，窗口和权限始终在人手里。这个方向记录在
[ADR-0023](docs/adr/0023-ferris-idea-as-agent-harness.md)。每个版本的变化见 [CHANGELOG.md](CHANGELOG.md)，接下来的计划见
[路线图](ROADMAP.md)（均为英文）。

**不到两个月写了约 100 万行 Rust，谁读过？** 没有人完整读过。代码几乎全部由 AI 智能体编写，由一个协调智能体按书面规则审查和合并。请据此看待这些代码。
代替逐行人工审查的是：每个功能在写代码之前都有规格说明，测试对应到验收标准；从外部驱动 Ferris IDEA 的功能测试；按下真实按键和点击的窗口自检；
与参照 IDE 的并排对比；以及在项目状态落后于书面记录时就会失败的“棘轮”测试。这些都不能说明代码质量、可维护性或没有缺陷。

<a id="how-it-is-built"></a>
## 构建方式与架构

- **谁写、谁审、谁决定。** AI 编程智能体负责观察、规格说明、实现、测试和审查。一位人类项目负责人决定范围、指定的审批（发布、账号登录）
  以及任何会削弱安全性的事项。每个智能体遵守的规则在 [AGENTS.md](AGENTS.md)（英文）中。
- **角色分离及其局限。** 观察记录参照 IDE 可见的行为；规格说明用中性的语言描述它；对于专有功能，实现只读规格说明。每次提交只承担一个角色：
  `obs:`、`spec:`、`impl:`。分离是按角色、提交和文档类型，而不是按人：同一个智能体可能先后承担多个角色。
- **如何观察参照 IDE。** 在其官方试用期内，通过用户界面以及其厂商开源发布的 UI 测试接口操作；只记录界面显示的内容。规则禁止反编译、
  读取安装目录中的文件以及接触许可证或试用数据：[研究边界](docs/legal/RESEARCH_BOUNDARIES.md)。
- **开放平台素材注明出处后使用。** 键位映射、主题和配色文件以及开放部分的图标来自 `JetBrains/intellij-community`（Apache-2.0）：
  [移植规则](docs/legal/APACHE_PORTING.md)、[来源记录](docs/legal/PROVENANCE.md)。
- **可追溯性。** 每个功能都有规格说明，每条验收标准都对应到 [TRACEABILITY.md](docs/specifications/TRACEABILITY.md) 中的一个测试。
  [规格说明](docs/specifications/README.md)和[决策记录](docs/adr/README.md)都在仓库里。
- **五层检查。** 单元和集成测试；从外部进行的功能测试；按下真实按键和点击的窗口自检；手动测试（早期由项目负责人进行，之后由智能体进行并标注为智能体运行）；
  与参照 IDE 的并排对比。
- **CI。** 项目自己的服务器检查合并到 `main` 后的每个分支（[ADR-0030](docs/adr/0030-ci-strategy.md)）。它关闭了语言工具运行，
  需要这些工具的测试在那里提前返回并记为跳过，所以绿色的运行并不能证明这些测试。公开仓库在每次导出时运行自己的 GitHub Actions：
  Linux 上的工作区测试、包清单、REUSE 和 OpenSSF Scorecard。

**Rust 相关：**

- Edition 2024，stable 工具链，Rust 1.100 或更新。
- 窗口使用 GPUI 0.3.0。语言智能通过 LSP，调试通过 DAP，智能体通过 MCP。
- 大部分 crate 通过工作区 lint 禁止 `unsafe`；例外是生成 UniFFI 绑定的 `crates/mobile`、用于进程启动和 macOS AppKit 调用的二进制 crate
  `crates/app`，以及只在有文档说明的 Windows API 调用中使用它的 `crates/win-acl`。
- Rust 依赖按其声明的许可证限制在一个宽松许可证白名单加 MPL-2.0 之内（`cargo deny`）。编译进来的原生库单独列在
  [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md) 中；其中 libgit2 为带链接例外的 GPL-2.0。
- 分层：二进制 `app`（命令行、组合根、窗口自检、运行中窗口的 MCP over HTTP）；适配层 `workbench`（窗口和视图，GPUI）、`mcp`（MCP 服务器，
  stdio 和 Streamable HTTP）、`serve`（无界面后端）；领域层 `languages`、`database`、`nosql`、`vcs`、`debugger`、`terminal`、`containers`、
  `profiler`、`http`、`plugins`、`ai`、`editor`、`ui`、`uidriver`、`formats`；远程层 `remote`、`session`、`host`、`pairing`、`web`、
  `mobile`；基础层 `core`（工作区、分层设置、文件监视、搜索、运行配置、项目模型、智能体权限、本地历史）。
  详见 [ARCHITECTURE.md](ARCHITECTURE.md)（英文）。

<a id="development-status"></a>
## 开发状态

**阶段：stable，即 1.0 阶段，自 v1.0.0（2026-11-17）起；当前版本为 v1.16.0（2026-12-26）。该阶段针对两个优先工作流：**
使用一种优先语言的项目（打开、编辑、导航、运行或调试、用 Git 提交），以及针对 PostgreSQL 或 MySQL 的 SQL 工作。这两个工作流的每个手动测试都在智能体运行中通过，
窗口自检在打上标签的提交上为绿色，v1.0.0 是一个带签名并经过公证的 macOS 下载的 GitHub 发布版本。1.0 是关于这两个工作流的声明，而不是关于每个功能的声明：
下面列出的不足依然存在。

| | |
|---|---|
| 版本和阶段 | v1.16.0，`stable`（1.0 阶段，自 v1.0.0 起） |
| 时间 | 首次提交 2026-10-30；到 2026-12-22 共 40 个带标签的版本 |
| 规模 | 39 个 crate，约 100.5 万行 Rust |
| 面向智能体 | 505 个 MCP 工具，21 项工作区权限，每个数据库连接 4 种权限 |
| 并排对比过的功能条目 | 57 个中的 53 个；其余 4 个可在窗口中或通过 MCP 使用 |
| 功能覆盖分数（项目自己的加权指标，不代表质量） | 98.5 %；94.9 % 的权重做过并排对比 |
| 下载 | 自 v1.0.0 起每个版本：用 Developer ID 签名、经过公证的 Apple Silicon 版 macOS DMG；自 v1.5.1 起还有未签名的 Linux 安装包和 Homebrew cask |

每个数字的测量方法见英文 README 的 [Development Status](README.md#development-status)。

缺失或薄弱之处：

- **手动测试尚未完成。** 至少五个失败的手动测试没有记录到通过的复测：查询计划、插件、Ruby、ER 图、模式比较。许多较新的功能只经过自动化测试或窗口中的部分智能体运行，没有经过人工检查。
- **只验证了一个平台。** 窗口在 macOS（Apple Silicon）上构建和测试。在 Linux 上运行无界面测试，窗口自检在虚拟机的虚拟 X 显示上通过过一次
  （[报告](docs/quality/QG-1-LINUX-WINDOW.md)）；窗口在真实 Linux 桌面上未经验证。Windows 预览版只在虚拟机中试用过，没有在 Windows 11 PC 上试用过。
- **只有 macOS 下载是签名的。** Linux 安装包未签名，由 `SHA256SUMS` 和构建来源证明（build provenance）覆盖。Windows ZIP（自 v1.16.0 起）同样未签名：Windows 可能显示警告，也没有安装程序。Ferris IDEA 自己不检查更新；可通过 Homebrew 或 AppImageUpdate 更新。
- **语言工具需要你自己安装。** 不捆绑语言服务器和调试适配器。
- **还有四个条目没有并排对比：** 参照 IDE 的兼容键位映射、AI 助手、带容器和远程的性能分析器、协作。41 个数据库连接器中有 28 个从未在真实系统上运行过。
- **智能体方面。** 见[安全模型未覆盖的内容](#what-the-model-does-not-cover)。
- **已实现但没有窗口验证：** 远程调试、更多主机类型、配对设备。Web 客户端是新功能。移动应用只在模拟器中运行过。
- **无障碍。** 屏幕阅读器只能读到窗口中自带描述的部分，例如设置、删除确认和许多工具窗口；编辑器文本、Commit 窗口和其他视图尚未描述，也尚未用 VoiceOver 实际试用（[ADR-0019](docs/adr/0019-accessibility-path-for-gpui.md)）。
- **没有对远程设计或智能体模型做过独立安全审计。**
- **部分跟踪文档是德文**（分数、功能矩阵、部分可追溯性矩阵、研究规则）。
- **界面只有一部分是简体中文**（自 v1.8.0 起）：欢迎窗口和 Settings › Appearance；其余部分仍为英文，正在逐步翻译。

<a id="platforms-and-requirements"></a>
## 平台与要求

[最新发布](https://github.com/DamienDrash/ferris-idea/releases/latest)中有签名并经过公证的 Apple Silicon 版 macOS DMG，自 v1.5.1 起还有
x86_64 和 aarch64 的未签名 Linux 安装包（便携压缩包、AppImage、Debian 包）。自 v1.16.0 起提供 x64 版 Windows 11 的未签名预览版（解压即可运行的 ZIP）。其中缺少的功能见
[WINDOWS_PORT.md](docs/architecture/WINDOWS_PORT.md)。

| 目标 | 状态 |
|---|---|
| 桌面窗口，Apple Silicon 版 macOS | Experimental：已构建、已自检、已手动测试 |
| 桌面窗口，Linux（X11、Wayland） | In progress：运行无界面测试；窗口自检在虚拟 X 显示上通过过一次；未在真实桌面上检查 |
| 桌面窗口，Windows 11（x64） | Experimental：自 v1.16.0 起的未签名预览版；只在虚拟机中试用过；尚无签名和安装程序（[ADR-0036](docs/adr/0036-windows-support.md)，提议中） |
| 无界面后端 `ferris-idea serve`，macOS、Linux、Windows | In progress：构建脚本已存在；并非每个目标都运行过 |
| macOS 应用包 | Works：发布的 DMG 用 Developer ID 签名、经过公证并附有公证票据；你自己构建的应用包为本机临时签名（ad-hoc） |
| iOS 和 Android 应用 | In progress：只在模拟器中运行；未上架应用商店 |

在一台机器上验证过：一台运行 macOS 27 的 Apple Silicon Mac。在你使用相应功能时 Ferris IDEA 会调用的外部程序：`git`、`ssh`、`kubectl`，
以及每种语言的语言服务器和调试适配器。

| 语言 | 语言服务器 | 调试适配器 |
|---|---|---|
| Python | pyright | debugpy |
| JavaScript、TypeScript | typescript-language-server | js-debug |
| Java | jdtls | java-debug |
| Kotlin | kotlin-language-server | kotlin-debug-adapter |
| SQL | 不需要 | — |

MCP 工具 `language_servers` 会列出 Ferris IDEA 找到了什么，并为缺失的部分给出安装命令。

<a id="install"></a>
## 安装

| 渠道 | 命令或位置 | 状态 |
|---|---|---|
| 直接下载，Apple Silicon 版 macOS | [最新发布](https://github.com/DamienDrash/ferris-idea/releases/latest)中签名并经过公证的 DMG；打开后把 Ferris IDEA 拖到“应用程序” | Works |
| 从源码构建，Apple Silicon 版 macOS（其他系统见[平台](#platforms-and-requirements)） | [从源码构建](#build-from-source) | Works |
| 直接下载，Linux x86_64 和 aarch64 | [最新发布](https://github.com/DamienDrash/ferris-idea/releases/latest)中的 AppImage、`.deb` 或便携压缩包；未签名，请用 `SHA256SUMS` 和 `gh attestation verify` 校验 | Works（窗口只在 macOS 上验证过） |
| Homebrew（tap `damiendrash/tap`），Apple Silicon 版 macOS | `brew install --cask damiendrash/tap/ferris-idea`（经过公证的应用，以及 `ferris-idea` 命令） | Works |
| 容器（`ghcr.io/damiendrash/ferris-idea`），Linux x86_64 和 aarch64 | `docker run -i --rm -v "$PWD:/workspace" ghcr.io/damiendrash/ferris-idea` 为挂载的目录启动 MCP 服务器；仅无界面（[容器镜像](docs/PACKAGING.md#container-image)，英文） | Works（自 v1.6.0 起） |
| 直接下载，Windows 11 x64 | [最新发布](https://github.com/DamienDrash/ferris-idea/releases/latest)中的 `ferris-idea-<version>-windows-x86_64-unsigned.zip`（自 v1.16.0 起）：解压后运行 `ferris-idea.exe`；未签名，请先校验（[方法](docs/PACKAGING.md#windows-preview)，英文），Windows 可能显示警告 | Experimental：预览版，无安装程序 |
| 直接下载，Android 9 及以上（arm64） | [最新发布](https://github.com/DamienDrash/ferris-idea/releases/latest)中的 `ferris-idea-<version>-android-arm64.apk`（自 v1.16.0 起）；安装前请将其证书与 [SECURITY.md](SECURITY.md#verifying-a-download) 核对；不在应用商店 | Experimental：只在模拟器上运行过 |
| 直接下载，iPhone（iOS 17 及以上） | [最新发布](https://github.com/DamienDrash/ferris-idea/releases/latest)中的 `ferris-idea-<version>-ios-unsigned.ipa`（自 v1.16.0 起）；iPhone 无法直接安装此文件：需用你自己的 Apple 账户签名，或从源码构建（[方法与限制](docs/site/src/content/docs/zh-cn/start/install.mdx#iphone)） | Experimental：只在模拟器中测试过 |
| winget、Scoop、Chocolatey，Windows | — | Planned：待预览版经受检验之后 |
| AUR（`ferris-idea-bin`），Arch Linux | — | Planned：包已准备好；AUR 目前不接受新账号 |
| Flathub，Linux | — | 暂时不可行：Flathub 的规则不接受由 AI 工具提交的申请及由 AI 编写的清单，而本项目的清单由智能体编写 |

命令行程序在应用包内：`/Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea`。MCP 客户端以 `ferris-idea mcp <project folder>`
启动它；分步说明（也适用于自行配置的 AI 智能体）见 [llms-install.md](llms-install.md)（英文）。

<a id="quick-start"></a>
## 快速上手

以下步骤使用 Apple Silicon 版 macOS 和 Homebrew；Linux 请先从[最新发布](https://github.com/DamienDrash/ferris-idea/releases/latest)下载
`.deb` 或 AppImage，命令行程序则是 `/usr/bin/ferris-idea`（Debian 包）或 AppImage 所在的位置。

1. 安装：

   ```sh
   brew install --cask damiendrash/tap/ferris-idea
   ```

2. 检查是否可以运行（输出包含版本和阶段，例如 `ferris-idea 1.8.0 (stable)`）：

   ```sh
   /Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea --version
   ```

3. 打开一个项目窗口。新项目默认处于安全模式（safe mode）：在你信任它之前，Ferris IDEA 不会运行项目中的任何代码。

   ```sh
   /Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea ui /path/to/project
   ```

4. 接入 AI 智能体（以 Claude Code 为例，在项目目录中运行）：

   ```sh
   claude mcp add ferris-idea -- /Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea mcp "$PWD"
   ```

   智能体现在可以读取、搜索和预览修改。第一次修改文件的调用会被拒绝，拒绝信息会写明需要在设置目录的 `agent-permissions.toml`
   中添加的配置项，例如：

   ```toml
   [[workspace]]
   path = "/Users/you/Projects/demo-shop"
   allow = ["write"]
   ```

   只授予任务需要的权限。每次会修改内容的调用都会记录在项目的 `.ferris-idea/agent-log.jsonl` 中。

其他 MCP 客户端的配置方式见上文[五分钟试用](#try-it-in-five-minutes)和 [llms-install.md](llms-install.md)（英文）；
通过 HTTP 连接运行中的窗口见[接入方式表格](#try-it-in-five-minutes)下方的说明。

<a id="build-from-source"></a>
## 从源码构建

要求：`git`，以及带 `rustfmt` 和 `clippy` 的 stable Rust 工具链（Rust 1.100 或更新），通过 [rustup](https://rustup.rs) 安装。
仓库中的 `rust-toolchain.toml` 指定了工具链；在仓库目录中运行 `rustup toolchain install` 即可安装或更新。macOS 上需要 Xcode 命令行工具
（`xcode-select --install`）。Linux 上（以下为 Debian 和 Ubuntu 的包名）需要 C 和 C++ 编译器以及 `pkg-config`（因为 SQLite 和 DuckDB
从捆绑的源码编译）、OpenSSL 头文件，以及窗口工具包需要的库：

```sh
sudo apt-get install -y build-essential pkg-config libssl-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libfontconfig-dev \
  libfreetype-dev libx11-xcb-dev libxcb1-dev libvulkan-dev
```

在 64 位 ARM Linux 上还需要 `lld`：仓库的 `.cargo/config.toml` 在该架构上用它链接，因为 GNU ld 无法链接那里的调试构建。要打开窗口，
Linux 需要 Vulkan 驱动；如果显卡驱动不带 Vulkan，可以使用 Mesa 的软件驱动（`mesa-vulkan-drivers`）。

用 `git clone` 和 GitHub 在 **Code** 下显示的 URL 克隆仓库，然后 `cd` 进入新目录。在该目录中：

1. 构建：`cargo build -p ferris-idea`（在一台 Apple Silicon Mac 上，全新克隆的冷调试构建测得一次用时 7 分 7 秒）。
2. 检查：`target/debug/ferris-idea --version`
3. 打开窗口：`target/debug/ferris-idea ui /path/to/project`
4. 或者不开窗口直接调用工具：`target/debug/ferris-idea call /path/to/project workspace_info`
5. 或者接入智能体：[五分钟试用](#try-it-in-five-minutes)

说明：

- `ferris-idea --help` 列出所有命令；`ferris-idea <command> --help` 解释单个命令。
- 在 macOS 上，`scripts/bundle-macos.sh` 会做一次发布构建（`cargo build --release -p ferris-idea`），并把本地临时签名的 `FerrisIDEA.app`
  放到 `target/bundle/macos/`；用 `open target/bundle/macos/FerrisIDEA.app` 启动。它没有经过公证，只能在构建它的 Mac 上运行。
- `ferris-idea ui --selftest` 在一个临时目录上打开窗口，并用按键和点击检查它。它会占用屏幕几分钟，运行期间不要打字或点击。
  最后一行是结果，例如 `{"checks":1063,"failed":[],"skipped":[]}`。
- `cargo test --workspace` 很重，许多测试需要外部工具；提交修改前请运行 `scripts/check-pr.sh`（[CONTRIBUTING.md](CONTRIBUTING.md)，英文）。

<a id="configuration-and-files"></a>
## 配置与文件

你的设置目录是 `$FERRIS_IDEA_CONFIG_DIR`，否则是 `$XDG_CONFIG_HOME/ferris-idea`，再否则是 `~/.config/ferris-idea`。

| 文件 | 位置 | 内容 |
|---|---|---|
| `settings.toml` | 设置目录 | 你的 IDE 设置 |
| `agent-permissions.toml` | 设置目录 | 你按工作区授予智能体的权限 |
| `trusted-projects.toml` | 设置目录 | 你信任的项目和目录 |
| `keymaps/FerrisIDEA.toml` | 设置目录 | 你自己的快捷键 |
| `window-layouts.json` | 设置目录 | 命名的窗口布局 |
| `mcp-http/<pid>.json` | 设置目录 | 运行中窗口的 MCP 服务器地址和 token；权限 0600 |
| `tickets/`、`tickets.toml`、`ticket-boards.toml` | 设置目录 | 每个项目的私有工单存储、每个项目选择的存储，以及你的看板选择 |
| `.ferris-idea/run.toml`、`breakpoints.toml`、`bookmarks.toml`、`changelists.toml` | 工作区 | 运行配置和项目状态 |
| `.ferris-idea/connections.toml`、`stores.toml` | 工作区 | 数据库和存储的配置，不含密码 |
| `.ferris-idea/agent-log.jsonl` | 工作区 | 智能体运行和请求的日志 |

例如，打开 MCP over HTTP 的 `settings.toml` 片段：

```toml
[mcp]
http = true
```

密码和 API 密钥保存在操作系统钥匙串中，不在这些文件里。格式和模式：[docs/formats](docs/formats/README.md)（英文）。要删除 Ferris IDEA 的数据，
请删除设置目录和每个项目的 `.ferris-idea` 目录，并从钥匙串中删除它的条目。

<a id="documentation"></a>
## 文档

英文为准，大部分文档只有英文。

| 主题 | 位置 |
|---|---|
| 文档网站 | [damiendrash.github.io/ferris-idea](https://damiendrash.github.io/ferris-idea/) |
| 所有文档的索引 | [docs/README.md](docs/README.md) |
| 架构、分层、crate、进程 | [ARCHITECTURE.md](ARCHITECTURE.md) |
| 决策记录 | [docs/adr](docs/adr/README.md) |
| 规格说明和可追溯性 | [docs/specifications](docs/specifications/README.md) |
| 智能体相关：权限、HTTP 传输、信任、UI 驱动 | [SPEC-0053](docs/specifications/SPEC-0053-agent-permissions.md)、[SPEC-0221](docs/specifications/SPEC-0221-mcp-http-transport.md)、[SPEC-0278](docs/specifications/SPEC-0278-project-trust-and-safe-mode.md)、[SPEC-0319](docs/specifications/SPEC-0319-ui-driver.md) |
| 远程、移动、Web | [REMOTE_AND_MOBILE.md](docs/architecture/REMOTE_AND_MOBILE.md)、[ADR-0025](docs/adr/0025-network-security-for-remote-connections.md) |
| 数据库连接器 | [docs/connectors](docs/connectors/README.md) |
| 路线图 | [ROADMAP](ROADMAP.md) |
| 各版本的变化 | [CHANGELOG.md](CHANGELOG.md) |
| 1.0 起保持稳定的内容 | [STABILITY.md](docs/STABILITY.md) |
| 贡献、检查、安全报告、行为准则 | [CONTRIBUTING.md](CONTRIBUTING.md)、[SECURITY.md](SECURITY.md)、[CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) |
| 许可证、名称和标志 | [LICENSING.md](LICENSING.md)、[TRADEMARKS.md](TRADEMARKS.md) |

**获取帮助。** 问题和 bug 报告请提交到仓库的 issues（英文为佳），两者都有表单。没有聊天群，也不承诺提供支持。

**版本规则。** [语义化版本](https://semver.org/lang/zh-CN/)。有用户可见变化的工作日会发布一个次版本并打上带注释的标签。1.0 起保持稳定的内容
（包括命令行以及 MCP 工具的名称和模式）见 [STABILITY.md](docs/STABILITY.md)。

<a id="faq"></a>
## 常见问题

<details>
<summary><b>让智能体使用我的 IDE 安全吗？</b></summary>

它增加了 shell 没有的检查，但并非没有风险。智能体可以不经询问读取你的项目，名称上通常含有密钥的文件除外。只有在你授权某个连接之后，它才能访问该数据库。
每个会修改内容的工具都会检查你按工作区授予的权限，其中一部分先预览，未信任的项目被设计为不运行任何代码并拒绝其数据库连接。智能体运行的程序没有沙箱：
拥有 `run` 权限的智能体会以你的身份启动程序。请先阅读[安全模型未覆盖的内容](#what-the-model-does-not-cover)。

</details>

<details>
<summary><b>应用程序有中文界面吗？</b></summary>

部分支持。自 v1.8.0 起，欢迎窗口和 Settings › Appearance 有简体中文，其余界面仍为英文。README 和文档网站的部分页面已有中文译文；两者不一致时以英文版为准。

</details>

<details>
<summary><b>支持哪些智能体和客户端？</b></summary>

任何通过 stdio，或通过带 bearer token 的 HTTP 使用 MCP 的客户端。项目用 Claude Code 测试。其他客户端预期可以使用，但尚未测试。

</details>

<details>
<summary><b>Ferris IDEA 自带智能体或模型吗？</b></summary>

不自带模型，也不自带智能体。它提供工具、权限和检查；智能体循环属于你接入的智能体。AI Chat 的 Agents 标签页会启动你自己安装的智能体，
例如 Claude Code 或使用 Agent Client Protocol 的智能体，并显示它们的状态、审批和修改（**Experimental**）。内置的 AI 助手是一个可选的聊天功能，连接你自己的接口。

</details>

<details>
<summary><b>可以接入其他大模型服务或本地模型吗？</b></summary>

AI 助手和行内补全可以使用任何 OpenAI 兼容的接口地址，也可以使用服务商自己的命令行程序（**Experimental**），例如在本机运行的代码模型。
Ferris IDEA 没有内置任何服务商，密钥保存在操作系统钥匙串中。项目只测试过它在开发中使用的服务；其他服务是否可用，取决于它们对该接口的兼容程度。
通过 MCP 接入的智能体则使用它自己的模型，与 Ferris IDEA 无关。

</details>

<details>
<summary><b>可以离线使用吗？</b></summary>

IDE、MCP 服务器和本地工具不需要网络，也不需要账号。只有你主动要求的操作（Git 远程仓库、HTTP 请求、包索引、远程主机、你打开的 AI 助手）以及
Ferris IDEA 在已信任项目中为你启动的工具会使用网络。

</details>

<details>
<summary><b>有中文界面吗？</b></summary>

部分有：欢迎窗口和 Settings › Appearance 自 v1.8.0 起有简体中文，其余界面仍为英文。这份 README 有简体中文译文，以英文版为准。

</details>

<details>
<summary><b>要花多少钱？</b></summary>

Ferris IDEA 没有价格、没有试用期、没有付费版本；适用[许可证](#license)条款。你自带的智能体或模型有它自己的费用。

</details>

<details>
<summary><b>它是开源的吗？</b></summary>

是的。自 2026-11-25 起，Ferris IDEA 使用 Apache License 2.0，这是 OSI 认可的开源许可证：你可以出于任何目的使用、修改和分发它，包括用于竞争产品。
名称和标志不在许可证范围内（[TRADEMARKS.md](TRADEMARKS.md)）。

</details>

<details>
<summary><b>它能替代 IntelliJ IDEA 吗？</b></summary>

不能。参照 IDE 定义了功能目标。Ferris IDEA 可以日常用于它的两个优先工作流（自 1.0 起的 stable 阶段）；许多其他功能还不如参照 IDE 完整。

</details>

<details>
<summary><b>为什么要信任一个由 AI 智能体写的 IDE？</b></summary>

不要信任它，要检查它。每个功能都有状态词，不足都写在这一页上，规格说明和测试都在仓库里，智能体遵守的规则在 [AGENTS.md](AGENTS.md) 中。

</details>

<a id="who-decides"></a>
## 谁来决策

项目负责人是一位个人开发者，同时也是许可方。他决定范围、发布以及任何会削弱安全性的事项。智能体在 [AGENTS.md](AGENTS.md) 的规则下提出、实现和审查修改。
许可方的姓名和联系方式见 [LICENSING.md](LICENSING.md)；安全报告见 [SECURITY.md](SECURITY.md)。

开发在一个私有的工作仓库中进行。公开仓库 `DamienDrash/ferris-idea` 接收它的导出，每次导出是一个压缩（squash）后的 pull request，使用全新的历史，不包含开发历史。

<a id="support-ferris-idea"></a>
## 支持 Ferris IDEA

Ferris IDEA 对所有人保持开源和免费，**赞助不会在 IDE 中解锁任何东西**：没有付费功能、没有抢先版本、没有优先权。赞助用于支付代码签名
（macOS 公证下载所需的 Apple Developer Program，以及 Windows 版本所需的 Windows 证书）、macOS、Linux 和 Windows 的测试机器，
以及编写和审查大部分代码所用的 AI 额度。[在 GitHub Sponsors 上赞助](https://github.com/sponsors/DamienDrash)。

不方便赞助？可以[报告 bug](https://github.com/DamienDrash/ferris-idea/issues)、提供复现步骤，或者把它介绍给别人；点一个 star 也能帮助其他人发现它。

<a id="contributing"></a>
## 参与贡献

欢迎提交 issue、复现步骤和安全报告；外部代码在你接受[贡献者许可协议](docs/legal/CLA.md)后合并。请先阅读 [CONTRIBUTING.md](CONTRIBUTING.md)
和[研究边界](docs/legal/RESEARCH_BOUNDARIES.md)，并按 [SECURITY.md](SECURITY.md) 的说明私下报告安全问题（均为英文）。

<a id="license"></a>
## 许可证

Ferris IDEA 以 [Apache License 2.0](LICENSE.md)（SPDX `Apache-2.0`）开源。**具有法律效力的是英文许可证文本 [LICENSE.md](LICENSE.md)；
本节只是不具约束力的中文摘要，不是法律意见，也不改变任何条款。**

简而言之：你可以出于任何目的使用、构建、修改和分发它，包括商业用途。任何从你那里获得副本的人，都必须同时获得许可证和 [NOTICE](NOTICE) 文件；
修改过的文件必须注明已被修改（许可证第 4 条）。许可证包含每位贡献者授予的专利许可；如果你提起专利诉讼，主张本作品侵犯专利，你获得的专利许可即告终止（第 3 条）。
2026-11-25 之前发布的版本使用 PolyForm Shield License 1.0.0；在那些条款下获得的副本继续适用那些条款。许可方及联系方式见 [LICENSING.md](LICENSING.md)（英文）。

在法律允许的范围内，Ferris IDEA 按“原样”提供，不附带任何担保（许可证第 7 条和第 8 条）。请备份你用它打开的内容。

名称和标志不在许可证范围内（第 6 条）：[TRADEMARKS.md](TRADEMARKS.md) 说明了项目希望如何使用它们。“Ferris IDEA” 不是注册商标。
第三方部分保留各自的许可证：[NOTICE](NOTICE)、[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md)、[LICENSES](docs/legal/THIRD_PARTY_LICENCES.md)
和 [PROVENANCE.md](docs/legal/PROVENANCE.md)。

<a id="independent-project-notice"></a>
## 独立项目声明

Ferris IDEA 是一个独立的研究项目，与 JetBrains 或 ArtCraft 团队没有隶属关系，也未获其认可或赞助。JetBrains、IntelliJ IDEA 和 DataGrip 是
JetBrains s.r.o. 的商标；ArtCraft 是 ArtCraft Team 的商标。所有其他名称均为其各自所有者的商标。

<a id="acknowledgements"></a>
## 致谢

- **IntelliJ Platform 社区版**（`JetBrains/intellij-community`，Apache-2.0）：捆绑的键位映射、主题和配色文件以及开放部分的图标是未经修改的副本；
  Ferris IDEA 主题继承自 Islands 主题并覆盖了颜色。全部记录在 [PROVENANCE.md](docs/legal/PROVENANCE.md) 中。
- **JetBrains Mono**（SIL OFL 1.1），编辑器字体，连同其许可证文件未经修改地捆绑。
- **Inter**（作者 Rasmus Andersson，SIL OFL 1.1）：本页顶部横幅的标语由它和 JetBrains Mono 的字形轮廓绘制；横幅中不包含字体文件。
- **Nord** 配色（MIT）：Ferris IDEA 主题和品牌的颜色值。
- 本项目依赖的 Rust 库，其中包括 GPUI、tree-sitter、ropey、gix、rmcp、wasmi、rustls、snow 和 libcrux，以及各语言社区的语言服务器和调试适配器。
  完整列表见 [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md)。
- Language Server Protocol、Debug Adapter Protocol 和 Model Context Protocol 规范。
- 行为准则采用 [Contributor Covenant](https://www.contributor-covenant.org/)。
