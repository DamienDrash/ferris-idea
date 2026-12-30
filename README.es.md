<!-- translation-of: README.md blob: edcbeb48c95d8aeec79b135ffc3de690bc31ad5d review: needed -->
<!-- Este archivo es una traducción al español de README.md. En caso de discrepancia, prevalece la versión en inglés. -->
<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/design/assets/ferris-idea-banner.svg">
    <img src="docs/design/assets/ferris-idea-banner-light.svg" width="100%" alt="Ferris IDEA. Your IDE. Your database. Your model. (Tu IDE. Tu base de datos. Tu modelo.) IDE nativo en Rust, cliente SQL integrado y la IA que tú traigas. Junto al texto, el símbolo del cangrejo de Ferris IDEA delante de una ventana de editor esquemática.">
  </picture>
</p>

<h1 align="center">Ferris IDEA</h1>

<p align="center">
  Un IDE de código abierto escrito en Rust, con un cliente SQL integrado.<br>
  Los agentes de IA que conectas usan las mismas operaciones, con los derechos que tú concedes.
</p>

<p align="center">
  <b>Objetivo: el alcance de IntelliJ IDEA Ultimate. 53 de 57 áreas de funciones comprobadas lado a lado.</b>
</p>

<p align="center">
  <a href="https://github.com/DamienDrash/ferris-idea/releases/latest"><img alt="Última versión publicada" src="https://img.shields.io/github/v/release/DamienDrash/ferris-idea?style=flat-square&label=release&color=88C0D0"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/actions/workflows/ci.yml"><img alt="CI del repositorio público" src="https://github.com/DamienDrash/ferris-idea/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="#license"><img alt="Licencia: Apache-2.0" src="https://img.shields.io/badge/license-Apache--2.0-4C566A?style=flat-square"></a>
  <a href="#install"><img alt="Ventana de escritorio verificada en macOS, Apple Silicon" src="https://img.shields.io/badge/verified%20on-macOS%20(Apple%20Silicon)-4C566A?style=flat-square"></a>
  <a href="#connect-your-agent"><img alt="Servidor MCP" src="https://img.shields.io/badge/MCP-server-4C566A?style=flat-square"></a>
</p>

<p align="center">
  <a href="#try-it-in-the-browser">Probar</a> ·
  <a href="#install"><b>Instalar</b></a> ·
  <a href="https://damiendrash.github.io/ferris-idea/"><b>Documentación</b></a> ·
  <a href="#status">Estado</a> ·
  <a href="#connect-your-agent">Conectar un agente</a> ·
  <a href="#contributing">Contribuir</a> ·
  <a href="#support-ferris-idea">Patrocinar</a>
</p>

<!-- language-switcher -->
<p align="center">
  <a href="README.md" lang="en">English</a> ·
  <a href="README.ar.md" lang="ar">العربية</a> ·
  <a href="README.bg.md" lang="bg">Български</a> ·
  <a href="README.de.md" lang="de">Deutsch</a> ·
  <b>Español</b> ·
  <a href="README.fr.md" lang="fr">Français</a> ·
  <a href="README.it.md" lang="it">Italiano</a> ·
  <a href="README.ru.md" lang="ru">Русский</a> ·
  <a href="README.tr.md" lang="tr">Türkçe</a> ·
  <a href="README.zh-CN.md" lang="zh-CN">简体中文</a>
</p>
<!-- /language-switcher -->

> [!NOTE]
> Esta es una traducción del [README.md](README.md) en inglés; donde ambos difieran, prevalece la versión
> en inglés. Esta traducción se redactó con ayuda de IA (traducción automática) y **necesita la revisión**
> de un hablante nativo, que aún no se ha hecho; las correcciones son bienvenidas como pull request
> ([CONTRIBUTING.md](CONTRIBUTING.md)).

> [!WARNING]
> **Estable solo para dos flujos de trabajo:** un proyecto en Python, JavaScript, TypeScript, Java o SQL,
> y SQL sobre PostgreSQL o MySQL. La ventana solo está verificada en macOS con Apple Silicon. El código lo
> escribieron casi por completo agentes de IA, y ninguna persona lo ha leído entero. No hubo ninguna
> revisión de seguridad externa. [Qué funciona y qué falta](#status)

<p align="center">
  <img src="docs/images/hero-dark.webp" width="100%" alt="Ventana de Ferris IDEA con un pequeño proyecto Python: a la izquierda el árbol Project, el editor detenido en un punto de interrupción en pricing.py con los valores de discount y goods junto al código, a la derecha el AI Chat con la petición de un agente de demostración para editar un archivo, su diff y los botones Don't allow, Don't allow, tell why… y Allow once, y debajo la ventana de herramientas Debug con tres marcos de pila y las variables discount, goods y lines">
</p>

<p align="center"><sub>Un programa Python detenido en un punto de interrupción, y la edición de un agente que espera tu respuesta. Dibujado fuera de pantalla el 2026-12-27 con una compilación de depuración del código fuente v1.16.0. El proyecto y el agente son inventados.</sub></p>

Ferris IDEA es un IDE de escritorio: editor, análisis de código (code insight), refactorización,
depurador, Git, herramientas de bases de datos, cliente HTTP y terminal en una sola ventana nativa. No
tiene precio, ni cuenta, ni comprobación de licencia.

Las mismas operaciones son herramientas [MCP](https://modelcontextprotocol.io/). Un agente como Claude
Code puede renombrar un símbolo, detenerse en un punto de interrupción o ejecutar SQL a través del IDE en
lugar de a través de una shell. Cada herramienta que cambia algo comprueba un derecho que tú concedes.

<sub>Proyecto independiente: sin afiliación, respaldo ni patrocinio de JetBrains. Aviso completo: <a href="#independent-project-notice">Aviso de proyecto independiente</a>.</sub>

<a id="try-it-in-the-browser"></a>

## Probar en el navegador

[Abre el editor con un proyecto de ejemplo](https://damiendrash.github.io/ferris-idea/try/) (en inglés): sin instalación y sin cuenta.
Edita archivos Java, Python y de otros tipos, busca en el proyecto y ejecuta SQL en una base de datos SQLite dentro de la página.
No es el IDE completo: no hay terminal, compilación, depurador, servidor de lenguaje, Git ni agente de IA, y no puedes
abrir tus propios archivos. Lo que escribes se pierde al cerrar la página.

<a id="install-in-one-line"></a><a id="platforms-and-requirements"></a><a id="install"></a>

## Instalación

macOS en Apple Silicon y en Intel, firmado y notarizado. La descarga para Mac con Intel está en fase
Experimental: un colaborador probó una compilación de prueba en un MacBook Pro (15,1) con macOS 15.8.5; no
está probada en nuestro propio hardware.

```sh
brew install --cask damiendrash/tap/ferris-idea
```

| Sistema | Qué obtienes |
|---|---|
| macOS sin Homebrew | el DMG de la [última versión publicada](https://github.com/DamienDrash/ferris-idea/releases/latest) |
| Linux, x86_64 y aarch64 | AppImage, paquete Debian o archivo en la [última versión publicada](https://github.com/DamienDrash/ferris-idea/releases/latest); sin firmar; la ventana no está verificada en un escritorio Linux real |
| Windows 11, x64 | un ZIP sin firmar, [una versión preliminar](https://damiendrash.github.io/ferris-idea/start/windows-preview/) (en inglés) sin instalador |
| Contenedor, sin ventana | `docker run -i --rm -v "$PWD:/workspace" ghcr.io/damiendrash/ferris-idea` inicia el servidor MCP para la carpeta |
| Teléfono y tableta | aplicaciones que se conectan a tu ordenador, [Experimental](https://damiendrash.github.io/ferris-idea/guides/remote/phone-and-tablet/) (en inglés); [beta para iPhone](https://damiendrash.github.io/ferris-idea/es/start/install/#iphone) |

Comandos para cada sistema y cómo comprobar una descarga:
[Instalar Ferris IDEA](https://damiendrash.github.io/ferris-idea/es/start/install/). Después sigue
[Tus primeros diez minutos](https://damiendrash.github.io/ferris-idea/start/first-ten-minutes/) (en
inglés). Los servidores de lenguaje y los adaptadores de depuración no están incluidos; Ferris IDEA indica
el comando de instalación del que falte.

<a id="whats-new"></a><a id="whats-new-in-15"></a>

## Novedades de la 1.20

Publicada el 2026-12-30.

- Una pestaña nueva, Overview, muestra tus proyectos con las tareas de sus agentes: estado, último mensaje, cambios,
  comprobaciones y coste.
- La vista general empieza por cada solicitud que te espera; allí mismo se puede permitir un comando una vez.
- Rollback en la ventana Commit nombra los archivos y antes guarda su texto en Local History.
- Un archivo eliminado conserva su fila en el árbol del proyecto, tachada, con un botón que lo recupera.
- La ventana Commit, el registro de Git, las ramas y los contenedores están en alemán, chino simplificado y búlgaro.
- Los atajos, los plugins y las ubicaciones de confianza tienen botones en sus filas, para ratón y teclado.
- Un clic abre un resultado de Search Everywhere.

En palabras sencillas: [What's new](https://damiendrash.github.io/ferris-idea/whats-new/) (en inglés).
Todos los cambios: [CHANGELOG.md](CHANGELOG.md) (en inglés).

<a id="development-status"></a><a id="status"></a>

## Estado

**Funciona** (Works) significa implementado, probado y utilizable hoy, sin estar pulido.
**Experimental** (Experimental) significa implementado, pero incompleto o inestable. **En curso** (In progress) significa que existen partes: todavía no cuentes con ellas.

La ventana en Linux, el servidor autoalojado, las salas de proyecto y las aplicaciones para teléfono y tableta están en
fase **Experimental** (Experimental). Todavía no cuentes con ellas cuando tus datos o tu seguridad dependan de ello: la ventana
en Linux solo se ha visto en pantallas virtuales y en máquinas virtuales, el servidor no ha tenido ninguna revisión de
seguridad independiente y los archivos publicados de las aplicaciones no se han instalado en un dispositivo real.

Solo algunas partes de la ventana se describen a los lectores de pantalla. Lo añadido desde la versión 1.6
todavía no se ha comparado lado a lado. Todas las carencias conocidas:
[Estado y límites conocidos](https://damiendrash.github.io/ferris-idea/start/status-and-limits/) (en inglés).

<a id="highlights"></a><a id="features"></a>

## Qué puedes hacer

**Escribir código.** Autocompletado, inspecciones, correcciones rápidas (quick fixes) y cambio de nombre o
extracción en varios archivos, para Python, JavaScript, TypeScript, Java, Kotlin, SQL, Go, Rust, C, C++,
PHP, Ruby, HTML y CSS. **Funciona.**
[Refactorizar y formatear código](https://damiendrash.github.io/ferris-idea/guides/project/edit-and-refactor/) (en inglés)

**Trabajar con datos.** Una consola SQL, edición en la cuadrícula de resultados, diagramas ER, planes de
consulta y una comparación de dos esquemas que escribe el script de migración. **Funciona** en PostgreSQL,
MySQL, MariaDB y SQLite.
[Usar Ferris IDEA como cliente SQL](https://damiendrash.github.io/ferris-idea/guides/databases/sql-client/) (en inglés) ·
[Otros sistemas](https://damiendrash.github.io/ferris-idea/guides/databases/systems/) (en inglés)

<p align="center">
  <img src="docs/images/database.webp" width="100%" alt="Ventana de Ferris IDEA con un archivo SQL que une customers y orders, debajo la cuadrícula de resultados con cinco filas de customer, city, orders y spent, y a la derecha la ventana de herramientas Database con el árbol de un esquema SQLite: cuatro tablas, las columnas, claves e índices de orders y una vista">
</p>

<p align="center"><sub>SQL, cuadrícula de resultados y árbol del esquema en una base de datos SQLite inventada. Dibujado fuera de pantalla el 2026-12-27 con una compilación de depuración del código fuente v1.16.0.</sub></p>

**Depurar y probar.** Puntos de interrupción con condiciones, valores junto al código, sustitución en
caliente (hot swap) para Java y un árbol de resultados de las pruebas. **Funciona.**
[Depurar un programa](https://damiendrash.github.io/ferris-idea/guides/run-debug/debug/) (en inglés)

**Usar Git.** Desde el commit con un diff hasta el rebase y los conflictos en tres paneles: **Funciona.** Ver
qué agente escribió una línea: **Experimental.**
[Confirmar cambios](https://damiendrash.github.io/ferris-idea/guides/vcs/git/) (en inglés) ·
[Ver qué líneas escribió un agente](https://damiendrash.github.io/ferris-idea/guides/vcs/line-authors/) (en inglés)

**Llegar más lejos.** Un cliente HTTP y un terminal: **Funciona.** Contenedores, Kubernetes, proyectos por
SSH y un perfilador: **Experimental.**
[Trabajar por SSH](https://damiendrash.github.io/ferris-idea/guides/remote/ssh/) (en inglés) ·
[Contenedores](https://damiendrash.github.io/ferris-idea/guides/remote/containers/) (en inglés)

**Trabajar con agentes.** En macOS, ejecuta Claude Code y otros agentes en la ventana y revisa por bloques
(hunk) lo que escribieron. Planifica con ellos en los mismos tickets. **Experimental.**
[Agentes](https://damiendrash.github.io/ferris-idea/guides/ai/agents/) (en inglés) ·
[Revisar cambios](https://damiendrash.github.io/ferris-idea/guides/ai/review-changes/) (en inglés) ·
[Tickets](https://damiendrash.github.io/ferris-idea/guides/planning/tickets/) (en inglés)

<a id="what-an-agent-can-do-with-it"></a><a id="try-it-in-five-minutes"></a><a id="what-an-agent-can-use"></a><a id="connect-your-agent"></a>

## Conecta tu agente

Con Ferris IDEA instalado en macOS, añádelo a Claude Code. No hace falta tener ninguna ventana abierta:

```sh
claude mcp add ferris-idea -- /Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea mcp /path/to/project
```

Otros sistemas y clientes MCP:
[Conectar un agente de IA](https://damiendrash.github.io/ferris-idea/es/start/connect-an-agent/). El
proyecto se prueba con Claude Code; se espera que otros clientes funcionen.

<a id="what-keeps-you-in-control"></a>

Leer está permitido desde el principio, salvo los archivos cuyos nombres suelen contener secretos. Un
cambio necesita un derecho, y una denegación dice cuál:

```console
$ ferris-idea call ~/shop copy_file '{"path":"app.py","target_dir":".","new_name":"copy.py","dry_run":false}'
error: not granted: this workspace does not grant agents the `write` right (create, change, move or
delete files of the workspace); nobody was asked. Only the user can grant it: …
```

Lo concedes en tu propia carpeta de ajustes. Un archivo del proyecto nunca concede nada a un agente. Hay
21 derechos para un proyecto y 4 para una conexión de base de datos, y cada llamada que cambia algo deja
una línea en un registro local.
[Conceder derechos a un agente](https://damiendrash.github.io/ferris-idea/guides/ai/rights/) (en inglés)

<a id="what-the-model-does-not-cover"></a><a id="what-leaves-your-machine"></a>

> [!CAUTION]
> **Lee esto antes de conceder `run`.** En un proyecto de confianza, un agente con `run` inicia programas
> como tú, sin sandbox. Los secretos solo se reconocen por el nombre del archivo. Lo que un agente lee,
> incluidas filas de una base de datos, llega al proveedor de su modelo.
> [Todos los límites conocidos](https://damiendrash.github.io/ferris-idea/explanation/security-and-privacy/#known-limits) (en inglés)

Ferris IDEA ofrece 508 herramientas MCP. Contadas con la v1.20.0 el 2026-12-30. Un número no dice nada
sobre la profundidad:
[todas las herramientas con sus derechos](https://damiendrash.github.io/ferris-idea/reference/mcp-tools/) (en inglés).

## Usarlo, o todavía no

**Prueba Ferris IDEA si**

- quieres la forma de IntelliJ de trabajar con código y bases de datos en una sola ventana nativa y de
  código abierto;
- construyes con agentes y quieres que usen un depurador, una sesión de base de datos y refactorizaciones
  en lugar de una shell;
- quieres leer una base de código escrita por agentes a partir de especificaciones;
- trabajas en macOS con Apple Silicon, o en Linux y aceptas una ventana que allí aún no está verificada.

**No lo uses todavía si**

- necesitas un IDE probado por años de uso diario, o un lenguaje fuera de los dos flujos de trabajo
  estables sin aristas;
- usas Windows y necesitas algo más que una versión preliminar sin firmar;
- necesitas compatibilidad completa con lectores de pantalla;
- necesitas una frontera de seguridad auditada entre un agente y tu máquina.

<a id="parity-and-beyond"></a><a id="ferris-idea-and-openidea"></a><a id="what-it-costs-compared"></a>

## Cómo se compara

El alcance de IntelliJ IDEA Ultimate está anotado como una lista de áreas de funciones. El recuento de la
parte superior de esta página son las áreas en las que Ferris IDEA se manejó junto al original y se
registraron las diferencias:
[Paridad con IntelliJ IDEA](https://damiendrash.github.io/ferris-idea/explanation/parity/) (en inglés).
Precios, condiciones y otros IDE de código abierto:
[Comparación](https://damiendrash.github.io/ferris-idea/explanation/comparison/) (en inglés), con todas
las fuentes en [docs/COMPARISON.md](docs/COMPARISON.md) (en inglés).

<a id="configuration-and-files"></a><a id="faq"></a>

## Documentación

- **Empezar:** [instalar](https://damiendrash.github.io/ferris-idea/es/start/install/), [primeros diez minutos](https://damiendrash.github.io/ferris-idea/start/first-ten-minutes/) (en inglés), [actualizar y desinstalar](https://damiendrash.github.io/ferris-idea/start/update-and-uninstall/) (en inglés)
- **Bases de datos:** [conectar](https://damiendrash.github.io/ferris-idea/guides/databases/connect/) (en inglés), [consultar y editar](https://damiendrash.github.io/ferris-idea/guides/databases/query-and-edit/) (en inglés)
- **Alojarlo para un equipo:** [instalar el servidor](https://damiendrash.github.io/ferris-idea/guides/self-hosting/install-the-server/) (en inglés)
- **Consultar:** [atajos](https://damiendrash.github.io/ferris-idea/reference/keyboard-shortcuts/), [línea de comandos](https://damiendrash.github.io/ferris-idea/reference/cli/), [archivos de configuración](https://damiendrash.github.io/ferris-idea/reference/file-formats/) (en inglés)
- **Preguntar:** [preguntas y respuestas](https://damiendrash.github.io/ferris-idea/es/faq/), o [una incidencia](https://github.com/DamienDrash/ferris-idea/issues). No hay chat ni promesa de soporte.
- **Para desarrolladores:** [ARCHITECTURE.md](ARCHITECTURE.md), [todos los documentos](docs/README.md), [hoja de ruta](ROADMAP.md), [qué se mantiene estable desde la 1.0](docs/STABILITY.md) (en inglés)

<a id="the-story"></a><a id="who-decides"></a>

## Cómo se construye

Agentes de IA escriben las especificaciones, el código y las pruebas, y los revisan. La persona que mantiene el
proyecto, a título particular, decide el alcance, la publicación y cualquier cosa que
debilitaría la seguridad. La regla es que cada función tiene primero una especificación, y que una función
propietaria se construye solo a partir de la especificación. Cómo funciona esto, sus límites, la historia
y las cifras medidas: [How Ferris IDEA is made](docs/HOW_IT_IS_MADE.md) (en inglés).

El desarrollo ocurre en un repositorio de trabajo privado. Este repositorio recibe exportaciones de él,
sin el historial de desarrollo. Contacto para todo lo que no sea una incidencia pública: la persona que mantiene el proyecto
(dirección de correo en el [README en inglés](README.md#who-decides)). Avisos de seguridad:
[SECURITY.md](SECURITY.md).

<a id="build-from-source"></a><a id="contributing"></a>

## Contribuir

Las incidencias, las reproducciones, las traducciones y los avisos de seguridad son bienvenidos. El código
externo se integra después de que aceptes el [Contributor License Agreement](docs/legal/CLA.md). Lee antes
[CONTRIBUTING.md](CONTRIBUTING.md) y los [límites de la investigación](docs/legal/RESEARCH_BOUNDARIES.md).
Cómo compilar el programa: [Build from source](CONTRIBUTING.md#build-from-source) (en inglés).

<a id="support-ferris-idea"></a>

## Apoyar Ferris IDEA

Ferris IDEA sigue siendo de código abierto y gratuito para todo el mundo, y **patrocinar no desbloquea
nada en el IDE**. [GitHub Sponsors](https://github.com/sponsors/DamienDrash) paga la firma de código, las
máquinas de prueba y las cuotas de IA con las que se escribe y revisa la mayor parte del código. Una
estrella o un informe de error también ayudan.

<a id="license"></a>

## Licencia

Ferris IDEA es de código abierto bajo la [licencia Apache 2.0](LICENSE.md) (SPDX `Apache-2.0`). En
resumen: puedes usarlo, compilarlo, modificarlo y redistribuirlo con cualquier fin, incluido el uso
comercial. Quien reciba una copia de ti debe recibir con ella la licencia y el archivo [NOTICE](NOTICE), y
los archivos modificados deben indicar que se han modificado. La licencia incluye una licencia de patente
de cada colaborador. El licenciante figura en [LICENSING.md](LICENSING.md); contacto: véase el
[README en inglés](README.md#license). Este párrafo es un
resumen, no las condiciones: decide el texto de la licencia. Las versiones publicadas antes del 2026-11-25
estaban bajo la PolyForm Shield License 1.0.0.

Ferris IDEA se ofrece tal cual, sin garantía, en la medida en que lo permita la ley (licencia, secciones 7
y 8). Guarda copias de seguridad de lo que abras con él.

El nombre y el logotipo no están cubiertos por la licencia: [TRADEMARKS.md](TRADEMARKS.md) indica cómo
quiere el proyecto que se usen. «Ferris IDEA» no es una marca registrada. Los componentes de terceros
conservan sus propias licencias: [NOTICE](NOTICE), [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md),
[LICENSES](docs/legal/THIRD_PARTY_LICENCES.md) y [PROVENANCE.md](docs/legal/PROVENANCE.md).

<a id="independent-project-notice"></a>

## Aviso de proyecto independiente

Ferris IDEA es un proyecto de investigación independiente. No está afiliado a JetBrains ni al equipo de
ArtCraft, ni cuenta con su respaldo o patrocinio. JetBrains, IntelliJ IDEA y DataGrip son marcas
registradas de JetBrains s.r.o.; ArtCraft es una marca del ArtCraft Team. Todos los demás nombres son
marcas de sus respectivos propietarios.

## Agradecimientos

Los mapas de teclado, los archivos de temas y los iconos de las áreas abiertas proceden de la IntelliJ
Platform, edición comunitaria (Apache-2.0), la fuente del editor es JetBrains Mono y los colores son los de
Nord. La lista completa: [Acknowledgements](docs/HOW_IT_IS_MADE.md#acknowledgements) (en inglés).
