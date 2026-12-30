<!-- translation-of: README.md blob: edcbeb48c95d8aeec79b135ffc3de690bc31ad5d review: needed -->
<!-- Този файл е превод на README.md на български език. Където двата текста се различават, важи английският. Първият ред записва английската версия (git blob), от която е направен преводът. -->
<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/design/assets/ferris-idea-banner.svg">
    <img src="docs/design/assets/ferris-idea-banner-light.svg" width="100%" alt="Ferris IDEA. Your IDE. Your database. Your model. (Твоята IDE. Твоята база данни. Твоят модел.) IDE, написана на Rust, с вграден SQL клиент, към която добавяш свой AI. До текста е символът на Ferris IDEA, рак, пред схематичен прозорец на редактор.">
  </picture>
</p>

<h1 align="center">Ferris IDEA</h1>

<p align="center">
  IDE с отворен код, написана на Rust, с вграден SQL клиент.<br>
  AI агентите, които свързваш, ползват същите операции, с права, които ти даваш.
</p>

<p align="center">
  <b>Цел: обхватът на IntelliJ IDEA Ultimate. 53 от 57 функционални области са проверени една до друга.</b>
</p>

<p align="center">
  <a href="https://github.com/DamienDrash/ferris-idea/releases/latest"><img alt="Последна версия" src="https://img.shields.io/github/v/release/DamienDrash/ferris-idea?style=flat-square&label=release&color=88C0D0"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/actions/workflows/ci.yml"><img alt="CI на публичното хранилище" src="https://github.com/DamienDrash/ferris-idea/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="#license"><img alt="Лиценз: Apache-2.0" src="https://img.shields.io/badge/license-Apache--2.0-4C566A?style=flat-square"></a>
  <a href="#install"><img alt="Прозорецът за настолен компютър е проверен на macOS, Apple Silicon" src="https://img.shields.io/badge/verified%20on-macOS%20(Apple%20Silicon)-4C566A?style=flat-square"></a>
  <a href="#connect-your-agent"><img alt="MCP сървър" src="https://img.shields.io/badge/MCP-server-4C566A?style=flat-square"></a>
</p>

<p align="center">
  <a href="#try-it-in-the-browser">Пробвай</a> ·
  <a href="#install"><b>Инсталиране</b></a> ·
  <a href="https://damiendrash.github.io/ferris-idea/"><b>Документация</b></a> ·
  <a href="#status">Състояние</a> ·
  <a href="#connect-your-agent">Свързване на агент</a> ·
  <a href="#contributing">Участие</a> ·
  <a href="#support-ferris-idea">Спонсорство</a>
</p>

<!-- language-switcher -->
<p align="center">
  <a href="README.md" lang="en">English</a> ·
  <a href="README.ar.md" lang="ar">العربية</a> ·
  <b>Български</b> ·
  <a href="README.de.md" lang="de">Deutsch</a> ·
  <a href="README.es.md" lang="es">Español</a> ·
  <a href="README.fr.md" lang="fr">Français</a> ·
  <a href="README.it.md" lang="it">Italiano</a> ·
  <a href="README.ru.md" lang="ru">Русский</a> ·
  <a href="README.tr.md" lang="tr">Türkçe</a> ·
  <a href="README.zh-CN.md" lang="zh-CN">简体中文</a>
</p>
<!-- /language-switcher -->

> [!NOTE]
> Това е превод на английския [README.md](README.md); където двата текста се различават, важи
> английският. Преводът е направен с помощта на AI и още не е прегледан от човек с роден български
> език; поправките са добре дошли. Част от свързаните страници са само на английски.

> [!WARNING]
> **Стабилна само за два работни процеса:** проект на Python, JavaScript, TypeScript, Java или SQL, и
> SQL върху PostgreSQL или MySQL. Прозорецът е проверен само на macOS с Apple Silicon. Кодът е написан
> почти изцяло от AI агенти и никой човек не го е прочел целия. Не е имало външен преглед на сигурността.
> [Какво работи и какво липсва](#status)

<p align="center">
  <img src="docs/images/hero-dark.webp" width="100%" alt="Прозорец на Ferris IDEA с малък Python проект: вляво дървото Project, редакторът е спрял на точка на прекъсване в pricing.py със стойностите на discount и goods до кода, вдясно AI Chat със заявка от демонстрационен агент да редактира един файл, нейния diff и бутоните Don't allow, Don't allow, tell why… и Allow once, а под тях прозорецът Debug с три стекови кадъра и променливите discount, goods и lines">
</p>

<p align="center"><sub>Python програма, спряна на точка на прекъсване, и редакция от агент, която чака твоя отговор. Начертано извън екрана на 2026-12-27 с debug компилация от изходния код на v1.16.0. Проектът и агентът са измислени.</sub></p>

Ferris IDEA е настолна IDE: редактор, анализ на кода, рефакториране, дебъгер, Git, инструменти за бази
данни, HTTP клиент и терминал в един нативен прозорец. Няма цена, акаунт или проверка на лиценз.

Същите операции са [MCP](https://modelcontextprotocol.io/) инструменти. Агент като Claude Code може да
преименува символ, да спре на точка на прекъсване или да изпълни SQL през IDE-то, вместо през shell.
Всеки инструмент, който променя нещо, проверява право, което ти даваш.

<sub>Независим проект: не е свързан с JetBrains, нито е одобрен или спонсориран от JetBrains. Пълно известие: <a href="#independent-project-notice">Известие за независим проект</a>.</sub>

<a id="try-it-in-the-browser"></a>

## Пробвай в браузъра

[Отвори редактора с примерен проект](https://damiendrash.github.io/ferris-idea/try/) (на английски): без инсталиране и без акаунт.
Редактирай файлове на Java, Python и други, търси в проекта и изпълнявай SQL върху база данни SQLite в самата страница.
Това не е пълната IDE: няма терминал, изграждане, дебъгер, езиков сървър, Git и AI агент и не можеш
да отваряш свои файлове. Написаното изчезва, когато затвориш страницата.

<a id="install-in-one-line"></a><a id="platforms-and-requirements"></a><a id="install"></a>

## Инсталиране

macOS на Apple Silicon и на Intel, подписана и нотаризирана. Изтеглянето за Mac с Intel е
Експериментално: участник в проекта провери негова тестова компилация на MacBook Pro (15,1) с
macOS 15.8.5; на наш собствен хардуер не е проверено.

```sh
brew install --cask damiendrash/tap/ferris-idea
```

| Система | Какво получаваш |
|---|---|
| macOS без Homebrew | DMG файла от [последната версия](https://github.com/DamienDrash/ferris-idea/releases/latest) |
| Linux, x86_64 и aarch64 | AppImage, Debian пакет или архив от [последната версия](https://github.com/DamienDrash/ferris-idea/releases/latest); без подпис; прозорецът не е проверен на истински Linux десктоп |
| Windows 11, x64 | ZIP без подпис, [предварителна версия](https://damiendrash.github.io/ferris-idea/start/windows-preview/) без инсталатор |
| Контейнер, без прозорец | `docker run -i --rm -v "$PWD:/workspace" ghcr.io/damiendrash/ferris-idea` стартира MCP сървъра за папката |
| Телефон и таблет | приложения, които се свързват с твоя компютър, [Експериментално](https://damiendrash.github.io/ferris-idea/guides/remote/phone-and-tablet/); [бета версия за iPhone](https://damiendrash.github.io/ferris-idea/bg/start/install/#iphone) |

Командите за всяка система и как да провериш изтегления файл:
[Инсталиране на Ferris IDEA](https://damiendrash.github.io/ferris-idea/start/install/). След това мини
през [първите десет минути](https://damiendrash.github.io/ferris-idea/start/first-ten-minutes/). Езикови
сървъри и дебъг адаптери не са включени; за липсващ Ferris IDEA назовава командата за инсталиране.

<a id="whats-new"></a><a id="whats-new-in-15"></a>

## Новото в 1.20

Издадена на 2026-12-30.

- Нов раздел, Overview, показва проектите ви със задачите на агентите им: състояние, последно съобщение, промени,
  проверки и цена.
- Прегледът започва с всяка заявка, която ви чака; една команда може да се разреши еднократно направо там.
- Rollback в прозореца Commit назовава файловете и първо запазва текста им в Local History.
- Изтрит файл запазва реда си в дървото на проекта, зачертан, с бутон, който го връща.
- Прозорецът Commit, дневникът на Git, клоновете и контейнерите са на немски, опростен китайски и български.
- Клавишните комбинации, плъгините и доверените места в настройките имат бутони на редовете си, за мишка и клавиатура.
- Едно щракване отваря резултат от Search Everywhere.

С прости думи: [Какво ново](https://damiendrash.github.io/ferris-idea/whats-new/). Всички промени:
[CHANGELOG.md](CHANGELOG.md).

<a id="development-status"></a><a id="status"></a>

## Състояние

**Работи** (Works) означава: реализирано, тествано и използваемо днес, но не изгладено.
**Експериментално** (Experimental) означава: реализирано, но непълно или нестабилно. **В процес на
разработка** (In progress) означава, че съществуват отделни части: още не разчитай на тях.

Прозорецът на Linux, самостоятелно хостваният сървър, проектните стаи и приложенията за телефон и таблет са
**Експериментални** (Experimental). Още не разчитай на тях там, където от тях зависят данните или сигурността ти:
прозорецът на Linux е виждан само на виртуални екрани и във виртуални машини, сървърът не е минал независим преглед
на сигурността, а файловете на приложенията от изданието не са инсталирани на истинско устройство.

Само част от прозореца е описана за екранните четци. Добавеното след версия 1.6 още не е сравнено една до
друга. Всички известни пропуски:
[Състояние и известни ограничения](https://damiendrash.github.io/ferris-idea/start/status-and-limits/).

<a id="highlights"></a><a id="features"></a>

## Какво можеш да правиш

**Да пишеш код.** Автодовършване, инспекции, бързи поправки и преименуване или извличане през няколко
файла, за Python, JavaScript, TypeScript, Java, Kotlin, SQL, Go, Rust, C, C++, PHP, Ruby, HTML и CSS.
**Работи.**
[Рефакториране и форматиране на код](https://damiendrash.github.io/ferris-idea/guides/project/edit-and-refactor/)

**Да работиш с данни.** SQL конзола, редактиране в таблицата с резултати, ER диаграми, планове на заявки
и сравнение на две схеми, което пише миграционния скрипт. **Работи** с PostgreSQL, MySQL, MariaDB и
SQLite.
[Ferris IDEA като SQL клиент](https://damiendrash.github.io/ferris-idea/guides/databases/sql-client/) ·
[Други системи](https://damiendrash.github.io/ferris-idea/guides/databases/systems/)

<p align="center">
  <img src="docs/images/database.webp" width="100%" alt="Прозорец на Ferris IDEA с SQL файл, който свързва customers и orders, под него таблицата с резултати с пет реда от customer, city, orders и spent, а вдясно прозорецът Database с дърво на SQLite схема: четири таблици, колоните, ключовете и индексите на orders и един изглед">
</p>

<p align="center"><sub>SQL, таблица с резултати и дърво на схемата върху измислена SQLite база. Начертано извън екрана на 2026-12-27 с debug компилация от изходния код на v1.16.0.</sub></p>

**Да дебъгваш и тестваш.** Точки на прекъсване с условия, стойности до кода, hot swap за Java и дърво с
резултатите от тестовете. **Работи.**
[Дебъгване на програма](https://damiendrash.github.io/ferris-idea/guides/run-debug/debug/)

**Да ползваш Git.** От commit с diff до rebase и конфликти в три панела: **Работи.** Да виждаш кой агент е
написал даден ред: **Експериментално.**
[Commit на промени](https://damiendrash.github.io/ferris-idea/guides/vcs/git/) ·
[Кои редове е написал агент](https://damiendrash.github.io/ferris-idea/guides/vcs/line-authors/)

**Да стигаш по-далеч.** HTTP клиент и терминал: **Работи.** Контейнери, Kubernetes, проекти през SSH и
профайлър: **Експериментално.** [Работа през SSH](https://damiendrash.github.io/ferris-idea/guides/remote/ssh/) ·
[Контейнери](https://damiendrash.github.io/ferris-idea/guides/remote/containers/)

**Да работиш с агенти.** На macOS пускаш Claude Code и други агенти в прозореца и преглеждаш написаното
от тях по hunk-ове. Планирате заедно в едни и същи тикети. **Експериментално.**
[Агенти](https://damiendrash.github.io/ferris-idea/guides/ai/agents/) ·
[Преглед на промените](https://damiendrash.github.io/ferris-idea/guides/ai/review-changes/) ·
[Тикети](https://damiendrash.github.io/ferris-idea/guides/planning/tickets/)

<a id="what-an-agent-can-do-with-it"></a><a id="try-it-in-five-minutes"></a><a id="what-an-agent-can-use"></a><a id="connect-your-agent"></a>

## Свържи своя агент

Когато Ferris IDEA е инсталирана на macOS, добави я към Claude Code така. Не е нужно да има отворен
прозорец:

```sh
claude mcp add ferris-idea -- /Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea mcp /path/to/project
```

Други системи и MCP клиенти:
[Свързване на AI агент](https://damiendrash.github.io/ferris-idea/start/connect-an-agent/). Проектът се
тества с Claude Code; очаква се и други клиенти да работят.

<a id="what-keeps-you-in-control"></a>

Четенето е позволено от самото начало, освен за файлове, чиито имена обикновено съдържат тайни. За
промяна е нужно право и отказът казва кое:

```console
$ ferris-idea call ~/shop copy_file '{"path":"app.py","target_dir":".","new_name":"copy.py","dry_run":false}'
error: not granted: this workspace does not grant agents the `write` right (create, change, move or
delete files of the workspace); nobody was asked. Only the user can grant it: …
```

Даваш го в собствената си папка с настройки. Файл от проекта никога не дава нищо на агент. Има 21 права
за проект и 4 за връзка с база данни, а всяко извикване, което променя нещо, оставя ред в локален
дневник. [Даване на права на агент](https://damiendrash.github.io/ferris-idea/guides/ai/rights/)

<a id="what-the-model-does-not-cover"></a><a id="what-leaves-your-machine"></a>

> [!CAUTION]
> **Прочети това, преди да дадеш `run`.** В проект, на който имаш доверие, агент с `run` стартира
> програми от твое име, без sandbox. Тайните се разпознават само по името на файла. Това, което агентът
> прочете, включително редове от база данни, отива при доставчика на неговия модел.
> [Всички известни ограничения](https://damiendrash.github.io/ferris-idea/explanation/security-and-privacy/#known-limits)

Ferris IDEA предлага 508 MCP инструмента. Преброени с v1.20.0 на 2026-12-30. Броят не казва нищо за
дълбочината:
[всички инструменти с правата им](https://damiendrash.github.io/ferris-idea/reference/mcp-tools/).

## Да я ползваш ли, или още не

**Опитай Ferris IDEA, ако**

- искаш начина на IntelliJ за работа с код и бази данни в един нативен прозорец с отворен код;
- разработваш с агенти и искаш те да ползват дебъгер, сесия към база данни и рефакторирания вместо shell;
- искаш да четеш кодова база, написана от агенти по спецификации;
- работиш на macOS с Apple Silicon или на Linux и приемаш прозорец, който там още не е проверен.

**Още не я ползвай, ако**

- ти трябва IDE, доказана с години ежедневна употреба, или език извън двата стабилни работни процеса без
  грапавини;
- си на Windows и ти трябва повече от предварителна версия без подпис;
- ти трябва пълна поддръжка на екранни четци;
- ти трябва одитирана граница на сигурност между агент и твоята машина.

<a id="parity-and-beyond"></a><a id="ferris-idea-and-openidea"></a><a id="what-it-costs-compared"></a>

## Как се сравнява

Обхватът на IntelliJ IDEA Ultimate е записан като списък от функционални области. Числото в началото на
тази страница са областите, в които Ferris IDEA е управлявана редом с оригинала и разликите са записани:
[Паритет с IntelliJ IDEA](https://damiendrash.github.io/ferris-idea/explanation/parity/). Цени, условия и
други IDE с отворен код:
[Сравнение](https://damiendrash.github.io/ferris-idea/explanation/comparison/), с всички източници в
[docs/COMPARISON.md](docs/COMPARISON.md).

<a id="configuration-and-files"></a><a id="faq"></a>

## Документация

- **Начало:** [инсталиране](https://damiendrash.github.io/ferris-idea/start/install/), [първите десет минути](https://damiendrash.github.io/ferris-idea/start/first-ten-minutes/), [обновяване и деинсталиране](https://damiendrash.github.io/ferris-idea/start/update-and-uninstall/)
- **Бази данни:** [свързване](https://damiendrash.github.io/ferris-idea/guides/databases/connect/), [заявки и редактиране](https://damiendrash.github.io/ferris-idea/guides/databases/query-and-edit/)
- **Хостване за екип:** [инсталиране на сървъра](https://damiendrash.github.io/ferris-idea/guides/self-hosting/install-the-server/)
- **Справки:** [клавишни комбинации](https://damiendrash.github.io/ferris-idea/reference/keyboard-shortcuts/), [команден ред](https://damiendrash.github.io/ferris-idea/reference/cli/), [конфигурационни файлове](https://damiendrash.github.io/ferris-idea/reference/file-formats/)
- **Въпроси:** [въпроси и отговори](https://damiendrash.github.io/ferris-idea/faq/) или [issue](https://github.com/DamienDrash/ferris-idea/issues). Няма чат и няма обещана поддръжка.
- **За разработчици:** [ARCHITECTURE.md](ARCHITECTURE.md), [всички документи](docs/README.md), [пътна карта](ROADMAP.md), [какво остава стабилно от 1.0](docs/STABILITY.md)

<a id="the-story"></a><a id="who-decides"></a>

## Как се създава

AI агенти пишат спецификациите, кода и тестовете и ги преглеждат. Поддържащият проекта, частно лице, решава за обхвата, публикуването и всичко, което би отслабило сигурността.
Правилото е, че всяка функция първо има спецификация и че патентована (proprietary) функция се изгражда
само по спецификацията. Как работи това, границите му, историята и измерените числа:
[Как се създава Ferris IDEA](docs/HOW_IT_IS_MADE.md).

Разработката се води в частно работно хранилище. Това хранилище получава експорти от него, без историята
на разработката. Контакт за всичко, което не е публичен issue: поддържащият проекта
(имейл адрес в [английския README](README.md#who-decides)). Сигнали за сигурността: [SECURITY.md](SECURITY.md).

<a id="build-from-source"></a><a id="contributing"></a>

## Участие

Добре дошли са issues, възпроизвеждания на проблеми, преводи и сигнали за сигурността. Код отвън се
приема, след като приемеш [Contributor License Agreement](docs/legal/CLA.md). Първо прочети
[CONTRIBUTING.md](CONTRIBUTING.md) и
[границите на изследването](docs/legal/RESEARCH_BOUNDARIES.md). Как се компилира програмата:
[Компилиране от изходния код](CONTRIBUTING.md#build-from-source).

<a id="support-ferris-idea"></a>

## Подкрепи Ferris IDEA

Ferris IDEA остава с отворен код и безплатна за всички, а **спонсорството не отключва нищо в IDE-то**.
[GitHub Sponsors](https://github.com/sponsors/DamienDrash) плаща подписването на кода, тестовите машини и
AI квотите, с които е написан и прегледан по-голямата част от кода. Звезда или доклад за грешка също
помагат.

<a id="license"></a>

## Лиценз

Ferris IDEA е с отворен код под [Apache License 2.0](LICENSE.md) (SPDX `Apache-2.0`). Накратко: можеш да я
ползваш, компилираш, променяш и разпространяваш за всякаква цел, включително търговска. Всеки, който
получи копие от теб, трябва да получи с него лиценза и файла [NOTICE](NOTICE), а променените файлове
трябва да казват, че са променени. Лицензът включва патентен лиценз от всеки сътрудник. Лицензодателят е
посочен в [LICENSING.md](LICENSING.md); контакт: вижте [английския README](README.md#license). Този
абзац е резюме, не са условията: решава текстът на лиценза. Версиите, публикувани преди 2026-11-25, бяха
под PolyForm Shield License 1.0.0.

Ferris IDEA се предоставя „както е“, без гаранция, доколкото законът позволява (лиценз, раздели 7 и 8).
Пази резервни копия на това, което отваряш с нея.

Името и логото не са покрити от лиценза: [TRADEMARKS.md](TRADEMARKS.md) описва как проектът иска да се
ползват. „Ferris IDEA“ не е регистрирана търговска марка. Частите от трети страни запазват своите
лицензи: [NOTICE](NOTICE), [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md),
[LICENSES](docs/legal/THIRD_PARTY_LICENCES.md) и [PROVENANCE.md](docs/legal/PROVENANCE.md).

<a id="independent-project-notice"></a>

## Известие за независим проект

Ferris IDEA е независим изследователски проект. Не е свързан с JetBrains или екипа на ArtCraft, нито е
одобрен или спонсориран от тях. JetBrains, IntelliJ IDEA и DataGrip са търговски марки на JetBrains
s.r.o.; ArtCraft е търговска марка на ArtCraft Team. Всички други имена са търговски марки на съответните
им притежатели.

<a id="acknowledgements"></a>

## Благодарности

Клавишните подредби, файловете с теми и иконите от отворените области идват от IntelliJ Platform,
community edition (Apache-2.0), шрифтът на редактора е JetBrains Mono, а цветовете са тези на Nord.
Пълният списък: [Благодарности](docs/HOW_IT_IS_MADE.md#acknowledgements).
