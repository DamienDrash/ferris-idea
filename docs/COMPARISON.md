# Ferris IDEA compared with other IDEs and editors

All facts about other products were read on **3 December 2026** from the sources linked below each
table, mostly the vendors' own pricing pages and documentation. JetBrains prices are in euros
without VAT, as the JetBrains store showed them to a visitor from Germany; the store itself says
the prices are approximate and that the final price is shown at checkout. Prices of the US vendors
are in US dollars without taxes, as their pages showed them. Regional prices, taxes, discounts
(students, startups, non-profits, users of competing tools) and promotions differ. *unknown* means
the sources did not say. If something here is out of date or wrong, please
[open an issue](https://github.com/DamienDrash/ferris-idea/issues) with a source.

Ferris IDEA's own column describes v1.16.0 and was checked on 27 December 2026. The other products
were not read again; [OpenIDEA](#ferris-idea-and-openidea) was read on 22 December 2026. The
sections on cost and terms do not say that Ferris IDEA does what the other products do: rebuilding
the functional scope of IntelliJ IDEA Ultimate, database tools included, is the project's target, and
how far it has come is in
[Status and known limits](https://damiendrash.github.io/ferris-idea/start/status-and-limits/) and in
[PARITY.md](research/PARITY.md) (German). On 2026-12-03, `scripts/parity.sh` gave a feature-presence
score of 98.5 % across 57 rows, 94.9 % of the weight compared side by side with the reference. The
score is the project's own weighted checklist of whether a feature exists and can be used, not a
measure of quality.

## Prices

| | Ferris IDEA | IntelliJ IDEA Ultimate | DataGrip | All Products Pack | JetBrains AI (add-on) |
|---|---|---|---|---|---|
| **Free of charge** | everything | core Java and Kotlin features after the 30-day trial (one unified download since the Community Edition) | non-commercial use, full feature set | no | AI Free: unlimited completion, 3 credits a month, only with a commercial IDE license |
| **Individual, yearly** | free of charge | €199, second year €159, third year on €119 | €109, €87, €65 | €299, €239, €179 (10 AI credits a month) | AI Pro €100 (10 credits a month), AI Ultimate €300 (35 credits a month) |
| **Individual, monthly** | free of charge | €19.90 | *not read* | €29.90 | *not read* |
| **Organization, yearly per user** | free of charge | €719 | €259 | €979 (20 AI credits a month) | governance Basic free, Business €17 per seat a month; usage paid with credits or your own provider keys |
| **Organization, monthly per user** | free of charge | €71.90 | *not read* | €97.90 | |
| **Announced from 1 February 2027** | | individual €209, €167, €125; organization €755 | organization €269 | individual €315, €252, €189; organization €1,029 | |

One JetBrains AI credit is USD 1.00 of AI use, charged in local currency; third-party models are
billed at public API rates. Every yearly JetBrains subscription includes a perpetual fallback
license, and the store offers to freeze the price for two or three years. The continuity prices
(second and third year) appear only for individual licenses.

| | Visual Studio Code | GitHub Copilot | Grok Build (formerly Cursor) | Zed | Eclipse IDE | Fleet |
|---|---|---|---|---|---|---|
| **Price** | free of charge | Free (2,000 completions a month, limited chat and agent); Pro $10, Pro+ $39, Max $100 a month; Business $19, Enterprise $39 per seat a month | Free (limited); Plus $8, Premium $30, Super $100, Ultra $200 a month; Teams from $30 per seat a month; third-party models billed separately | Personal $0 with your own keys or agents; Pro $10 a month ($5 of tokens, more at API price plus 10 %); Business $30 per seat a month | free of charge | no longer distributed |

Fleet: JetBrains stopped distributing Fleet on 22 December 2025; in May 2026 it named the agentic
product Air as Fleet's successor. Cursor: cursor.com said on 3 December 2026 that Cursor is now
called Grok Build, and its pricing address forwards to the Grok plans.

### Sources

- **IntelliJ IDEA:** [subscription prices](https://www.jetbrains.com/idea/buy/) (individual and
  organization, yearly and monthly; the 2027 prices under "New pricing from Feb 1, 2027") ·
  [download, unified distribution and what stays free after the trial](https://www.jetbrains.com/idea/download/)
- **DataGrip:** [prices and the non-commercial license](https://www.jetbrains.com/datagrip/buy/)
- **All Products Pack:** shown on the [IntelliJ IDEA](https://www.jetbrains.com/idea/buy/) and
  [DataGrip](https://www.jetbrains.com/datagrip/buy/) price pages
- **JetBrains AI:** [AI plans and pricing](https://www.jetbrains.com/store/ai/) (individual plans,
  governance plans for organizations, credits)
- **Visual Studio Code:** [download](https://code.visualstudio.com/Download)
- **GitHub Copilot:** [plans](https://github.com/features/copilot/plans) ·
  [plans in the documentation, Business and Enterprise](https://docs.github.com/en/copilot/get-started/plans)
- **Grok Build (formerly Cursor):** [cursor.com](https://cursor.com/) (rename notice) ·
  [Grok pricing](https://grok.com/pricing) (personal and team plans; `cursor.com/pricing` forwards
  there)
- **Zed:** [pricing](https://zed.dev/pricing)
- **Eclipse IDE:** [eclipseide.org](https://eclipseide.org/)
- **Fleet:** [The Future of Fleet](https://blog.jetbrains.com/fleet/2025/12/the-future-of-fleet/)
  (8 December 2025, with the update of May 2026)

## Three years of cost

List prices of the tables above, yearly billing where it exists, without VAT, discounts or the
price of AI usage beyond what a plan includes. The products in one row do not buy the same thing:
an IDE license, an AI plan and an editor with hosted AI are different goods. Ferris IDEA costs
nothing to license, but its AI features need a model or agent you bring and pay for yourself.

| | One developer | Team of 10 (organization licenses) |
|---|---|---|
| **Ferris IDEA** | €0 | €0 |
| **IntelliJ IDEA Ultimate** | €477 (€199 + €159 + €119); with AI Pro €777 | €21,570 (€719 × 3 × 10) |
| **DataGrip** | €261 (€109 + €87 + €65) | €7,770 (€259 × 3 × 10) |
| **All Products Pack** | €717 (€299 + €239 + €179) | €29,370 (€979 × 3 × 10) |
| **Visual Studio Code with GitHub Copilot** | $360 (Pro, $10 × 36) | $6,840 (Business, $19 × 36 × 10) |
| **Grok Build (formerly Cursor)** | $288 (Plus) to $1,080 (Premium) | $10,800 (Teams at $30 × 36 × 10) |
| **Zed** | $0 (Personal) or $360 (Pro) | $0 (Personal) or $10,800 (Business, $30 × 36 × 10) |
| **Eclipse IDE** | $0 | $0 |

With the JetBrains prices announced from 1 February 2027 for the second and third year, the
three-year figures rise to €491 for one developer on IntelliJ IDEA Ultimate (€199 + €167 + €125)
and to €22,290 for ten (€719 + €755 + €755, × 10). JetBrains licenses for individuals are bought
and paid for by the person who uses them; a company paying for its developers buys organization
licenses.

## License, account, privacy and scope

| | Ferris IDEA | IntelliJ IDEA (Ultimate) | DataGrip | Visual Studio Code | Grok Build (formerly Cursor) | Zed | Eclipse IDE |
|---|---|---|---|---|---|---|---|
| **License** | open source, Apache-2.0 | proprietary; the community platform is Apache-2.0 | proprietary | Microsoft product license; source (Code - OSS) MIT | proprietary | open source, GPL-3.0-or-later with Apache-2.0 parts | open source, EPL-2.0 |
| **Account** | none | for the subscription: JetBrains Account, activation code or license server | same as IntelliJ IDEA | *unknown* for the editor; Copilot needs a GitHub account | yes, for the plans | not stated for the editor; hosted AI and collaboration are services | *unknown* |
| **Telemetry** | none found by static reading of the code (traffic of the running window not watched) | off by default in release builds except automatic error reports; no data collection without the Ultimate subscription | non-commercial license: anonymous data collected, detailed code-related data on by default and can be switched off | collected unless `telemetry.telemetryLevel` is `off` | *unknown* | can be switched off in settings; default not stated | *unknown* |
| **AI and where it runs** | no AI of its own: any agent you bring drives more than 500 MCP tools; optional chat and inline completion against your own endpoint, local or hosted (Experimental) | JetBrains AI with hosted models, your own keys, or agents over ACP | as IntelliJ IDEA | Copilot (hosted) or other extensions | hosted agents and models | hosted on Pro, or your own keys and external agents | *none named on the home page* |
| **Database tools** | built in: SQL against PostgreSQL and MySQL Works; 41 connectors: 13 tested live, 18 that can connect but never ran against the real system, 10 that cannot connect yet | built in; limited without the Ultimate subscription | the product's purpose | *not checked* | *not checked* | *not checked* | *not checked* |
| **Remote development** | SSH hosts and remote projects: Experimental; remote debugging In progress; devices that cannot reach each other can meet at a relay you host yourself (built from source) | SSH and JetBrains Gateway; the license needed is not stated on the page read | *not checked* | Remote - SSH extension | *not checked* | over SSH | *not checked* |
| **Platforms** | macOS on Apple Silicon (signed); Linux packages unsigned, window not verified on a real desktop; Windows x64 as an unsigned preview | Windows, macOS, Linux | Windows, macOS, Linux | Windows, macOS, Linux | macOS download shown; others *not checked* | macOS (Apple Silicon), Windows, Linux | *not listed on the home page* |

### Sources

- **Ferris IDEA:** [README](../README.md) (What Leaves Your Machine, Features, Remote Development,
  Development Status), [ADR-0007](adr/0007-no-restrictions.md) (no account, trial, license check or
  telemetry), [ADR-0038](adr/0038-open-source-licence-apache-2-0.md) (Apache-2.0)
- **IntelliJ IDEA:** [subscription activation](https://www.jetbrains.com/help/idea/register.html) ·
  [data sharing](https://www.jetbrains.com/help/idea/settings-usage-statistics.html) ·
  [database tool window, limits without Ultimate](https://www.jetbrains.com/help/idea/database-tool-window.html) ·
  [remote development](https://www.jetbrains.com/help/idea/remote-development-overview.html) ·
  [AI plans, own keys and ACP agents](https://www.jetbrains.com/store/ai/) ·
  [download, platforms](https://www.jetbrains.com/idea/download/) ·
  [community platform repository](https://github.com/JetBrains/intellij-community)
- **DataGrip:** [price page with the non-commercial license and its data collection](https://www.jetbrains.com/datagrip/buy/)
- **Visual Studio Code:** [product license](https://code.visualstudio.com/license) ·
  [telemetry](https://code.visualstudio.com/docs/configure/telemetry) ·
  [Remote - SSH](https://code.visualstudio.com/docs/remote/ssh) ·
  [download](https://code.visualstudio.com/Download)
- **Grok Build (formerly Cursor):** [cursor.com](https://cursor.com/) · [Grok pricing](https://grok.com/pricing)
- **Zed:** [pricing](https://zed.dev/pricing) · [telemetry](https://zed.dev/docs/telemetry) ·
  [remote development](https://zed.dev/docs/remote-development) ·
  [download](https://zed.dev/download) ·
  [repository README, license](https://github.com/zed-industries/zed)
- **Eclipse IDE:** [eclipseide.org](https://eclipseide.org/)

## Ferris IDEA and OpenIDEA

[OpenIDEA](https://github.com/l0ng-ai/openidea) is an open-source IDE with a Rust core that follows the
IntelliJ way of working. Read on **22 December 2026** at commit `b6a3122` (v0.1.62), from its README,
its documentation and its source; Ferris IDEA at v1.16.0. OpenIDEA was not installed or run for this
comparison. *None found* means that its documentation does not mention the feature; it may exist.
The table is in
[Ferris IDEA and other IDEs](https://damiendrash.github.io/ferris-idea/explanation/other-ides/); here is where each row comes from.

| Row | OpenIDEA | Ferris IDEA |
|---|---|---|
| Window | [`src-tauri/Cargo.toml`](https://github.com/l0ng-ai/openidea/blob/b6a312223af44b14614c632310bc2d0ef60f8f22/src-tauri/Cargo.toml) (Tauri), [`package.json`](https://github.com/l0ng-ai/openidea/blob/b6a312223af44b14614c632310bc2d0ef60f8f22/package.json) (CodeMirror) | GPUI, [ARCHITECTURE.md](../ARCHITECTURE.md) |
| Measured against IntelliJ IDEA | [benchmark in its README](https://github.com/l0ng-ai/openidea/blob/b6a312223af44b14614c632310bc2d0ef60f8f22/README.md#benchmark) | [PARITY.md](research/PARITY.md), `scripts/parity.sh` |
| MCP tools | [64 in the tool table and 5 for dev containers](https://github.com/l0ng-ai/openidea/blob/b6a312223af44b14614c632310bc2d0ef60f8f22/docs/en/guide/mcp.mdx) | 507, listed under [MCP tools](https://damiendrash.github.io/ferris-idea/reference/mcp-tools/) |
| MCP without a running IDE, agent rights, SQL by an agent | [MCP server: Background projects, Safety, Limits](https://github.com/l0ng-ai/openidea/blob/b6a312223af44b14614c632310bc2d0ef60f8f22/docs/en/guide/mcp.mdx) | [SPEC-0053](specifications/SPEC-0053-agent-permissions.md), [SPEC-0012](specifications/SPEC-0012-sql-over-mcp.md) |
| Databases | [Database, with its section Not supported](https://github.com/l0ng-ai/openidea/blob/b6a312223af44b14614c632310bc2d0ef60f8f22/docs/en/guide/database.mdx); a comparison of two schemas is not mentioned | [Use Ferris IDEA as a SQL client](https://damiendrash.github.io/ferris-idea/guides/databases/sql-client/) |
| Kubernetes | [Services, Not supported](https://github.com/l0ng-ai/openidea/blob/b6a312223af44b14614c632310bc2d0ef60f8f22/docs/en/guide/services.mdx); its plugin catalogue lists one | [Containers](https://damiendrash.github.io/ferris-idea/guides/remote/containers/) |
| Tickets, working together live | none found; [GitHub issues are listed as not supported](https://github.com/l0ng-ai/openidea/blob/b6a312223af44b14614c632310bc2d0ef60f8f22/docs/en/guide/github.mdx) | [Tickets](https://damiendrash.github.io/ferris-idea/guides/planning/tickets/), [work together](https://damiendrash.github.io/ferris-idea/guides/team/work-together/) |
| Agents in the window | [Agents](https://github.com/l0ng-ai/openidea/blob/b6a312223af44b14614c632310bc2d0ef60f8f22/docs/en/guide/agents.mdx) | [Agents in the window](https://damiendrash.github.io/ferris-idea/guides/ai/agents/) |
| Platforms, updates | [Install](https://github.com/l0ng-ai/openidea/blob/b6a312223af44b14614c632310bc2d0ef60f8f22/docs/en/guide/install.mdx); macOS builds signed and notarized, Windows builds not signed | [Install](https://damiendrash.github.io/ferris-idea/start/install/) |
| Coverage, notebooks, Vim, Perforce | [Coverage](https://github.com/l0ng-ai/openidea/blob/b6a312223af44b14614c632310bc2d0ef60f8f22/docs/en/guide/coverage.mdx) · [Notebooks](https://github.com/l0ng-ai/openidea/blob/b6a312223af44b14614c632310bc2d0ef60f8f22/docs/en/guide/notebook.mdx) · [Vim](https://github.com/l0ng-ai/openidea/blob/b6a312223af44b14614c632310bc2d0ef60f8f22/docs/en/guide/vim.mdx) · [Perforce](https://github.com/l0ng-ai/openidea/blob/b6a312223af44b14614c632310bc2d0ef60f8f22/docs/en/guide/perforce.mdx) | not in Ferris IDEA |

**Speed and memory.** OpenIDEA publishes its own benchmark: a Python project of about 770 files on
Windows 11, ready after 1.1 s with 169 MB, against 13.2 s and 2,011 MB for IntelliJ IDEA 2026.2.3.
It notes that IntelliJ IDEA analyses Python more deeply. Ferris IDEA was not measured
that way, so no speeds are compared here.

**Phones.** Both projects have iOS and Android apps that work on a paired computer. Ferris IDEA's are
Experimental: Android ran on an emulator only, development builds of the iPhone app also on one real iPhone.

## What others have and Ferris IDEA does not (yet)

To be fair about the gaps, as of v1.16.0:

| Gap | Who has it |
|---|---|
| A signed Windows build with an installer, and a window verified on Linux desktops | IntelliJ IDEA, DataGrip, Visual Studio Code, Zed, OpenIDEA |
| Years of daily use by many developers, and a person who has read all of the code | the established products; Ferris IDEA's code was written almost entirely by AI agents since 2026-10-30 |
| Every feature checked side by side with the reference | Ferris IDEA compares 53 of 57 feature rows side by side; many newer features have only automated tests |
| A screen-reader tree for the whole window | the established IDEs; Ferris IDEA's covers only parts of the window, not the editor's text yet |
| An independent security review | *not compared here*; Ferris IDEA has had none |
| Bundled language servers and debug adapters | IntelliJ IDEA and DataGrip bring their own analysis; in Ferris IDEA you install the language tools |
| A plugin and extension ecosystem | IntelliJ IDEA, Visual Studio Code, Eclipse, Zed, OpenIDEA |
| Hosted AI included in a plan | JetBrains AI, GitHub Copilot, Grok Build, Zed Pro; Ferris IDEA uses the model or agent you bring |
| Private support | JetBrains commercial licenses (private tickets); JetBrains AI Business (first response within 4 hours for critical requests); Ferris IDEA has public issues only |

The full list of known gaps is in
[Status and known limits](https://damiendrash.github.io/ferris-idea/start/status-and-limits/).
