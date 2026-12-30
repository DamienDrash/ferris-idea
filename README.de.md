<!-- translation-of: README.md blob: edcbeb48c95d8aeec79b135ffc3de690bc31ad5d review: needed -->
<!-- Diese Datei ist eine deutsche Übersetzung von README.md. Wo beide voneinander abweichen, gilt die englische Fassung. Die Zeile darüber hält fest, welche englische Fassung (Git-Blob) übersetzt wurde. -->
<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/design/assets/ferris-idea-banner.svg">
    <img src="docs/design/assets/ferris-idea-banner-light.svg" width="100%" alt="Ferris IDEA. Your IDE. Your database. Your model. (Deine IDE. Deine Datenbank. Dein Modell.) Rust-native IDE mit eingebautem SQL-Client, die KI bringst du selbst mit. Neben dem Text das Krabben-Symbol von Ferris IDEA vor einem schematischen Editorfenster.">
  </picture>
</p>

<h1 align="center">Ferris IDEA</h1>

<p align="center">
  Eine quelloffene IDE, geschrieben in Rust, mit eingebautem SQL-Client.<br>
  KI-Agenten, die du verbindest, nutzen dieselben Operationen, mit Rechten, die du vergibst.
</p>

<p align="center">
  <b>Ziel: der Umfang von IntelliJ IDEA Ultimate. 53 von 57 Funktionsbereichen direkt verglichen.</b>
</p>

<p align="center">
  <a href="https://github.com/DamienDrash/ferris-idea/releases/latest"><img alt="Neuestes Release" src="https://img.shields.io/github/v/release/DamienDrash/ferris-idea?style=flat-square&label=release&color=88C0D0"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/actions/workflows/ci.yml"><img alt="CI des öffentlichen Repositorys" src="https://github.com/DamienDrash/ferris-idea/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="#license"><img alt="Lizenz: Apache-2.0" src="https://img.shields.io/badge/license-Apache--2.0-4C566A?style=flat-square"></a>
  <a href="#install"><img alt="Desktop-Fenster geprüft auf macOS, Apple Silicon" src="https://img.shields.io/badge/verified%20on-macOS%20(Apple%20Silicon)-4C566A?style=flat-square"></a>
  <a href="#connect-your-agent"><img alt="MCP-Server" src="https://img.shields.io/badge/MCP-server-4C566A?style=flat-square"></a>
</p>

<p align="center">
  <a href="#try-it-in-the-browser">Ausprobieren</a> ·
  <a href="#install"><b>Installieren</b></a> ·
  <a href="https://damiendrash.github.io/ferris-idea/"><b>Dokumentation</b></a> ·
  <a href="#status">Stand</a> ·
  <a href="#connect-your-agent">Agenten verbinden</a> ·
  <a href="#contributing">Mitwirken</a> ·
  <a href="#support-ferris-idea">Sponsern</a>
</p>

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

> [!NOTE]
> Dies ist eine Übersetzung der englischen [README.md](README.md); wo beide voneinander abweichen, gilt
> die englische Fassung. Sie wurde mit KI-Unterstützung erstellt und noch nicht von Muttersprachlern
> geprüft; Korrekturen sind willkommen. Die verlinkten Seiten sind teils nur auf Englisch verfügbar.

> [!WARNING]
> **Stabil nur für zwei Arbeitsabläufe:** ein Projekt in Python, JavaScript, TypeScript, Java oder SQL, und
> SQL auf PostgreSQL oder MySQL. Das Fenster ist nur auf macOS mit Apple Silicon geprüft. Der Code wurde
> fast vollständig von KI-Agenten geschrieben, und kein Mensch hat ihn ganz gelesen. Es gab kein externes
> Sicherheitsreview. [Was funktioniert und was fehlt](#status)

<p align="center">
  <img src="docs/images/hero-dark.webp" width="100%" alt="Fenster von Ferris IDEA mit einem kleinen Python-Projekt: links der Project-Baum, der Editor angehalten an einem Breakpoint in pricing.py mit den Werten von discount und goods neben dem Code, rechts der AI Chat mit der Anfrage eines Demo-Agenten, eine Datei zu bearbeiten, ihrem Diff und den Knöpfen Don't allow, Don't allow, tell why… und Allow once, darunter das Debug-Toolfenster mit drei Stack-Frames und den Variablen discount, goods und lines">
</p>

<p align="center"><sub>Ein Python-Programm, angehalten an einem Breakpoint, und die Änderung eines Agenten, die auf deine Antwort wartet. Außerhalb des Bildschirms gezeichnet am 2026-12-27 mit einem Debug-Build aus dem Quellcode von v1.16.0. Projekt und Agent sind erfunden.</sub></p>

Ferris IDEA ist eine Desktop-IDE: Editor, Code-Analyse, Refactoring, Debugger, Git, Datenbankwerkzeuge,
HTTP-Client und Terminal in einem nativen Fenster. Sie hat keinen Preis, kein Konto und keine
Lizenzprüfung.

Dieselben Operationen sind [MCP](https://modelcontextprotocol.io/)-Werkzeuge. Ein Agent wie Claude Code
kann über die IDE statt über eine Shell ein Symbol umbenennen, an einem Breakpoint anhalten oder SQL
ausführen. Jedes Werkzeug, das etwas ändert, prüft ein Recht, das du vergibst.

<sub>Unabhängiges Projekt: nicht mit JetBrains verbunden und von JetBrains weder unterstützt noch gesponsert. Vollständiger Hinweis: <a href="#independent-project-notice">Hinweis zum unabhängigen Projekt</a>.</sub>

<a id="try-it-in-the-browser"></a>

## Im Browser ausprobieren

[Den Editor mit einem Beispielprojekt öffnen](https://damiendrash.github.io/ferris-idea/try/) (Englisch): ohne Installation, ohne Konto.
Bearbeite Java-, Python- und andere Dateien, durchsuche das Projekt und führe SQL auf einer SQLite-Datenbank innerhalb der Seite aus.
Das ist nicht die vollständige IDE: Es gibt kein Terminal, keinen Build, keinen Debugger, keinen Sprachserver, kein Git und keinen KI-Agenten,
und du kannst keine eigenen Dateien öffnen. Was du tippst, ist weg, sobald du die Seite schließt.

<a id="install-in-one-line"></a><a id="platforms-and-requirements"></a><a id="install"></a>

## Installieren

macOS auf Apple Silicon und auf Intel, signiert und notarisiert. Der Download für Intel-Macs ist
Experimentell: Ein Mitwirkender hat einen Testbuild davon auf einem MacBook Pro (15,1) mit macOS 15.8.5
geprüft; auf eigener Hardware ist er nicht geprüft.

```sh
brew install --cask damiendrash/tap/ferris-idea
```

| System | Was du bekommst |
|---|---|
| macOS ohne Homebrew | das DMG im [neuesten Release](https://github.com/DamienDrash/ferris-idea/releases/latest) |
| Linux, x86_64 und aarch64 | AppImage, Debian-Paket oder Archiv im [neuesten Release](https://github.com/DamienDrash/ferris-idea/releases/latest); unsigniert; das Fenster ist nicht auf einem echten Linux-Desktop geprüft |
| Windows 11, x64 | ein unsigniertes ZIP, [eine Vorschau](https://damiendrash.github.io/ferris-idea/start/windows-preview/) ohne Installer |
| Container, ohne Fenster | `docker run -i --rm -v "$PWD:/workspace" ghcr.io/damiendrash/ferris-idea` startet den MCP-Server für den Ordner |
| Smartphone und Tablet | Apps, die sich mit deinem Computer verbinden, [Experimentell](https://damiendrash.github.io/ferris-idea/guides/remote/phone-and-tablet/); [iPhone-Beta](https://damiendrash.github.io/ferris-idea/de/start/install/#iphone) |

Befehle für jedes System und wie du einen Download prüfst:
[Ferris IDEA installieren](https://damiendrash.github.io/ferris-idea/start/install/). Danach folgen
[deine ersten zehn Minuten](https://damiendrash.github.io/ferris-idea/start/first-ten-minutes/). Language
Server und Debug-Adapter sind nicht enthalten; für einen fehlenden nennt Ferris IDEA den
Installationsbefehl.

<a id="whats-new"></a><a id="whats-new-in-15"></a>

## Neu in 1.20

Veröffentlicht am 2026-12-30.

- Ein neuer Tab, Overview, zeigt deine Projekte mit ihren Agentenaufgaben: Zustand, letzte Nachricht, Änderungen,
  Prüfungen und Kosten.
- Die Übersicht beginnt mit jeder Anfrage, die auf dich wartet; ein Befehl lässt sich dort einmalig erlauben.
- Rollback im Commit-Fenster nennt die Dateien und bewahrt ihren Text zuerst in der Local History auf.
- Eine gelöschte Datei behält ihre Zeile im Projektbaum, durchgestrichen, mit einem Knopf, der sie zurückholt.
- Commit-Fenster, Git-Log, Branches und Container sprechen Deutsch, vereinfachtes Chinesisch und Bulgarisch.
- Tastenkürzel, Plugins und vertraute Orte in den Einstellungen haben Knöpfe in ihren Zeilen, für Maus und Tastatur.
- Ein Klick öffnet ein Ergebnis von Search Everywhere.

In einfachen Worten: [Was ist neu](https://damiendrash.github.io/ferris-idea/whats-new/). Jede Änderung:
[CHANGELOG.md](CHANGELOG.md).

<a id="development-status"></a><a id="status"></a>

## Stand

**Funktioniert** (Works) heißt: heute implementiert, getestet und benutzbar, aber nicht ausgefeilt.
**Experimentell** (Experimental) heißt: implementiert, aber unvollständig oder instabil. **In Arbeit**
(In progress) heißt, dass Teile existieren: Verlass dich noch nicht darauf.

Das Fenster unter Linux, der selbst gehostete Server, Projekträume und die Apps für Smartphone und Tablet sind
**Experimentell** (Experimental). Verlass dich noch nicht darauf, wo deine Daten oder deine Sicherheit davon abhängen:
Das Fenster unter Linux wurde nur auf virtuellen Bildschirmen und in virtuellen Maschinen gesehen, der Server hat keine
unabhängige Sicherheitsprüfung, und die Release-Dateien der Apps wurden nicht auf einem echten Gerät installiert.

Nur Teile des Fensters werden Screenreadern beschrieben. Was seit Version 1.6 hinzugekommen ist, wurde
noch nicht direkt verglichen. Jede bekannte Lücke:
[Stand und bekannte Grenzen](https://damiendrash.github.io/ferris-idea/start/status-and-limits/).

<a id="highlights"></a><a id="features"></a>

## Was du damit tun kannst

**Code schreiben.** Vervollständigung, Inspektionen, Quick Fixes sowie Umbenennen oder Extrahieren über
Dateien hinweg, für Python, JavaScript, TypeScript, Java, Kotlin, SQL, Go, Rust, C, C++, PHP, Ruby, HTML
und CSS. **Funktioniert.**
[Code umbauen und formatieren](https://damiendrash.github.io/ferris-idea/guides/project/edit-and-refactor/)

**Mit Daten arbeiten.** Eine SQL-Konsole, Bearbeiten im Ergebnisraster, ER-Diagramme, Abfragepläne und ein
Vergleich zweier Schemas, der das Migrationsskript schreibt. **Funktioniert** mit PostgreSQL, MySQL,
MariaDB und SQLite.
[Ferris IDEA als SQL-Client nutzen](https://damiendrash.github.io/ferris-idea/guides/databases/sql-client/) ·
[Andere Systeme](https://damiendrash.github.io/ferris-idea/guides/databases/systems/)

<p align="center">
  <img src="docs/images/database.webp" width="100%" alt="Fenster von Ferris IDEA mit einer SQL-Datei, die customers und orders verbindet, darunter das Ergebnisraster mit fünf Zeilen zu customer, city, orders und spent, rechts das Database-Toolfenster mit dem Schemabaum einer SQLite-Datenbank: vier Tabellen, die Spalten, Schlüssel und Indizes von orders und eine View">
</p>

<p align="center"><sub>SQL, Ergebnisraster und Schemabaum an einer erfundenen SQLite-Datenbank. Außerhalb des Bildschirms gezeichnet am 2026-12-27 mit einem Debug-Build aus dem Quellcode von v1.16.0.</sub></p>

**Debuggen und testen.** Breakpoints mit Bedingungen, Werte neben dem Code, Hot Swap für Java und ein Baum
der Testergebnisse. **Funktioniert.**
[Ein Programm debuggen](https://damiendrash.github.io/ferris-idea/guides/run-debug/debug/)

**Git nutzen.** Vom Commit mit Diff bis zu Rebase und Konflikten in drei Spalten: **Funktioniert.** Sehen,
welcher Agent eine Zeile geschrieben hat: **Experimentell.**
[Änderungen committen](https://damiendrash.github.io/ferris-idea/guides/vcs/git/) ·
[Sehen, welche Zeilen ein Agent geschrieben hat](https://damiendrash.github.io/ferris-idea/guides/vcs/line-authors/)

**Weiter hinaus.** Ein HTTP-Client und ein Terminal: **Funktioniert.** Container, Kubernetes, Projekte über
SSH und ein Profiler: **Experimentell.**
[Über SSH arbeiten](https://damiendrash.github.io/ferris-idea/guides/remote/ssh/) ·
[Container](https://damiendrash.github.io/ferris-idea/guides/remote/containers/)

**Mit Agenten arbeiten.** Unter macOS führst du Claude Code und andere Agenten im Fenster aus und prüfst,
was sie geschrieben haben, Hunk für Hunk. Plane mit ihnen in denselben Tickets. **Experimentell.**
[Agenten](https://damiendrash.github.io/ferris-idea/guides/ai/agents/) ·
[Änderungen prüfen](https://damiendrash.github.io/ferris-idea/guides/ai/review-changes/) ·
[Tickets](https://damiendrash.github.io/ferris-idea/guides/planning/tickets/)

<a id="what-an-agent-can-do-with-it"></a><a id="try-it-in-five-minutes"></a><a id="what-an-agent-can-use"></a><a id="connect-your-agent"></a>

## Deinen Agenten verbinden

Ist Ferris IDEA auf macOS installiert, fügst du es so zu Claude Code hinzu. Es muss kein Fenster offen
sein:

```sh
claude mcp add ferris-idea -- /Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea mcp /path/to/project
```

Andere Systeme und MCP-Clients:
[KI-Agenten verbinden](https://damiendrash.github.io/ferris-idea/start/connect-an-agent/). Das Projekt wird
mit Claude Code getestet; andere Clients sollten funktionieren.

<a id="what-keeps-you-in-control"></a>

Lesen ist von Anfang an erlaubt, außer bei Dateien, deren Namen üblicherweise Geheimnisse enthalten. Eine
Änderung braucht ein Recht, und eine Ablehnung sagt, welches:

```console
$ ferris-idea call ~/shop copy_file '{"path":"app.py","target_dir":".","new_name":"copy.py","dry_run":false}'
error: not granted: this workspace does not grant agents the `write` right (create, change, move or
delete files of the workspace); nobody was asked. Only the user can grant it: …
```

Du vergibst es in deinem eigenen Einstellungsordner. Eine Datei des Projekts gibt einem Agenten nie ein
Recht. Es gibt 21 Rechte für ein Projekt und 4 für eine Datenbankverbindung, und jeder Aufruf, der etwas
ändert, hinterlässt eine Zeile in einem lokalen Protokoll.
[Einem Agenten Rechte geben](https://damiendrash.github.io/ferris-idea/guides/ai/rights/)

<a id="what-the-model-does-not-cover"></a><a id="what-leaves-your-machine"></a>

> [!CAUTION]
> **Lies das, bevor du `run` vergibst.** In einem Projekt, dem du vertraust, startet ein Agent mit `run`
> Programme als du, ohne Sandbox. Geheimnisse werden nur am Dateinamen erkannt. Was ein Agent liest, auch
> Zeilen einer Datenbank, geht an den Anbieter seines Modells.
> [Jede bekannte Grenze](https://damiendrash.github.io/ferris-idea/explanation/security-and-privacy/#known-limits)

Ferris IDEA bietet 508 MCP-Werkzeuge. Gezählt mit v1.20.0 am 2026-12-30. Eine Anzahl sagt nichts über die
Tiefe: [alle Werkzeuge mit ihren Rechten](https://damiendrash.github.io/ferris-idea/reference/mcp-tools/).

## Jetzt nutzen, oder noch nicht

**Probiere Ferris IDEA aus, wenn**

- du die IntelliJ-Art, mit Code und Datenbanken zu arbeiten, in einem quelloffenen, nativen Fenster willst;
- du mit Agenten baust und sie einen Debugger, eine Datenbanksitzung und Refactorings statt einer Shell
  benutzen sollen;
- du eine Codebasis lesen willst, die Agenten aus Spezifikationen geschrieben haben;
- du unter macOS auf Apple Silicon arbeitest, oder unter Linux und ein dort noch nicht geprüftes Fenster
  akzeptierst.

**Nutze es noch nicht, wenn**

- du eine IDE brauchst, die sich in Jahren täglicher Nutzung bewährt hat, oder eine Sprache außerhalb der
  zwei stabilen Arbeitsabläufe ohne Ecken und Kanten;
- du unter Windows arbeitest und mehr als eine unsignierte Vorschau brauchst;
- du vollständige Screenreader-Unterstützung brauchst;
- du eine geprüfte (auditierte) Sicherheitsgrenze zwischen einem Agenten und deinem Rechner brauchst.

<a id="parity-and-beyond"></a><a id="ferris-idea-and-openidea"></a><a id="what-it-costs-compared"></a>

## Der Vergleich

Der Umfang von IntelliJ IDEA Ultimate ist als Liste von Funktionsbereichen festgehalten. Die Zahl oben auf
dieser Seite sind die Bereiche, in denen Ferris IDEA neben dem Original bedient und die Unterschiede
notiert wurden:
[Parität mit IntelliJ IDEA](https://damiendrash.github.io/ferris-idea/explanation/parity/). Preise,
Bedingungen und andere quelloffene IDEs:
[Vergleich](https://damiendrash.github.io/ferris-idea/explanation/comparison/), mit allen Quellen in
[docs/COMPARISON.md](docs/COMPARISON.md).

<a id="configuration-and-files"></a><a id="faq"></a>

## Dokumentation

- **Start:** [installieren](https://damiendrash.github.io/ferris-idea/start/install/), [die ersten zehn Minuten](https://damiendrash.github.io/ferris-idea/start/first-ten-minutes/), [aktualisieren und deinstallieren](https://damiendrash.github.io/ferris-idea/start/update-and-uninstall/)
- **Datenbanken:** [verbinden](https://damiendrash.github.io/ferris-idea/guides/databases/connect/), [abfragen und bearbeiten](https://damiendrash.github.io/ferris-idea/guides/databases/query-and-edit/)
- **Für ein Team hosten:** [den Server installieren](https://damiendrash.github.io/ferris-idea/guides/self-hosting/install-the-server/)
- **Nachschlagen:** [Tastenkürzel](https://damiendrash.github.io/ferris-idea/reference/keyboard-shortcuts/), [Kommandozeile](https://damiendrash.github.io/ferris-idea/reference/cli/), [Konfigurationsdateien](https://damiendrash.github.io/ferris-idea/reference/file-formats/)
- **Fragen:** [Fragen und Antworten](https://damiendrash.github.io/ferris-idea/faq/) oder [ein Issue](https://github.com/DamienDrash/ferris-idea/issues). Es gibt keinen Chat und keine Zusage für Support.
- **Für Entwickler:** [ARCHITECTURE.md](ARCHITECTURE.md), [alle Dokumente](docs/README.md), [Roadmap](ROADMAP.md), [was seit 1.0 stabil bleibt](docs/STABILITY.md)

<a id="the-story"></a><a id="who-decides"></a>

## Wie es gebaut wird

KI-Agenten schreiben die Spezifikationen, den Code und die Tests und prüfen sie. Wer das Projekt betreut, eine Privatperson, entscheidet über Umfang, Veröffentlichung und alles, was die
Sicherheit schwächen würde. Die Regel ist, dass jede Funktion zuerst eine Spezifikation hat und dass eine
proprietäre Funktion nur anhand der Spezifikation gebaut wird. Wie das funktioniert, die Grenzen, die
Geschichte und die gemessenen Zahlen: [Wie Ferris IDEA entsteht](docs/HOW_IT_IS_MADE.md).

Entwickelt wird in einem privaten Arbeitsrepository. Dieses Repository erhält Exporte daraus, ohne die
Entwicklungsgeschichte. Kontakt für alles, was kein öffentliches Issue ist: wer das Projekt betreut
(E-Mail-Adresse in der [englischen README](README.md#who-decides)). Sicherheitsmeldungen: [SECURITY.md](SECURITY.md).

<a id="build-from-source"></a><a id="contributing"></a>

## Mitwirken

Issues, Reproduktionen, Übersetzungen und Sicherheitsmeldungen sind willkommen. Code von außen wird
übernommen, nachdem du das [Contributor License Agreement](docs/legal/CLA.md) angenommen hast. Lies zuerst
[CONTRIBUTING.md](CONTRIBUTING.md) und die
[Forschungsgrenzen](docs/legal/RESEARCH_BOUNDARIES.md). Wie du das Programm baust:
[Aus dem Quellcode bauen](CONTRIBUTING.md#build-from-source).

<a id="support-ferris-idea"></a>

## Ferris IDEA unterstützen

Ferris IDEA bleibt für alle quelloffen und kostenlos, und **Sponsern schaltet in der IDE nichts frei**.
[GitHub Sponsors](https://github.com/sponsors/DamienDrash) bezahlt Code-Signierung, Testrechner und die
KI-Kontingente, mit denen der größte Teil des Codes geschrieben und geprüft wird. Ein Stern oder ein
Fehlerbericht hilft ebenfalls.

<a id="license"></a>

## Lizenz

Ferris IDEA ist Open Source unter der [Apache License 2.0](LICENSE.md) (SPDX `Apache-2.0`). Kurz gesagt:
Du darfst es für jeden Zweck nutzen, bauen, ändern und weitergeben, auch kommerziell. Wer eine Kopie von
dir bekommt, muss die Lizenz und die Datei [NOTICE](NOTICE) mitbekommen, und geänderte Dateien müssen
angeben, dass sie geändert wurden. Die Lizenz enthält eine Patentlizenz jedes Mitwirkenden. Der Lizenzgeber
ist in [LICENSING.md](LICENSING.md) genannt; Kontakt: siehe [englische README](README.md#license).
Dieser Absatz ist eine Zusammenfassung, nicht die Bedingungen: Maßgeblich ist der Lizenztext. Versionen,
die vor dem 2026-11-25 veröffentlicht wurden, standen unter der PolyForm Shield License 1.0.0.

Ferris IDEA wird so bereitgestellt, wie es ist, ohne Gewährleistung, soweit das Gesetz es erlaubt
(Lizenz, Abschnitte 7 und 8). Mach Sicherungskopien von dem, was du damit öffnest.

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

Keymaps, Theme-Dateien und Icons offener Bereiche stammen aus der IntelliJ Platform, Community Edition
(Apache-2.0), die Editorschrift ist JetBrains Mono, und die Farben sind die von Nord. Die vollständige
Liste: [Danksagungen](docs/HOW_IT_IS_MADE.md#acknowledgements).
