<!-- translation-of: README.md blob: 7c3d5ab7358297fc133fa7e5bffefcfb3e441e7a review: needed -->
<!-- Diese Datei ist eine deutsche Übersetzung von README.md. Wo beide voneinander abweichen, gilt die englische Fassung. Die Zeile darüber hält fest, welche englische Fassung (Git-Blob) übersetzt wurde. -->
<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/design/assets/ferris-idea-banner.svg">
    <img src="docs/design/assets/ferris-idea-banner-light.svg" width="100%" alt="Banner von Ferris IDEA: Your IDE. Your database. Your model. (Deine IDE. Deine Datenbank. Dein Modell.) Rust-native IDE mit eingebautem SQL-Client, die KI bringst du selbst mit. Neben dem Text das Krabben-Symbol von Ferris IDEA vor einem schematischen Editorfenster.">
  </picture>
</p>

<h1 align="center">Ferris IDEA</h1>

<!-- language-switcher -->
<p align="center">
  <a href="README.md" lang="en">English</a> ·
  <a href="README.ar.md" lang="ar">العربية</a> ·
  <a href="README.bg.md" lang="bg">Български</a> ·
  <b>Deutsch</b> ·
  <a href="README.es.md" lang="es">Español</a> ·
  <a href="README.fr.md" lang="fr">Français</a> ·
  <a href="README.it.md" lang="it">Italiano</a> ·
  <a href="README.ru.md" lang="ru">Русский</a> ·
  <a href="README.tr.md" lang="tr">Türkçe</a> ·
  <a href="README.zh-CN.md" lang="zh-CN">简体中文</a>
</p>
<!-- /language-switcher -->

<p align="center">
  <b>Der Umfang von IntelliJ IDEA Ultimate als Ziel, 53 von 57 Funktionsbereichen direkt verglichen,<br>
  und eine IDE, die dein KI-Agent bedienen kann, mit Rechten, die du vergibst.</b>
</p>

<p align="center">
  <a href="#development-status"><img alt="Stufe: stable" src="https://img.shields.io/badge/stage-stable-A3BE8C?style=flat-square"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/actions/workflows/ci.yml"><img alt="CI des öffentlichen Repositorys" src="https://github.com/DamienDrash/ferris-idea/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/releases/latest"><img alt="Neuestes Release" src="https://img.shields.io/github/v/release/DamienDrash/ferris-idea?style=flat-square&label=release&color=88C0D0"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/releases"><img alt="Downloads aller Releases" src="https://img.shields.io/github/downloads/DamienDrash/ferris-idea/total?style=flat-square&label=downloads&color=88C0D0"></a>
  <a href="https://github.com/DamienDrash/ferris-idea"><img alt="GitHub-Sterne" src="https://img.shields.io/github/stars/DamienDrash/ferris-idea?style=flat-square&color=4C566A"></a>
  <a href="#license"><img alt="Lizenz: Apache-2.0" src="https://img.shields.io/badge/license-Apache--2.0-4C566A?style=flat-square"></a>
  <a href="#platforms-and-requirements"><img alt="Desktop-Fenster geprüft auf macOS, Apple Silicon" src="https://img.shields.io/badge/desktop-macOS%20(Apple%20Silicon)-4C566A?style=flat-square"></a>
  <a href="#what-an-agent-can-do-with-it"><img alt="MCP-Server" src="https://img.shields.io/badge/MCP-server-4C566A?style=flat-square"></a>
</p>

<p align="center">
  <a href="#install-in-one-line">Installation</a> ·
  <a href="#parity-and-beyond">Parität und mehr</a> ·
  <a href="#ferris-idea-and-openidea">Vergleich mit OpenIDEA</a> ·
  <a href="#what-an-agent-can-do-with-it">KI-Harness</a> ·
  <a href="#features">Funktionen</a> ·
  <a href="#development-status">Stand</a> ·
  <a href="#the-story">Geschichte</a> ·
  <a href="https://damiendrash.github.io/ferris-idea/">Website</a> ·
  <a href="docs/README.md">Doku (Englisch)</a> ·
  <a href="#support-ferris-idea"><b>Sponsern</b></a>
</p>

<p align="center">
  <img src="docs/images/shot-1-hero-dark.png" width="100%" alt="Fenster von Ferris IDEA mit einem kleinen Java-Projekt: links der Project-Baum, der Editor angehalten an einem Breakpoint in Warehouse.java mit Variablenwerten neben dem Code, darunter das Debug-Toolfenster mit zwei Stack-Frames und den Variablen batch, ordered, item, fresh, this und items">
</p>

<p align="center"><sub>Ein Java-Programm, angehalten an einem Breakpoint, mit Inline-Werten und dem Debug-Toolfenster · Demoprojekt · Theme Ferris IDEA Dark · Debug-Build von Commit <code>970f18e3</code>, 2026-11-14</sub></p>

Ferris IDEA ist eine quelloffene Desktop-IDE, geschrieben in Rust: Editor, Code-Insight, Refactoring,
Debugger, Git, Datenbankwerkzeuge, HTTP-Client und Terminal in einem nativen Fenster. Das Ziel ist der
funktionale Umfang von IntelliJ IDEA Ultimate, einschließlich der Datenbankwerkzeuge. Wo sich die Arbeit
verändert hat, geht Ferris IDEA weiter: Es ist auch das, was wir ein **IDE AI harness** (KI-Harness für
die IDE) nennen. Mehr als 500 seiner Operationen sind typisierte MCP-Werkzeuge. Der Agent, den du
mitbringst, kann also über die IDE statt über eine Shell ein Symbol umbenennen, an einem Breakpoint
anhalten oder SQL ausführen. Jedes Werkzeug, das etwas ändert, prüft ein Recht, das du vergibst.

<a id="install-in-one-line"></a>
### Installation in einer Zeile

macOS auf Apple Silicon, signiert und notarisiert:

```sh
brew install --cask damiendrash/tap/ferris-idea
```

Gib deinem Agenten die IDE, hier Claude Code; dafür muss kein Fenster offen sein:

```sh
claude mcp add ferris-idea -- ferris-idea mcp /path/to/project
```

Linux-Pakete, das Container-Image und alle anderen Wege: [Installation](#install).

<sub>Unabhängiges Projekt: nicht mit JetBrains verbunden, nicht von JetBrains unterstützt oder gesponsert. Vollständiger Hinweis: <a href="#independent-project-notice">Hinweis zum unabhängigen Projekt</a>.</sub>

> [!NOTE]
> Dies ist eine Übersetzung der englischen [README.md](README.md); wo beide voneinander abweichen, gilt
> die englische Fassung. Die Übersetzung kann hinterherhinken; Zahlen und Versionen richten sich nach
> der englischen Fassung. Diese Übersetzung wurde mit KI-Unterstützung erstellt und ist noch nicht von
> einer Muttersprachlerin oder einem Muttersprachler geprüft worden; Korrekturen sind als Pull Request
> willkommen ([CONTRIBUTING.md](CONTRIBUTING.md)).

> [!WARNING]
> **Stufe stable (die 1.0-Stufe, seit v1.0.0) für zwei Workflows:** ein Projekt in einer vorrangigen
> Sprache und SQL auf PostgreSQL oder MySQL. Das Fenster ist nur auf macOS auf Apple Silicon geprüft;
> Linux-Pakete und eine unsignierte Windows-Vorschau gibt es. Der Code wurde seit dem 2026-10-30 fast vollständig von
> KI-Agenten geschrieben, kein Mensch hat ihn ganz gelesen, und es gab kein externes Security-Review.
> Viele Funktionen, die neuer sind als v1.4, haben nur automatisierte Tests. Alle bekannten Lücken:
> [Entwicklungsstand](#development-status).

> [!TIP]
> **Ferris IDEA ist Open Source und kostenlos, und das bleibt so: kein Abo, kein Konto, keine
> Lizenzprüfung.** Eine Lizenz von IntelliJ IDEA Ultimate für eine Organisation kostet laut Liste €719
> pro Entwickler und Jahr, €21,570 über drei Jahre für ein Team von zehn
> ([Vergleich](docs/COMPARISON.md), Englisch). Wenn Ferris IDEA dir nützt, hilft ein Stern anderen, es zu
> finden, und [Sponsoring](https://github.com/sponsors/DamienDrash) hält das Projekt am Laufen.

<a id="parity-and-beyond"></a>
## Parität und mehr

### Parität: gemessen, nicht behauptet

Der Umfang von IntelliJ IDEA Ultimate ist als Checkliste mit 57 Funktionsbereichen aufgeschrieben. Ein
Bereich gilt erst dann als geprüft, wenn Ferris IDEA neben dem Original bedient wurde und die
Unterschiede festgehalten sind.

| Teil der IDE | Direkt verglichen | Noch offen |
|---|---|---|
| Projekte, Einstellungen, Editor, Suche, Tabs, lokale Historie | 14 von 15 | die kompatible Keymap des Originals |
| Code-Insight, Inspektionen, Quick Fixes, Navigation, Sprachen und Frameworks | 11 von 11 | |
| Datenbankwerkzeuge: SQL-Konsole, Datenbearbeitung, ER-Diagramme, Schemavergleich, Abfrageplan | 11 von 11 | |
| Debugger, Refactoring, Git, Terminal, Ausführen und Testen, HTTP-Client, Plugins, KI | 14 von 17 | KI-Assistent; Profiler, Container und Remote; Zusammenarbeit |
| Themes, Icons, Fensteraufbau | 3 von 3 | |
| **Alle Bereiche** | **53 von 57** | alle vier sind nutzbar, aber noch nicht verglichen |

Gewichtet danach, wie sehr ein Bereich im Alltag fehlen würde, ergibt das einen Feature-Presence-Score
von **98.5 %**. Der Score ist das eigene Maß dieses Projekts dafür, ob eine Funktion vorhanden und nutzbar
ist. Er misst weder Tiefe noch Feinschliff, und eine Zeile kann für viel stehen, etwa für ganz Java und
Kotlin. Die Zeilen, ihre Gewichte und die festgehaltenen Unterschiede:
[PARITY.md](docs/research/PARITY.md) (Deutsch).

### Mehr: was Ferris IDEA ergänzt

| Ergänzung | Was du davon hast | Status |
|---|---|---|
| **Die IDE als Werkzeuge für jeden Agenten** | Code-Insight, Debugger, Datenbanken, Git, Container und das Fenster selbst über MCP; auch ohne Fenster, über stdio oder als Container | Experimental |
| **Rechte, die ein Agent sich nicht selbst geben kann** | 21 Rechte pro Workspace und 4 pro Datenbankverbindung, alle außerhalb des Projekts; jeder ändernde Aufruf hinterlässt eine Zeile in einem lokalen Log | Experimental |
| **Agenten im Fenster** | Claude Code und Agenten über ACP in einer Sandbox und einem eigenen Git-Worktree, mit Change-Set-Review pro Hunk, Budgets und Zeitplänen | Experimental |
| **Planung neben dem Code** | Tickets als Textdateien mit Kanban-, Scrum-, Gantt-, Eisenhower-, Flow- und To-do-Boards, gemeinsam genutzt von Menschen und Agenten; Abgleich mit GitHub, GitLab, Jira und Linear | Experimental |
| **Projekt-Cockpit** | Flow, Agenten, Kosten und Pull Requests auf einer Seite, mit Schwellenwerten | Experimental |
| **Jede Fähigkeit als Befehl** | `ferris-idea <domain> <verb>` mit JSON-Ausgabe, stabilen IDs und einem Rust-SDK | Experimental |
| **Git-Aktionen, die du zurücknehmen kannst** | Reset, Merge, Rebase, Stash und Pull exakt rückgängig machen und wiederholen, einschließlich Stashes und lokaler Änderungen | Experimental |
| **Keine Bedingungen** | Apache-2.0, kein Konto, keine Testphase, keine Lizenzprüfung | Works |

<a id="ferris-idea-and-openidea"></a>
## Ferris IDEA und OpenIDEA

[OpenIDEA](https://github.com/l0ng-ai/openidea) ist ein weiteres Open-Source-Projekt, das die Arbeitsweise
von IntelliJ rund um Rust neu baut. Beide stehen unter Apache-2.0, beide sind jung, beide sind für die
Arbeit mit Agenten gebaut. Sie haben sich unterschiedlich entschieden:

| | Ferris IDEA | OpenIDEA |
|---|---|---|
| **Fenster** | nativ von Rust auf der GPU gezeichnet (GPUI), keine Web-Ansicht | Kern in Rust; die Oberfläche ist React und CodeMirror in der Web-Ansicht des Systems (Tauri) |
| **Gemessen an IntelliJ IDEA** | eine öffentliche Checkliste, 53 von 57 Bereichen direkt verglichen | ein veröffentlichter Benchmark für Tempo und Speicher; keine Funktions-Checkliste gefunden |
| **MCP-Werkzeuge für externe Agenten** | 505 | 69 dokumentiert |
| **MCP ohne laufende IDE** | ja: stdio oder ein Container | die App muss laufen; sie kann Projekte ohne Fenster bereitstellen |
| **Was ein Agent darf** | 21 Rechte pro Workspace, 4 pro Datenbankverbindung, Dry Runs, ein lokales Log ändernder Aufrufe | Server und einzelne Werkzeuge an oder aus, Projektvertrauen, eine Rückfrage vor Ausführen, Bauen und SQL |
| **SQL durch einen Agenten** | Lesen und Schreiben, jeweils mit eigener Berechtigung; Schreiben zeigt zuerst eine Vorschau | nur lesende Anweisungen, jede einzeln bestätigt |
| **Datenbanken** | ER-Diagramme, Abfrageplan, **Schemavergleich mit Migrationsskript**; MongoDB und Redis (Experimental) | ER-Diagramme, Abfrageplan, jeder JDBC-Treiber; keine nativen Treiber für MongoDB oder Redis |
| **Kubernetes** | eingebaut, über `kubectl` (Experimental) | über ein Plugin |
| **Tickets und Boards** | Kanban, Scrum, Gantt und mehr (Experimental) | keine gefunden |
| **Live zusammenarbeiten** | Projekträume mit Rollen und Rückgängig pro Person (In progress) | nichts gefunden |
| **Agenten im Fenster** | Claude Code und ACP-Agenten, Worktrees, Zeitpläne (Experimental) | Kommandozeilen- und ACP-Agenten, Worktrees, Automatisierungen |
| **Plattformen** | macOS auf Apple Silicon signiert; Linux-Pakete; Windows x64 als unsignierte Vorschau | **macOS, Windows und Linux**, x64 und arm64 |
| **Sprachwerkzeuge** | Server und Debugger installierst du | **aus der IDE installiert, über 60 Sprachen** |
| **Plugins** | WebAssembly-Sandbox, kein Marktplatz | WebAssembly-Sandbox, **mit Plugin-Katalog** |
| **Außerdem dabei** | | Coverage-Ansicht, Jupyter-Notebooks, Vim-Modus, Perforce, Updates aus der App heraus |

**Nimm Ferris IDEA**, wenn du Datenbankwerkzeuge und Refactorings willst, die mit dem Original verglichen
sind, einen Agenten, der die ganze IDE unter nachlesbaren Rechten bedient, und die Planung im selben
Fenster. **Nimm OpenIDEA**, wenn du heute unter Windows mehr als eine Vorschau brauchst, Sprachwerkzeuge, die sich selbst installieren,
oder einen Plugin-Katalog.

<sub>Gelesen am 2026-12-22 in README, Dokumentation und Quellcode von OpenIDEA bei Commit <a href="https://github.com/l0ng-ai/openidea/tree/b6a312223af44b14614c632310bc2d0ef60f8f22">b6a3122</a> (v0.1.62). „Nicht gefunden“ heißt: Die Dokumentation erwähnt es nicht. Die Zahl der Werkzeuge sagt nichts über die Tiefe. Ferris IDEA wurde nicht im Benchmark von OpenIDEA gemessen, deshalb vergleicht diese Seite kein Tempo. Quellen pro Zeile: <a href="docs/COMPARISON.md#ferris-idea-and-openidea">docs/COMPARISON.md</a> (Englisch). Etwas ist falsch oder veraltet? <a href="https://github.com/DamienDrash/ferris-idea/issues">Eröffne ein Issue</a>.</sub>

<a id="highlights"></a>
## Highlights

Jede Zeile trägt ein Statuswort; die Wörter sind unter [Funktionen](#features) erklärt.

- Umbenennen, Variable, Konstante und Methode extrahieren sowie Inline, über Dateigrenzen hinweg: **Works**
- Vervollständigung, Diagnosen, Quick Fixes und Navigation für Python, JavaScript und TypeScript, Java
  und Kotlin, über Language Server, die du selbst installierst: **Works**
- Debugger über DAP mit sechs Adaptern; Test-Runner mit Ergebnisbaum: **Works**
- Git von Status bis Rebase, mit Hooks: **Works**
- SQL-Konsole, Ergebnistabelle, Datenbearbeitung, Schemabaum, ER-Diagramme, Schemavergleich und
  Abfrageplan, im direkten Vergleich geprüft: **Works**; 13 Datenbank-Konnektoren live getestet: **Experimental**
- All das als MCP-Werkzeuge für einen Agenten, unter Rechten: **Experimental**
- Remote-Projekte über SSH mit einem Backend auf dem Host: **Experimental**
- Kein Konto und keine Lizenzprüfung im Produkt; beim statischen Lesen des Codes wurden weder Telemetrie
  noch eine Update-Prüfung gefunden

<a id="use-it-or-not-yet"></a>
## Jetzt nutzen oder noch nicht

**Probier Ferris IDEA aus, wenn**

- du die Arbeitsweise von IntelliJ mit Code und Datenbanken in einem quelloffenen, nativen Fenster willst;
- du mit Agenten baust und willst, dass sie einen Debugger, eine Datenbanksitzung und Refactorings statt
  einer Shell nutzen;
- du eine von Agenten geschriebene, spezifikationsgetriebene Codebasis lesen willst;
- du mit macOS auf Apple Silicon arbeitest (signierter Download oder Homebrew), oder mit Linux und
  ein Fenster akzeptierst, das dort noch nicht geprüft ist.

**Nutze es noch nicht, wenn**

- du eine IDE brauchst, die sich über Jahre im Alltag bewährt hat, oder eine Sprache außerhalb der beiden
  stabilen Workflows ohne Ecken und Kanten;
- du Windows nutzt und mehr als eine unsignierte Vorschau brauchst oder Linux und ein geprüftes Fenster brauchst;
- du einen Screenreader brauchst;
- du eine auditierte Sicherheitsgrenze zwischen einem Agenten und deinem Rechner brauchst.

<a id="what-it-costs-compared"></a>
## Was es im Vergleich kostet

| | Ferris IDEA | IntelliJ IDEA Ultimate | DataGrip | VS Code mit Copilot | Grok Build (früher Cursor) | Zed |
|---|---|---|---|---|---|---|
| Preis | **kostenlos** | €199 pro Jahr für Einzelpersonen (danach €159, €119); €719 pro Nutzer und Jahr für Organisationen | €109 pro Jahr für Einzelpersonen; €259 für Organisationen; kostenlos für nichtkommerzielle Nutzung | Editor kostenlos; Copilot Pro $10, Business $19 pro Platz und Monat | Plus $8 bis Ultra $200 pro Monat; Teams ab $30 pro Platz | Personal $0; Pro $10; Business $30 pro Platz und Monat |
| Drei Jahre, ein Entwickler | **€0** | €477 | €261 | $360 | $288 bis $1,080 | $0 bis $360 |
| Drei Jahre, Team von zehn | **€0** | €21,570 | €7,770 | $6,840 | $10,800 | $0 bis $10,800 |
| Open Source | **Apache-2.0** | nein | nein | Quellcode MIT, Produkt unter einer Microsoft-Lizenz; Copilot nein | nein | GPL-3.0-or-later |
| Konto | **keins** | für das Abo | für das Abo | für Copilot | ja | für gehostete KI |
| Telemetrie | **keine gefunden** im Code | standardmäßig aus, außer Fehlerberichten | erhoben unter der nichtkommerziellen Lizenz | an, bis man sie abschaltet | *unbekannt* | abschaltbar |
| KI | der Agent oder das Modell, das du mitbringst, über 505 MCP-Werkzeuge oder deinen eigenen Endpunkt | JetBrains AI (AI Pro €100 pro Jahr), eigene Schlüssel, Agenten | wie IntelliJ IDEA | Copilot, gehostet | gehostet | gehostet oder eigene Schlüssel |
| Datenbankwerkzeuge | eingebaut; SQL auf PostgreSQL und MySQL **Works** | eingebaut | Zweck des Produkts | *nicht geprüft* | *nicht geprüft* | *nicht geprüft* |

Preise, Pläne und Bedingungen, wie die Anbieter sie am 3. Dezember 2026 veröffentlicht haben: JetBrains in
Euro ohne Mehrwertsteuer, wie der Shop sie in Deutschland zeigte, die anderen in US-Dollar ohne Steuern;
drei Jahre zum Listenpreis bei jährlicher Abrechnung, ohne die von JetBrains angekündigten Preise ab dem
1. Februar 2027. Die Spalten kaufen nicht dasselbe: Im Preis von Ferris IDEA fehlt der KI-Anbieter, den du
selbst bezahlst. Den funktionalen Umfang von IntelliJ IDEA Ultimate nachzubauen ist das Ziel des Projekts,
keine vollendete Tatsache ([Entwicklungsstand](#development-status)). Ferris IDEA hat für Windows nur
eine Vorschau, ein nur auf macOS geprüftes Fenster, Screenreader-Unterstützung nur für Teile des Fensters, kein
Plugin-Ökosystem wie die etablierten IDEs, keinen privaten Support und Code, den kein Mensch ganz gelesen
hat. Jeder Preis mit seiner Quelle, das All Products Pack, JetBrains AI, Eclipse und Fleet:
**[docs/COMPARISON.md](docs/COMPARISON.md)** (Englisch).

<a id="whats-new-in-15"></a>
<a id="whats-new"></a>
## Was ist neu

Das aktuelle Release ist v1.16.0 (2026-12-26), ein Sicherheitsrelease: Aktualisiere darauf, wenn du eine
frühere Version nutzt. Was die Versionen seit 1.6 hinzugefügt haben, hat automatisierte Tests und ist noch
nicht Teil des direkten Vergleichs, deshalb ist jede Zeile **Experimental**. Vollständige Listen:
[CHANGELOG.md](CHANGELOG.md) (Englisch).

- **Git, das du zurücknehmen kannst** (1.15): Reset, Merge, Rebase, Cherry-Pick, Stash und Pull werden
  exakt rückgängig gemacht und wiederholt; Agenten nehmen ihre eigenen Git-Aktionen zurück, und das
  Umschreiben der Historie braucht ein eigenes Recht.
- **Line Authors** (1.15): neben jeder Zeile, welcher Agent sie geschrieben hat, oder du, oder unbekannt.
- **Themes** (1.15): Darcula, High Contrast und elf bekannte Farbpaletten, darunter Catppuccin, Dracula,
  Gruvbox, Nord, Solarized und Tokyo Night.
- **Abgleich mit Trackern** (1.14): Issues aus GitHub, GitLab, Jira Cloud und Linear neben deinen Tickets;
  zurückgeschrieben wird erst, nachdem du bestätigt hast.
- **Selbst hosten** (1.14, 1.15): eine einzige Konfigurationsdatei, ein Web-Client zum gemeinsamen
  Bearbeiten, Passkeys und OpenID Connect.
- **Budgets und Zeitpläne für Agenten** (1.10 bis 1.13): Obergrenzen für das, was Agenten zusammen
  ausgeben, und Aufgaben, die nach Uhrzeit, bei einem fehlgeschlagenen CI-Lauf oder bei einem
  Merge-Konflikt starten.
- **Change-Set-Review** (1.10): Nimm an oder lehne ab, was ein Agent geschrieben hat, pro Hunk, Datei oder
  Set; jeder gehostete Agent arbeitet in seinem eigenen Git-Worktree.
- **Tresor** (1.10 bis 1.12): Agenten nutzen Zugangsdaten, ohne sie zu sehen, auch aus 1Password und
  KeePassXC, und du erlaubst jede Nutzung.
- **Befehle und SDK** (1.7, 1.8): jede Fähigkeit als `ferris-idea <domain> <verb>`, Shell-Vervollständigung
  und ein Rust-SDK.

### Tickets und Boards in Bewegung

Die Animationen dieser Seite sind mit dem notarisierten Release-Build von v1.5.1 auf einem Demoprojekt aufgenommen.
Ein Skript hat das Fenster über dessen eigenen UI-Treiber gesteuert, und jedes Bild ist ein
`ferris-idea drive screenshot` des Fensters; nachträglich wurde nichts gezeichnet oder bearbeitet. Wie
sie entstanden sind: [docs/media/demos](docs/media/demos/README.md) (Englisch).

<p align="center">
  <img src="docs/media/demos/tickets-boards.webp" width="100%" alt="Animation des Tickets-Toolfensters in einem Demo-Shop-Projekt: die Ticketliste, dann das Kanban-Board mit den Spalten proposed, ready, assigned und in progress, das Scrum-Board mit Backlog, sprint-3-Gruppen, Burndown und Velocity-Balken, das Gantt-Diagramm mit kritischem Pfad und als verspätet markierten Balken sowie die Eisenhower-Matrix mit den Quadranten Do now, Plan, Hand off und Later; die Felder des ausgewählten Tickets bleiben rechts sichtbar">
</p>

<p align="center"><sub>List, Kanban, Scrum, Gantt und Eisenhower auf denselben 18 Demo-Tickets · <code>ferris-idea drive click id=tickets-view-…</code> · Release-Build v1.5.1, Ferris IDEA Dark, IDE-Zoom 80 %, 2026-12-01</sub></p>

**Aus 1.3 bis 1.5:**

- **Tickets und Boards:** View › Tool Windows › Tickets speichert die Tickets des Projekts als
  Textdateien und zeigt sie als Liste oder auf vier Boards: Kanban mit einer Spalte pro Zustand, Scrum
  mit Backlog, Iteration, Burndown und Velocity, Gantt mit kritischem Pfad und verspäteten Einträgen
  sowie eine Eisenhower-Matrix nach Priorität und Dringlichkeit. Agenten lesen und ändern dieselben
  Tickets über MCP (`ticket_board`, `ticket_scrum`, `gantt_schedule`, `ticket_eisenhower`); ändert ein
  Agent die Priorität oder ein Planungsfeld, wartet die Änderung auf deine Bestätigung im Fenster.
- **Ticket verschieben:** Move to im Ticketdetail bietet nur die Zustände an, die die Zustandstabelle
  von der aktuellen Stelle aus erlaubt; auf dem Kanban-Board lässt sich eine Karte auch in eine andere
  Spalte ziehen, und ein abgelehnter Wechsel nennt den Grund. Spalten haben ein WIP-Limit mit − und +.
- **Inline-KI-Vorschläge, Wort für Wort:** ⌥→ übernimmt das nächste Wort, ⌘→ den Rest der Zeile, Tab
  alles. Die Vervollständigung kann ein eigenes Modell und einen eigenen Endpunkt nutzen, zum Beispiel
  ein kleines lokales Code-Modell, und die Fill-in-the-Middle-Form der Completions-API. Es wird nichts
  gesendet, bevor du den Assistenten einschaltest und einen Endpunkt angibst.
- **Zoom IDE:** ⌃⌥= und ⌃⌥- zoomen jedes Fenster als Ganzes in Schritten von 50 bis 200 %, ⌃⌥0 setzt
  zurück; die Statusleiste zeigt den Zoom, solange er nicht 100 % ist.
- **Agents-Tab** in AI Chat: Claude Code und Agenten über ACP laufen im Fenster mit Zustand, Modi und
  Modellen; frühere Claude-Code-Sitzungen gehen mit Continue weiter. Eine neue Sitzung startet in dem
  Modus des Agenten, der vor Änderungen fragt; ein Modus ohne Rückfragen ist allein deine Wahl.
- **Send to Claude Code** schickt die ausgewählten Zeilen an das mit dem Projekt verbundene Claude Code.
- **AI Chat:** „+“ und @ hängen Dateien, die Deklaration eines Symbols, einen Commit oder die
  Projektstruktur als sichtbare Chips an; Regenerate fragt erneut, ‹ › blättert durch die Antworten.
- **Run Anything** (zweimal Control), **Befehle in Search Everywhere** (`/fi` Tab öffnet Files) und das
  **Projekt-Cockpit** (View › Tool Windows › Cockpit).
- **Capability Registry:** `ferris-idea capabilities` und das MCP-Werkzeug `capabilities` listen jede
  Operation mit stabiler ID, Schemas, Effekten und Rechten.
- **Installation:** Homebrew-Cask für macOS und Linux-Pakete (AppImage, Debian-Paket, Archiv) bei jedem
  Release.

Weitere Animationen: [What's New](README.md#whats-new) (Englisch).

<a id="what-an-agent-can-do-with-it"></a>
## Was ein Agent damit tun kann

**IDE AI harness** ist unser Begriff für eine IDE, die ihre eigenen Operationen KI-Agenten als
typisierte Werkzeuge anbietet: Refactorings, den Debugger, Datenbanksitzungen, Versionskontrolle,
Run Configurations, das Fenster selbst.

In Ferris IDEA prüft jedes Werkzeug, das etwas ändert, ein Recht, das du vergibst; ein Teil der
Werkzeuge zeigt standardmäßig zuerst eine Vorschau, und jeder ändernde Aufruf hinterlässt eine Zeile in
einem lokalen Log. Die Schleife des Agenten und sein Modell bleiben draußen: Ferris IDEA liefert weder
einen Agenten noch ein Modell mit. Es stellt die Werkzeuge bereit, die Prüfungen und ihre Grenzen und
das Fenster, in dem du zusiehst und nachprüfst.

```mermaid
flowchart TB
    agent["KI-Agent<br/>beliebiger MCP-Client, dein Modell"]
    you["Du"]
    subgraph ide["Ferris IDEA"]
        mcp["MCP-Server<br/>stdio oder HTTP auf 127.0.0.1"]
        gate{"Recht oder Datenbank-<br/>berechtigung vergeben?<br/>Projekt vertraut?"}
        svc["IDE-Dienste<br/>Code-Insight · Refactoring · Debugger<br/>Datenbanken · Git · Ausführen · Terminal"]
        win["Fenster<br/>Editoren und Toolfenster"]
        log[("Log ändernder Aufrufe<br/>.ferris-idea/agent-log.jsonl")]
    end
    agent <-->|"Werkzeugaufruf, Ergebnis oder Ablehnung"| mcp
    mcp --> gate
    gate -->|"ja"| svc
    gate -.->|"nein: nennt das fehlende Recht"| mcp
    svc --> win
    mcp -.->|"jeder ändernde Aufruf, auch abgelehnte"| log
    you -->|"vergibt Rechte, vertraut Projekten"| gate
    you <-->|"sieht zu, bearbeitet, prüft"| win
```

<sub>Der Weg eines Werkzeugaufrufs. Dateien lesen und Vorschauen brauchen kein Recht. Ein Werkzeug mit Dry Run zeigt eine Vorschau, solange der Aufruf nichts anderes sagt. Gestrichelte Linien: nicht jeder Aufruf nimmt sie. Was die Schranke nicht abdeckt, steht unter <a href="#what-the-model-does-not-cover">Was das Modell nicht abdeckt</a>.</sub>

<a id="try-it-in-five-minutes"></a>
### In fünf Minuten ausprobieren

Aus dem Quellcode bauen und an Claude Code anbinden:

```sh
cargo build -p ferris-idea
claude mcp add ferris-idea -- "$PWD/target/debug/ferris-idea" mcp /path/to/project
```

Für jeden anderen MCP-Client derselbe Server als Konfigurationseintrag:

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
> Das Projekt wird mit Claude Code entwickelt und von Hand getestet. Die Zeile `claude mcp add` ist die
> Syntax dieses Clients. Andere Clients sollten mit dem Eintrag oben funktionieren, sind aber noch nicht
> getestet.

| Zugang | Befehl oder Adresse | Status |
|---|---|---|
| MCP über stdio, ohne Fenster | `ferris-idea mcp <directory> [--trust]` | Works |
| Ein Werkzeugaufruf aus einer Shell | `ferris-idea call <directory> <tool> ['<json>']` | Works |
| Agent-Benchmark aufgezeichneter Werkzeugskripte, Bericht als JSON | `ferris-idea agent-bench [<tasks folder>] [--out <file>]` | Experimental |
| MCP über HTTP aus dem laufenden Fenster, mit deinem ungespeicherten Editortext | `http://127.0.0.1:<port>/mcp`, Bearer-Token pro Start | Experimental |
| Das Fenster aus einer Shell steuern: Fensterbefehle, Klicks auf annotierte Elemente, Tippen in Editoren und Popups, Fenster-Screenshots auf macOS | `ferris-idea drive <verb> …` | Experimental |

MCP über HTTP ist standardmäßig aus. Du schaltest es in Settings › Tools › AI Assistant › „Serve MCP to
local agents over HTTP“ ein; es startet sofort, ohne Neustart. Das laufende Fenster schreibt dann Adresse
und Token nach `mcp-http/<pid>.json` in deinem Einstellungsordner. Kopiere dieses Token nicht in ein
Issue oder einen Chat. Der Server bietet nur Werkzeuge an: keine MCP-Ressourcen, Prompts, Sampling oder
Elicitation.

Was ein Agent damit tut, in fünf Schritten. Jedes Werkzeug lässt sich aus einer Shell mit
`ferris-idea call` ausprobieren.

1. **Eine semantische Vorschau.** `rename_symbol` antwortet mit den Änderungen, die es dateiübergreifend
   vornehmen würde; ein Dry Run ist der Standard.
2. **Die Schranke.** Derselbe Aufruf mit `"dry_run":false` und ohne das Recht `write` wird abgelehnt, und
   die Ablehnung nennt den Eintrag, den du hinzufügen musst.
3. **Der Debugger.** `set_breakpoint`, `debug_start` und `debug_evaluate` halten ein Programm an einer
   Zeile an und liefern den Wert einer Variablen.
4. **Eine Datenbank.** Eine Verbindung, die das Projekt beschreibt, gibt einem Agenten nichts, bevor du
   sie freigibst. In einem Projekt, dem du nicht vertraust (`ferris-idea trust add ~/shop`), wird die
   Verbindung nicht einmal geöffnet. In einem vertrauten Projekt nennt die Ablehnung den Eintrag, den du
   hinzufügen musst (echte englische Ausgabe des Programms):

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

   Nachdem du diesen Eintrag hinzugefügt hast, liefert die Abfrage typisierte Zeilen. Eine Anweisung,
   die Daten ändert, wird nur in der Vorschau gezeigt, und mit `apply: true` wird sie abgelehnt, weil du
   nur Lesen erlaubt hast und die Verbindungsdatei des Projekts nicht mehr zulässt.
5. **Das Protokoll.** Jeder dieser Aufrufe hat eine Zeile im Log des Workspace hinterlassen, auch die
   abgelehnten. Die Zeile enthält Längen und Klassen, nie die Anweisung selbst.

Weitere echte Ausgaben (die Abfrage mit Ergebnis, Dateien, Programme, zurückgehaltene Geheimnisse):
[Try It in Five Minutes](README.md#try-it-in-five-minutes) (Englisch).

<a id="how-it-differs"></a>
### Worin es sich unterscheidet

| Verglichen mit | Der Unterschied |
|---|---|
| Einer IDE mit Chat-Panel | Dort ist der Assistent eine Funktion in der IDE. Hier ist die IDE das Instrument des Agenten: Jeder externe Agent steuert sie über ein Protokoll, das Chat-Panel ist optional. |
| Einem Agenten, der Dateien über eine Shell bearbeitet | So ein Agent sieht Text und Exit-Codes. Hier bekommt er die Semantik des Projekts („benenne dieses Symbol um“, „wer ruft das auf“, „halte an dieser Zeile an und lies die Variable“) und Rechte pro Operation statt pro Shell-Befehl. |
| Einer Language-Server-Brücke | Eine Brücke macht zugänglich, was ein Language Server über Code weiß. Hier decken die Werkzeuge auch Debugger, Datenbanken, Versionskontrolle, Ausführen und Testen, den HTTP-Client, Container und Remote-Hosts ab. |
| Einem MCP-Toolkit auf Basis von Language Servern | So ein Toolkit gibt einem Agenten Werkzeuge auf Symbolebene ohne Fenster. Ferris IDEA ist die IDE selbst: die Operationen, die ein Mensch im Fenster nutzt, während dieser Mensch im selben Fenster zusieht. |

Das sind Unterschiede im Design. Ob sie Agenten messbar besser machen, ist noch nicht gezeigt; ein
Benchmark ist **Planned**.

<a id="what-an-agent-can-use"></a>
### Was ein Agent nutzen kann

Der Weg für Agenten ist insgesamt **Experimental**: nutzbar, durch Protokolltests getestet, Handtests
stehen aus. Das gilt für jede Zeile, egal welchen Status dieselbe Funktion im Fenster unter
[Funktionen](#features) hat. Das Fenster lässt sich teilweise über Werkzeuge steuern (**Experimental**):
Fensterbefehle, Screenshots sowie Klicks und Tasten auf Elementen, die ihre Effekte deklarieren.

Gruppiert nach den Domänen der Capability Registry: `ferris-idea capabilities <domain>` listet sie mit
Schemas, Effekten und Rechten. Jedes Werkzeug gehört zu einer Domäne, und die Domänen ergeben zusammen die
unter [Entwicklungsstand](#development-status) gezählten Werkzeuge. Gezählt mit v1.15.1 am 2026-12-22.
Eine Anzahl sagt nichts über die Tiefe.

| Domäne | Inhalt | Werkzeuge |
|---|---|---|
| `workspace` | Dateien, Suche, lokale Historie, Lesezeichen, TODO | 33 |
| `code` | Code-Insight und Inspektionen über die Language Server, die du installiert hast, Refactoring, Code-Aktionen, Formatierung, Change Sets | 80 |
| `git` | von Status bis Rebase, mit Hooks und Konflikten | 40 |
| `debug` | Breakpoints, Schrittweise Ausführung, Variablen, Auswerten | 27 |
| `database` | Schemas, SQL, Daten, Vergleich, Export | 42 |
| `execution` | Run Configurations, Build, Terminal, Umgebungen, Profiler | 39 |
| `web` | HTTP-Client, Endpunkte | 7 |
| `containers` | Docker und Kubernetes | 18 |
| `remote` | SSH-Hosts, Remote-Projekte, Pairing, Projekträume | 60 |
| `ui` | das Fenster und seine Toolfenster, Tickets und Planung, das Cockpit, der Agents-Tab und der KI-Assistent, Einstellungen, Plugins, der UI-Treiber (`ui_*`) | 159 |

Wenn ein MCP-Client startet, zeigt `tools/list` einen Kern von neun Werkzeugen, darunter `find_tools`,
das die anderen nach Aufgabe findet; `?tools=all` in der HTTP-Adresse oder `--tools all` auf der
Kommandozeile listet alle Werkzeuge auf einmal.

<a id="what-keeps-you-in-control"></a>
### Was dir die Kontrolle lässt

- **Rechte pro Workspace.** Dateien des Workspace lesen und Vorschauen sind frei. Jedes Werkzeug, das
  etwas ändert (Projektdateien, das Repository, deine Einstellungen, den Zustand des Fensters, einen
  Prozess, eine Datenbank), prüft eines von 21 Rechten: `write`, `vcs-write`, `run`, `http`, `debug`,
  `remote`, `ssh`, `trust`, `quit`, `terminal-read`, `ports`, `ui`, `secret-read`, `settings`,
  `recent-projects` (die Ordner deiner anderen zuletzt genutzten Projekte lesen), `agents` (die
  Coding-Agenten starten und steuern, die du für den Agent-Host eingerichtet hast), `vault` (Einträge im
  internen Tresor ablegen, nie einen Wert lesen), `ticket-write` (Tickets anlegen, kommentieren und
  verschieben), `portfolio` (die wichtigsten Werte der anderen Projekte deines Portfolios lesen,
  standardmäßig aus), `audit-read` (das Audit-Log eines Servers lesen, standardmäßig aus), `vcs-history`
  (die Git-Historie umschreiben: Reset, Rebase, Branches löschen; standardmäßig aus). Eine Tabelle hat pro Werkzeug eine Zeile, die nennt, was es ändert und welche Rechte es
  prüft, und Tests schlagen fehl für ein Werkzeug ohne Zeile und für eine Änderung ohne Recht
  ([SPEC-0053](docs/specifications/SPEC-0053-agent-permissions.md)).
- **Eine Projektdatei gibt einem Agenten nie etwas.** Rechte und Datenbankberechtigungen liegen in
  `agent-permissions.toml` in deinem Einstellungsordner. Eine Datei des Projekts kann einem Agenten
  etwas wegnehmen, nie geben, und kein MCP-Werkzeug schreibt die Datei mit den Freigaben
  ([ADR-0031](docs/adr/0031-project-files-never-grant-agents.md)).
- **Datenbankberechtigungen gehören dir.** Jede Verbindung hat vier (`read-schema`, `read-data`,
  `modify-data`, `modify-schema`). Du vergibst sie pro Workspace, Verbindung und Ziel; standardmäßig ist
  nichts vergeben, auch Lesen nicht. Die Verbindungsdatei des Projekts kann sie nur einschränken. Ändert
  das Projekt, wohin eine Verbindung führt, gilt deine Freigabe nicht mehr. Eine Anweisung, die Daten
  oder Schema ändern kann, läuft nur mit `apply: true`. Eine Datei-Datenbank liegt im Workspace, oder du
  hast genau diese Datei freigegeben ([SPEC-0012](docs/specifications/SPEC-0012-sql-over-mcp.md)).
- **Erst die Vorschau, bei einem Teil der Werkzeuge.** 143 Werkzeuge haben einen Parameter `dry_run` und
  handeln nur mit `dry_run: false`; die Datenbankwerkzeuge zeigen eine Vorschau, bis der Aufruf
  `apply: true` sagt (gezählt aus der Capability Registry von v1.5.1, 2026-12-01).
- **Projektvertrauen.** In einem nicht vertrauten Projekt ist Ferris IDEA so gebaut, dass es keinen Code
  des Projekts ausführt, egal welche Rechte vergeben sind, und jedes Werkzeug ablehnt, das eine
  Verbindung des Projekts nennt ([SPEC-0278](docs/specifications/SPEC-0278-project-trust-and-safe-mode.md)).
- **Genaue Ablehnungen.** Ein abgelehnter Aufruf nennt das Recht und den Eintrag, den du hinzufügen
  musst, und sagt, dass niemand gefragt wurde. Über HTTP fragt stattdessen das Fenster dich: Deny, Allow
  Once oder Always for This Workspace (bei einer Datenbank: Always for This Connection). Ohne Fenster wird
  der Aufruf abgelehnt.
- **Geheimnisse nach Dateiname.** `.env`-Dateien, Schlüssel, Keystores und Ähnliches werden ohne
  `secret-read` zurückgehalten. Datenbankpasswörter und API-Schlüssel bleiben im Schlüsselbund des
  Betriebssystems und werden nie zurückgegeben.
- **Ein lokales Log jedes ändernden Aufrufs.** Jeder Aufruf eines Werkzeugs, das etwas ändert, hängt eine
  Zeile an `.ferris-idea/agent-log.jsonl` an, abgelehnte Aufrufe und Dry Runs eingeschlossen, und das
  tut auch jeder Aufruf, der eine Datenbankverbindung nutzt, selbst wenn er nur liest. Die Zeile nennt
  das Werkzeug, was es ändert, die geprüften Rechte und das Ergebnis. Sie enthält nie Dateiinhalte,
  Anweisungen, Befehle oder Werte.

<a id="what-the-model-does-not-cover"></a>
### Was das Modell nicht abdeckt

> [!CAUTION]
> **Lies das, bevor du `run` vergibst und bevor du einen Agenten mit einem Projekt verbindest, das du
> nicht selbst geschrieben hast.** Mit `run` startet ein Agent in einem vertrauten Projekt Programme als
> du. Es gibt keine Sandbox.

- **Keine Sandbox für das, was ein Agent startet.** Es gibt keine Allow-Listen pro Befehl. Eine Sandbox
  für Agent-Prozesse existiert (Seatbelt auf macOS, Landlock auf Linux, MCP `sandbox_policy`), aber mit
  `run` gestartete Programme laufen noch nicht darin. *Planned: sie darin starten.*
- **Manche Werkzeuge, die nur lesen, starten ohne Recht ein Programm oder erreichen einen deiner
  Dienste.** Language Server starten allein aufgrund des Projektvertrauens. Das gilt auch für den
  eigenen Formatter und Linter des Projekts (`format_file`, `prettier_file`, `eslint_file`,
  `optimize_imports`), auch im Dry Run. Commit-Hooks laufen unter `vcs-write`. Prozesse auflisten und die
  Docker Engine oder einen Kubernetes-Cluster lesen braucht kein Recht. Das ist als offen für eine
  spätere Entscheidung festgehalten (SPEC-0053, behavior 14).
- **Die Regel „jede Änderung prüft ein Recht“ wird durch Tests gesichert, die den Quellcode der Werkzeuge
  lesen.** Sie belegen, dass eine Prüfung im Code eines Werkzeugs steht, nicht, dass jeder Pfad sie
  erreicht. Zwei markierte Ausnahmen brauchen kein Recht: der Not-Halt des UI-Treibers und
  `local_history`, das nur die eigene Aufzeichnung von Ferris IDEA schreibt.
- **SQL wird nach seinem Text eingeordnet.** Eine Funktion oder View der Datenbank selbst, die beim Lesen
  Daten ändert, wird nicht erkannt; dort ist die Nur-Lese-Sitzung die zweite Verteidigungslinie.
- **Das Log ist eine Aufzeichnung, kein Beweis.** Es ist eine einfache lokale Datei, die ein mit `run`
  gestartetes Programm verändern könnte, und es enthält nicht, was geschrieben wurde, nur dass ein Aufruf
  etwas geändert hat.
- **Dry Run gibt es nicht überall.** Werkzeuge ohne ihn handeln sofort, wenn das Recht vergeben ist, zum
  Beispiel `rename_file`, `git_create_branch` und `git_stash`. *Planned: ein Dry Run für die übrigen
  schreibenden Werkzeuge.*
- **Geheimnisse werden nur am Dateinamen erkannt.** Ein Geheimnis in einer Datei mit gewöhnlichem Namen
  wird nicht erkannt. Ausgaben von Programmen und HTTP-Antworten werden nicht gefiltert.
- **Der HTTP-Transport ist standardmäßig aus.** Du schaltest ihn in Settings › Tools › AI Assistant ein
  (Einstellung `mcp.http`). Dann lauscht er nur auf Loopback, auf einem zufälligen Port, mit einem neuen
  Token pro Start und Prüfungen von `Host` und `Origin`. Das Token liegt in einer Datei, die nur dein
  Benutzer lesen kann; das heißt, jeder Prozess, der als du läuft, kann es lesen. Ein Agent kann den
  Transport über MCP abschalten, nie einschalten.
- **Inhalte als nicht vertrauenswürdig zu markieren verhindert keine Prompt Injection.** 334 der 433
  Werkzeugbeschreibungen sagen dem Agenten, dass das, was das Werkzeug liefert (Dateien,
  Terminalausgabe, Datenbankzeilen, Web-Antworten, Tickettext), Daten sind, nie Anweisungen (gezählt in
  `tools/list` von v1.5.1, 2026-12-01). Ein Agent kann trotzdem Anweisungen folgen, die er dort liest.
- **Der UI-Treiber erreicht nur, was seine Effekte deklariert.** Externe Clients führen Fensterbefehle
  aus, machen Fenster-Screenshots (macOS), klicken annotierte Elemente an und tippen in Editoren und
  Popup-Felder; eine Taste oder ein Ablageziel ohne deklarierten Effekt antwortet mit `undeclared`,
  Scrollen mit `unsupported`. Einstellungsseiten für KI und Vertrauen, Berechtigungsfragen und Paste
  bleiben dem Nutzer vorbehalten. *In progress: Annotationen für weitere Ansichten.*
- **Kein externes Security-Review** wurde durchgeführt.

Melde ein Sicherheitsproblem vertraulich: [SECURITY.md](SECURITY.md) (Englisch). Spezifikationen
(Englisch):
[Agent-Rechte](docs/specifications/SPEC-0053-agent-permissions.md) ·
[MCP über HTTP](docs/specifications/SPEC-0221-mcp-http-transport.md) ·
[UI-Treiber](docs/specifications/SPEC-0319-ui-driver.md) ·
[SQL über MCP](docs/specifications/SPEC-0012-sql-over-mcp.md)

<a id="what-leaves-your-machine"></a>
### Was deinen Rechner verlässt

Aus eigenem Antrieb schickt Ferris IDEA nichts: Es hat kein Konto und keine Lizenzprüfung, und beim
statischen Lesen des Codes wurden weder Telemetrie noch eine Update-Prüfung gefunden (nicht durch
Beobachten des Netzwerkverkehrs des laufenden Fensters bestätigt). Werkzeuge, die es in einem vertrauten
Projekt für dich startet, etwa Language Server, Build-Werkzeuge und Paketmanager, können selbst das
Netzwerk nutzen. Dein Agent ist ein eigenes Programm: Was er über die Werkzeuge liest, einschließlich
Zeilen einer verbundenen Datenbank, geht an seinen Modellanbieter, zu dessen Bedingungen.

<a id="features"></a>
## Funktionen

Statuswörter, nach Reife geordnet (sie bleiben in dieser Übersetzung englisch):

| Statuswort | Bedeutung |
|---|---|
| **Works** | umgesetzt, getestet, heute nutzbar |
| **Experimental** | umgesetzt, unvollständig oder instabil |
| **In progress** | Code auf `main`, noch nicht nutzbar |
| **Planned** | geplant, noch kein Code |
| **Not planned** | per Entscheidung außerhalb des Umfangs |

Works heißt: Die Funktion hat ihre Tests bestanden und, wo die Anmerkungen es sagen, einen direkten
Vergleich mit der Referenz, der benannte Abweichungen festgehalten hat. Es heißt nicht „ausgereift“.

Eine Sprachfunktion braucht den Language Server für diese Sprache, den du selbst installierst; Ferris
IDEA findet installierte Server und nennt den Installationsbefehl für einen fehlenden. Vollständige
Listen pro Version: [CHANGELOG.md](CHANGELOG.md) (Englisch). Belege pro Zeile:
[FEATURE_MATRIX.md](docs/research/FEATURE_MATRIX.md) und [PARITY.md](docs/research/PARITY.md)
(Deutsch). Die ausführlichen Tabellen zu jeder Funktion: [Features](README.md#features) (Englisch).

| Bereich | Status |
|---|---|
| Editor | Works; TODO, Lesezeichen und Dateieigenschaften Experimental |
| Code-Insight für Python, JavaScript/TypeScript, Java/Kotlin, SQL, Go, Rust, C und C++, PHP, Ruby, HTML, CSS | Works |
| Andere Sprachen über ihre Server | Experimental |
| Refactoring | Works für Umbenennen, Extrahieren und Inline; der Rest Experimental |
| Ausführen, Debuggen, Testen | Works; der Profiler Experimental |
| Versionskontrolle | Works; Changelists Experimental |
| Datenbankwerkzeuge | Works; Konnektoren, die nie gegen ein echtes System liefen, In progress |
| HTTP-Client, Terminal | Works |
| Container, Kubernetes | Experimental |
| Tickets, Planung, Cockpit | Experimental |
| Remote-Entwicklung | Experimental |
| Plugins | Works, ohne Marktplatz |
| KI-Assistent, Agents-Tab, Inline-Vervollständigung | Experimental |
| Zusammenarbeit, Mobil-Apps, Web-Client | In progress |

<p align="center">
  <img src="docs/images/shot-2-database.png" width="100%" alt="Fenster von Ferris IDEA mit einer SQL-Konsole, die orders und customers verknüpft, darunter die Ergebnistabelle mit vier Zeilen aus customer, orders und spent, rechts das Database-Toolfenster mit einem SQLite-Schemabaum mit Tabellen, Spalten, Schlüsseln, einem Index und Views">
</p>

<p align="center"><sub>SQL-Konsole, Ergebnistabelle und Schemabaum auf einer SQLite-Beispieldatenbank · Demoprojekt · Theme Ferris IDEA Dark · Debug-Build von Commit <code>970f18e3</code>, 2026-11-14</sub></p>

<a id="database-tools"></a>
### Datenbankwerkzeuge (SQL-Client)

Jede Datenbankzeile der Checkliste des Projekts ist im direkten Vergleich mit der Referenz gegen lokale
PostgreSQL-, MySQL- und MariaDB-Server und SQLite geprüft, mit benannten Abweichungen.

| Funktion | Status | Anmerkungen |
|---|---|---|
| SQL-Konsole mit Vervollständigung, Inspektionen, Abfrageverlauf | Works | im direkten Vergleich geprüft |
| Ergebnistabelle: Sortieren, Filtern, Seiten, Datensatzansicht, Copy as (10 Formate), Export | Works | im direkten Vergleich geprüft |
| Datenbearbeitung: Zellen, Zeilen, DML-Vorschau, manuelle Transaktionen mit Savepoints, Tabelle kopieren | Works | im direkten Vergleich geprüft |
| Aufteilen von SQL-Skripten für 7 Dialekte | Works | im direkten Vergleich geprüft; SQL Server `GO` und Oracle `/` nur durch Tests |
| Verbindungen: Profile, Passwörter im Schlüsselbund des Betriebssystems, TLS, SSH-Tunnel | Works | im direkten Vergleich geprüft; SSH mit Schlüsseln oder dem Agent, nie mit Passwort |
| Schemabaum mit Schlüsseln und Indizes, Show DDL | Works | im direkten Vergleich geprüft |
| ER-Diagramme mit Export | Works | im direkten Vergleich geprüft; Schlüsselnotation statt Klassendiagramm |
| Datenbank-Refactorings: Tabelle oder Spalte umbenennen, Spaltentyp ändern | Works | im direkten Vergleich geprüft |
| Schemavergleich mit Migrationsskript | Works | im direkten Vergleich geprüft |
| Abfrageplan | Works | im direkten Vergleich geprüft |
| Live getestete Konnektoren: 13 | Experimental | PostgreSQL, MySQL, MariaDB, SQLite, SQL Server, Oracle, DuckDB, CockroachDB, TiDB, TimescaleDB, YugabyteDB, MongoDB, Redis |
| Eingebaute, aber nie gegen das echte System gelaufene Konnektoren: 28 | In progress | Cloud- und kostenpflichtige Systeme |
| MongoDB und Redis: Profile, Konsolen, Browser-Baum, Export | Experimental | |

Oracle braucht einen installierten Oracle Instant Client.

<a id="languages"></a>
### Code-Insight nach Sprache

| Sprache | Status | Anmerkungen |
|---|---|---|
| **Python**: pyright; Interpreter und virtuelle Umgebungen, Pakete, debugpy, ruff oder black | Works | fünf benannte Abweichungen akzeptiert |
| **JavaScript und TypeScript**: typescript-language-server; Node, Paketmanager, Vitest und Jest, ESLint, Prettier | Works | benannte Abweichungen akzeptiert |
| **Java und Kotlin**: jdtls, kotlin-language-server; Build und Tests mit Maven und Gradle, Generate, Optimize Imports | Works | |
| **SQL**: eigene Vervollständigung und Inspektionen von Ferris IDEA | Works | |
| **Go, Rust, C und C++, PHP, Ruby, HTML, CSS** | Works | im direkten Vergleich geprüft mit gopls, rust-analyzer, clangd, intelephense, ruby-lsp und den HTML- und CSS-Servern; benannte Abweichungen |
| **JSON, XML, YAML, Markdown, TOML, Shell, Dockerfile, Groovy, Scala, SCSS, Less, Swift, Lua, R** | Experimental | Server registriert und Syntaxhervorhebung; nicht weiter geprüft |
| **Frameworks**: Spring-Bean-Modell, HTTP-Endpunkte, Beans und Konfigurationsschlüssel für Jakarta EE, Quarkus, Micronaut | Works | im direkten Vergleich geprüft |

<a id="ai-features"></a>
### Plugins, KI-Assistent und Agenten

| Funktion | Status | Anmerkungen |
|---|---|---|
| Plugins als WebAssembly-Module in einer Sandbox mit Fuel- und Speichergrenzen: Aktionen, Inspektionen mit Quick Fixes, Vervollständigung, Dateitypen, Toolfenster | Works | im direkten Vergleich geprüft; kein Marktplatz, keine automatischen Updates |
| Plugins der Referenz-IDE laden | Not planned | |
| AI Chat: gestreamte Antworten, Explain Code, mit „+“ oder @ gewählte Anhänge als maskierte Chips, Regenerate mit ‹ › | Experimental | standardmäßig aus |
| KI-Endpunkt: jede OpenAI-kompatible URL oder das eigene Kommandozeilenprogramm des Anbieters; Einstellungen mit Apply und Revert, ein gespeicherter Schlüssel maskiert mit Replace und Remove | Experimental | kein Anbieter eingebaut; der Schlüssel bleibt im Schlüsselbund des Betriebssystems |
| Inline-Vervollständigung: graue Vorschläge am Cursor, ⌥→ Wort, ⌘→ Zeile, Tab alles; eigenes Modell und eigener Endpunkt; Fill-in-the-Middle | Experimental | standardmäßig aus |
| Agents-Tab: Claude Code und Agenten über ACP laufen im Fenster mit Zustand, Modi und Modellen; jede Bearbeitung und jeden Befehl annehmen oder ablehnen; einen Durchgang rückgängig machen; frühere Claude-Code-Sitzungen fortsetzen | Experimental | eine neue Sitzung startet im Modus, der vor Änderungen fragt |
| Claude Code mit dem Fenster als seiner IDE verbunden; Send to Claude Code | Experimental | |

Assistent und Agenten senden nichts, bevor du sie einschaltest und einen Endpunkt angibst oder einen
Agenten startest.

<a id="remote-development"></a>
## Remote-Entwicklung

| Funktion | Status |
|---|---|
| Remote-Host-Toolfenster über das `ssh` des Systems: Durchsuchen, Bearbeiten mit Upload beim Speichern, SSH-Terminal; Dateien zwischen Project-Baum und Host ziehen, ohne je eine Datei zu ersetzen | Experimental |
| Remote-Projekte: ein Ordner auf einem SSH-Host als Projektfenster; `ferris-idea serve` auf dem Host verwaltet die Dokumente, das Fenster verbindet sich mit Replay neu | Experimental |
| Remote-Debugging auf dem Host | In progress |
| Container, Kubernetes-Pods, WSL und Hosts ohne SSH als Projekt-Hosts | In progress |
| Gekoppelte Geräte: Kopplung per QR- oder Kurzcode, Rechte pro Gerät, Widerruf | In progress |

> [!NOTE]
> Die kryptografischen Primitive stammen aus Bibliotheken Dritter (`snow`, `libcrux-ml-kem`, `ring`,
> `rustls`). Wie sie kombiniert werden, der hybride Noise-Handshake und die hybride TLS-Gruppe, ist
> eigener Code dieses Projekts und wurde nicht unabhängig auditiert. Verlass dich nicht darauf, dass
> diese Wege etwas Wichtiges schützen, bis jemand Unabhängiges sie geprüft hat.

Was der Code durchsetzen soll:

- **Jedes `ssh`, das Ferris IDEA startet.** Der Schlüsselaustausch ist auf hybride Post-Quanten-Verfahren
  beschränkt (bevorzugt `mlkem768x25519-sha256`, `sntrup761x25519-sha512` für OpenSSH 9.0 bis 9.8), mit
  strikter Host-Key-Prüfung und Batch-Modus. Ein Host, der keines davon anbietet, wird mit einer Meldung
  abgelehnt; `FERRIS_IDEA_SSH_KEX=mlkem` erlaubt nur ML-KEM. Code: `crates/remote/src/pq.rs`. Eine
  Ausnahme ist standardmäßig aktiv: Git über SSH zu Azure-DevOps-Hosts darf nach den Post-Quanten-Verfahren
  auf zwei klassische Diffie-Hellman-Gruppen zurückfallen (Einstellung
  `git.ssh.allowClassicKexForAzureDevOps`, `crates/remote/src/pq_git.rs`).
- **Gekoppelter Kanal.** Noise `XXpsk3` bei der ersten Kopplung und danach `XKpsk3`, immer hybrid mit
  ML-KEM-1024, ohne Aushandlung; gegenseitige Authentifizierung über fest hinterlegte statische
  Schlüssel; lauscht auf `127.0.0.1`, solange du das Netzwerk nicht erlaubst. Code:
  `crates/pairing/src/noise.rs`.
- **WebSocket-Endpunkt.** Nur TLS 1.3, nur die Schlüsselaustauschgruppe X25519MLKEM768, Prüfungen von
  Origin und Host, Authentifizierung vor dem Projektzugriff. Code: `crates/web/src/tls.rs`,
  `crates/web/src/pq.rs`.
- **Lokales MCP über HTTP.** Standardmäßig aus; nur du schaltest es in den Einstellungen ein. Nur
  Loopback, zufälliger Port, Bearer-Token pro Start, Prüfungen von `Host` und `Origin`, Discovery-Datei
  mit Modus 0600. [SPEC-0221](docs/specifications/SPEC-0221-mcp-http-transport.md).

Design und Bedrohungsmodell: [ADR-0025](docs/adr/0025-network-security-for-remote-connections.md)
(Englisch).

<a id="the-story"></a>
## Die Geschichte

Ferris IDEA begann am 2026-10-30 als Forschungsfrage: Lässt sich eine IDE mit dem funktionalen Umfang
einer vollständigen kommerziellen polyglotten IDE mit Datenbankwerkzeugen von KI-Agenten, die für eine
Person arbeiten, von Grund auf in Rust schreiben? Die Methode folgt Clean-Room-Prinzipien mit einem
benannten Unterschied: Beobachtung, Spezifikation und Umsetzung sind getrennte Rollen mit getrennten
Commits und getrennten Eingaben, aber die Rollen übernehmen KI-Agenten, keine getrennten Teams.
Proprietäres Verhalten wird über die Benutzeroberfläche beobachtet und in neutralen Worten
aufgeschrieben, bevor es umgesetzt wird; offen lizenziertes Plattformmaterial wird mit Quellenangabe
verwendet.

Ein MCP-Server war vom ersten Tag an geplant ([ADR-0008](docs/adr/0008-mcp-server.md)). Geändert hat sich
sein Gewicht: Eine IDE mit Agenten zu bauen hat gezeigt, was Agenten fehlt. Sie arbeiten mit Text und
Shell-Ausgaben, während die IDE daneben die Symbole, den Aufrufgraphen, den Zustand des Debuggers und das
Datenbankschema längst kennt. Ferris IDEA behandelt den Agenten heute als vollwertigen Nutzer der IDE:
Jede Funktion, die wir bauen, bekommt ein Werkzeug; ein Werkzeug, das etwas ändert, prüft ein Recht, und
ein Teil der Werkzeuge zeigt standardmäßig zuerst eine Vorschau. Fenster und Rechte bleiben bei den
Menschen. Diese Richtung ist in [ADR-0023](docs/adr/0023-ferris-idea-as-agent-harness.md) festgehalten,
angenommen am 2026-11-17. 40 getaggte Versionen von 2026-10-30 bis 2026-12-22; die Chronik Version für
Version: [Timeline](README.md#timeline). Was als Nächstes kommt: [Roadmap](ROADMAP.md) (beides
Englisch).

**Rund eine Million Zeilen Rust in weniger als zwei Monaten. Wer hat das gelesen?** Niemand vollständig. Der Code wurde
fast vollständig von KI-Agenten geschrieben; Änderungen prüft und merged ein koordinierender Agent nach
schriftlichen Regeln. Behandle den Code entsprechend. An die Stelle eines zeilenweisen menschlichen
Reviews treten: eine Spezifikation pro Funktion, geschrieben vor dem Code, mit Tests, die ihren
Akzeptanzkriterien zugeordnet sind; Funktionstests, die Ferris IDEA von außen steuern; ein
Fenster-Selbsttest, der echte Tasten drückt und klickt; der direkte Vergleich mit der Referenz; und
Ratchet-Tests, die fehlschlagen, wenn der Stand des Projekts hinter dem Aufgeschriebenen zurückbleibt.
Nichts davon zeigt Codequalität, Wartbarkeit oder Fehlerfreiheit. Mehr dazu:
[Questions You Will Ask](README.md#questions-you-will-ask) (Englisch).

<a id="how-it-is-built"></a>
## Wie es gebaut wird

- **Wer schreibt, wer prüft, wer entscheidet.** KI-Coding-Agenten beobachten, spezifizieren, setzen um,
  testen und prüfen. Ein menschlicher Projektverantwortlicher entscheidet über den Umfang, die benannten
  Freigaben (Veröffentlichung, Konto-Logins) und alles, was die Sicherheit schwächen würde. Die Regeln,
  denen jeder Agent folgt, stehen in [AGENTS.md](AGENTS.md) (Englisch).
- **Getrennte Rollen und ihre Grenze.** Die Beobachtung hält fest, was die Referenz sichtbar tut. Die
  Spezifikation formuliert es in neutralen Worten, mit einer Quellenart pro Aussage. Die Regel ist, dass
  die Umsetzung bei proprietären Funktionen nur Spezifikationen liest. Eine Rolle pro Commit: `obs:`,
  `spec:`, `impl:`. Die Trennung verläuft nach Rolle, Commit und Dokumentart, nicht nach Person: Ein Agent
  kann mehrere Rollen nacheinander übernehmen.
- **Wie die Referenz beobachtet wird.** Sie wird im Rahmen ihrer offiziellen Testversion bedient, über
  ihre Benutzeroberfläche und über die UI-Testschnittstelle, die ihr Hersteller als Open Source
  veröffentlicht; festgehalten wird nur, was die Oberfläche zeigt. Die Regeln verbieten Dekompilieren,
  das Lesen der Dateien der Installation und jeden Zugriff auf Lizenz- oder Testdaten:
  [Forschungsgrenzen](docs/legal/RESEARCH_BOUNDARIES.md). Wo eine Regel gebrochen wurde, wurde das
  Material entfernt. Verglichen wurde mit Version 2026.2.4 der Referenz, ab dem 2026-10-31.
- **Offenes Plattformmaterial wird mit Quellenangabe verwendet.** Keymaps, Theme- und
  Farbschema-Dateien sowie Icons offener Bereiche stammen aus `JetBrains/intellij-community` unter
  Apache-2.0: [Portierungsregeln](docs/legal/APACHE_PORTING.md), [Herkunft](docs/legal/PROVENANCE.md).
- **Nachverfolgbarkeit.** Die Regel lautet: Jede Funktion hat eine Spezifikation, und jedes
  Akzeptanzkriterium ist in [TRACEABILITY.md](docs/specifications/TRACEABILITY.md) einem Test zugeordnet.
  Es gibt 293 [Spezifikationen](docs/specifications/README.md), 45 Entscheidungsdokumente und 126
  Beobachtungsprotokolle; die Beobachtungsprotokolle bleiben im Arbeits-Repository des Projekts und
  werden nicht veröffentlicht.
- **Fünf Prüfebenen.** Unit- und Integrationstests; Funktionstests von außen für 55 von 57
  Funktionszeilen; ein Fenster-Selbsttest, der echte Tasten drückt und klickt (120 Gruppen, 2,785
  Schritte, gezählt bei Commit `4223536e`); Handtests, in den frühen Runden durch den Verantwortlichen,
  später durch Agenten und als Agentenläufe markiert; der direkte Vergleich mit der Referenz.
- **CI.** Der eigene Server des Projekts prüft jeden Branch so, wie er in `main` gemerged wäre
  ([ADR-0030](docs/adr/0030-ci-strategy.md)). Er läuft mit abgeschalteten Sprachwerkzeugen; Tests, die sie
  brauchen, kehren dort früh zurück und werden als übersprungen gemeldet, ein grüner Lauf beweist sie
  also nicht. Das öffentliche Repository führt bei jedem Export eigene GitHub Actions aus: die
  Workspace-Tests auf Linux, die Paketmanifeste, REUSE und die OpenSSF Scorecard.

**Zu Rust:**

- Edition 2024, Stable-Toolchain, Rust 1.100 oder neuer; 39 Workspace-Crates.
- Das Fenster nutzt GPUI 0.3.0. Sprachintelligenz kommt über LSP, Debugging über DAP, Agenten über MCP.
- `unsafe` ist in 36 von 39 Crates per Workspace-Lint verboten. Die Ausnahmen sind `crates/mobile`
  (generierte UniFFI-Bindings), das Binary-Crate `crates/app`, das die Workspace-Lints nicht anwendet und
  `unsafe` für den Prozessstart und Aufrufe von macOS AppKit nutzt, und `crates/win-acl` (Windows-ACLs),
  das es außerhalb dokumentierter Aufrufe der Windows-API verbietet.
- Rust-Pakete sind nach ihrer deklarierten Lizenz auf eine Allow-List freizügiger Lizenzen plus MPL-2.0
  beschränkt (`cargo deny`). Einkompilierte native Bibliotheken stehen gesondert in
  [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md); eine davon, libgit2, steht unter GPL-2.0 mit
  Linking-Ausnahme.
- 27 gemessene Performance-Budgets, 18 Fuzz-Ziele und ein nächtlicher Soak-Test.
- Schichten und Crates: [ARCHITECTURE.md](ARCHITECTURE.md) (Englisch).

<a id="development-status"></a>
## Entwicklungsstand

**Stufe: stable, die 1.0-Stufe, seit v1.0.0 (2026-11-17); aktuelle Version v1.16.0 (2026-12-26). Die
Stufe gilt für beide vorrangigen Workflows:** ein Projekt in einer vorrangigen Sprache (öffnen,
bearbeiten, navigieren, ausführen oder debuggen, mit Git committen) und SQL gegen PostgreSQL oder MySQL.
Jeder Handtest beider Workflows hat in einem Agentenlauf bestanden, der Fenster-Selbsttest ist auf dem
getaggten Commit grün, die Zeilen beider Workflows stehen auf Parity-Stufe 3 oder höher, und v1.0.0 ist
ein GitHub-Release mit einem signierten und notarisierten macOS-Download. 1.0 ist eine Aussage über diese
beiden Workflows, nicht über jede Funktion: Die Lücken unten gelten weiterhin. Das Quality Gate QG-1
([ADR-0015](docs/adr/0015-quality-gate-ai-native.md)) fragt, ob die klassische IDE vollständig genug für
die KI-native Phase ist; das Repository verzeichnet es als am 2026-11-16 erreicht, mit den im
[Gate-Bericht](docs/quality/QG-1-REPORT.md) benannten Grenzen. Das Gate ist keine Stufe.

| | |
|---|---|
| Version und Stufe | v1.16.0, `stable` (die 1.0-Stufe, seit v1.0.0) |
| Alter | erster Commit 2026-10-30; 40 getaggte Versionen bis 2026-12-22 |
| Größe | 39 Crates, etwa 1,005,000 Zeilen Rust in 1,863 Dateien |
| Für Agenten | 505 MCP-Werkzeuge, 21 Workspace-Rechte, 4 Berechtigungen pro Datenbankverbindung |
| Tests | 3,703 bestanden und 32 übersprungen im Linux-Lauf des Workspace am 2026-11-15, einschließlich Tests, die ohne ihr externes Werkzeug früh zurückkehren |
| Im direkten Vergleich geprüfte Funktionszeilen | 53 von 57; die anderen 4 im Fenster oder über MCP nutzbar |
| Feature-Presence-Score (eigenes gewichtetes Maß, keine Qualitätsaussage) | 98.5 %; 94.9 % des Gewichts im direkten Vergleich geprüft (das Quality Gate verlangt 85 % und 50 %) |
| Downloads, Installer, Releases | jedes Release seit v1.0.0: ein DMG für macOS auf Apple Silicon, signiert mit einer Developer ID, notarisiert und gestapelt (stapled); seit v1.5.1 auch unsignierte Linux-Pakete und ein Homebrew-Cask |

Wie jede Zahl gemessen wurde: [Development Status](README.md#development-status) (Englisch).

Was fehlt oder schwach ist:

- **Handtests stehen aus.** Eine Runde von 144 Handtests war am 2026-11-10 offen (seitdem nicht neu
  gezählt). Mindestens fünf fehlgeschlagene Handtests haben keinen festgehaltenen bestandenen Nachtest:
  Abfrageplan, Plugins, Ruby, ER-Diagramm, Schemavergleich. Viele neuere Funktionen sind nur durch
  automatisierte Tests oder teilweise Agentenläufe im Fenster geprüft, nicht durch einen Menschen.
- **Eine Plattform ist geprüft.** Das Fenster wird auf macOS (Apple Silicon) gebaut und getestet. Auf
  Linux laufen die Headless-Tests, und der Fenster-Selbsttest hat einmal in einer virtuellen Maschine auf
  einem virtuellen X-Display bestanden ([Bericht](docs/quality/QG-1-LINUX-WINDOW.md)); das Fenster auf
  einem echten Linux-Desktop ist nicht geprüft. Die Windows-Vorschau wurde nur in virtuellen Maschinen ausprobiert, nicht auf einem Windows-11-PC.
- **Signierter Download nur für macOS.** Das DMG für macOS auf Apple Silicon ist signiert und
  notarisiert. Die Linux-Pakete (seit v1.5.1) sind unsigniert, abgedeckt durch `SHA256SUMS` und Build
  Provenance; das Fenster ist nur auf macOS geprüft. Auch das Windows-ZIP (seit v1.16.0) ist
  unsigniert: Windows zeigt eventuell eine Warnung, und es gibt keinen Installer. Ferris IDEA
  sucht nicht selbst nach Updates; Homebrew und AppImageUpdate tun das.
- **Die Sprachwerkzeuge installierst du.** Language Server und Debug-Adapter werden nicht mitgeliefert.
- **Vier Zeilen sind noch nicht im direkten Vergleich geprüft:** die kompatible Keymap der Referenz, der
  KI-Assistent, der Profiler mit Containern und Remote sowie die Zusammenarbeit. 28 von 41
  Datenbank-Konnektoren liefen nie gegen das echte System.
- **Keymap.** 384 der 419 Aktionen der offenen macOS-Keymap existieren
  ([KEYMAP_COVERAGE.md](docs/research/KEYMAP_COVERAGE.md), aus dem Quelltext gemessen); Keymaps anderer
  Plattformen sind nicht gemessen.
- **Agentenseite.** Siehe [Was das Modell nicht abdeckt](#what-the-model-does-not-cover).
- **Umgesetzt ohne Nachweis im Fenster:** Remote-Debugging, weitere Host-Typen, gekoppelte Geräte.
  Projekträume haben Fensterteile, die nicht von Hand getestet sind. Der Web-Client ist neu. Die
  Mobil-Apps laufen nur in einem Simulator und einem Emulator.
- **Barrierefreiheit.** Screenreader erhalten nur die Teile des Fensters, die sich selbst
  beschreiben, etwa die Einstellungen, die Löschfrage und viele Werkzeugfenster; der Text des Editors,
  das Commit-Fenster und andere Ansichten werden noch nicht beschrieben, und mit VoiceOver selbst ist es nicht erprobt
  ([ADR-0019](docs/adr/0019-accessibility-path-for-gpui.md)).
- **Bekannter Fehler, seitdem nicht reproduziert.** Einmal zeigten Go to File und Recent Files direkt
  nach „Trust Project“ in einem neuen Projekt nichts an; spätere Fensterläufe zeigten es nicht wieder,
  die Ursache ist nicht gefunden.
- **Abhängigkeiten.** `cargo deny` ignoriert mehrere „unmaintained“-Hinweise, die über das UI-Toolkit
  hereinkommen; die Gründe stehen in [`deny.toml`](deny.toml).
- **Kein unabhängiges Security-Audit** des Remote-Designs oder des Agentenmodells.
- **Vergleiche hängen von der Testversion der Referenz ab.** Direkte Vergleiche laufen unter ihrer
  offiziellen, zeitlich begrenzten Testversion.
- **Einige Tracking-Dokumente sind auf Deutsch** (der Score, die Feature-Matrix, ein Teil der
  Traceability-Matrix, die Forschungsregeln).
- **Die Oberfläche ist erst zum Teil auf Deutsch.** Das Willkommensfenster und Settings › Appearance gibt
  es auf Deutsch; der Rest ist Englisch und folgt Bereich für Bereich.

<a id="platforms-and-requirements"></a>
## Plattformen und Voraussetzungen

Das [neueste Release](https://github.com/DamienDrash/ferris-idea/releases/latest) enthält ein
signiertes und notarisiertes DMG für macOS auf Apple Silicon und seit v1.5.1 unsignierte Linux-Pakete
für x86_64 und aarch64 (portables Archiv, AppImage, Debian-Paket). Seit v1.16.0 gibt es eine unsignierte Vorschau für
Windows 11 auf x64, ein ZIP, das entpackt läuft. Was dort fehlt:
[WINDOWS_PORT.md](docs/architecture/WINDOWS_PORT.md) (Englisch).

| Ziel | Stand |
|---|---|
| Desktop-Fenster, macOS auf Apple Silicon | Experimental: gebaut, selbstgetestet, von Hand getestet |
| Desktop-Fenster, Linux (X11, Wayland) | In progress: Headless-Tests laufen; Fenster-Selbsttest hat einmal auf einem virtuellen X-Display bestanden; auf einem echten Desktop nicht geprüft |
| Desktop-Fenster, Windows 11 (x64) | Experimental: unsignierte Vorschau seit v1.16.0; nur in virtuellen Maschinen ausprobiert; noch keine Signatur und kein Installer ([ADR-0036](docs/adr/0036-windows-support.md), vorgeschlagen) |
| Headless-Backend `ferris-idea serve`, macOS, Linux, Windows | In progress: Build-Skript existiert; nicht jedes Ziel ist gelaufen |
| macOS-App-Bundle | Works: das Release-DMG ist mit einer Developer ID signiert, notarisiert und gestapelt; ein selbst gebautes Bundle ist ad hoc für deinen Rechner signiert |
| iOS- und Android-Apps | In progress: nur Simulator und Emulator; nicht in einem App Store |

Geprüft auf einem Rechner: einem Apple-Silicon-Mac mit macOS 27. Externe Programme, die Ferris IDEA
aufruft, wenn du die jeweilige Funktion nutzt: `git`, `ssh`, `kubectl` und pro Sprache ein Server und ein
Debug-Adapter.

| Sprache | Language Server | Debug-Adapter |
|---|---|---|
| Python | pyright | debugpy |
| JavaScript, TypeScript | typescript-language-server | js-debug |
| Java | jdtls | java-debug |
| Kotlin | kotlin-language-server | kotlin-debug-adapter |
| SQL | keiner nötig | — |

Das MCP-Werkzeug `language_servers` listet, was Ferris IDEA gefunden hat, und nennt den
Installationsbefehl für das, was fehlt.

<a id="install"></a>
## Installation

| Kanal | Befehl oder Ort | Status |
|---|---|---|
| Direkter Download, macOS auf Apple Silicon | das signierte und notarisierte DMG im [neuesten Release](https://github.com/DamienDrash/ferris-idea/releases/latest); öffnen und Ferris IDEA in „Programme“ ziehen | Works |
| Aus dem Quellcode bauen, macOS auf Apple Silicon (andere Systeme: [Plattformen](#platforms-and-requirements)) | [Aus dem Quellcode bauen](#build-from-source) | Works |
| Direkter Download, Linux x86_64 und aarch64 | AppImage, `.deb` oder portables Archiv im [neuesten Release](https://github.com/DamienDrash/ferris-idea/releases/latest); unsigniert, prüfe mit `SHA256SUMS` und `gh attestation verify` | Works (das Fenster ist nur auf macOS geprüft) |
| Homebrew (Tap `damiendrash/tap`), macOS auf Apple Silicon | `brew install --cask damiendrash/tap/ferris-idea` (die notarisierte App und der Befehl `ferris-idea`) | Works |
| Container (`ghcr.io/damiendrash/ferris-idea`), Linux x86_64 und aarch64 | `docker run -i --rm -v "$PWD:/workspace" ghcr.io/damiendrash/ferris-idea` startet den MCP-Server für den eingebundenen Ordner; nur headless ([Container image](docs/PACKAGING.md#container-image), Englisch) | Works (ab v1.6.0) |
| Direkter Download, Windows 11 x64 | `ferris-idea-<version>-windows-x86_64-unsigned.zip` im [neuesten Release](https://github.com/DamienDrash/ferris-idea/releases/latest) (seit v1.16.0): entpacken und `ferris-idea.exe` starten; unsigniert, deshalb zuerst prüfen ([wie](docs/PACKAGING.md#windows-preview), Englisch), Windows zeigt eventuell eine Warnung | Experimental: eine Vorschau ohne Installer |
| Direkter Download, Android 9 oder neuer (arm64) | `ferris-idea-<version>-android-arm64.apk` im [neuesten Release](https://github.com/DamienDrash/ferris-idea/releases/latest) (seit v1.16.0); vergleiche vor der Installation das Zertifikat mit [SECURITY.md](SECURITY.md#verifying-a-download); in keinem App Store | Experimental: nur auf einem Emulator gelaufen |
| Direkter Download, iPhone (iOS 17 oder neuer) | `ferris-idea-<version>-ios-unsigned.ipa` im [neuesten Release](https://github.com/DamienDrash/ferris-idea/releases/latest) (seit v1.16.0); so installiert ein iPhone die Datei nicht: du signierst sie oder baust aus dem Quellcode mit eigenem Apple-Account ([wie, und die Grenzen](docs/site/src/content/docs/de/start/install.mdx#iphone)) | Experimental: nur im Simulator getestet |
| winget, Scoop, Chocolatey, Windows | — | Planned: sobald sich die Vorschau bewährt hat |
| AUR (`ferris-idea-bin`), Arch Linux | — | Planned: Das Paket ist fertig; das AUR nimmt derzeit keine neuen Konten an |
| Flathub, Linux | — | vorerst nicht möglich: Die Regeln von Flathub schließen Einreichungen aus, die von KI-Werkzeugen eröffnet wurden, und von ihnen geschriebene Manifeste, und die Manifeste dieses Projekts schreiben Agenten |

Das Kommandozeilenprogramm liegt in der App: `/Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea`.
Ein MCP-Client startet es als `ferris-idea mcp <project folder>`; Schritt für Schritt, auch für
KI-Agenten, die es selbst einrichten: [llms-install.md](llms-install.md) (Englisch).

<a id="quick-start"></a>
## Schnellstart

Die Schritte gehen von macOS auf Apple Silicon mit Homebrew aus. Unter Linux lädst du zuerst ein
`.deb` oder AppImage aus dem [neuesten Release](https://github.com/DamienDrash/ferris-idea/releases/latest)
und nutzt in den Befehlen den Pfad deiner Installation.

1. Installieren:

   ```sh
   brew install --cask damiendrash/tap/ferris-idea
   ```

2. Prüfen, ob es läuft (die Ausgabe nennt Version und Stufe):

   ```sh
   /Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea --version
   ```

3. Ein Projektfenster öffnen. Ein neues Projekt startet im Safe Mode (abgesicherter Modus): Bevor du
   ihm vertraust, führt Ferris IDEA keinen Code des Projekts aus.

   ```sh
   /Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea ui /path/to/project
   ```

4. Einen KI-Agenten anbinden (am Beispiel Claude Code, im Projektordner ausgeführt):

   ```sh
   claude mcp add ferris-idea -- /Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea mcp "$PWD"
   ```

   Der Agent kann jetzt lesen, suchen und Änderungen in der Vorschau zeigen. Der erste Aufruf, der eine
   Datei ändern würde, wird abgelehnt, und die Ablehnung nennt den Eintrag für `agent-permissions.toml`
   in deinem Einstellungsordner, zum Beispiel:

   ```toml
   [[workspace]]
   path = "/Users/you/Projects/demo-shop"
   allow = ["write"]
   ```

   Vergib nur die Rechte, die die Aufgabe braucht. Jeder ändernde Aufruf wird im
   `.ferris-idea/agent-log.jsonl` des Projekts festgehalten.

Andere MCP-Clients: [In fünf Minuten ausprobieren](#try-it-in-five-minutes) und
[llms-install.md](llms-install.md) (Englisch); zu MCP über HTTP aus dem laufenden Fenster siehe den
Hinweis unter der Tabelle der Zugänge im selben Abschnitt.

<a id="build-from-source"></a>
## Aus dem Quellcode bauen

Voraussetzungen: `git` und die Stable-Rust-Toolchain mit `rustfmt` und `clippy`, Rust 1.100 oder neuer,
installiert mit [rustup](https://rustup.rs). Die Datei `rust-toolchain.toml` im Checkout nennt diese
Toolchain; `rustup toolchain install` im Checkout installiert oder aktualisiert sie. Auf macOS die Xcode
Command Line Tools (`xcode-select --install`). Auf Linux (Paketnamen für Debian und Ubuntu): ein C- und
C++-Compiler und `pkg-config`, weil SQLite und DuckDB aus ihren mitgelieferten Quellen kompiliert werden;
die OpenSSL-Header; und die Bibliotheken, die das Fenster-Toolkit braucht:

```sh
sudo apt-get install -y build-essential pkg-config libssl-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libfontconfig-dev \
  libfreetype-dev libx11-xcb-dev libxcb1-dev libvulkan-dev
```

Auf 64-Bit-ARM-Linux zusätzlich `lld`: Die `.cargo/config.toml` des Checkouts linkt dort damit, weil
GNU ld den Debug-Build auf dieser Architektur nicht linken kann. Um das Fenster zu öffnen, braucht Linux
einen Vulkan-Treiber; ohne Grafiktreiber, der einen mitbringt, funktioniert der Software-Treiber von Mesa
(`mesa-vulkan-drivers`).

Klone das Repository mit `git clone` und der URL, die GitHub unter **Code** zeigt, und wechsle mit `cd`
in den neuen Ordner. In diesem Checkout:

1. Bauen: `cargo build -p ferris-idea` (ein kalter Debug-Build eines frischen Klons dauerte auf einem
   Apple-Silicon-Mac 7 min 7 s, einmal gemessen).
2. Prüfen: `target/debug/ferris-idea --version`
3. Das Fenster öffnen: `target/debug/ferris-idea ui /path/to/project`
4. Oder ein Werkzeug ohne Fenster aufrufen: `target/debug/ferris-idea call /path/to/project workspace_info`
5. Oder einen Agenten anbinden: [In fünf Minuten ausprobieren](#try-it-in-five-minutes)

Hinweise:

- `ferris-idea --help` listet jeden Befehl; `ferris-idea <command> --help` erklärt einen.
- Auf macOS macht `scripts/bundle-macos.sh` einen Release-Build (`cargo build --release -p ferris-idea`)
  und legt eine lokale, ad hoc signierte `FerrisIDEA.app` nach `target/bundle/macos/`; starte sie mit
  `open target/bundle/macos/FerrisIDEA.app`. Sie ist nicht notarisiert und läuft auf dem Mac, der sie
  gebaut hat.
- `ferris-idea ui --selftest` öffnet ein Fenster auf einem temporären Ordner und prüft es mit
  Tastendrücken und Klicks. Es übernimmt den Bildschirm für einige Minuten; tippe und klicke nicht,
  solange es läuft. Die letzte Zeile ist das Ergebnis, etwa `{"checks":1063,"failed":[],"skipped":[]}`.
- `cargo test --workspace` ist aufwendig, und viele Tests brauchen externe Werkzeuge; für eine Änderung
  führe `scripts/check-pr.sh` aus ([CONTRIBUTING.md](CONTRIBUTING.md), Englisch).

<a id="configuration-and-files"></a>
## Konfiguration und Dateien

Dein Einstellungsordner ist `$FERRIS_IDEA_CONFIG_DIR`, sonst `$XDG_CONFIG_HOME/ferris-idea`, sonst
`~/.config/ferris-idea`.

| Datei | Ort | Inhalt |
|---|---|---|
| `settings.toml` | Einstellungsordner | deine IDE-Einstellungen |
| `agent-permissions.toml` | Einstellungsordner | die Rechte, die du Agenten pro Workspace gegeben hast |
| `trusted-projects.toml` | Einstellungsordner | die Projekte und Ordner, denen du vertraust |
| `keymaps/FerrisIDEA.toml` | Einstellungsordner | deine eigenen Tastenkürzel |
| `window-layouts.json` | Einstellungsordner | benannte Fensterlayouts |
| `mcp-http/<pid>.json` | Einstellungsordner | Adresse und Token des MCP-Servers eines laufenden Fensters; Modus 0600 |
| `tickets/`, `tickets.toml`, `ticket-boards.toml` | Einstellungsordner | der private Ticketspeicher jedes Projekts, der pro Projekt gewählte Speicher und deine Board-Auswahl |
| `.ferris-idea/run.toml`, `breakpoints.toml`, `bookmarks.toml`, `changelists.toml` | Workspace | Run Configurations und Zustand pro Projekt |
| `.ferris-idea/connections.toml`, `stores.toml` | Workspace | Datenbank- und Speicherprofile, ohne Passwörter |
| `.ferris-idea/agent-log.jsonl` | Workspace | das Log der Läufe und Anfragen von Agenten |

Zum Beispiel der Ausschnitt aus `settings.toml`, der MCP über HTTP einschaltet:

```toml
[mcp]
http = true
```

Passwörter und API-Schlüssel liegen im Schlüsselbund des Betriebssystems, nicht in diesen Dateien.
Formate und Schemas: [docs/formats](docs/formats/README.md) (Englisch). Um die Daten von Ferris IDEA zu
entfernen, lösche den Einstellungsordner und den Ordner `.ferris-idea` jedes Projekts und entferne seine
Einträge aus dem Schlüsselbund.

<a id="documentation"></a>
## Dokumentation

Englisch ist maßgeblich; die meisten Dokumente gibt es nur auf Englisch.

| Thema | Ort |
|---|---|
| Dokumentations-Website | [damiendrash.github.io/ferris-idea](https://damiendrash.github.io/ferris-idea/) |
| Verzeichnis aller Dokumente | [docs/README.md](docs/README.md) |
| Architektur, Schichten, Crates, Prozesse | [ARCHITECTURE.md](ARCHITECTURE.md) |
| Entscheidungen | [docs/adr](docs/adr/README.md) |
| Spezifikationen und Nachverfolgbarkeit | [docs/specifications](docs/specifications/README.md) |
| Agentenseite: Rechte, HTTP-Transport, Vertrauen, UI-Treiber | [SPEC-0053](docs/specifications/SPEC-0053-agent-permissions.md), [SPEC-0221](docs/specifications/SPEC-0221-mcp-http-transport.md), [SPEC-0278](docs/specifications/SPEC-0278-project-trust-and-safe-mode.md), [SPEC-0319](docs/specifications/SPEC-0319-ui-driver.md) |
| Richtung: Agent-Harness, spätere Phase | [ADR-0023](docs/adr/0023-ferris-idea-as-agent-harness.md), [Vision](docs/architecture/AI_NATIVE_VISION.md) |
| Remote, Mobil, Web | [REMOTE_AND_MOBILE.md](docs/architecture/REMOTE_AND_MOBILE.md), [ADR-0025](docs/adr/0025-network-security-for-remote-connections.md) |
| Feature-Matrix und Score (Deutsch) | [FEATURE_MATRIX.md](docs/research/FEATURE_MATRIX.md), [PARITY.md](docs/research/PARITY.md) |
| Datenbank-Konnektoren | [docs/connectors](docs/connectors/README.md) |
| Forschungsregeln und rechtliche Zusammenfassung | [docs/legal](docs/legal/README.md) |
| Roadmap | [ROADMAP](ROADMAP.md) |
| Änderungen pro Version | [CHANGELOG.md](CHANGELOG.md) |
| Was ab 1.0 stabil bleibt | [STABILITY.md](docs/STABILITY.md) |
| Mitwirken, Prüfungen, Sicherheitsmeldungen, Verhaltenskodex | [CONTRIBUTING.md](CONTRIBUTING.md), [Prüfungen und Selbsttest](docs/testing/CHECKS_AND_SELFTEST.md), [SECURITY.md](SECURITY.md), [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) |
| Lizenzierung, Name und Logo | [LICENSING.md](LICENSING.md), [TRADEMARKS.md](TRADEMARKS.md) |

**Hilfe bekommen.** Fragen und Fehlerberichte gehören in die Issues des Repositorys (am besten auf
Englisch); für beides gibt es Formulare. Es gibt keinen Chat und kein Support-Versprechen.

**Versionierung.** [Semantic Versioning](https://semver.org/lang/de/); Versionen vor 1.0.0 waren `0.x`.
Ein Arbeitstag mit für Nutzer sichtbaren Änderungen bekommt eine Minor-Version und einen annotierten Tag;
veröffentlichte Versionen haben außerdem ein GitHub-Release mit den Downloads. Dateiformate tragen eine
Version, ältere werden beim Lesen migriert. Was ab 1.0 stabil bleibt, darunter die Kommandozeile sowie
die Namen und Schemas der MCP-Werkzeuge, steht in [STABILITY.md](docs/STABILITY.md) (Englisch).

<a id="faq"></a>
## FAQ

<details>
<summary><b>Ist es sicher, einen Agenten meine IDE nutzen zu lassen?</b></summary>

Es fügt Prüfungen hinzu, die eine Shell nicht hat, und es ist nicht ohne Risiko. Ein Agent kann dein
Projekt ohne Nachfrage lesen, außer Dateien, deren Namen üblicherweise Geheimnisse enthalten. Eine
Datenbank erreicht er erst, nachdem du diese Verbindung freigegeben hast. Jedes Werkzeug, das etwas
ändert, prüft ein Recht, das du pro Workspace vergibst, ein Teil davon zeigt zuerst eine Vorschau, und ein
nicht vertrautes Projekt ist so gebaut, dass es keinen Code ausführt und seine Datenbankverbindungen
ablehnt. Was ein Agent ausführt, läuft nicht in einer Sandbox: Mit dem Recht `run` startet ein Agent
Programme als du. Lies zuerst [Was das Modell nicht abdeckt](#what-the-model-does-not-cover).

</details>

<details>
<summary><b>Gibt es die Anwendung auf Deutsch?</b></summary>

Zum Teil. Das Willkommensfenster und Settings › Appearance gibt es auf Deutsch, der Rest der
Benutzeroberfläche ist Englisch und folgt Bereich für Bereich. Übersetzt sind außerdem diese README
und einige Seiten der Dokumentations-Website; maßgeblich ist die englische Fassung.

</details>

<details>
<summary><b>Welche Agenten und Clients funktionieren?</b></summary>

Jeder Client, der MCP über stdio spricht oder über HTTP mit einem Bearer-Token. Das Projekt wird mit
Claude Code getestet. Andere Clients sollten funktionieren, sind aber noch nicht getestet.

</details>

<details>
<summary><b>Bringt Ferris IDEA einen Agenten oder ein Modell mit?</b></summary>

Weder ein eigenes Modell noch einen eigenen Agenten. Es stellt Werkzeuge, Rechte und Prüfungen bereit;
die Schleife des Agenten gehört dem Agenten, den du verbindest. Der Agents-Tab von AI Chat startet
Agenten, die du selbst installiert hast, etwa Claude Code oder einen Agenten, der das Agent Client
Protocol spricht, und zeigt ihren Zustand, ihre Freigaben und Änderungen (**Experimental**). Der
eingebaute KI-Assistent ist ein optionaler Chat mit deinem Endpunkt.

</details>

<details>
<summary><b>Kann ich andere KI-Anbieter oder lokale Modelle verwenden?</b></summary>

Der KI-Assistent und die Inline-Vervollständigung nutzen jede OpenAI-kompatible URL oder das eigene
Kommandozeilenprogramm des Anbieters (**Experimental**); die Vervollständigung kann ein eigenes Modell und
einen eigenen Endpunkt haben, zum Beispiel ein kleines lokales Code-Modell. Ferris IDEA hat keinen
Anbieter eingebaut; der Schlüssel bleibt im Schlüsselbund des Betriebssystems. Ein Agent, den du über MCP
verbindest, nutzt sein eigenes Modell, unabhängig von Ferris IDEA.

</details>

<details>
<summary><b>Kann ein Agent sich durch das Fenster klicken?</b></summary>

Teilweise (**Experimental**), standardmäßig aus und hinter einem eigenen Recht `ui`. Fensterbefehle
öffnen Dateien, Toolfenster und Einstellungsseiten und lösen erlaubte Aktionen aus; Klicks und Tasten
erreichen die Elemente, die ihre Effekte deklarieren; Text geht in Editoren und Popup-Felder;
Screenshots des Fensters funktionieren auf macOS. Die Animationen unter [Was ist neu](#whats-new)
sind so entstanden.

</details>

<details>
<summary><b>Funktioniert es offline?</b></summary>

Die IDE, der MCP-Server und die lokalen Werkzeuge brauchen weder Netzwerk noch Konto. Das Netzwerk nutzt
nur, was du anforderst (Git-Remotes, HTTP-Anfragen, Paketindizes, Remote-Hosts, der KI-Assistent, wenn du
ihn einschaltest), und Werkzeuge, die Ferris IDEA in einem vertrauten Projekt für dich startet.

</details>

<details>
<summary><b>Was kostet es?</b></summary>

Ferris IDEA hat keinen Preis, keine Testphase und keine kostenpflichtige Stufe; es gelten die Bedingungen
der [Lizenz](#license). Der Agent, den du mitbringst, hat seine eigenen Kosten.

</details>

<details>
<summary><b>Ist es Open Source?</b></summary>

Ja. Seit dem 2026-11-25 steht Ferris IDEA unter der Apache License 2.0, einer von der OSI anerkannten
Open-Source-Lizenz: Du darfst es für jeden Zweck nutzen, ändern und weitergeben, auch für ein
Konkurrenzprodukt. Name und Logo sind nicht abgedeckt ([TRADEMARKS.md](TRADEMARKS.md), Englisch).

</details>

<details>
<summary><b>Ersetzt es die Referenz-IDE?</b></summary>

Nein. Die Referenz definiert das funktionale Ziel. Ferris IDEA ist für seine zwei vorrangigen Workflows
im Alltag nutzbar (die Stufe stable seit 1.0); viele andere Funktionen sind weniger vollständig als in
der Referenz.

</details>

<details>
<summary><b>Warum sollte ich einer IDE trauen, die KI-Agenten geschrieben haben?</b></summary>

Trau ihr nicht; prüf sie. Jede Funktion hat ein Statuswort, die Lücken stehen auf dieser Seite, die
Spezifikationen und Tests liegen im Repository, und die Regeln, denen die Agenten folgen, stehen in
[AGENTS.md](AGENTS.md) (Englisch).

</details>

<a id="listings-and-checks"></a>
## Verzeichnisse und Prüfungen

<p align="center">
  <a href="https://registry.modelcontextprotocol.io/v0/servers?search=io.github.DamienDrash/ferris-idea"><img alt="Offizielle MCP Registry: io.github.DamienDrash/ferris-idea" src="https://img.shields.io/badge/MCP%20Registry-io.github.DamienDrash%2Fferris--idea-4C566A?style=flat-square"></a>
  <a href="https://lobehub.com/mcp/damiendrash-ferris-idea"><img alt="Gelistet bei LobeHub MCP" src="https://lobehub.com/badge/mcp/damiendrash-ferris-idea"></a>
  <a href="https://glama.ai/mcp/servers/DamienDrash/ferris-idea"><img alt="MCP-Server DamienDrash/ferris-idea bei Glama" src="https://glama.ai/mcp/servers/DamienDrash/ferris-idea/badges/score.svg"></a>
  <a href="https://mcpservers.org/servers/damiendrash/ferris-idea"><img alt="Gelistet bei mcpservers.org" src="https://mcpservers.org/badge.svg"></a>
  <a href="https://github.com/jaywcjlove/awesome-mac#ide"><img alt="Gelistet in Awesome Mac, IDEs" src="https://img.shields.io/badge/Awesome%20Mac-listed-4C566A?style=flat-square"></a>
  <a href="https://github.com/zed-industries/awesome-gpui#developer-tools"><img alt="Gelistet in Awesome GPUI, Entwicklerwerkzeuge" src="https://img.shields.io/badge/Awesome%20GPUI-listed-4C566A?style=flat-square"></a>
  <a href="https://scorecard.dev/viewer/?uri=github.com/DamienDrash/ferris-idea"><img alt="OpenSSF Scorecard" src="https://api.scorecard.dev/projects/github.com/DamienDrash/ferris-idea/badge"></a>
  <a href="https://www.bestpractices.dev/projects/17348"><img alt="OpenSSF Best Practices" src="https://www.bestpractices.dev/projects/17348/badge"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/actions/workflows/reuse.yml"><img alt="REUSE-Konformitätsprüfung" src="https://github.com/DamienDrash/ferris-idea/actions/workflows/reuse.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/sponsors/DamienDrash"><img alt="Auf GitHub sponsern" src="https://img.shields.io/github/sponsors/DamienDrash?style=flat-square&label=sponsor&color=4C566A"></a>
</p>

<a id="who-decides"></a>
## Wer entscheidet

Der Projektverantwortliche ist eine Privatperson und zugleich der Lizenzgeber. Er entscheidet über den
Umfang, die Veröffentlichung und alles, was die Sicherheit schwächen würde. Agenten schlagen vor, setzen
um und prüfen nach den Regeln in [AGENTS.md](AGENTS.md). Name und Kontakt des Lizenzgebers stehen in
[LICENSING.md](LICENSING.md); Sicherheitsmeldungen: [SECURITY.md](SECURITY.md) (beides Englisch).

Entwickelt wird in einem privaten Arbeits-Repository. Dieses Repository, `DamienDrash/ferris-idea`,
bekommt Exporte daraus mit frischer Historie, jeweils als ein gesquashter Pull Request (für jede
veröffentlichte Version und manchmal dazwischen), ohne die Entwicklungshistorie.

<a id="support-ferris-idea"></a>
## Ferris IDEA unterstützen

<p align="center">
  <a href="https://github.com/sponsors/DamienDrash"><img alt="Ferris IDEA auf GitHub Sponsors unterstützen" src="https://img.shields.io/badge/sponsor-GitHub%20Sponsors-4C566A?style=flat-square&logo=githubsponsors&logoColor=white"></a>
</p>

Ferris IDEA bleibt für alle Open Source und kostenlos, und **Sponsoring schaltet in der IDE nichts frei**:
keine bezahlten Funktionen, keine frühen Builds, keine Priorität. Sponsoring bezahlt die Code-Signatur
(das Apple Developer Program für den notarisierten macOS-Download, ein Windows-Zertifikat für den
Windows-Build), Testrechner für macOS, Linux und Windows sowie die KI-Kontingente, mit denen der
größte Teil des Codes geschrieben und geprüft wird.

Sponsern geht nicht? [Melde einen Fehler](https://github.com/DamienDrash/ferris-idea/issues), schick eine
Reproduktion oder erzähl anderen davon; ein Stern hilft anderen, es zu finden.

<a id="contributing"></a>
## Mitwirken

Issues, Reproduktionen und Sicherheitsmeldungen sind willkommen; Code von außen wird gemerged, nachdem du
das [Contributor License Agreement](docs/legal/CLA.md) akzeptiert hast. Lies zuerst
[CONTRIBUTING.md](CONTRIBUTING.md) und die [Forschungsgrenzen](docs/legal/RESEARCH_BOUNDARIES.md) und melde
Sicherheitsprobleme vertraulich, wie [SECURITY.md](SECURITY.md) es beschreibt (alles Englisch).

<a id="license"></a>
## Lizenz

Ferris IDEA ist Open Source unter der [Apache License 2.0](LICENSE.md) (SPDX `Apache-2.0`). **Rechtlich
maßgeblich ist der englische Lizenztext in [LICENSE.md](LICENSE.md); dieser Abschnitt ist nur eine
unverbindliche Zusammenfassung, keine Rechtsberatung, und ändert keine Bedingung.**

Kurz gesagt: Du darfst es für jeden Zweck nutzen, bauen, ändern und weitergeben, auch kommerziell. Wer
eine Kopie von dir bekommt, muss die Lizenz und die Datei [NOTICE](NOTICE) mitbekommen, und geänderte
Dateien müssen angeben, dass sie geändert wurden. Die Lizenz enthält eine Patentlizenz jedes
Mitwirkenden. Versionen, die vor dem 2026-11-25 veröffentlicht wurden, standen unter der PolyForm Shield
License 1.0.0. Lizenzgeber und Kontakt: [LICENSING.md](LICENSING.md) (Englisch).

Ferris IDEA wird ohne Gewährleistung bereitgestellt, soweit das Gesetz es erlaubt (Lizenz, Abschnitte 7
und 8). Mach Sicherungskopien von dem, was du damit öffnest.

Name und Logo sind nicht von der Lizenz abgedeckt: [TRADEMARKS.md](TRADEMARKS.md) sagt, wie das Projekt
sie verwendet sehen möchte. „Ferris IDEA“ ist keine eingetragene Marke. Teile Dritter behalten ihre
eigenen Lizenzen: [NOTICE](NOTICE), [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md),
[LICENSES](docs/legal/THIRD_PARTY_LICENCES.md) und [PROVENANCE.md](docs/legal/PROVENANCE.md).

<a id="independent-project-notice"></a>
## Hinweis zum unabhängigen Projekt

Ferris IDEA ist ein unabhängiges Forschungsprojekt. Es ist nicht mit JetBrains oder dem ArtCraft-Team
verbunden und wird von ihnen weder unterstützt noch gesponsert. JetBrains, IntelliJ IDEA und DataGrip sind
Marken der JetBrains s.r.o.; ArtCraft ist eine Marke des ArtCraft Team. Alle anderen Namen sind Marken
ihrer jeweiligen Inhaber.

<a id="acknowledgements"></a>
## Danksagungen

- **IntelliJ Platform, Community Edition** (`JetBrains/intellij-community`, Apache-2.0): Die
  mitgelieferten Keymaps, Theme- und Farbschema-Dateien und Icons offener Bereiche sind unveränderte
  Kopien; die Themes von Ferris IDEA erben von den Islands-Themes und überschreiben Farben. Regeln,
  Standardwerte, Action-IDs und Menütitel offener Bereiche wurden aus denselben Quellen neu formuliert.
  Alles ist in [PROVENANCE.md](docs/legal/PROVENANCE.md) festgehalten.
- **JetBrains Mono** (SIL OFL 1.1), die Editorschrift, unverändert mit ihrer Lizenzdatei mitgeliefert.
- **Inter** von Rasmus Andersson (SIL OFL 1.1): Der Slogan des Banners oben auf dieser Seite ist aus ihren
  Umrissen gezeichnet, zusammen mit JetBrains Mono; das Banner enthält keine Schriftdatei.
- **Nord**-Farbpalette (MIT): die Farbwerte der Themes und der Marke von Ferris IDEA.
- Die Rust-Bibliotheken, auf denen dieses Projekt steht, darunter GPUI, tree-sitter, ropey, gix, rmcp,
  wasmi, rustls, snow und libcrux, sowie die Language Server und Debug-Adapter der Communitys jeder
  Sprache. Die vollständige Liste steht in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
- Die Spezifikationen des Language Server Protocol, des Debug Adapter Protocol und des Model Context
  Protocol.
- Der [Contributor Covenant](https://www.contributor-covenant.org/) für den Verhaltenskodex. Der Aufbau
  dieser Seite folgt README-Konventionen der ArtCraft-Repositorys; keine Verbindung.
