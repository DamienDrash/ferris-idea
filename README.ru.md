<!-- translation-of: README.md blob: 21e114fb9717165a1e8b293ba9000b9d3d171666 review: needed -->
<!-- Этот файл — перевод README.md на русский язык. Если тексты расходятся, действует английская версия. В первой строке записана версия английского файла (git blob), с которой сделан перевод. -->
<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/design/assets/ferris-idea-banner.svg">
    <img src="docs/design/assets/ferris-idea-banner-light.svg" width="100%" alt="Ferris IDEA. Your IDE. Your database. Your model. (Ваша IDE. Ваша база данных. Ваша модель.) IDE на Rust со встроенным SQL-клиентом, ИИ вы подключаете сами. Рядом с текстом — символ Ferris IDEA, краб, перед схематичным окном редактора.">
  </picture>
</p>

<h1 align="center">Ferris IDEA</h1>

<p align="center">
  IDE с открытым исходным кодом, написанная на Rust, со встроенным SQL-клиентом.<br>
  ИИ-агенты, которых вы подключаете, выполняют те же операции с правами, которые вы им выдаёте.
</p>

<p align="center">
  <b>Цель: объём возможностей IntelliJ IDEA Ultimate. 53 из 57 функциональных областей проверены бок о бок.</b>
</p>

<p align="center">
  <a href="https://github.com/DamienDrash/ferris-idea/releases/latest"><img alt="Последний релиз" src="https://img.shields.io/github/v/release/DamienDrash/ferris-idea?style=flat-square&label=release&color=88C0D0"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/actions/workflows/ci.yml"><img alt="CI публичного репозитория" src="https://github.com/DamienDrash/ferris-idea/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="#license"><img alt="Лицензия: Apache-2.0" src="https://img.shields.io/badge/license-Apache--2.0-4C566A?style=flat-square"></a>
  <a href="#install"><img alt="Окно приложения проверено на macOS, Apple Silicon" src="https://img.shields.io/badge/verified%20on-macOS%20(Apple%20Silicon)-4C566A?style=flat-square"></a>
  <a href="#connect-your-agent"><img alt="MCP-сервер" src="https://img.shields.io/badge/MCP-server-4C566A?style=flat-square"></a>
</p>

<p align="center">
  <a href="#try-it-in-the-browser">Попробовать</a> ·
  <a href="#install"><b>Установка</b></a> ·
  <a href="https://damiendrash.github.io/ferris-idea/"><b>Документация</b></a> ·
  <a href="#status">Состояние</a> ·
  <a href="#connect-your-agent">Подключить агента</a> ·
  <a href="#contributing">Участие</a> ·
  <a href="#support-ferris-idea">Спонсорство</a>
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
  <b>Русский</b> ·
  <a href="README.tr.md" lang="tr">Türkçe</a> ·
  <a href="README.zh-CN.md" lang="zh-CN">简体中文</a>
</p>
<!-- /language-switcher -->

> [!NOTE]
> Это перевод английского [README.md](README.md); если тексты расходятся, действует английская версия.
> Перевод подготовлен с помощью ИИ и ещё не проверен носителем языка; исправления приветствуются. Часть
> страниц по ссылкам есть только на английском.

> [!WARNING]
> **Стабильна только для двух сценариев:** проект на Python, JavaScript, TypeScript, Java или SQL и
> SQL на PostgreSQL или MySQL. Окно проверено только на macOS с Apple Silicon. Код почти полностью
> написан ИИ-агентами, и ни один человек не прочитал его целиком. Внешнего аудита безопасности не было.
> [Что работает и чего не хватает](#status)

<p align="center">
  <img src="docs/images/hero-dark.webp" width="100%" alt="Окно Ferris IDEA с небольшим Python-проектом: слева дерево Project, редактор остановлен на точке останова в pricing.py, значения discount и goods показаны рядом с кодом, справа AI Chat с запросом демонстрационного агента на изменение одного файла, его diff и кнопками Don't allow, Don't allow, tell why… и Allow once, а ниже — окно Debug с тремя кадрами стека и переменными discount, goods и lines">
</p>

<p align="center"><sub>Python-программа, остановленная на точке останова, и изменение от агента, ожидающее вашего ответа. Отрисовано вне экрана 2026-12-27 отладочной сборкой из исходного кода v1.16.0. Проект и агент вымышлены.</sub></p>

Ferris IDEA — настольная IDE: редактор, анализ кода, рефакторинг, отладчик, Git, инструменты для баз
данных, HTTP-клиент и терминал в одном нативном окне. У неё нет цены, учётной записи и проверки лицензии.

Те же операции доступны как инструменты [MCP](https://modelcontextprotocol.io/). Агент вроде Claude Code
может переименовать символ, остановиться на точке останова или выполнить SQL через IDE, а не через shell.
Каждый инструмент, который что-то меняет, проверяет право, которое вы выдаёте.

<sub>Независимый проект: не связан с JetBrains, не одобрен и не спонсируется JetBrains. Полное уведомление: <a href="#independent-project-notice">Уведомление о независимом проекте</a>.</sub>

<a id="try-it-in-the-browser"></a>

## Попробовать в браузере

[Откройте редактор с примером проекта](https://damiendrash.github.io/ferris-idea/try/) (на английском): без установки и без учётной записи.
Редактируйте файлы Java, Python и другие, ищите по проекту и выполняйте SQL в базе SQLite прямо на странице.
Это не полная IDE: здесь нет терминала, сборки, отладчика, языкового сервера, Git и ИИ-агента, а свои файлы открыть
нельзя. Всё, что вы набрали, пропадает при закрытии страницы.

<a id="install-in-one-line"></a><a id="platforms-and-requirements"></a><a id="install"></a>

## Установка

macOS на Apple Silicon и на Intel, с подписью и нотаризацией. Загрузка для Mac с Intel экспериментальная:
участник проекта проверил её тестовую сборку на MacBook Pro (15,1) с macOS 15.8.5; на нашем собственном
оборудовании она не проверена.

```sh
brew install --cask damiendrash/tap/ferris-idea
```

| Система | Что вы получаете |
|---|---|
| macOS без Homebrew | DMG из [последнего релиза](https://github.com/DamienDrash/ferris-idea/releases/latest) |
| Linux, x86_64 и aarch64 | AppImage, Debian-пакет или архив из [последнего релиза](https://github.com/DamienDrash/ferris-idea/releases/latest); без подписи; окно не проверено на настоящем рабочем столе Linux |
| Windows 11, x64 | неподписанный ZIP, [предварительная версия](https://damiendrash.github.io/ferris-idea/start/windows-preview/) без установщика |
| Контейнер, без окна | `docker run -i --rm -v "$PWD:/workspace" ghcr.io/damiendrash/ferris-idea` запускает MCP-сервер для папки |
| Телефон и планшет | приложения, которые подключаются к вашему компьютеру, [Экспериментально](https://damiendrash.github.io/ferris-idea/guides/remote/phone-and-tablet/); [бета-версия для iPhone](https://damiendrash.github.io/ferris-idea/ru/start/install/#iphone) |

Команды для каждой системы и способы проверить скачанный файл:
[Установка Ferris IDEA](https://damiendrash.github.io/ferris-idea/start/install/). Затем пройдите
[первые десять минут](https://damiendrash.github.io/ferris-idea/start/first-ten-minutes/). Языковые
серверы и отладочные адаптеры не входят в поставку; для отсутствующего Ferris IDEA называет команду
установки.

<a id="whats-new"></a><a id="whats-new-in-15"></a>

## Что нового в 1.20

Выпущена 2026-12-30.

- Новая вкладка Overview показывает ваши проекты с задачами их агентов: состояние, последнее сообщение, изменения,
  проверки и стоимость.
- Обзор начинается со всех запросов, которые ждут вас; команду можно разрешить один раз прямо там.
- Rollback в окне Commit называет файлы и сначала сохраняет их текст в Local History.
- Удалённый файл сохраняет свою строку в дереве проекта, зачёркнутую, с кнопкой, которая его возвращает.
- Окно Commit, журнал Git, ветки и контейнеры доступны на немецком, упрощённом китайском и болгарском.
- У сочетаний клавиш, плагинов и доверенных мест в настройках есть кнопки в строках, для мыши и клавиатуры.
- Один щелчок открывает результат Search Everywhere.

Простыми словами: [Что нового](https://damiendrash.github.io/ferris-idea/whats-new/). Все изменения:
[CHANGELOG.md](CHANGELOG.md).

<a id="development-status"></a><a id="status"></a>

## Состояние

**Работает** (Works) означает: реализовано, протестировано и пригодно к использованию сегодня, но не
отшлифовано. **Экспериментально** (Experimental) означает: реализовано, но неполно или нестабильно.
**В разработке** (In progress) означает, что есть отдельные части: пока не полагайтесь на них.

Окно в Linux, самостоятельно размещаемый сервер, проектные комнаты и приложения для телефона и планшета
сейчас **экспериментальные** (Experimental). Пока не полагайтесь на них там, где от этого зависят ваши данные или
безопасность: окно в Linux видели только на виртуальных дисплеях и в виртуальных машинах, сервер не проходил
независимой проверки безопасности, а релизные файлы приложений не устанавливались на настоящее устройство.

Экранным дикторам описана только часть окна. Добавленное после версии 1.6 ещё не сравнивалось бок о бок.
Все известные пробелы:
[Состояние и известные ограничения](https://damiendrash.github.io/ferris-idea/start/status-and-limits/).

<a id="highlights"></a><a id="features"></a>

## Что вы можете делать

**Писать код.** Автодополнение, инспекции, быстрые исправления, переименование и извлечение сразу по
нескольким файлам для Python, JavaScript, TypeScript, Java, Kotlin, SQL, Go, Rust, C, C++, PHP, Ruby, HTML
и CSS. **Работает.**
[Рефакторинг и форматирование кода](https://damiendrash.github.io/ferris-idea/guides/project/edit-and-refactor/)

**Работать с данными.** SQL-консоль, редактирование в таблице результатов, ER-диаграммы, планы запросов и
сравнение двух схем, которое пишет скрипт миграции. **Работает** с PostgreSQL, MySQL, MariaDB и SQLite.
[Ferris IDEA как SQL-клиент](https://damiendrash.github.io/ferris-idea/guides/databases/sql-client/) ·
[Другие системы](https://damiendrash.github.io/ferris-idea/guides/databases/systems/)

<p align="center">
  <img src="docs/images/database.webp" width="100%" alt="Окно Ferris IDEA с SQL-файлом, объединяющим customers и orders, под ним таблица результатов с пятью строками customer, city, orders и spent, а справа окно Database с деревом схемы SQLite: четыре таблицы, столбцы, ключи и индексы таблицы orders и одно представление">
</p>

<p align="center"><sub>SQL, таблица результатов и дерево схемы на вымышленной базе SQLite. Отрисовано вне экрана 2026-12-27 отладочной сборкой из исходного кода v1.16.0.</sub></p>

**Отлаживать и тестировать.** Точки останова с условиями, значения рядом с кодом, hot swap для Java и
дерево результатов тестов. **Работает.**
[Отладка программы](https://damiendrash.github.io/ferris-idea/guides/run-debug/debug/)

**Пользоваться Git.** От commit с diff до rebase и конфликтов в трёх панелях: **Работает.** Видеть, какой
агент написал строку: **Экспериментально.**
[Фиксация изменений](https://damiendrash.github.io/ferris-idea/guides/vcs/git/) ·
[Какие строки написал агент](https://damiendrash.github.io/ferris-idea/guides/vcs/line-authors/)

**Идти дальше.** HTTP-клиент и терминал: **Работает.** Контейнеры, Kubernetes, проекты по SSH и
профилировщик: **Экспериментально.** [Работа по SSH](https://damiendrash.github.io/ferris-idea/guides/remote/ssh/) ·
[Контейнеры](https://damiendrash.github.io/ferris-idea/guides/remote/containers/)

**Работать с агентами.** В macOS запускайте Claude Code и других агентов в окне и проверяйте написанное ими
по фрагментам (hunk). Планируйте с ними в одних и тех же тикетах. **Экспериментально.**
[Агенты](https://damiendrash.github.io/ferris-idea/guides/ai/agents/) ·
[Проверка изменений](https://damiendrash.github.io/ferris-idea/guides/ai/review-changes/) ·
[Тикеты](https://damiendrash.github.io/ferris-idea/guides/planning/tickets/)

<a id="what-an-agent-can-do-with-it"></a><a id="try-it-in-five-minutes"></a><a id="what-an-agent-can-use"></a><a id="connect-your-agent"></a>

## Подключите своего агента

Когда Ferris IDEA установлена в macOS, добавьте её в Claude Code так. Открытое окно не требуется:

```sh
claude mcp add ferris-idea -- /Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea mcp /path/to/project
```

Другие системы и MCP-клиенты:
[Подключить ИИ-агента](https://damiendrash.github.io/ferris-idea/start/connect-an-agent/). Проект
тестируется с Claude Code; другие клиенты должны работать.

<a id="what-keeps-you-in-control"></a>

Чтение разрешено с самого начала, кроме файлов, имена которых обычно указывают на секреты. Для изменения
нужно право, и в отказе сказано, какое:

```console
$ ferris-idea call ~/shop copy_file '{"path":"app.py","target_dir":".","new_name":"copy.py","dry_run":false}'
error: not granted: this workspace does not grant agents the `write` right (create, change, move or
delete files of the workspace); nobody was asked. Only the user can grant it: …
```

Вы выдаёте его в собственной папке настроек. Файл проекта никогда не даёт агенту никаких прав. Есть 21
право для проекта и 4 для подключения к базе данных, и каждый вызов, который что-то меняет, оставляет
строку в локальном журнале. [Выдача прав агенту](https://damiendrash.github.io/ferris-idea/guides/ai/rights/)

<a id="what-the-model-does-not-cover"></a><a id="what-leaves-your-machine"></a>

> [!CAUTION]
> **Прочитайте это, прежде чем выдавать `run`.** В проекте, которому вы доверяете, агент с `run`
> запускает программы от вашего имени, без песочницы. Секреты распознаются только по имени файла. То, что
> агент читает, включая строки базы данных, уходит поставщику его модели.
> [Все известные ограничения](https://damiendrash.github.io/ferris-idea/explanation/security-and-privacy/#known-limits)

Ferris IDEA предлагает 508 MCP-инструментов. Подсчитано на v1.20.1 2026-12-31. Количество ничего не
говорит о глубине:
[все инструменты и их права](https://damiendrash.github.io/ferris-idea/reference/mcp-tools/).

## Пользоваться уже сейчас или подождать

**Попробуйте Ferris IDEA, если**

- вам нужен подход IntelliJ к работе с кодом и базами данных в одном нативном окне с открытым кодом;
- вы разрабатываете с агентами и хотите, чтобы вместо shell они пользовались отладчиком, сессией базы
  данных и рефакторингами;
- вы хотите читать кодовую базу, написанную агентами по спецификациям;
- вы работаете в macOS на Apple Silicon или в Linux и готовы к окну, которое там ещё не проверено.

**Пока не пользуйтесь, если**

- вам нужна IDE, проверенная годами ежедневной работы, или язык вне двух стабильных сценариев без
  шероховатостей;
- вы работаете в Windows и вам нужно больше, чем неподписанная предварительная версия;
- вам нужна полная поддержка экранных дикторов;
- вам нужна проверенная аудитом граница безопасности между агентом и вашим компьютером.

<a id="parity-and-beyond"></a><a id="ferris-idea-and-openidea"></a><a id="what-it-costs-compared"></a>

## Сравнение

Объём IntelliJ IDEA Ultimate записан в виде списка функциональных областей. Число в начале этой страницы —
это области, в которых Ferris IDEA использовали рядом с оригиналом и записывали различия:
[Паритет с IntelliJ IDEA](https://damiendrash.github.io/ferris-idea/explanation/parity/). Цены, условия и
другие IDE с открытым кодом:
[Сравнение](https://damiendrash.github.io/ferris-idea/explanation/comparison/), со всеми источниками в
[docs/COMPARISON.md](docs/COMPARISON.md).

<a id="configuration-and-files"></a><a id="faq"></a>

## Документация

- **Начало:** [установка](https://damiendrash.github.io/ferris-idea/start/install/), [первые десять минут](https://damiendrash.github.io/ferris-idea/start/first-ten-minutes/), [обновление и удаление](https://damiendrash.github.io/ferris-idea/start/update-and-uninstall/)
- **Базы данных:** [подключение](https://damiendrash.github.io/ferris-idea/guides/databases/connect/), [запросы и редактирование](https://damiendrash.github.io/ferris-idea/guides/databases/query-and-edit/)
- **Хостинг для команды:** [установка сервера](https://damiendrash.github.io/ferris-idea/guides/self-hosting/install-the-server/)
- **Справка:** [сочетания клавиш](https://damiendrash.github.io/ferris-idea/reference/keyboard-shortcuts/), [командная строка](https://damiendrash.github.io/ferris-idea/reference/cli/), [файлы конфигурации](https://damiendrash.github.io/ferris-idea/reference/file-formats/)
- **Вопросы:** [вопросы и ответы](https://damiendrash.github.io/ferris-idea/faq/) или [issue](https://github.com/DamienDrash/ferris-idea/issues). Чата нет, и поддержка не гарантируется.
- **Разработчикам:** [ARCHITECTURE.md](ARCHITECTURE.md), [все документы](docs/README.md), [дорожная карта](ROADMAP.md), [что остаётся стабильным с версии 1.0](docs/STABILITY.md)

<a id="the-story"></a><a id="who-decides"></a>

## Как это создаётся

ИИ-агенты пишут спецификации, код и тесты и проверяют их. Сопровождающий проекта, частное
лицо, решает, что входит в объём, что публикуется и всё, что могло бы ослабить безопасность. Правило таково:
у каждой функции сначала есть спецификация, а проприетарная (proprietary) функция создаётся только по
спецификации. Как это устроено, где границы, история и измеренные цифры:
[Как делается Ferris IDEA](docs/HOW_IT_IS_MADE.md).

Разработка идёт в закрытом рабочем репозитории. Этот репозиторий получает из него выгрузки без истории
разработки. Контакт для всего, что не является публичным issue: сопровождающий проекта
(адрес электронной почты — в [английском README](README.md#who-decides)). Сообщения о безопасности: [SECURITY.md](SECURITY.md).

<a id="build-from-source"></a><a id="contributing"></a>

## Участие

Приветствуются issues, воспроизведения ошибок, переводы и сообщения об уязвимостях. Код извне принимается
после того, как вы примете [Contributor License Agreement](docs/legal/CLA.md). Сначала прочитайте
[CONTRIBUTING.md](CONTRIBUTING.md) и
[границы исследования](docs/legal/RESEARCH_BOUNDARIES.md). Как собрать программу:
[Сборка из исходного кода](CONTRIBUTING.md#build-from-source).

<a id="support-ferris-idea"></a>

## Поддержать Ferris IDEA

Ferris IDEA остаётся открытой и бесплатной для всех, а **спонсорство ничего не разблокирует в IDE**.
[GitHub Sponsors](https://github.com/sponsors/DamienDrash) оплачивает подпись кода, тестовые машины и
квоты ИИ, с помощью которых написана и проверена большая часть кода. Звезда или сообщение об ошибке тоже
помогают.

<a id="license"></a>

## Лицензия

Ferris IDEA — открытое ПО под [Apache License 2.0](LICENSE.md) (SPDX `Apache-2.0`). Коротко: вы можете
использовать, собирать, изменять и передавать её для любых целей, в том числе коммерческих. Тот, кто
получает от вас копию, должен получить вместе с ней лицензию и файл [NOTICE](NOTICE), а изменённые файлы
должны сообщать, что они изменены. Лицензия включает патентную лицензию от каждого участника. Лицензиар назван в
[LICENSING.md](LICENSING.md); контакт: см. [английский README](README.md#license). Этот абзац —
краткое изложение, а не условия: решающим является текст лицензии. Версии, опубликованные до 2026-11-25,
распространялись под PolyForm Shield License 1.0.0.

Ferris IDEA предоставляется «как есть», без гарантий, в той мере, в какой это допускает закон (лицензия,
разделы 7 и 8). Делайте резервные копии того, что открываете в ней.

Название и логотип не покрываются лицензией: [TRADEMARKS.md](TRADEMARKS.md) описывает, как проект хочет,
чтобы их использовали. «Ferris IDEA» не является зарегистрированным товарным знаком. Сторонние части
сохраняют собственные лицензии: [NOTICE](NOTICE), [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md),
[LICENSES](docs/legal/THIRD_PARTY_LICENCES.md) и [PROVENANCE.md](docs/legal/PROVENANCE.md).

<a id="independent-project-notice"></a>

## Уведомление о независимом проекте

Ferris IDEA — независимый исследовательский проект. Он не связан с JetBrains или командой ArtCraft, не
одобрен и не спонсируется ими. JetBrains, IntelliJ IDEA и DataGrip — товарные знаки JetBrains s.r.o.;
ArtCraft — товарный знак ArtCraft Team. Все прочие названия являются товарными знаками их владельцев.

<a id="acknowledgements"></a>

## Благодарности

Раскладки клавиш, файлы тем и значки из открытых областей взяты из IntelliJ Platform, community edition
(Apache-2.0), шрифт редактора — JetBrains Mono, цвета — Nord. Полный список:
[Благодарности](docs/HOW_IT_IS_MADE.md#acknowledgements).
