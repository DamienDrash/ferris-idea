# AI Chat redesign: research folder

Research input for the redesign of the Ferris IDEA **AI Chat** tool window (tabs Chat, Agents).
Public sources only (`docs/legal/RESEARCH_BOUNDARIES.md`); all sources accessed on 2026-12-01.
Nothing in this folder is a specification or a decision.

| File | What it holds |
|---|---|
| [REPORT.md](REPORT.md) | Lead report: executive summary, comparison of all tools across layout, states, approvals/diffs, context, model/mode, multi-agent, errors, keyboard and accessibility; Ferris IDEA 1.5.1 against the field per hand-test finding; where Ferris IDEA is ahead; top 10 design principles; deduplicated source list; open questions |
| [PATTERNS.md](PATTERNS.md) | Catalogue of best practices (BP-nn) and anti-patterns (AP-nn) with the tools that show them, community evidence and the mapping to ADR-0009, rule 12 (security first) and ADR-0008 |
| [PERSONAS.md](PERSONAS.md) | Personas from beginner to power user and from chat-only to agent user, each with frustrations tied to sourced themes, success criteria and test tasks a tester agent can play in the real window |
| [COMMUNITY.md](COMMUNITY.md) | Community feedback themes T1–T13 (approvals, run state, review, context loss, performance, model pickers, errors, sign-in, layout, multi-agent, notifications, keyboard, accessibility) with design rules R1–R13 |
| [CURRENT_STATE.md](CURRENT_STATE.md) | The window as it is in the code at `947a04934` (v1.5.1): layout, every agent state, reusable GPUI building blocks, root cause of every hand-test 220 finding, MCP tools, constraints |
| [tools/jetbrains.md](tools/jetbrains.md) | JetBrains AI Assistant (AI Chat), agents in AI Chat (Claude Agent, Codex, ACP), Junie, agent workspace "Air in IDEs" (EAP) |
| [tools/zed-vscode.md](tools/zed-vscode.md) | Zed (Agent Panel, Threads Sidebar, ACP) and VS Code (Chat view, Agents window, sessions, cloud agent) |
| [tools/cursor-windsurf.md](tools/cursor-windsurf.md) | Cursor (Editor and Agents Window) and Windsurf Cascade / Devin Desktop |
| [tools/claude-codex.md](tools/claude-codex.md) | Claude Code (VS Code, JetBrains plugin, Desktop, TUI) and OpenAI Codex (IDE, CLI, desktop, cloud) |
| [tools/others.md](tools/others.md) | Xcode, Android Studio, Visual Studio, Warp, Amp, Augment, Google Antigravity |
| [tools/oss-agents.md](tools/oss-agents.md) | Continue, Cline, Roo Code, Aider, Kilo Code, OpenCode, Goose |

**Suggested reading order:** REPORT.md §1 and §4, then PATTERNS.md, then PERSONAS.md; the per-tool
notes and COMMUNITY.md hold the evidence behind each claim.

**Known limits:** Reddit could not be read; some JetBrains pages returned HTTP 403 and are cited from
search summaries; several features are preview or EAP and may change. Each note marks these cases.
