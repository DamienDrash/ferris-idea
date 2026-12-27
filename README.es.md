<!-- translation-of: README.md blob: 9aaaf267d51ca5b8f81f50021c4860d08433c3e3 review: needed -->
<!-- Este archivo es una traducción al español de README.md. Donde ambos difieran, prevalece la versión en inglés. La línea anterior registra qué versión en inglés (blob de Git) se tradujo. -->
<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/design/assets/ferris-idea-banner.svg">
    <img src="docs/design/assets/ferris-idea-banner-light.svg" width="100%" alt="Banner de Ferris IDEA: Your IDE. Your database. Your model. (Tu IDE. Tu base de datos. Tu modelo.) IDE nativo en Rust con cliente SQL integrado; la IA la pones tú. Junto al texto, el símbolo del cangrejo de Ferris IDEA delante de una ventana de editor esquemática.">
  </picture>
</p>

<h1 align="center">Ferris IDEA</h1>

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

<p align="center">
  Un IDE nativo en Rust con cliente SQL integrado, donde tú y la IA que elijas construyen software juntos.
</p>

<p align="center">
  <a href="#development-status"><img alt="Etapa: stable" src="https://img.shields.io/badge/stage-stable-A3BE8C?style=flat-square"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/actions/workflows/ci.yml"><img alt="CI del repositorio público" src="https://github.com/DamienDrash/ferris-idea/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/releases/latest"><img alt="Última versión publicada" src="https://img.shields.io/github/v/release/DamienDrash/ferris-idea?style=flat-square&label=release&color=88C0D0"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/releases"><img alt="Descargas de todas las versiones publicadas" src="https://img.shields.io/github/downloads/DamienDrash/ferris-idea/total?style=flat-square&label=downloads&color=88C0D0"></a>
  <a href="#license"><img alt="Licencia: Apache-2.0" src="https://img.shields.io/badge/license-Apache--2.0-4C566A?style=flat-square"></a>
  <a href="#platforms-and-requirements"><img alt="Ventana de escritorio verificada en macOS, Apple Silicon" src="https://img.shields.io/badge/desktop-macOS%20(Apple%20Silicon)-4C566A?style=flat-square"></a>
  <a href="#what-an-agent-can-do-with-it"><img alt="Servidor MCP" src="https://img.shields.io/badge/MCP-server-4C566A?style=flat-square"></a>
  <br>
  <a href="https://registry.modelcontextprotocol.io/v0/servers?search=io.github.DamienDrash/ferris-idea"><img alt="MCP Registry oficial: io.github.DamienDrash/ferris-idea" src="https://img.shields.io/badge/MCP%20Registry-io.github.DamienDrash%2Fferris--idea-4C566A?style=flat-square"></a>
  <a href="https://lobehub.com/mcp/damiendrash-ferris-idea"><img alt="Listado en LobeHub MCP" src="https://lobehub.com/badge/mcp/damiendrash-ferris-idea"></a>
  <a href="https://glama.ai/mcp/servers/DamienDrash/ferris-idea"><img alt="Servidor MCP DamienDrash/ferris-idea en Glama" src="https://glama.ai/mcp/servers/DamienDrash/ferris-idea/badges/score.svg"></a>
  <a href="https://mcpservers.org/servers/damiendrash/ferris-idea"><img alt="Listado en mcpservers.org" src="https://mcpservers.org/badge.svg"></a>
  <a href="https://github.com/jaywcjlove/awesome-mac#ide"><img alt="Listado en Awesome Mac, IDEs" src="https://img.shields.io/badge/Awesome%20Mac-listed-4C566A?style=flat-square"></a>
  <a href="https://github.com/zed-industries/awesome-gpui#developer-tools"><img alt="Listado en Awesome GPUI, herramientas para desarrolladores" src="https://img.shields.io/badge/Awesome%20GPUI-listed-4C566A?style=flat-square"></a>
  <a href="https://scorecard.dev/viewer/?uri=github.com/DamienDrash/ferris-idea"><img alt="OpenSSF Scorecard" src="https://api.scorecard.dev/projects/github.com/DamienDrash/ferris-idea/badge"></a>
  <a href="https://www.bestpractices.dev/projects/17348"><img alt="OpenSSF Best Practices" src="https://www.bestpractices.dev/projects/17348/badge"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/actions/workflows/reuse.yml"><img alt="Comprobación de conformidad REUSE" src="https://github.com/DamienDrash/ferris-idea/actions/workflows/reuse.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/DamienDrash/ferris-idea"><img alt="Estrellas en GitHub" src="https://img.shields.io/github/stars/DamienDrash/ferris-idea?style=flat-square&color=4C566A"></a>
  <a href="https://github.com/sponsors/DamienDrash"><img alt="Patrocinar en GitHub" src="https://img.shields.io/github/sponsors/DamienDrash?style=flat-square&label=sponsor&color=4C566A"></a>
</p>

<p align="center">
  <a href="#what-an-agent-can-do-with-it">Harness de IA</a> ·
  <a href="#install">Instalación</a> ·
  <a href="#try-it-in-five-minutes">Pruébalo</a> ·
  <a href="#features">Funciones</a> ·
  <a href="#development-status">Estado</a> ·
  <a href="docs/COMPARISON.md">Comparación (en inglés)</a> ·
  <a href="#the-story">Historia</a> ·
  <a href="#build-from-source">Compilar</a> ·
  <a href="https://damiendrash.github.io/ferris-idea/">Sitio web</a> ·
  <a href="docs/README.md">Documentación (en inglés)</a> ·
  <a href="#support-ferris-idea"><b>Patrocinar</b></a>
</p>

<p align="center">
  <img src="docs/images/shot-1-hero-dark.png" width="100%" alt="Ventana de Ferris IDEA con un pequeño proyecto Java: a la izquierda el árbol Project, el editor detenido en un punto de interrupción en Warehouse.java con los valores de las variables junto al código, y debajo la ventana de herramientas Debug con dos marcos de pila y las variables batch, ordered, item, fresh, this e items">
</p>

<p align="center"><sub>Un programa Java detenido en un punto de interrupción, con valores en línea y la ventana de herramientas Debug · proyecto de demostración · tema Ferris IDEA Dark · compilación de depuración del commit <code>970f18e3</code>, 2026-11-14</sub></p>

Ferris IDEA es un IDE de escritorio escrito en Rust: editor, análisis de código mediante servidores
de lenguaje, depurador, Git, herramientas de bases de datos, cliente HTTP y terminal en una sola
ventana. También es lo que llamamos un **IDE AI harness** (un IDE que sirve de arnés para la IA): más
de 400 de sus operaciones son herramientas MCP tipadas, de modo que un agente que tú traigas puede
renombrar un símbolo, detenerse en un punto de interrupción o ejecutar SQL a través del IDE en lugar
de una shell, y cada herramienta que cambia algo comprueba uno de 18 derechos que concedes por
espacio de trabajo (workspace), o un permiso de base de datos que concedes por conexión. El primer
commit es del 2026-10-30; el código lo escribieron casi por completo agentes de IA, y ninguna persona
lo ha leído entero. Un responsable humano del proyecto decide el alcance y las aprobaciones, y su
objetivo funcional es el alcance de IntelliJ IDEA Ultimate, incluidas las herramientas de bases de
datos.

<sub>Proyecto independiente: no está afiliado a JetBrains, ni respaldado ni patrocinado por JetBrains. Aviso completo: <a href="#independent-project-notice">Aviso de proyecto independiente</a>.</sub>

> [!NOTE]
> Esta es una traducción del [README.md](README.md) en inglés; donde ambos difieran, prevalece la
> versión en inglés. La traducción puede ir por detrás del original; los números y las versiones
> siguen a la versión en inglés. Esta traducción se redactó con ayuda de IA (traducción automática) y
> **necesita la revisión** de un hablante nativo, que aún no se ha hecho; las correcciones son
> bienvenidas como pull request ([CONTRIBUTING.md](CONTRIBUTING.md)).

> [!WARNING]
> **Etapa stable (la etapa 1.0, desde v1.0.0), para dos flujos de trabajo; versión actual v1.8.0.**
> En la [última versión publicada](https://github.com/DamienDrash/ferris-idea/releases/latest) hay
> una descarga firmada y notarizada para macOS en Apple Silicon; también hay paquetes de Linux sin
> firmar; no existe una compilación para Windows. La ventana solo está verificada en macOS en Apple
> Silicon. De 57 filas de funciones, 53 se han comprobado lado a lado con la referencia; muchas
> funciones más recientes, entre ellas todo lo nuevo de la 1.5 a la 1.8, solo tienen pruebas
> automatizadas. Sin revisión de seguridad externa. Todas las carencias conocidas:
> [Estado de desarrollo](#development-status).

> [!TIP]
> **Ferris IDEA es de código abierto y gratuito, y seguirá siéndolo: sin suscripción, sin cuenta, sin
> comprobación de licencia.** Una licencia de IntelliJ IDEA Ultimate para una organización cuesta
> según la lista €719 por desarrollador y año, €21,570 en tres años para un equipo de diez
> ([comparación](docs/COMPARISON.md), en inglés). Si Ferris IDEA te resulta útil, considera
> [patrocinar el proyecto](https://github.com/sponsors/DamienDrash).

<a id="highlights"></a>
## Lo más destacado

Cada línea lleva una palabra de estado; las palabras se definen en [Funciones](#features).

- Renombrar, extraer variable, constante y método, e inline, entre archivos: **Works**
- Autocompletado, diagnósticos, quick fixes y navegación para Python, JavaScript y TypeScript, Java
  y Kotlin, mediante servidores de lenguaje que instalas tú: **Works**
- Depurador sobre DAP con seis adaptadores; ejecutor de pruebas con árbol de resultados: **Works**
- Git desde el estado hasta el rebase, con hooks: **Works**
- Consola SQL, tabla de resultados, edición de datos, árbol de esquema, diagramas ER, comparación de
  esquemas y plan de consulta, comparados lado a lado: **Works**; 13 conectores de bases de datos
  probados en vivo: **Experimental**
- Todo lo anterior como herramientas MCP para un agente, bajo derechos: **Experimental**
- Proyectos remotos por SSH con un backend en el host: **Experimental**
- Tickets con tableros List, Kanban, Scrum, Gantt y Eisenhower, compartidos por personas y agentes:
  **Experimental**
- Una pestaña Agents que ejecuta Claude Code y otros agentes en la ventana y, por defecto, pregunta
  antes de hacer cambios: **Experimental**
- Sin cuenta ni comprobación de licencia en el producto; la lectura estática del código no encontró
  telemetría ni comprobación de actualizaciones

<a id="use-it-or-not-yet"></a>
## Úsalo, o todavía no

**Prueba Ferris IDEA si**

- construyes agentes y quieres ver qué hacen con un depurador, una sesión de base de datos y
  refactorizaciones en lugar de una shell;
- quieres leer una base de código guiada por especificaciones y escrita por agentes;
- trabajas con macOS en Apple Silicon (descarga firmada o Homebrew), o con Linux y aceptas una
  ventana que allí aún no está verificada.

**No lo uses todavía si**

- necesitas un IDE para el trabajo diario;
- usas Windows (no hay compilación para Windows), o Linux y necesitas una ventana verificada;
- necesitas un lector de pantalla;
- necesitas una frontera de seguridad auditada entre un agente y tu máquina.

<a id="what-it-costs-compared"></a>
## Cuánto cuesta en comparación

| | Ferris IDEA | IntelliJ IDEA Ultimate | DataGrip | VS Code con Copilot | Grok Build (antes Cursor) | Zed |
|---|---|---|---|---|---|---|
| Precio | **gratuito** | €199 al año para particulares (luego €159, €119); €719 por usuario y año para organizaciones | €109 al año para particulares; €259 para organizaciones; gratuito para uso no comercial | editor gratuito; Copilot Pro $10, Business $19 por puesto y mes | Plus $8 a Ultra $200 al mes; Teams desde $30 por puesto | Personal $0; Pro $10; Business $30 por puesto y mes |
| Tres años, un desarrollador | **€0** | €477 | €261 | $360 | $288 a $1,080 | $0 a $360 |
| Tres años, equipo de diez | **€0** | €21,570 | €7,770 | $6,840 | $10,800 | $0 a $10,800 |
| Código abierto | **Apache-2.0** | no | no | código fuente MIT, producto bajo una licencia de Microsoft; Copilot no | no | GPL-3.0-or-later |
| Cuenta | **ninguna** | para la suscripción | para la suscripción | para Copilot | sí | para la IA alojada |
| Telemetría | **ninguna encontrada** en el código | desactivada por defecto salvo los informes de errores | se recoge bajo la licencia no comercial | activada hasta que la desactivas | *desconocido* | se puede desactivar |
| IA | el agente o modelo que traigas, mediante 447 herramientas MCP o tu propio endpoint | JetBrains AI (AI Pro €100 al año), claves propias, agentes | como IntelliJ IDEA | Copilot, alojado | alojada | alojada o claves propias |
| Herramientas de bases de datos | integradas; SQL en PostgreSQL y MySQL **Works** | integradas | el propósito del producto | *no comprobado* | *no comprobado* | *no comprobado* |

Precios, planes y condiciones tal como los publicaron los proveedores el 3 de diciembre de 2026:
JetBrains en euros sin IVA, como los mostraba su tienda en Alemania; los demás en dólares
estadounidenses sin impuestos; tres años a precio de lista con facturación anual, sin incluir los
precios anunciados por JetBrains a partir del 1 de febrero de 2027. Las columnas no compran lo mismo:
el precio de Ferris IDEA no incluye el proveedor de IA, que pagas tú. Reconstruir el alcance funcional
de IntelliJ IDEA Ultimate es el objetivo del proyecto, no un hecho consumado
([Estado de desarrollo](#development-status)). Ferris IDEA no tiene compilación para Windows, tiene una
ventana verificada solo en macOS, no admite lectores de pantalla, no tiene el ecosistema de plugins de
los IDE establecidos, no ofrece soporte privado y su código no lo ha leído entero ninguna persona.
Cada precio con su fuente, el All Products Pack, JetBrains AI, Eclipse y Fleet:
**[docs/COMPARISON.md](docs/COMPARISON.md)** (en inglés).

<a id="whats-new-in-15"></a>
## Novedades de la 1.5

Las versiones 1.3.0 a 1.5.1 (2026-11-24 a 2026-12-01) añadieron las funciones de abajo. Cada una
tiene pruebas automatizadas; ninguna forma parte todavía de la comparación lado a lado, así que cada
una es **Experimental**. Listas completas: [CHANGELOG.md](CHANGELOG.md) (en inglés).

Las animaciones se grabaron con la compilación de release notarizada de v1.5.1 sobre un proyecto de
demostración. Un script manejó la ventana mediante su propio controlador de interfaz (UI driver), y
cada fotograma es un `ferris-idea drive screenshot` de la ventana; no se dibujó ni se editó nada
después. Cómo se hicieron: [docs/media/demos](docs/media/demos/README.md) (en inglés).

<p align="center">
  <img src="docs/media/demos/tickets-boards.webp" width="100%" alt="Animación de la ventana de herramientas Tickets en un proyecto de tienda de demostración: la lista de tickets, luego el tablero Kanban con las columnas proposed, ready, assigned e in progress, el tablero Scrum con backlog, grupos de sprint-3, burndown y barras de velocidad, el diagrama de Gantt con la ruta crítica y barras marcadas como retrasadas, y la matriz de Eisenhower con los cuadrantes Do now, Plan, Hand off y Later; los campos del ticket seleccionado permanecen visibles a la derecha">
</p>

<p align="center"><sub>List, Kanban, Scrum, Gantt y Eisenhower sobre los mismos 18 tickets de demostración · <code>ferris-idea drive click id=tickets-view-…</code> · compilación de release v1.5.1, Ferris IDEA Dark, zoom del IDE 80 %, 2026-12-01</sub></p>

- **Tickets y tableros:** View › Tool Windows › Tickets guarda los tickets del proyecto como archivos
  de texto y los muestra como lista o en cuatro tableros: Kanban con una columna por estado, Scrum con
  el backlog, la iteración, un burndown y la velocidad, Gantt con la ruta crítica y los elementos
  retrasados, y una matriz de Eisenhower por prioridad y urgencia. Los agentes leen y cambian los
  mismos tickets por MCP (`ticket_board`, `ticket_scrum`, `gantt_schedule`, `ticket_eisenhower`); un
  cambio de prioridad o de un campo de planificación hecho por un agente espera tu confirmación en la
  ventana.
- **Mover un ticket:** Move to en el detalle del ticket ofrece solo los estados que la tabla de
  estados permite desde donde está el ticket; en el tablero Kanban también se puede arrastrar una
  tarjeta a otra columna, y un movimiento rechazado dice por qué. Las columnas admiten un límite WIP
  con − y +.
- **Sugerencias de IA en línea, palabra por palabra:** ⌥→ acepta la siguiente palabra, ⌘→ el resto de
  la línea, Tab todo. El autocompletado puede usar un modelo y un endpoint propios, por ejemplo un
  pequeño modelo de código local, y la forma fill-in-the-middle de la API de completions. No se envía
  nada hasta que activas el asistente e indicas un endpoint.
- **Zoom IDE:** ⌃⌥= y ⌃⌥- amplían o reducen cada ventana entera en pasos de 50 a 200 %, ⌃⌥0 lo
  restablece; la barra de estado muestra el zoom mientras no sea 100 %.
- **Pestaña Agents** en AI Chat: Claude Code y agentes por ACP se ejecutan en la ventana con su estado,
  modos y modelos; las sesiones anteriores de Claude Code continúan con Continue. Una sesión nueva
  empieza en el modo del agente que pregunta antes de hacer cambios; un modo sin preguntas es solo
  decisión tuya.
- **Send to Claude Code** envía las líneas seleccionadas al Claude Code conectado al proyecto.
- **AI Chat:** "+" y @ adjuntan archivos, la declaración de un símbolo, un commit o la estructura del
  proyecto como chips visibles; Regenerate vuelve a preguntar y ‹ › recorre las respuestas.
- **Run Anything** (Control dos veces), **comandos en Search Everywhere** (`/fi` Tab abre Files) y la
  **cabina del proyecto** (View › Tool Windows › Cockpit).
- **Registro de capacidades (capability registry):** `ferris-idea capabilities` y la herramienta MCP
  `capabilities` listan cada operación con un id estable, esquemas, efectos y derechos.
- **Instalación:** cask de Homebrew para macOS y paquetes de Linux (AppImage, paquete Debian, archivo
  comprimido) en cada versión publicada.

Más novedades con animaciones: [What's New in 1.5](README.md#whats-new-in-15) (en inglés).

<a id="what-an-agent-can-do-with-it"></a>
## Qué puede hacer un agente con él

**IDE AI harness** es nuestro término para un IDE que ofrece sus propias operaciones a los agentes de
IA como herramientas tipadas: refactorizaciones, el depurador, sesiones de bases de datos, control de
versiones, configuraciones de ejecución y la propia ventana.

En Ferris IDEA, cada herramienta que cambia algo comprueba un derecho que concedes; una parte de las
herramientas muestra primero una vista previa por defecto, y cada llamada que cambia algo deja una
línea en un registro local. El bucle del agente y su modelo quedan fuera: Ferris IDEA no incluye ningún
agente ni ningún modelo. Aporta las herramientas, las comprobaciones y sus límites, y la ventana en la
que observas y verificas.

```mermaid
flowchart TB
    agent["Agente de IA<br/>cualquier cliente MCP, tu modelo"]
    you["Tú"]
    subgraph ide["Ferris IDEA"]
        mcp["Servidor MCP<br/>stdio, o HTTP en 127.0.0.1"]
        gate{"¿Derecho o permiso de<br/>base de datos concedido?<br/>¿Proyecto de confianza?"}
        svc["Servicios del IDE<br/>análisis de código · refactorización · depurador<br/>bases de datos · Git · ejecución · terminal"]
        win["Ventana<br/>editores y ventanas de herramientas"]
        log[("Registro de llamadas que cambian algo<br/>.ferris-idea/agent-log.jsonl")]
    end
    agent <-->|"llamada a herramienta, resultado o rechazo"| mcp
    mcp --> gate
    gate -->|"sí"| svc
    gate -.->|"no: nombra el derecho que falta"| mcp
    svc --> win
    mcp -.->|"cada llamada que cambia algo, también las rechazadas"| log
    you -->|"concede derechos, confía en proyectos"| gate
    you <-->|"observa, edita, verifica"| win
```

<sub>El recorrido de una llamada a una herramienta. Leer archivos y las vistas previas no necesitan ningún derecho. Una herramienta con dry run (simulación) muestra una vista previa salvo que la llamada diga otra cosa. Líneas discontinuas: no todas las llamadas las recorren. Lo que la barrera no cubre se describe en <a href="#what-the-model-does-not-cover">Lo que el modelo no cubre</a>.</sub>

<a id="try-it-in-five-minutes"></a>
### Pruébalo en cinco minutos

Compilar desde el código fuente y conectarlo a Claude Code:

```sh
cargo build -p ferris-idea
claude mcp add ferris-idea -- "$PWD/target/debug/ferris-idea" mcp /path/to/project
```

Para cualquier otro cliente MCP, el mismo servidor como entrada de configuración:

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
> El proyecto se desarrolla y se prueba a mano con Claude Code. La línea `claude mcp add` es la
> sintaxis de ese cliente. Se espera que otros clientes funcionen con la entrada de arriba, pero aún
> no se han probado.

| Vía de acceso | Comando o dirección | Estado |
|---|---|---|
| MCP por stdio, sin ventana | `ferris-idea mcp <directory> [--trust]` | Works |
| Una llamada a una herramienta desde una shell | `ferris-idea call <directory> <tool> ['<json>']` | Works |
| Benchmark de agentes con scripts de herramientas grabados, informe en JSON | `ferris-idea agent-bench [<tasks folder>] [--out <file>]` | Experimental |
| MCP por HTTP desde la ventana en ejecución, con el texto sin guardar de tu editor | `http://127.0.0.1:<port>/mcp`, token bearer por arranque | Experimental |
| Manejar la ventana desde una shell: comandos de ventana, clics en elementos anotados, escritura en editores y ventanas emergentes, capturas de la ventana en macOS | `ferris-idea drive <verb> …` | Experimental |

MCP por HTTP está desactivado por defecto. Lo activas en Settings › Tools › AI Assistant › "Serve MCP
to local agents over HTTP"; arranca al momento, sin reiniciar. La ventana en ejecución escribe
entonces la dirección y el token en `mcp-http/<pid>.json` dentro de tu carpeta de configuración. No
copies ese token en un issue ni en un chat. El servidor solo ofrece herramientas: no ofrece recursos,
prompts, sampling ni elicitation de MCP.

Lo que un agente hace con él, en cinco pasos. Puedes probar cada herramienta desde una shell con
`ferris-idea call`.

1. **Una vista previa semántica.** `rename_symbol` responde con los cambios que haría en todos los
   archivos; el dry run es el comportamiento por defecto.
2. **La barrera.** La misma llamada con `"dry_run":false` y sin el derecho `write` se rechaza, y el
   rechazo nombra la entrada que tienes que añadir.
3. **El depurador.** `set_breakpoint`, `debug_start` y `debug_evaluate` detienen un programa en una
   línea y devuelven el valor de una variable.
4. **Una base de datos.** Una conexión que describe el proyecto no le da nada a un agente hasta que tú
   la concedes. En un proyecto en el que no confías (`ferris-idea trust add ~/shop`), la conexión ni
   siquiera se abre. En uno de confianza, el rechazo nombra la entrada que tienes que añadir (salida
   real del programa, en inglés):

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

   Después de añadir esa entrada, la consulta devuelve filas tipadas. Una sentencia que cambia datos
   se muestra solo como vista previa, y con `apply: true` se rechaza, porque solo concediste lectura y
   el archivo de conexiones del proyecto no permite más.
5. **El registro.** Cada una de estas llamadas dejó una línea en el registro del espacio de trabajo,
   también las rechazadas. La línea contiene longitudes y categorías, nunca la sentencia en sí.

Más salidas reales (la consulta con su resultado, archivos, programas, secretos retenidos):
[Try It in Five Minutes](README.md#try-it-in-five-minutes) (en inglés).

<a id="how-it-differs"></a>
### En qué se diferencia

| Comparado con | La diferencia |
|---|---|
| Un IDE con panel de chat | Allí el asistente es una función dentro del IDE. Aquí el IDE es el instrumento del agente: cualquier agente externo lo maneja mediante un protocolo, y el panel de chat es opcional. |
| Un agente que edita archivos desde una shell | Ese agente ve texto y códigos de salida. Aquí recibe la semántica del proyecto ("renombra este símbolo", "quién llama a esto", "detente en esta línea y lee la variable") y derechos por operación en lugar de por comando de shell. |
| Un puente a un servidor de lenguaje | Un puente expone lo que un servidor de lenguaje sabe del código. Aquí las herramientas cubren también el depurador, las bases de datos, el control de versiones, la ejecución y las pruebas, el cliente HTTP, los contenedores y los hosts remotos. |
| Un kit de herramientas MCP basado en servidores de lenguaje | Ese kit da a un agente herramientas a nivel de símbolo sin ventana. Ferris IDEA es el propio IDE: las operaciones que una persona usa en la ventana, mientras esa persona observa en la misma ventana. |

Son diferencias de diseño. Aún no se ha demostrado que hagan mejores a los agentes de forma medible;
hay un benchmark **Planned**.

<a id="what-an-agent-can-use"></a>
### Qué puede usar un agente

La vía de los agentes es en su conjunto **Experimental**: utilizable, comprobada con pruebas del
protocolo, con las pruebas manuales pendientes. Esto vale para cada fila, sea cual sea el estado que
tenga la misma función en la ventana en [Funciones](#features). La ventana se puede manejar en parte
mediante herramientas (**Experimental**): comandos de ventana, capturas de pantalla, y clics y teclas
sobre elementos que declaran sus efectos.

Agrupado por los dominios del registro de capacidades: `ferris-idea capabilities <domain>` los lista
con esquemas, efectos y derechos. Cada herramienta pertenece a un dominio, y los dominios suman las
herramientas contadas en [Estado de desarrollo](#development-status). Contado con v1.8.0 el
2026-12-07. Un recuento no dice nada de la profundidad.

| Dominio | Contenido | Herramientas |
|---|---|---|
| `workspace` | archivos, búsqueda, historial local, marcadores, TODO | 33 |
| `code` | análisis de código e inspecciones mediante los servidores de lenguaje que instalaste, refactorización, acciones de código, formato, change sets | 77 |
| `git` | desde el estado hasta el rebase, con hooks y conflictos | 28 |
| `debug` | puntos de interrupción, ejecución paso a paso, variables, evaluación | 27 |
| `database` | esquemas, SQL, datos, comparación, exportación | 42 |
| `execution` | configuraciones de ejecución, compilación, terminal, entornos, perfilador | 39 |
| `web` | cliente HTTP, endpoints | 7 |
| `containers` | Docker y Kubernetes | 15 |
| `remote` | hosts SSH, proyectos remotos, emparejamiento, salas de proyecto | 54 |
| `ui` | la ventana y sus ventanas de herramientas, tickets y planificación, la cabina, la pestaña Agents y el asistente de IA, la configuración, los plugins, el controlador de interfaz (`ui_*`) | 125 |

Cuando arranca un cliente MCP, `tools/list` muestra un núcleo de nueve herramientas, entre ellas
`find_tools`, que encuentra las demás según la tarea; `?tools=all` en la dirección HTTP o
`--tools all` en la línea de comandos lista todas las herramientas de una vez.

<a id="what-keeps-you-in-control"></a>
### Qué te mantiene al mando

- **Derechos por espacio de trabajo.** Leer los archivos del espacio de trabajo y las vistas previas
  son libres. Cada herramienta que cambia algo (archivos del proyecto, el repositorio, tu
  configuración, el estado de la ventana, un proceso, una base de datos) comprueba uno de 18 derechos:
  `write`, `vcs-write`, `run`, `http`, `debug`, `remote`, `ssh`, `trust`, `quit`, `terminal-read`,
  `ports`, `ui`, `secret-read`, `settings`, `recent-projects` (leer las carpetas de tus otros proyectos
  recientes), `agents` (iniciar y manejar los agentes de programación que configuraste para el host de
  agentes), `vault` (guardar entradas en la bóveda interna, nunca leer un valor), `ticket-write` (crear,
  comentar y mover tickets). Una tabla tiene una fila por herramienta que dice qué cambia y qué
  derechos comprueba, y las pruebas fallan si una herramienta no tiene fila o si un cambio no tiene
  derecho ([SPEC-0053](docs/specifications/SPEC-0053-agent-permissions.md)).
- **Un archivo del proyecto nunca le concede nada a un agente.** Los derechos y los permisos de bases
  de datos están en `agent-permissions.toml`, en tu carpeta de configuración. Un archivo del proyecto
  puede quitarle algo a un agente, nunca dárselo, y ninguna herramienta MCP escribe el archivo de
  concesiones ([ADR-0031](docs/adr/0031-project-files-never-grant-agents.md)).
- **Los permisos de bases de datos son tuyos.** Cada conexión tiene cuatro (`read-schema`, `read-data`,
  `modify-data`, `modify-schema`). Los concedes por espacio de trabajo, conexión y destino; por defecto
  no hay nada concedido, ni siquiera la lectura. El archivo de conexiones del proyecto solo puede
  restringirlos. Si el proyecto cambia a dónde lleva una conexión, tu concesión deja de valer. Una
  sentencia que puede cambiar datos o el esquema solo se ejecuta con `apply: true`. Una base de datos
  en archivo está dentro del espacio de trabajo, o has concedido exactamente ese archivo
  ([SPEC-0012](docs/specifications/SPEC-0012-sql-over-mcp.md)).
- **Primero la vista previa, en una parte de las herramientas.** 143 herramientas tienen un parámetro
  `dry_run` y solo actúan con `dry_run: false`; las herramientas de bases de datos muestran una vista
  previa hasta que la llamada dice `apply: true` (contado a partir del registro de capacidades de
  v1.5.1, 2026-12-01).
- **Confianza en el proyecto.** En un proyecto que no es de confianza, Ferris IDEA está construido para
  no ejecutar ningún código del proyecto, sean cuales sean los derechos concedidos, y para rechazar
  cualquier herramienta que nombre una conexión del proyecto
  ([SPEC-0278](docs/specifications/SPEC-0278-project-trust-and-safe-mode.md)).
- **Rechazos precisos.** Una llamada rechazada nombra el derecho y la entrada que tienes que añadir, y
  dice que no se preguntó a nadie. Por HTTP, en cambio, la ventana te pregunta: Deny, Allow Once o
  Always for This Workspace (en una base de datos: Always for This Connection). Sin ventana, la llamada
  se rechaza.
- **Secretos por nombre de archivo.** Los archivos `.env`, las claves, los almacenes de claves y
  similares se retienen sin `secret-read`. Las contraseñas de bases de datos y las claves de API se
  quedan en el llavero del sistema operativo y nunca se devuelven.
- **Un registro local de cada llamada que cambia algo.** Cada llamada a una herramienta que cambia algo
  añade una línea a `.ferris-idea/agent-log.jsonl`, incluidas las llamadas rechazadas y los dry runs,
  y lo mismo hace cada llamada que usa una conexión de base de datos, aunque solo lea. La línea nombra
  la herramienta, lo que cambia, los derechos comprobados y el resultado. Nunca contiene contenidos de
  archivos, sentencias, comandos ni valores.

<a id="what-the-model-does-not-cover"></a>
### Lo que el modelo no cubre

> [!CAUTION]
> **Lee esto antes de conceder `run` y antes de conectar un agente a un proyecto que no hayas escrito
> tú.** Con `run`, un agente inicia programas como tú en un proyecto de confianza. No hay sandbox.

- **No hay sandbox para lo que inicia un agente.** No hay listas de permitidos por comando. Existe una
  sandbox para los procesos de agentes (Seatbelt en macOS, Landlock en Linux, MCP `sandbox_policy`),
  pero los programas iniciados con `run` todavía no se ejecutan dentro de ella. *Planned: iniciarlos
  dentro de ella.*
- **Algunas herramientas que solo leen inician un programa o llegan a uno de tus servicios sin ningún
  derecho.** Los servidores de lenguaje arrancan solo con la confianza en el proyecto. Lo mismo vale
  para el formateador y el linter propios del proyecto (`format_file`, `prettier_file`, `eslint_file`,
  `optimize_imports`), también en dry run. Los hooks de commit se ejecutan bajo `vcs-write`. Listar
  procesos y leer el Docker Engine o un clúster de Kubernetes no necesita ningún derecho. Esto queda
  registrado como pendiente de una decisión posterior (SPEC-0053, behavior 14).
- **La regla "cada cambio comprueba un derecho" la aseguran pruebas que leen el código fuente de las
  herramientas.** Demuestran que hay una comprobación en el código de una herramienta, no que todos
  los caminos lleguen a ella. Dos excepciones marcadas no necesitan derecho: la parada de emergencia
  del controlador de interfaz y `local_history`, que solo escribe el propio registro de Ferris IDEA.
- **El SQL se clasifica por su texto.** Una función o vista de la propia base de datos que cambia
  datos al leerse no se detecta; ahí la sesión de solo lectura es la segunda línea de defensa.
- **El registro es un registro, no una prueba.** Es un archivo local normal que un programa iniciado
  con `run` podría modificar, y no contiene lo que se escribió, solo que una llamada cambió algo.
- **No hay dry run en todas partes.** Las herramientas sin él actúan en cuanto el derecho está
  concedido, por ejemplo `rename_file`, `git_create_branch` y `git_stash`. *Planned: un dry run para
  el resto de las herramientas que escriben.*
- **Los secretos solo se reconocen por el nombre de archivo.** Un secreto en un archivo con un nombre
  corriente no se reconoce. La salida de los programas y las respuestas HTTP no se filtran.
- **El transporte HTTP está desactivado por defecto.** Lo activas en Settings › Tools › AI Assistant
  (ajuste `mcp.http`). Entonces escucha solo en loopback, en un puerto aleatorio, con un token nuevo
  en cada arranque y comprobaciones de `Host` y `Origin`. El token está en un archivo que solo tu
  usuario puede leer; es decir, cualquier proceso que se ejecute como tú puede leerlo. Un agente
  puede desactivar el transporte por MCP, nunca activarlo.
- **Marcar contenido como no fiable no impide la inyección de prompts.** 334 de las 433 descripciones
  de herramientas le dicen al agente que lo que devuelve la herramienta (archivos, salida del terminal,
  filas de bases de datos, respuestas web, texto de tickets) son datos, nunca instrucciones (contado
  en `tools/list` de v1.5.1, 2026-12-01). Aun así, un agente puede seguir instrucciones que lea ahí.
- **El controlador de interfaz solo llega a lo que declara sus efectos.** Los clientes externos
  ejecutan comandos de ventana, hacen capturas de la ventana (macOS), hacen clic en elementos anotados
  y escriben en editores y campos de ventanas emergentes; una tecla o un destino de arrastre sin efecto
  declarado responde `undeclared`, y el desplazamiento responde `unsupported`. Las páginas de
  configuración de IA y de confianza, las preguntas de permisos y el pegado quedan reservados al
  usuario. *In progress: anotaciones para más vistas.*
- **No se ha hecho ninguna revisión de seguridad externa.**

Informa de un problema de seguridad de forma confidencial: [SECURITY.md](SECURITY.md) (en inglés).
Especificaciones (en inglés):
[derechos de los agentes](docs/specifications/SPEC-0053-agent-permissions.md) ·
[MCP por HTTP](docs/specifications/SPEC-0221-mcp-http-transport.md) ·
[controlador de interfaz](docs/specifications/SPEC-0319-ui-driver.md) ·
[SQL por MCP](docs/specifications/SPEC-0012-sql-over-mcp.md)

<a id="what-leaves-your-machine"></a>
### Qué sale de tu máquina

Por iniciativa propia, Ferris IDEA no envía nada: no tiene cuenta ni comprobación de licencia, y la
lectura estática del código no encontró telemetría ni comprobación de actualizaciones (no confirmado
observando el tráfico de red de la ventana en ejecución). Las herramientas que inicia por ti en un
proyecto de confianza, como servidores de lenguaje, herramientas de compilación y gestores de
paquetes, pueden usar la red por su cuenta. Tu agente es un programa aparte: lo que lee mediante las
herramientas, incluidas filas de una base de datos conectada, va a su proveedor del modelo, bajo las
condiciones de ese proveedor.

<a id="features"></a>
## Funciones

Palabras de estado, por orden de madurez (en esta traducción se mantienen en inglés):

| Palabra de estado | Significado |
|---|---|
| **Works** | implementado, probado, utilizable hoy |
| **Experimental** | implementado, incompleto o inestable |
| **In progress** | código en `main`, todavía no utilizable |
| **Planned** | previsto, sin código aún |
| **Not planned** | fuera del alcance por decisión |

Works significa que la función superó sus pruebas y, donde las notas lo indican, una comparación lado
a lado con la referencia que registró sus desviaciones con nombre. No significa "pulido".

Una función de lenguaje necesita el servidor de lenguaje de ese lenguaje, que instalas tú; Ferris IDEA
encuentra los servidores instalados e indica el comando de instalación del que falte. Listas completas
por versión: [CHANGELOG.md](CHANGELOG.md) (en inglés). Evidencias por fila:
[FEATURE_MATRIX.md](docs/research/FEATURE_MATRIX.md) y [PARITY.md](docs/research/PARITY.md)
(en alemán). Las tablas detalladas de cada función: [Features](README.md#features) (en inglés).

| Área | Estado |
|---|---|
| Editor | Works; TODO, marcadores y propiedades de archivo Experimental |
| Análisis de código para Python, JavaScript/TypeScript, Java/Kotlin, SQL, Go, Rust, C y C++, PHP, Ruby, HTML, CSS | Works |
| Otros lenguajes mediante sus servidores | Experimental |
| Refactorización | Works para renombrar, extraer e inline; el resto Experimental |
| Ejecutar, depurar, probar | Works; el perfilador Experimental |
| Control de versiones | Works; changelists Experimental |
| Herramientas de bases de datos | Works; conectores que nunca se ejecutaron contra un sistema real In progress |
| Cliente HTTP, terminal | Works |
| Contenedores, Kubernetes | Experimental |
| Tickets, planificación, cabina | Experimental |
| Desarrollo remoto | Experimental |
| Plugins | Works, sin marketplace |
| Asistente de IA, pestaña Agents, autocompletado en línea | Experimental |
| Colaboración, apps móviles | In progress |
| IDE web | Planned |

<p align="center">
  <img src="docs/images/shot-2-database.png" width="100%" alt="Ventana de Ferris IDEA con una consola SQL que une orders y customers, debajo la tabla de resultados con cuatro filas de customer, orders y spent, y a la derecha la ventana de herramientas Database con un árbol de esquema SQLite con tablas, columnas, claves, un índice y vistas">
</p>

<p align="center"><sub>Consola SQL, tabla de resultados y árbol de esquema sobre una base de datos SQLite de ejemplo · proyecto de demostración · tema Ferris IDEA Dark · compilación de depuración del commit <code>970f18e3</code>, 2026-11-14</sub></p>

<a id="database-tools"></a>
### Herramientas de bases de datos (cliente SQL)

Cada fila de bases de datos de la lista de comprobación del proyecto se ha comprobado lado a lado con
la referencia contra servidores locales de PostgreSQL, MySQL y MariaDB y contra SQLite, con
desviaciones con nombre.

| Función | Estado | Notas |
|---|---|---|
| Consola SQL con autocompletado, inspecciones, historial de consultas | Works | comparado lado a lado |
| Tabla de resultados: ordenar, filtrar, páginas, vista de registro, Copy as (10 formatos), exportación | Works | comparado lado a lado |
| Edición de datos: celdas, filas, vista previa de DML, transacciones manuales con savepoints, copiar tabla | Works | comparado lado a lado |
| División de scripts SQL para 7 dialectos | Works | comparado lado a lado; `GO` de SQL Server y `/` de Oracle solo mediante pruebas |
| Conexiones: perfiles, contraseñas en el llavero del sistema operativo, TLS, túneles SSH | Works | comparado lado a lado; SSH con claves o con el agente, nunca con contraseña |
| Árbol de esquema con claves e índices, Show DDL | Works | comparado lado a lado |
| Diagramas ER con exportación | Works | comparado lado a lado; notación de claves en lugar de diagrama de clases |
| Refactorizaciones de bases de datos: renombrar tabla o columna, cambiar el tipo de columna | Works | comparado lado a lado |
| Comparación de esquemas con script de migración | Works | comparado lado a lado |
| Plan de consulta | Works | comparado lado a lado |
| Conectores probados en vivo: 13 | Experimental | PostgreSQL, MySQL, MariaDB, SQLite, SQL Server, Oracle, DuckDB, CockroachDB, TiDB, TimescaleDB, YugabyteDB, MongoDB, Redis |
| Conectores integrados que nunca se ejecutaron contra el sistema real: 28 | In progress | sistemas en la nube y de pago |
| MongoDB y Redis: perfiles, consolas, árbol de navegación, exportación | Experimental | |

Oracle necesita un Oracle Instant Client instalado.

<a id="languages"></a>
### Análisis de código por lenguaje

| Lenguaje | Estado | Notas |
|---|---|---|
| **Python**: pyright; intérpretes y entornos virtuales, paquetes, debugpy, ruff o black | Works | cinco desviaciones con nombre aceptadas |
| **JavaScript y TypeScript**: typescript-language-server; Node, gestores de paquetes, Vitest y Jest, ESLint, Prettier | Works | desviaciones con nombre aceptadas |
| **Java y Kotlin**: jdtls, kotlin-language-server; compilación y pruebas con Maven y Gradle, Generate, Optimize Imports | Works | |
| **SQL**: autocompletado e inspecciones propios de Ferris IDEA | Works | |
| **Go, Rust, C y C++, PHP, Ruby, HTML, CSS** | Works | comparado lado a lado con gopls, rust-analyzer, clangd, intelephense, ruby-lsp y los servidores de HTML y CSS; desviaciones con nombre |
| **JSON, XML, YAML, Markdown, TOML, Shell, Dockerfile, Groovy, Scala, SCSS, Less, Swift, Lua, R** | Experimental | servidor registrado y resaltado de sintaxis; sin más comprobaciones |
| **Frameworks**: modelo de beans de Spring, endpoints HTTP, beans y claves de configuración para Jakarta EE, Quarkus, Micronaut | Works | comparado lado a lado |

<a id="ai-features"></a>
### Plugins, asistente de IA y agentes

| Función | Estado | Notas |
|---|---|---|
| Plugins como módulos WebAssembly en una sandbox con límites de fuel y de memoria: acciones, inspecciones con quick fixes, autocompletado, tipos de archivo, ventanas de herramientas | Works | comparado lado a lado; sin marketplace, sin actualizaciones automáticas |
| Cargar plugins del IDE de referencia | Not planned | |
| AI Chat: respuestas en streaming, Explain Code, adjuntos elegidos con "+" o @ como chips enmascarados, Regenerate con ‹ › | Experimental | desactivado por defecto |
| Endpoint de IA: cualquier URL compatible con OpenAI o el propio programa de línea de comandos del proveedor; ajustes con Apply y Revert, una clave guardada enmascarada con Replace y Remove | Experimental | ningún proveedor integrado; la clave se queda en el llavero del sistema operativo |
| Autocompletado en línea: sugerencias en gris en el cursor, ⌥→ palabra, ⌘→ línea, Tab todo; modelo y endpoint propios; fill-in-the-middle | Experimental | desactivado por defecto |
| Pestaña Agents: Claude Code y agentes por ACP se ejecutan en la ventana con su estado, modos y modelos; aceptar o rechazar cada edición y cada comando; deshacer una ronda; continuar sesiones anteriores de Claude Code | Experimental | una sesión nueva empieza en el modo que pregunta antes de hacer cambios |
| Claude Code conectado a la ventana como su IDE; Send to Claude Code | Experimental | |

El asistente y los agentes no envían nada hasta que los activas e indicas un endpoint o inicias un
agente.

<a id="remote-development"></a>
## Desarrollo remoto

| Función | Estado |
|---|---|
| Ventana de herramientas de hosts remotos mediante el `ssh` del sistema: explorar, editar con subida al guardar, terminal SSH; arrastrar archivos entre el árbol Project y el host sin reemplazar nunca un archivo | Experimental |
| Proyectos remotos: una carpeta en un host SSH como ventana de proyecto; `ferris-idea serve` en el host gestiona los documentos y la ventana se reconecta con replay | Experimental |
| Depuración remota en el host | In progress |
| Contenedores, pods de Kubernetes, WSL y hosts sin SSH como hosts de proyecto | In progress |
| Dispositivos emparejados: emparejamiento por código QR o código corto, derechos por dispositivo, revocación | In progress |

> [!NOTE]
> Las primitivas criptográficas provienen de bibliotecas de terceros (`snow`, `libcrux-ml-kem`,
> `ring`, `rustls`). Cómo se combinan, el handshake Noise híbrido y el grupo TLS híbrido, es código
> propio de este proyecto y no lo ha auditado nadie independiente. No confíes en que estas vías
> protejan nada importante hasta que alguien independiente las haya revisado.

Lo que el código debe imponer:

- **Cada `ssh` que inicia Ferris IDEA.** El intercambio de claves se limita a métodos híbridos
  poscuánticos (preferido `mlkem768x25519-sha256`, `sntrup761x25519-sha512` para OpenSSH 9.0 a 9.8),
  con comprobación estricta de la clave del host y modo batch. Un host que no ofrece ninguno de ellos
  se rechaza con un mensaje; `FERRIS_IDEA_SSH_KEX=mlkem` permite solo ML-KEM. Código:
  `crates/remote/src/pq.rs`. Una excepción está activa por defecto: Git por SSH hacia hosts de Azure
  DevOps puede recurrir, después de los métodos poscuánticos, a dos grupos Diffie-Hellman clásicos
  (ajuste `git.ssh.allowClassicKexForAzureDevOps`, `crates/remote/src/pq_git.rs`).
- **Canal emparejado.** Noise `XXpsk3` en el primer emparejamiento y `XKpsk3` después, siempre híbrido
  con ML-KEM-1024, sin negociación; autenticación mutua mediante claves estáticas fijadas; escucha en
  `127.0.0.1` mientras no permitas la red. Código: `crates/pairing/src/noise.rs`.
- **Endpoint WebSocket.** Solo TLS 1.3, solo el grupo de intercambio de claves X25519MLKEM768,
  comprobaciones de Origin y Host, autenticación antes de acceder al proyecto. Código:
  `crates/web/src/tls.rs`, `crates/web/src/pq.rs`.
- **MCP local por HTTP.** Desactivado por defecto; solo tú lo activas en la configuración. Solo
  loopback, puerto aleatorio, token bearer por arranque, comprobaciones de `Host` y `Origin`, archivo
  de descubrimiento con modo 0600. [SPEC-0221](docs/specifications/SPEC-0221-mcp-http-transport.md).

Diseño y modelo de amenazas: [ADR-0025](docs/adr/0025-network-security-for-remote-connections.md)
(en inglés).

<a id="the-story"></a>
## La historia

Ferris IDEA empezó el 2026-10-30 como una pregunta de investigación: ¿se puede escribir desde cero en
Rust, mediante agentes de IA que trabajan para una persona, un IDE con el alcance funcional de un IDE
comercial políglota completo con herramientas de bases de datos? El método sigue los principios de
sala limpia (clean room) con una diferencia declarada: observación, especificación e implementación
son roles separados, con commits y entradas separados, pero los roles los asumen agentes de IA, no
equipos separados. El comportamiento propietario se observa a través de la interfaz de usuario y se
describe con palabras neutras antes de implementarlo; el material de plataforma con licencia abierta
se usa con atribución.

Un servidor MCP formaba parte del plan desde el primer día ([ADR-0008](docs/adr/0008-mcp-server.md)).
Lo que cambió es su peso: construir un IDE con agentes mostró lo que les falta a los agentes. Trabajan
con texto y con la salida de la shell, mientras que el IDE de al lado ya conoce los símbolos, el grafo
de llamadas, el estado del depurador y el esquema de la base de datos. Ferris IDEA trata hoy al agente
como un usuario de pleno derecho del IDE: cada función que construimos recibe una herramienta; una
herramienta que cambia algo comprueba un derecho, y una parte de las herramientas muestra primero una
vista previa por defecto. Las personas conservan la ventana y los derechos. Esta dirección está
recogida en [ADR-0023](docs/adr/0023-ferris-idea-as-agent-harness.md), aceptado el 2026-11-17. 31
versiones etiquetadas del 2026-10-30 al 2026-12-07; la cronología versión por versión:
[Timeline](README.md#timeline). Lo que viene después: [Roadmap](ROADMAP.md) (ambos en
inglés).

**Unas 790,000 líneas de Rust en aproximadamente un mes. ¿Quién las ha leído?** Nadie por completo.
El código lo escribieron casi por completo agentes de IA; un agente coordinador revisa e integra los
cambios según reglas escritas. Trata el código en consecuencia. En lugar de una revisión humana línea
por línea hay: una especificación por función, escrita antes del código, con pruebas asignadas a sus
criterios de aceptación; pruebas funcionales que manejan Ferris IDEA desde fuera; una autoprueba de la
ventana que pulsa teclas reales y hace clics reales; la comparación lado a lado con la referencia; y
pruebas de trinquete (ratchet tests) que fallan cuando el estado del proyecto se queda por detrás de lo
escrito. Nada de esto demuestra la calidad del código, su mantenibilidad ni la ausencia de errores.
Más información: [Questions You Will Ask](README.md#questions-you-will-ask) (en inglés).

<a id="how-it-is-built"></a>
## Cómo se construye

- **Quién escribe, quién revisa, quién decide.** Agentes de programación de IA observan, especifican,
  implementan, prueban y revisan. Un responsable humano del proyecto decide el alcance, las
  aprobaciones con nombre (publicación, inicios de sesión en cuentas) y todo lo que debilitaría la
  seguridad. Las reglas que sigue cada agente están en [AGENTS.md](AGENTS.md) (en inglés).
- **Roles separados y su límite.** La observación registra lo que la referencia hace de forma visible.
  La especificación lo formula con palabras neutras, con un tipo de fuente por afirmación. La regla es
  que, para funciones propietarias, la implementación solo lee especificaciones. Un rol por commit:
  `obs:`, `spec:`, `impl:`. La separación se hace por rol, commit y tipo de documento, no por persona:
  un agente puede asumir varios roles uno tras otro.
- **Cómo se observa la referencia.** Se maneja dentro de su versión de prueba oficial, mediante su
  interfaz de usuario y mediante la interfaz de pruebas de UI que su fabricante publica como código
  abierto; solo se registra lo que muestra la interfaz. Las reglas prohíben descompilar, leer los
  archivos de la instalación y cualquier acceso a datos de licencia o de prueba:
  [límites de la investigación](docs/legal/RESEARCH_BOUNDARIES.md). Donde se rompió una regla, el
  material se retiró. La comparación se hizo con la versión 2026.2.4 de la referencia, a partir del
  2026-10-31.
- **El material abierto de la plataforma se usa con atribución.** Los keymaps, los archivos de temas y
  de esquemas de color y los iconos de las áreas abiertas proceden de `JetBrains/intellij-community`
  bajo Apache-2.0: [reglas de portado](docs/legal/APACHE_PORTING.md),
  [procedencia](docs/legal/PROVENANCE.md).
- **Trazabilidad.** La regla es: cada función tiene una especificación, y cada criterio de aceptación
  está asignado a una prueba en [TRACEABILITY.md](docs/specifications/TRACEABILITY.md). Hay 269
  [especificaciones](docs/specifications/README.md), 38 documentos de decisión y 126 protocolos de
  observación; los protocolos de observación se quedan en el repositorio de trabajo del proyecto y no
  se publican.
- **Cinco niveles de comprobación.** Pruebas unitarias y de integración; pruebas funcionales desde fuera
  para 55 de 57 filas de funciones; una autoprueba de la ventana que pulsa teclas reales y hace clics
  reales (120 grupos, 2,785 pasos, contados en el commit `4223536e`); pruebas manuales, en las primeras
  rondas a cargo del responsable y después a cargo de agentes, marcadas como ejecuciones de agentes; y
  la comparación lado a lado con la referencia.
- **CI.** El servidor propio del proyecto comprueba cada rama tal como quedaría integrada en `main`
  ([ADR-0030](docs/adr/0030-ci-strategy.md)). Se ejecuta con las herramientas de lenguaje
  desactivadas; las pruebas que las necesitan terminan pronto allí y se informan como omitidas, así que
  una ejecución en verde no las demuestra. El repositorio público ejecuta en cada exportación sus
  propias GitHub Actions: las pruebas del workspace en Linux, los manifiestos de paquetes, REUSE y el
  OpenSSF Scorecard.

**Sobre Rust:**

- Edición 2024, toolchain stable, Rust 1.100 o posterior; 34 crates en el workspace.
- La ventana usa GPUI 0.3.0. La inteligencia de lenguaje llega por LSP, la depuración por DAP, los
  agentes por MCP.
- `unsafe` está prohibido en 31 de 34 crates mediante un lint del workspace. Las excepciones son
  `crates/mobile` (bindings UniFFI generados), el crate binario `crates/app`, que no aplica los lints del
  workspace y usa `unsafe` para el arranque del proceso y llamadas a AppKit de macOS, y `crates/win-acl`
  (ACL de Windows), que lo prohíbe fuera de llamadas documentadas a la API de Windows.
- Los paquetes de Rust están limitados, según su licencia declarada, a una lista de licencias
  permisivas más MPL-2.0 (`cargo deny`). Las bibliotecas nativas compiladas dentro se enumeran aparte
  en [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md); una de ellas, libgit2, está bajo GPL-2.0 con
  excepción de enlazado.
- 27 presupuestos de rendimiento medidos, 18 objetivos de fuzzing y una prueba de resistencia (soak
  test) nocturna.
- Capas y crates: [ARCHITECTURE.md](ARCHITECTURE.md) (en inglés).

<a id="development-status"></a>
## Estado de desarrollo

**Etapa: stable, la etapa 1.0, desde v1.0.0 (2026-11-17); versión actual v1.8.0 (2026-12-07). La
etapa vale para los dos flujos de trabajo prioritarios:** un proyecto en un lenguaje prioritario
(abrir, editar, navegar, ejecutar o depurar, hacer commit con Git) y SQL contra PostgreSQL o MySQL.
Cada prueba manual de ambos flujos pasó en una ejecución de agente, la autoprueba de la ventana está en
verde en el commit etiquetado, las filas de ambos flujos están en la etapa de paridad 3 o superior, y
v1.0.0 es un release de GitHub con una descarga para macOS firmada y notarizada. La 1.0 es una
afirmación sobre estos dos flujos de trabajo, no sobre cada función: las carencias de abajo siguen
vigentes. La puerta de calidad QG-1 ([ADR-0015](docs/adr/0015-quality-gate-ai-native.md)) pregunta si
el IDE clásico es lo bastante completo para la fase nativa de IA; el repositorio la registra como
alcanzada el 2026-11-16, con los límites que nombra el
[informe de la puerta](docs/quality/QG-1-REPORT.md). La puerta no es una etapa.

| | |
|---|---|
| Versión y etapa | v1.8.0, `stable` (la etapa 1.0, desde v1.0.0) |
| Antigüedad | primer commit 2026-10-30; 31 versiones etiquetadas hasta el 2026-12-07 |
| Tamaño | 34 crates, unas 790,000 líneas de Rust en 1,327 archivos |
| Para agentes | 447 herramientas MCP, 18 derechos por espacio de trabajo, 4 permisos por conexión de base de datos |
| Pruebas | 3,703 superadas y 32 omitidas en la ejecución en Linux del workspace el 2026-11-15, incluidas pruebas que terminan pronto sin su herramienta externa |
| Filas de funciones comparadas lado a lado | 53 de 57; las otras 4, utilizables en la ventana o por MCP |
| Puntuación de presencia de funciones (medida ponderada propia, no una afirmación de calidad) | 98.5 %; 94.9 % del peso comparado lado a lado (la puerta de calidad pide 85 % y 50 %) |
| Descargas, instaladores, releases | cada release desde v1.0.0: un DMG para macOS en Apple Silicon, firmado con un Developer ID, notarizado y grapado (stapled); desde v1.5.1, también paquetes de Linux sin firmar y un cask de Homebrew |

Cómo se midió cada número: [Development Status](README.md#development-status) (en inglés).

Lo que falta o es débil:

- **Hay pruebas manuales pendientes.** Una ronda de 144 pruebas manuales estaba abierta el 2026-11-10
  (no se ha vuelto a contar desde entonces). Al menos cinco pruebas manuales fallidas no tienen una
  nueva prueba superada registrada: plan de consulta, plugins, Ruby, diagrama ER, comparación de
  esquemas. Muchas funciones más recientes solo están comprobadas por pruebas automatizadas o por
  ejecuciones parciales de agentes en la ventana, no por una persona.
- **Hay una plataforma verificada.** La ventana se compila y se prueba en macOS (Apple Silicon). En
  Linux se ejecutan las pruebas headless, y la autoprueba de la ventana pasó una vez en una máquina
  virtual sobre una pantalla X virtual ([informe](docs/quality/QG-1-LINUX-WINDOW.md)); la ventana en
  un escritorio Linux real no está verificada. No hay compilación de escritorio para Windows.
- **Descarga firmada solo para macOS.** El DMG para macOS en Apple Silicon está firmado y notarizado.
  Los paquetes de Linux (desde v1.5.1) no están firmados, y los cubren `SHA256SUMS` y la build
  provenance; la ventana solo está verificada en macOS. No hay paquetes para Windows ni actualización
  automática.
- **Las herramientas de lenguaje las instalas tú.** Los servidores de lenguaje y los adaptadores de
  depuración no se incluyen.
- **Cuatro filas aún no se han comparado lado a lado:** el keymap compatible de la referencia, el
  asistente de IA, el perfilador con contenedores y remoto, y la colaboración. 28 de 41 conectores de
  bases de datos nunca se ejecutaron contra el sistema real.
- **Keymap.** Existen 384 de las 419 acciones del keymap abierto de macOS
  ([KEYMAP_COVERAGE.md](docs/research/KEYMAP_COVERAGE.md), medido a partir del texto fuente); los
  keymaps de otras plataformas no están medidos.
- **Lado de los agentes.** Consulta [Lo que el modelo no cubre](#what-the-model-does-not-cover).
- **Implementado sin prueba en la ventana:** depuración remota, más tipos de host, dispositivos
  emparejados. Las salas de proyecto tienen partes de ventana que no se han probado a mano. El IDE web
  no tiene cliente. Las apps móviles solo se ejecutan en un simulador y un emulador.
- **Accesibilidad.** La versión del toolkit de interfaz en uso no ofrece un árbol para lectores de
  pantalla; las alertas del sistema, como la pregunta de borrado, sí llegan a VoiceOver. El camino
  acordado es pasar a la versión upstream de GPUI
  ([ADR-0019](docs/adr/0019-accessibility-path-for-gpui.md)).
- **Defecto conocido, no reproducido desde entonces.** Una vez, Go to File y Recent Files no mostraron
  nada justo después de "Trust Project" en un proyecto nuevo; ejecuciones posteriores de la ventana no
  volvieron a mostrarlo, y no se ha encontrado la causa.
- **Dependencias.** `cargo deny` ignora varios avisos de "unmaintained" que llegan a través del
  toolkit de interfaz; los motivos están en [`deny.toml`](deny.toml).
- **No hay auditoría de seguridad independiente** del diseño remoto ni del modelo de agentes.
- **Las comparaciones dependen de la versión de prueba de la referencia.** Las comprobaciones lado a
  lado se hacen con su versión de prueba oficial, que tiene un tiempo limitado.
- **Algunos documentos de seguimiento están en alemán** (la puntuación, la matriz de funciones, parte
  de la matriz de trazabilidad, las reglas de investigación).
- **La interfaz solo está en inglés.** La aplicación no tiene interfaz en español.

<a id="platforms-and-requirements"></a>
## Plataformas y requisitos

La [última versión publicada](https://github.com/DamienDrash/ferris-idea/releases/latest) tiene un DMG
firmado y notarizado para macOS en Apple Silicon y, desde v1.5.1, paquetes de Linux sin firmar para
x86_64 y aarch64 (archivo portátil, AppImage, paquete Debian). No hay compilación para Windows: el
backend de Windows del toolkit de ventanas aún no está construido, y solo el backend headless se
compila de forma cruzada para Windows
([WINDOWS_PORT.md](docs/architecture/WINDOWS_PORT.md), en inglés).

| Destino | Estado |
|---|---|
| Ventana de escritorio, macOS en Apple Silicon | Experimental: compilada, con autoprueba, probada a mano |
| Ventana de escritorio, Linux (X11, Wayland) | In progress: se ejecutan las pruebas headless; la autoprueba de la ventana pasó una vez en una pantalla X virtual; no comprobada en un escritorio real |
| Ventana de escritorio, Windows | Planned: aún no hay compilación para Windows ([ADR-0036](docs/adr/0036-windows-support.md), propuesto) |
| Backend headless `ferris-idea serve`, macOS, Linux, Windows | In progress: existe el script de compilación; no se han ejecutado todos los destinos |
| Paquete de app de macOS | Works: el DMG del release está firmado con un Developer ID, notarizado y grapado; un paquete que compiles tú está firmado ad hoc para tu máquina |
| Apps de iOS y Android | In progress: solo simulador y emulador; no están en ninguna tienda de apps |

Verificado en una máquina: un Mac con Apple Silicon y macOS 27. Programas externos a los que llama
Ferris IDEA cuando usas la función correspondiente: `git`, `ssh`, `kubectl` y, por lenguaje, un
servidor y un adaptador de depuración.

| Lenguaje | Servidor de lenguaje | Adaptador de depuración |
|---|---|---|
| Python | pyright | debugpy |
| JavaScript, TypeScript | typescript-language-server | js-debug |
| Java | jdtls | java-debug |
| Kotlin | kotlin-language-server | kotlin-debug-adapter |
| SQL | no hace falta | — |

La herramienta MCP `language_servers` lista lo que Ferris IDEA ha encontrado e indica el comando de
instalación de lo que falta.

<a id="install"></a>
## Instalación

| Canal | Comando o lugar | Estado |
|---|---|---|
| Descarga directa, macOS en Apple Silicon | el DMG firmado y notarizado de la [última versión publicada](https://github.com/DamienDrash/ferris-idea/releases/latest); ábrelo y arrastra Ferris IDEA a Aplicaciones | Works |
| Compilar desde el código fuente, macOS en Apple Silicon (otros sistemas: [Plataformas](#platforms-and-requirements)) | [Compilar desde el código fuente](#build-from-source) | Works |
| Descarga directa, Linux x86_64 y aarch64 | AppImage, `.deb` o archivo portátil de la [última versión publicada](https://github.com/DamienDrash/ferris-idea/releases/latest); sin firmar, compruébalo con `SHA256SUMS` y `gh attestation verify` | Works (la ventana solo está verificada en macOS) |
| Homebrew (tap `damiendrash/tap`), macOS en Apple Silicon | `brew install --cask damiendrash/tap/ferris-idea` (la app notarizada y el comando `ferris-idea`) | Works |
| Contenedor (`ghcr.io/damiendrash/ferris-idea`), Linux x86_64 y aarch64 | `docker run -i --rm -v "$PWD:/workspace" ghcr.io/damiendrash/ferris-idea` inicia el servidor MCP para la carpeta montada; solo headless ([Container image](docs/PACKAGING.md#container-image), en inglés) | Works (desde v1.6.0) |
| winget, Scoop, Chocolatey, Windows | — | no previsto por ahora: no hay compilación para Windows que empaquetar |
| AUR (`ferris-idea-bin`), Arch Linux | — | Planned: el paquete está listo; el AUR no acepta cuentas nuevas en este momento |
| Flathub, Linux | — | no es posible por ahora: las reglas de Flathub excluyen los envíos abiertos por herramientas de IA y los manifiestos escritos por ellas, y los manifiestos de este proyecto los escriben agentes |

El programa de línea de comandos está dentro de la app:
`/Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea`. Un cliente MCP lo inicia como
`ferris-idea mcp <project folder>`; paso a paso, también para agentes de IA que lo configuran ellos
mismos: [llms-install.md](llms-install.md) (en inglés).

<a id="quick-start"></a>
## Inicio rápido

Los pasos suponen macOS en Apple Silicon con Homebrew. En Linux, descarga primero un `.deb` o una
AppImage de la [última versión publicada](https://github.com/DamienDrash/ferris-idea/releases/latest)
y usa en los comandos la ruta de tu instalación.

1. Instalar:

   ```sh
   brew install --cask damiendrash/tap/ferris-idea
   ```

2. Comprobar que funciona (la salida indica la versión y la etapa):

   ```sh
   /Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea --version
   ```

3. Abrir una ventana de proyecto. Un proyecto nuevo empieza en Safe Mode (modo seguro): hasta que
   confíes en él, Ferris IDEA no ejecuta ningún código del proyecto.

   ```sh
   /Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea ui /path/to/project
   ```

4. Conectar un agente de IA (con Claude Code como ejemplo, ejecutado en la carpeta del proyecto):

   ```sh
   claude mcp add ferris-idea -- /Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea mcp "$PWD"
   ```

   Ahora el agente puede leer, buscar y mostrar cambios como vista previa. La primera llamada que
   cambiaría un archivo se rechaza, y el rechazo nombra la entrada para `agent-permissions.toml` en tu
   carpeta de configuración, por ejemplo:

   ```toml
   [[workspace]]
   path = "/Users/you/Projects/demo-shop"
   allow = ["write"]
   ```

   Concede solo los derechos que necesita la tarea. Cada llamada que cambia algo queda registrada en
   el `.ferris-idea/agent-log.jsonl` del proyecto.

Otros clientes MCP: [Pruébalo en cinco minutos](#try-it-in-five-minutes) y
[llms-install.md](llms-install.md) (en inglés); para MCP por HTTP desde la ventana en ejecución,
consulta la nota bajo la tabla de vías de acceso en esa misma sección.

<a id="build-from-source"></a>
## Compilar desde el código fuente

Requisitos: `git` y la toolchain stable de Rust con `rustfmt` y `clippy`, Rust 1.100 o posterior,
instalada con [rustup](https://rustup.rs). El archivo `rust-toolchain.toml` del checkout nombra esa
toolchain; `rustup toolchain install` en el checkout la instala o la actualiza. En macOS, las Xcode
Command Line Tools (`xcode-select --install`). En Linux (nombres de paquetes de Debian y Ubuntu): un
compilador de C y C++ y `pkg-config`, porque SQLite y DuckDB se compilan desde sus fuentes incluidas;
las cabeceras de OpenSSL; y las bibliotecas que necesita el toolkit de ventanas:

```sh
sudo apt-get install -y build-essential pkg-config libssl-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libfontconfig-dev \
  libfreetype-dev libx11-xcb-dev libxcb1-dev libvulkan-dev
```

En Linux ARM de 64 bits, además `lld`: el `.cargo/config.toml` del checkout enlaza con él ahí, porque
GNU ld no puede enlazar la compilación de depuración en esa arquitectura. Para abrir la ventana, Linux
necesita un driver de Vulkan; sin un driver gráfico que lo incluya, funciona el driver por software de
Mesa (`mesa-vulkan-drivers`).

Clona el repositorio con `git clone` y la URL que GitHub muestra en **Code**, y entra con `cd` en la
carpeta nueva. En ese checkout:

1. Compilar: `cargo build -p ferris-idea` (una compilación de depuración en frío de un clon nuevo tardó
   7 min 7 s en un Mac con Apple Silicon, medido una vez).
2. Comprobar: `target/debug/ferris-idea --version`
3. Abrir la ventana: `target/debug/ferris-idea ui /path/to/project`
4. O llamar a una herramienta sin ventana: `target/debug/ferris-idea call /path/to/project workspace_info`
5. O conectar un agente: [Pruébalo en cinco minutos](#try-it-in-five-minutes)

Notas:

- `ferris-idea --help` lista todos los comandos; `ferris-idea <command> --help` explica uno.
- En macOS, `scripts/bundle-macos.sh` hace una compilación de release
  (`cargo build --release -p ferris-idea`) y deja una `FerrisIDEA.app` local firmada ad hoc en
  `target/bundle/macos/`; iníciala con `open target/bundle/macos/FerrisIDEA.app`. No está notarizada y
  funciona en el Mac que la compiló.
- `ferris-idea ui --selftest` abre una ventana sobre una carpeta temporal y la comprueba con
  pulsaciones de teclas y clics. Ocupa la pantalla durante unos minutos; no escribas ni hagas clic
  mientras se ejecuta. Su última línea es el resultado, por ejemplo
  `{"checks":1063,"failed":[],"skipped":[]}`.
- `cargo test --workspace` es pesado y muchas pruebas necesitan herramientas externas; para un cambio,
  ejecuta `scripts/check-pr.sh` ([CONTRIBUTING.md](CONTRIBUTING.md), en inglés).

<a id="configuration-and-files"></a>
## Configuración y archivos

Tu carpeta de configuración es `$FERRIS_IDEA_CONFIG_DIR`; si no está definida, `$XDG_CONFIG_HOME/ferris-idea`;
y si tampoco, `~/.config/ferris-idea`.

| Archivo | Ubicación | Contenido |
|---|---|---|
| `settings.toml` | carpeta de configuración | tus ajustes del IDE |
| `agent-permissions.toml` | carpeta de configuración | los derechos que has dado a los agentes por espacio de trabajo |
| `trusted-projects.toml` | carpeta de configuración | los proyectos y carpetas en los que confías |
| `keymaps/FerrisIDEA.toml` | carpeta de configuración | tus propios atajos de teclado |
| `window-layouts.json` | carpeta de configuración | disposiciones de ventana con nombre |
| `mcp-http/<pid>.json` | carpeta de configuración | dirección y token del servidor MCP de una ventana en ejecución; modo 0600 |
| `tickets/`, `tickets.toml`, `ticket-boards.toml` | carpeta de configuración | el almacén privado de tickets de cada proyecto, el almacén elegido por proyecto y tu selección de tableros |
| `.ferris-idea/run.toml`, `breakpoints.toml`, `bookmarks.toml`, `changelists.toml` | espacio de trabajo | configuraciones de ejecución y estado por proyecto |
| `.ferris-idea/connections.toml`, `stores.toml` | espacio de trabajo | perfiles de bases de datos y de almacenes, sin contraseñas |
| `.ferris-idea/agent-log.jsonl` | espacio de trabajo | el registro de ejecuciones y solicitudes de agentes |

Por ejemplo, el fragmento de `settings.toml` que activa MCP por HTTP:

```toml
[mcp]
http = true
```

Las contraseñas y las claves de API están en el llavero del sistema operativo, no en estos archivos.
Formatos y esquemas: [docs/formats](docs/formats/README.md) (en inglés). Para eliminar los datos de
Ferris IDEA, borra la carpeta de configuración y la carpeta `.ferris-idea` de cada proyecto, y quita
sus entradas del llavero.

<a id="documentation"></a>
## Documentación

El inglés es la versión de referencia; la mayoría de los documentos solo existen en inglés.

| Tema | Dónde |
|---|---|
| Sitio web de la documentación | [damiendrash.github.io/ferris-idea](https://damiendrash.github.io/ferris-idea/) |
| Índice de todos los documentos | [docs/README.md](docs/README.md) |
| Arquitectura, capas, crates, procesos | [ARCHITECTURE.md](ARCHITECTURE.md) |
| Decisiones | [docs/adr](docs/adr/README.md) |
| Especificaciones y trazabilidad | [docs/specifications](docs/specifications/README.md) |
| Lado de los agentes: derechos, transporte HTTP, confianza, controlador de interfaz | [SPEC-0053](docs/specifications/SPEC-0053-agent-permissions.md), [SPEC-0221](docs/specifications/SPEC-0221-mcp-http-transport.md), [SPEC-0278](docs/specifications/SPEC-0278-project-trust-and-safe-mode.md), [SPEC-0319](docs/specifications/SPEC-0319-ui-driver.md) |
| Dirección: harness de agentes, fase posterior | [ADR-0023](docs/adr/0023-ferris-idea-as-agent-harness.md), [visión](docs/architecture/AI_NATIVE_VISION.md) |
| Remoto, móvil, web | [REMOTE_AND_MOBILE.md](docs/architecture/REMOTE_AND_MOBILE.md), [ADR-0025](docs/adr/0025-network-security-for-remote-connections.md) |
| Matriz de funciones y puntuación (en alemán) | [FEATURE_MATRIX.md](docs/research/FEATURE_MATRIX.md), [PARITY.md](docs/research/PARITY.md) |
| Conectores de bases de datos | [docs/connectors](docs/connectors/README.md) |
| Reglas de investigación y resumen legal | [docs/legal](docs/legal/README.md) |
| Hoja de ruta | [ROADMAP](ROADMAP.md) |
| Cambios por versión | [CHANGELOG.md](CHANGELOG.md) |
| Qué se mantiene estable desde la 1.0 | [STABILITY.md](docs/STABILITY.md) |
| Contribuir, comprobaciones, informes de seguridad, código de conducta | [CONTRIBUTING.md](CONTRIBUTING.md), [comprobaciones y autoprueba](docs/testing/CHECKS_AND_SELFTEST.md), [SECURITY.md](SECURITY.md), [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) |
| Licencias, nombre y logotipo | [LICENSING.md](LICENSING.md), [TRADEMARKS.md](TRADEMARKS.md) |

**Obtener ayuda.** Las preguntas y los informes de errores van a los issues del repositorio
(preferiblemente en inglés); hay formularios para ambos. No hay chat ni compromiso de soporte.

**Versionado.** [Versionado Semántico](https://semver.org/lang/es/); las versiones anteriores a 1.0.0
eran `0.x`. Un día de trabajo con cambios visibles para los usuarios recibe una versión menor y una
etiqueta anotada; las versiones publicadas tienen además un release de GitHub con las descargas. Los
formatos de archivo llevan una versión, y los antiguos se migran al leerlos. Qué se mantiene estable
desde la 1.0, entre otras cosas la línea de comandos y los nombres y esquemas de las herramientas MCP,
está en [STABILITY.md](docs/STABILITY.md) (en inglés).

<a id="faq"></a>
## Preguntas frecuentes

<details>
<summary><b>¿Es seguro dejar que un agente use mi IDE?</b></summary>

Añade comprobaciones que una shell no tiene, y no está libre de riesgos. Un agente puede leer tu
proyecto sin preguntar, salvo los archivos cuyos nombres suelen contener secretos. Solo llega a una base
de datos después de que hayas concedido esa conexión. Cada herramienta que cambia algo comprueba un
derecho que concedes por espacio de trabajo, una parte de ellas muestra primero una vista previa, y un
proyecto que no es de confianza está construido para no ejecutar ningún código y rechazar sus
conexiones de bases de datos. Lo que ejecuta un agente no está en una sandbox: con el derecho `run`, un
agente inicia programas como tú. Lee primero [Lo que el modelo no cubre](#what-the-model-does-not-cover).

</details>

<details>
<summary><b>¿Está la aplicación disponible en español?</b></summary>

Todavía no. Hoy la interfaz de usuario de la aplicación solo está en inglés. Están traducidos este
README y algunas páginas del sitio web de la documentación; la versión de referencia es la inglesa.
Estas traducciones se redactaron con ayuda de IA y necesitan la revisión de un hablante nativo.

</details>

<details>
<summary><b>¿Qué agentes y clientes funcionan?</b></summary>

Cualquier cliente que hable MCP por stdio, o por HTTP con un token bearer. El proyecto se prueba con
Claude Code. Se espera que otros clientes funcionen, pero aún no se han probado.

</details>

<details>
<summary><b>¿Incluye Ferris IDEA un agente o un modelo?</b></summary>

Ni un modelo ni un agente propios. Aporta herramientas, derechos y comprobaciones; el bucle del agente
pertenece al agente que conectes. La pestaña Agents de AI Chat inicia agentes que has instalado tú,
como Claude Code o un agente que hable el Agent Client Protocol, y muestra su estado, sus aprobaciones y
sus cambios (**Experimental**). El asistente de IA integrado es un chat opcional con tu propio
endpoint.

</details>

<details>
<summary><b>¿Puedo usar otros proveedores de IA o modelos locales?</b></summary>

El asistente de IA y el autocompletado en línea usan cualquier URL compatible con OpenAI o el propio
programa de línea de comandos del proveedor (**Experimental**); el autocompletado puede tener un modelo
y un endpoint propios, por ejemplo un pequeño modelo de código local. Ferris IDEA no tiene ningún
proveedor integrado; la clave se queda en el llavero del sistema operativo. Un agente que conectes por
MCP usa su propio modelo, con independencia de Ferris IDEA.

</details>

<details>
<summary><b>¿Puede un agente hacer clic por la ventana?</b></summary>

En parte (**Experimental**), desactivado por defecto y detrás de un derecho propio, `ui`. Los comandos
de ventana abren archivos, ventanas de herramientas y páginas de configuración, y lanzan acciones
permitidas; los clics y las teclas llegan a los elementos que declaran sus efectos; el texto va a
editores y campos de ventanas emergentes; las capturas de la ventana funcionan en macOS. Las
animaciones de [Novedades de la 1.5](#whats-new-in-15) se hicieron así.

</details>

<details>
<summary><b>¿Funciona sin conexión?</b></summary>

El IDE, el servidor MCP y las herramientas locales no necesitan red ni cuenta. La red la usa lo que tú
pides (remotos de Git, peticiones HTTP, índices de paquetes, hosts remotos, el asistente de IA si lo
activas) y las herramientas que Ferris IDEA inicia por ti en un proyecto de confianza.

</details>

<details>
<summary><b>¿Cuánto cuesta?</b></summary>

Ferris IDEA no tiene precio, ni período de prueba, ni nivel de pago; se aplican los términos de la
[licencia](#license). El agente que traigas tiene sus propios costes.

</details>

<details>
<summary><b>¿Es de código abierto?</b></summary>

Sí. Desde el 2026-11-25, Ferris IDEA está bajo la Apache License 2.0, una licencia de código abierto
aprobada por la OSI: puedes usarlo, modificarlo y distribuirlo para cualquier fin, también para un
producto de la competencia. El nombre y el logotipo no están cubiertos
([TRADEMARKS.md](TRADEMARKS.md), en inglés).

</details>

<details>
<summary><b>¿Sustituye al IDE de referencia?</b></summary>

No. La referencia define el objetivo funcional. Ferris IDEA se puede usar a diario para sus dos flujos
de trabajo prioritarios (la etapa stable desde la 1.0); muchas otras funciones están menos completas
que en la referencia.

</details>

<details>
<summary><b>¿Por qué debería confiar en un IDE escrito por agentes de IA?</b></summary>

No confíes en él; compruébalo. Cada función tiene una palabra de estado, las carencias están en esta
página, las especificaciones y las pruebas están en el repositorio, y las reglas que siguen los agentes
están en [AGENTS.md](AGENTS.md) (en inglés).

</details>

<a id="who-decides"></a>
## Quién decide

El responsable del proyecto es una persona particular y, a la vez, el licenciante. Decide el alcance,
la publicación y todo lo que debilitaría la seguridad. Los agentes proponen, implementan y revisan
según las reglas de [AGENTS.md](AGENTS.md). El nombre y el contacto del licenciante están en
[LICENSING.md](LICENSING.md); informes de seguridad: [SECURITY.md](SECURITY.md) (ambos en inglés).

El desarrollo se hace en un repositorio de trabajo privado. Este repositorio, `DamienDrash/ferris-idea`,
recibe exportaciones desde allí con un historial nuevo, cada una como un único pull request combinado
(squash) (para cada versión publicada y a veces entre medias), sin el historial de desarrollo.

<a id="support-ferris-idea"></a>
## Apoyar a Ferris IDEA

<p align="center">
  <a href="https://github.com/sponsors/DamienDrash"><img alt="Apoyar a Ferris IDEA en GitHub Sponsors" src="https://img.shields.io/badge/sponsor-GitHub%20Sponsors-4C566A?style=flat-square&logo=githubsponsors&logoColor=white"></a>
</p>

Ferris IDEA sigue siendo de código abierto y gratuito para todos, y **el patrocinio no desbloquea nada
en el IDE**: ni funciones de pago, ni compilaciones anticipadas, ni prioridad. El patrocinio paga la
firma de código (el Apple Developer Program para la descarga notarizada de macOS, un certificado de
Windows cuando haya una compilación para Windows), máquinas de prueba para macOS, Linux y Windows, y
las cuotas de IA con las que se escribe y se revisa la mayor parte del código.

¿No puedes patrocinar? [Informa de un error](https://github.com/DamienDrash/ferris-idea/issues), envía
una reproducción o cuéntaselo a otras personas; una estrella ayuda a que otros lo encuentren.

<a id="contributing"></a>
## Contribuir

Los issues, las reproducciones y los informes de seguridad son bienvenidos; el código externo se
integra después de que aceptes el [Contributor License Agreement](docs/legal/CLA.md). Lee primero
[CONTRIBUTING.md](CONTRIBUTING.md) y los [límites de la investigación](docs/legal/RESEARCH_BOUNDARIES.md),
e informa de los problemas de seguridad de forma confidencial, como describe [SECURITY.md](SECURITY.md)
(todo en inglés).

<a id="license"></a>
## Licencia

Ferris IDEA es de código abierto bajo la [Apache License 2.0](LICENSE.md) (SPDX `Apache-2.0`).
**Lo que tiene validez legal es el texto en inglés de la licencia en [LICENSE.md](LICENSE.md); esta
sección es solo un resumen no vinculante, no constituye asesoramiento jurídico y no cambia ningún
término.**

En resumen: puedes usarlo, compilarlo, modificarlo y distribuirlo para cualquier fin, también
comercial. Quien reciba una copia de ti debe recibir también la licencia y el archivo
[NOTICE](NOTICE), y los archivos modificados deben indicar que se modificaron. La licencia incluye una
licencia de patentes de cada contribuidor. Las versiones publicadas antes del 2026-11-25 estaban bajo
la PolyForm Shield License 1.0.0. Licenciante y contacto: [LICENSING.md](LICENSING.md) (en inglés).

Ferris IDEA se proporciona sin garantía, en la medida en que la ley lo permita (licencia, secciones 7
y 8). Haz copias de seguridad de lo que abras con él.

El nombre y el logotipo no están cubiertos por la licencia: [TRADEMARKS.md](TRADEMARKS.md) explica cómo
desea el proyecto que se usen. "Ferris IDEA" no es una marca registrada. Las partes de terceros
conservan sus propias licencias: [NOTICE](NOTICE), [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md),
[LICENSES](docs/legal/THIRD_PARTY_LICENCES.md) y [PROVENANCE.md](docs/legal/PROVENANCE.md).

<a id="independent-project-notice"></a>
## Aviso de proyecto independiente

Ferris IDEA es un proyecto de investigación independiente. No está afiliado a JetBrains ni al equipo de
ArtCraft, ni respaldado ni patrocinado por ellos. JetBrains, IntelliJ IDEA y DataGrip son marcas de
JetBrains s.r.o.; ArtCraft es una marca de ArtCraft Team. Todos los demás nombres son marcas de sus
respectivos titulares.

<a id="acknowledgements"></a>
## Agradecimientos

- **IntelliJ Platform, Community Edition** (`JetBrains/intellij-community`, Apache-2.0): los keymaps,
  los archivos de temas y de esquemas de color y los iconos de las áreas abiertas que se incluyen son
  copias sin modificar; los temas de Ferris IDEA heredan de los temas Islands y sobrescriben colores.
  Las reglas, los valores por defecto, los ID de acciones y los títulos de menú de las áreas abiertas
  se reformularon a partir de esas mismas fuentes. Todo está registrado en
  [PROVENANCE.md](docs/legal/PROVENANCE.md).
- **JetBrains Mono** (SIL OFL 1.1), la fuente del editor, incluida sin modificar con su archivo de
  licencia.
- **Inter**, de Rasmus Andersson (SIL OFL 1.1): el lema del banner en la parte superior de esta página
  está dibujado a partir de sus contornos, junto con JetBrains Mono; el banner no contiene ningún
  archivo de fuente.
- La paleta de colores **Nord** (MIT): los valores de color de los temas y de la marca de Ferris IDEA.
- Las bibliotecas de Rust sobre las que se apoya este proyecto, entre ellas GPUI, tree-sitter, ropey,
  gix, rmcp, wasmi, rustls, snow y libcrux, y los servidores de lenguaje y adaptadores de depuración de
  las comunidades de cada lenguaje. La lista completa está en
  [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
- Las especificaciones del Language Server Protocol, del Debug Adapter Protocol y del Model Context
  Protocol.
- El [Contributor Covenant](https://www.contributor-covenant.org/) para el código de conducta. La
  estructura de esta página sigue convenciones de README de los repositorios de ArtCraft; sin
  afiliación.
