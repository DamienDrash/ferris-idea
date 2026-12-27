<!-- translation-of: README.md blob: 9aaaf267d51ca5b8f81f50021c4860d08433c3e3 review: needed -->
<!-- Questo file è una traduzione italiana di README.md. Dove i due testi differiscono, vale la versione inglese. La riga precedente registra quale versione inglese (blob Git) è stata tradotta. -->
<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/design/assets/ferris-idea-banner.svg">
    <img src="docs/design/assets/ferris-idea-banner-light.svg" width="100%" alt="Banner di Ferris IDEA: Your IDE. Your database. Your model. (Il tuo IDE. Il tuo database. Il tuo modello.) IDE nativo in Rust con client SQL integrato, l'IA la porti tu. Accanto al testo il simbolo a forma di granchio di Ferris IDEA davanti a una finestra di editor schematica.">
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
  <b>Italiano</b> ·
  <a href="README.ru.md" lang="ru">Русский</a> ·
  <a href="README.tr.md" lang="tr">Türkçe</a> ·
  <a href="README.zh-CN.md" lang="zh-CN">简体中文</a>
</p>
<!-- /language-switcher -->

<p align="center">
  Un IDE nativo in Rust con client SQL integrato, in cui tu e l'IA che scegli costruite software insieme.
</p>

<p align="center">
  <a href="#development-status"><img alt="Stadio: stable" src="https://img.shields.io/badge/stage-stable-A3BE8C?style=flat-square"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/actions/workflows/ci.yml"><img alt="CI del repository pubblico" src="https://github.com/DamienDrash/ferris-idea/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/releases/latest"><img alt="Ultima release" src="https://img.shields.io/github/v/release/DamienDrash/ferris-idea?style=flat-square&label=release&color=88C0D0"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/releases"><img alt="Download di tutte le release" src="https://img.shields.io/github/downloads/DamienDrash/ferris-idea/total?style=flat-square&label=downloads&color=88C0D0"></a>
  <a href="#license"><img alt="Licenza: Apache-2.0" src="https://img.shields.io/badge/license-Apache--2.0-4C566A?style=flat-square"></a>
  <a href="#platforms-and-requirements"><img alt="Finestra desktop verificata su macOS, Apple Silicon" src="https://img.shields.io/badge/desktop-macOS%20(Apple%20Silicon)-4C566A?style=flat-square"></a>
  <a href="#what-an-agent-can-do-with-it"><img alt="Server MCP" src="https://img.shields.io/badge/MCP-server-4C566A?style=flat-square"></a>
  <br>
  <a href="https://registry.modelcontextprotocol.io/v0/servers?search=io.github.DamienDrash/ferris-idea"><img alt="MCP Registry ufficiale: io.github.DamienDrash/ferris-idea" src="https://img.shields.io/badge/MCP%20Registry-io.github.DamienDrash%2Fferris--idea-4C566A?style=flat-square"></a>
  <a href="https://lobehub.com/mcp/damiendrash-ferris-idea"><img alt="Elencato su LobeHub MCP" src="https://lobehub.com/badge/mcp/damiendrash-ferris-idea"></a>
  <a href="https://glama.ai/mcp/servers/DamienDrash/ferris-idea"><img alt="Server MCP DamienDrash/ferris-idea su Glama" src="https://glama.ai/mcp/servers/DamienDrash/ferris-idea/badges/score.svg"></a>
  <a href="https://mcpservers.org/servers/damiendrash/ferris-idea"><img alt="Elencato su mcpservers.org" src="https://mcpservers.org/badge.svg"></a>
  <a href="https://github.com/jaywcjlove/awesome-mac#ide"><img alt="Elencato in Awesome Mac, IDE" src="https://img.shields.io/badge/Awesome%20Mac-listed-4C566A?style=flat-square"></a>
  <a href="https://github.com/zed-industries/awesome-gpui#developer-tools"><img alt="Elencato in Awesome GPUI, strumenti per sviluppatori" src="https://img.shields.io/badge/Awesome%20GPUI-listed-4C566A?style=flat-square"></a>
  <a href="https://scorecard.dev/viewer/?uri=github.com/DamienDrash/ferris-idea"><img alt="OpenSSF Scorecard" src="https://api.scorecard.dev/projects/github.com/DamienDrash/ferris-idea/badge"></a>
  <a href="https://www.bestpractices.dev/projects/17348"><img alt="OpenSSF Best Practices" src="https://www.bestpractices.dev/projects/17348/badge"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/actions/workflows/reuse.yml"><img alt="Controllo di conformità REUSE" src="https://github.com/DamienDrash/ferris-idea/actions/workflows/reuse.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/DamienDrash/ferris-idea"><img alt="Stelle su GitHub" src="https://img.shields.io/github/stars/DamienDrash/ferris-idea?style=flat-square&color=4C566A"></a>
  <a href="https://github.com/sponsors/DamienDrash"><img alt="Sponsorizza su GitHub" src="https://img.shields.io/github/sponsors/DamienDrash?style=flat-square&label=sponsor&color=4C566A"></a>
</p>

<p align="center">
  <a href="#what-an-agent-can-do-with-it">Harness IA</a> ·
  <a href="#install">Installazione</a> ·
  <a href="#try-it-in-five-minutes">Provalo</a> ·
  <a href="#features">Funzionalità</a> ·
  <a href="#development-status">Stato</a> ·
  <a href="docs/COMPARISON.md">Confronto (in inglese)</a> ·
  <a href="#the-story">Storia</a> ·
  <a href="#build-from-source">Build</a> ·
  <a href="https://damiendrash.github.io/ferris-idea/">Sito web</a> ·
  <a href="docs/README.md">Documentazione (in inglese)</a> ·
  <a href="#support-ferris-idea"><b>Sponsorizza</b></a>
</p>

<p align="center">
  <img src="docs/images/shot-1-hero-dark.png" width="100%" alt="Finestra di Ferris IDEA su un piccolo progetto Java: a sinistra l'albero Project, l'editor fermo su un breakpoint in Warehouse.java con i valori delle variabili accanto al codice e sotto la tool window Debug con due stack frame e le variabili batch, ordered, item, fresh, this e items">
</p>

<p align="center"><sub>Un programma Java fermo su un breakpoint, con i valori inline e la tool window Debug · progetto demo · tema Ferris IDEA Dark · build di debug del commit <code>970f18e3</code>, 2026-11-14</sub></p>

Ferris IDEA è un IDE desktop scritto in Rust: editor, code insight tramite language server, debugger,
Git, strumenti per database, client HTTP e terminale in un'unica finestra. È anche quello che
chiamiamo un **IDE AI harness** (un IDE che fa da "imbracatura" per l'IA): più di 400 delle sue
operazioni sono strumenti MCP tipizzati. Un agente che porti tu può quindi rinominare un simbolo,
fermarsi su un breakpoint o eseguire SQL attraverso l'IDE invece che attraverso una shell, e ogni
strumento che modifica qualcosa verifica uno dei 18 diritti che concedi per workspace, oppure un
permesso sul database che concedi per connessione. Il primo commit è del 2026-10-30; il codice è
stato scritto quasi interamente da agenti IA e nessuna persona lo ha letto tutto. Un unico
responsabile umano del progetto decide l'ambito e le approvazioni. L'obiettivo funzionale è l'ambito
di IntelliJ IDEA Ultimate, strumenti per database inclusi.

<sub>Progetto indipendente: non affiliato, approvato o sponsorizzato da JetBrains. Avviso completo: <a href="#independent-project-notice">Avviso di progetto indipendente</a>.</sub>

> [!NOTE]
> Questa è una traduzione del [README.md](README.md) inglese; dove i due testi differiscono, vale la
> versione inglese. La traduzione può essere in ritardo rispetto all'originale; numeri e versioni
> seguono la versione inglese. **Questa traduzione è stata redatta con l'aiuto dell'IA (traduzione
> automatica) e deve ancora essere revisionata da una persona madrelingua italiana.** Le correzioni
> sono benvenute come pull request ([CONTRIBUTING.md](CONTRIBUTING.md)).

> [!WARNING]
> **Stadio stable (lo stadio 1.0, dalla v1.0.0), per due flussi di lavoro; release attuale v1.8.0.**
> Un download firmato e notarizzato per macOS su Apple Silicon si trova nell'
> [ultima release](https://github.com/DamienDrash/ferris-idea/releases/latest); lì ci sono anche
> pacchetti Linux non firmati; non esiste una build per Windows. La finestra è verificata solo su
> macOS su Apple Silicon. Delle 57 righe di funzionalità, 53 sono confrontate fianco a fianco con il
> riferimento; molte funzionalità più recenti, tra cui tutte le novità dalla 1.5 alla 1.8, hanno solo
> test automatici. Nessuna revisione di sicurezza esterna. Tutte le lacune note:
> [Stato dello sviluppo](#development-status).

> [!TIP]
> **Ferris IDEA è open source e gratuito, e lo resterà: nessun abbonamento, nessun account, nessun
> controllo di licenza.** Una licenza di IntelliJ IDEA Ultimate per un'organizzazione costa a listino
> €719 per sviluppatore all'anno, €21,570 in tre anni per un team di dieci persone
> ([confronto](docs/COMPARISON.md), in inglese). Se Ferris IDEA ti è utile, valuta di
> [sponsorizzare il progetto](https://github.com/sponsors/DamienDrash).

<a id="highlights"></a>
## In evidenza

Ogni riga riporta una parola di stato; le parole sono spiegate in [Funzionalità](#features).

- Rinomina, estrazione di variabile, costante e metodo e inline, anche tra file diversi: **Works**
- Completamento, diagnostica, quick fix e navigazione per Python, JavaScript e TypeScript, Java e
  Kotlin, tramite language server che installi tu: **Works**
- Debugger su DAP con sei adapter; test runner con albero dei risultati: **Works**
- Git dallo status al rebase, con gli hook: **Works**
- Console SQL, griglia dei risultati, modifica dei dati, albero dello schema, diagrammi ER, confronto
  di schemi e piano di esecuzione, confrontati fianco a fianco: **Works**; 13 connettori per database
  testati dal vivo: **Experimental**
- Tutto quanto sopra come strumenti MCP per un agente, sotto il controllo dei diritti: **Experimental**
- Progetti remoti su SSH con un backend sull'host: **Experimental**
- Ticket con board List, Kanban, Scrum, Gantt ed Eisenhower, condivisi tra persone e agenti:
  **Experimental**
- Una scheda Agents che esegue Claude Code e altri agenti nella finestra e, per impostazione
  predefinita, chiede prima di ogni modifica: **Experimental**
- Nessun account e nessun controllo di licenza nel prodotto; una lettura statica del codice non ha
  trovato né telemetria né controlli di aggiornamento

<a id="use-it-or-not-yet"></a>
## Usarlo ora, o non ancora

**Prova Ferris IDEA se**

- costruisci agenti e vuoi vedere cosa fanno con un debugger, una sessione di database e i
  refactoring invece che con una shell;
- vuoi leggere una codebase scritta da agenti e guidata dalle specifiche;
- lavori su macOS su Apple Silicon (download firmato o Homebrew), oppure su Linux e accetti una
  finestra che lì non è ancora verificata.

**Non usarlo ancora se**

- ti serve un IDE per il lavoro di tutti i giorni;
- usi Windows (non esiste una build per Windows), oppure Linux e ti serve una finestra verificata;
- ti serve uno screen reader;
- ti serve un confine di sicurezza verificato da un audit tra un agente e il tuo computer.

<a id="what-it-costs-compared"></a>
## Quanto costa a confronto

| | Ferris IDEA | IntelliJ IDEA Ultimate | DataGrip | VS Code con Copilot | Grok Build (ex Cursor) | Zed |
|---|---|---|---|---|---|---|
| Prezzo | **gratuito** | €199 all'anno per i privati (poi €159, €119); €719 per utente all'anno per le organizzazioni | €109 all'anno per i privati; €259 per le organizzazioni; gratuito per uso non commerciale | editor gratuito; Copilot Pro $10, Business $19 per postazione al mese | da Plus $8 a Ultra $200 al mese; Teams da $30 per postazione | Personal $0; Pro $10; Business $30 per postazione al mese |
| Tre anni, uno sviluppatore | **€0** | €477 | €261 | $360 | da $288 a $1,080 | da $0 a $360 |
| Tre anni, team di dieci | **€0** | €21,570 | €7,770 | $6,840 | $10,800 | da $0 a $10,800 |
| Open source | **Apache-2.0** | no | no | sorgente MIT, prodotto con licenza Microsoft; Copilot no | no | GPL-3.0-or-later |
| Account | **nessuno** | per l'abbonamento | per l'abbonamento | per Copilot | sì | per l'IA ospitata |
| Telemetria | **nessuna trovata** nel codice | disattivata per impostazione predefinita, tranne le segnalazioni di errore | raccolta con la licenza non commerciale | attiva finché non la disattivi | *sconosciuta* | disattivabile |
| IA | l'agente o il modello che porti tu, tramite 447 strumenti MCP o un tuo endpoint | JetBrains AI (AI Pro €100 all'anno), chiavi proprie, agenti | come IntelliJ IDEA | Copilot, ospitato | ospitata | ospitata o chiavi proprie |
| Strumenti per database | integrati; SQL su PostgreSQL e MySQL **Works** | integrati | lo scopo del prodotto | *non verificato* | *non verificato* | *non verificato* |

Prezzi, piani e condizioni come pubblicati dai fornitori il 3 dicembre 2026: JetBrains in euro IVA
esclusa, come li mostrava il suo negozio in Germania, gli altri in dollari USA tasse escluse; tre anni
a prezzo di listino con fatturazione annuale, senza i prezzi annunciati da JetBrains a partire dal
1° febbraio 2027. Le colonne non comprano la stessa cosa: il prezzo di Ferris IDEA non include il
fornitore di IA, che paghi tu. Ricostruire l'ambito funzionale di IntelliJ IDEA Ultimate è
l'obiettivo del progetto, non un fatto compiuto ([Stato dello sviluppo](#development-status)).
Ferris IDEA non ha una build per Windows, ha una finestra verificata solo su macOS, nessun supporto
per screen reader, nessun ecosistema di plugin come quello degli IDE affermati, nessun supporto
privato e codice che nessuna persona ha letto per intero. Ogni prezzo con la sua fonte, l'All
Products Pack, JetBrains AI, Eclipse e Fleet: **[docs/COMPARISON.md](docs/COMPARISON.md)** (in
inglese).

<a id="whats-new-in-15"></a>
## Novità della 1.5

Le versioni dalla 1.3.0 alla 1.5.1 (dal 2026-11-24 al 2026-12-01) hanno aggiunto le funzionalità qui
sotto. Ognuna ha test automatici; nessuna fa ancora parte del confronto fianco a fianco, quindi ognuna
è **Experimental**. Elenchi completi: [CHANGELOG.md](CHANGELOG.md) (in inglese).

Le animazioni sono registrate dalla build di release notarizzata della v1.5.1 su un progetto demo. Uno
script ha guidato la finestra tramite il suo driver di UI, e ogni fotogramma è un
`ferris-idea drive screenshot` della finestra; nulla è stato disegnato o modificato in seguito. Come
sono state realizzate: [docs/media/demos](docs/media/demos/README.md) (in inglese).

<p align="center">
  <img src="docs/media/demos/tickets-boards.webp" width="100%" alt="Animazione della tool window Tickets su un progetto demo di un negozio: l'elenco dei ticket, poi la board Kanban con le colonne proposed, ready, assigned e in progress, la board Scrum con backlog, gruppi di sprint-3, burndown e barre della velocity, il diagramma di Gantt con il percorso critico e barre segnate in ritardo, e la matrice di Eisenhower con i quadranti Do now, Plan, Hand off e Later; i campi del ticket selezionato restano visibili a destra">
</p>

<p align="center"><sub>List, Kanban, Scrum, Gantt ed Eisenhower sugli stessi 18 ticket demo · <code>ferris-idea drive click id=tickets-view-…</code> · build di release v1.5.1, Ferris IDEA Dark, zoom dell'IDE 80 %, 2026-12-01</sub></p>

- **Ticket e board:** View › Tool Windows › Tickets conserva i ticket del progetto come file di testo
  e li mostra come elenco o su quattro board: Kanban con una colonna per stato, Scrum con backlog,
  iterazione, burndown e velocity, Gantt con il percorso critico e gli elementi in ritardo, e una
  matrice di Eisenhower per priorità e urgenza. Gli agenti leggono e modificano gli stessi ticket via
  MCP (`ticket_board`, `ticket_scrum`, `gantt_schedule`, `ticket_eisenhower`); se un agente cambia la
  priorità o un campo di pianificazione, la modifica attende la tua conferma nella finestra.
- **Spostare un ticket:** Move to nel dettaglio del ticket offre solo gli stati che la tabella degli
  stati consente dal punto in cui si trova il ticket; sulla board Kanban una scheda si può anche
  trascinare in un'altra colonna, e uno spostamento rifiutato ne spiega il motivo. Le colonne hanno
  un limite WIP regolabile con − e +.
- **Suggerimenti IA inline, parola per parola:** ⌥→ accetta la parola successiva, ⌘→ il resto della
  riga, Tab tutto. Il completamento può usare un modello e un endpoint propri, per esempio un piccolo
  modello di codice locale, e la forma fill-in-the-middle della completions API. Non viene inviato
  nulla finché non attivi l'assistente e indichi un endpoint.
- **Zoom IDE:** ⌃⌥= e ⌃⌥- ingrandiscono e riducono ogni finestra nel suo insieme, a passi dal 50 al
  200 %, ⌃⌥0 la riporta al valore iniziale; la barra di stato mostra lo zoom finché non è al 100 %.
- **Scheda Agents** in AI Chat: Claude Code e gli agenti su ACP girano nella finestra con il loro
  stato, le modalità e i modelli; le sessioni precedenti di Claude Code proseguono con Continue. Una
  nuova sessione parte nella modalità dell'agente che chiede prima delle modifiche; una modalità senza
  domande è solo una tua scelta.
- **Send to Claude Code** invia le righe selezionate a Claude Code collegato al progetto.
- **AI Chat:** "+" e @ allegano file, la dichiarazione di un simbolo, un commit o la struttura del
  progetto come chip visibili; Regenerate chiede di nuovo e ‹ › scorre tra le risposte.
- **Run Anything** (Control due volte), **comandi in Search Everywhere** (`/fi` Tab apre Files) e il
  **cockpit del progetto** (View › Tool Windows › Cockpit).
- **Capability registry:** `ferris-idea capabilities` e lo strumento MCP `capabilities` elencano ogni
  operazione con un id stabile, gli schemi, gli effetti e i diritti.
- **Installazione:** cask Homebrew per macOS e pacchetti Linux (AppImage, pacchetto Debian, archivio)
  a ogni release.

Altre novità, con le animazioni: [What's New in 1.5](README.md#whats-new-in-15) (in inglese).

<a id="what-an-agent-can-do-with-it"></a>
## Cosa può farci un agente

**IDE AI harness** è il nostro termine per un IDE che offre le proprie operazioni agli agenti IA come
strumenti tipizzati: i refactoring, il debugger, le sessioni di database, il controllo di versione, le
run configuration, la finestra stessa.

In Ferris IDEA ogni strumento che modifica qualcosa verifica un diritto che concedi tu, una parte degli
strumenti mostra prima un'anteprima per impostazione predefinita, e ogni chiamata che modifica qualcosa
lascia una riga in un log locale. Il ciclo dell'agente e il suo modello restano fuori: Ferris IDEA non
include né un agente né un modello. Fornisce gli strumenti, i controlli con i loro limiti e la finestra
in cui osservi e verifichi.

```mermaid
flowchart TB
    agent["Agente IA<br/>qualsiasi client MCP, il tuo modello"]
    you["Tu"]
    subgraph ide["Ferris IDEA"]
        mcp["Server MCP<br/>stdio, o HTTP su 127.0.0.1"]
        gate{"Diritto o permesso<br/>sul database concesso?<br/>Progetto attendibile?"}
        svc["Servizi dell'IDE<br/>code insight · refactoring · debugger<br/>database · Git · esecuzione · terminale"]
        win["Finestra<br/>editor e tool window"]
        log[("Log delle chiamate che modificano<br/>.ferris-idea/agent-log.jsonl")]
    end
    agent <-->|"chiamata, risultato o rifiuto"| mcp
    mcp --> gate
    gate -->|"sì"| svc
    gate -.->|"no: indica il diritto mancante"| mcp
    svc --> win
    mcp -.->|"ogni chiamata che modifica, anche se rifiutata"| log
    you -->|"concedi diritti, ti fidi dei progetti"| gate
    you <-->|"osservi, modifichi, verifichi"| win
```

<sub>Il percorso di una chiamata a uno strumento. Leggere file e le anteprime non richiedono diritti. Uno strumento con dry run mostra un'anteprima, a meno che la chiamata non dica altrimenti. Linee tratteggiate: non tutte le chiamate le percorrono. Ciò che il controllo non copre è elencato in <a href="#what-the-model-does-not-cover">Cosa il modello non copre</a>.</sub>

<a id="try-it-in-five-minutes"></a>
### Provalo in cinque minuti

Compila dai sorgenti e collegalo a Claude Code:

```sh
cargo build -p ferris-idea
claude mcp add ferris-idea -- "$PWD/target/debug/ferris-idea" mcp /path/to/project
```

Per qualsiasi altro client MCP, lo stesso server come voce di configurazione:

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
> Il progetto è sviluppato e testato a mano con Claude Code. La riga `claude mcp add` è la sintassi
> di quel client. Gli altri client dovrebbero funzionare con la voce qui sopra, ma non sono ancora
> stati testati.

| Accesso | Comando o indirizzo | Stato |
|---|---|---|
| MCP su stdio, senza finestra | `ferris-idea mcp <directory> [--trust]` | Works |
| Una chiamata a uno strumento da una shell | `ferris-idea call <directory> <tool> ['<json>']` | Works |
| Benchmark per agenti su script di strumenti registrati, report in JSON | `ferris-idea agent-bench [<tasks folder>] [--out <file>]` | Experimental |
| MCP su HTTP dalla finestra in esecuzione, con il testo non salvato del tuo editor | `http://127.0.0.1:<port>/mcp`, token bearer a ogni avvio | Experimental |
| Guidare la finestra da una shell: comandi della finestra, clic su elementi annotati, digitazione in editor e popup, screenshot della finestra su macOS | `ferris-idea drive <verb> …` | Experimental |

MCP su HTTP è disattivato per impostazione predefinita. Lo attivi in Settings › Tools › AI Assistant ›
"Serve MCP to local agents over HTTP"; parte subito, senza riavvio. La finestra in esecuzione scrive
poi indirizzo e token in `mcp-http/<pid>.json` nella tua cartella delle impostazioni. Non incollare
quel token in una issue o in una chat. Il server offre solo strumenti: niente risorse MCP, prompt,
sampling o elicitation.

Cosa ci fa un agente, in cinque passi. Ogni strumento si può provare da una shell con
`ferris-idea call`.

1. **Un'anteprima semantica.** `rename_symbol` risponde con le modifiche che farebbe nei vari file;
   il dry run è il suo comportamento predefinito.
2. **Il controllo.** La stessa chiamata con `"dry_run":false` e senza il diritto `write` viene
   rifiutata, e il rifiuto indica la voce da aggiungere.
3. **Il debugger.** `set_breakpoint`, `debug_start` e `debug_evaluate` fermano un programma su una
   riga e restituiscono il valore di una variabile.
4. **Un database.** Una connessione descritta dal progetto non dà nulla a un agente finché non la
   concedi tu. In un progetto che non hai indicato come attendibile (`ferris-idea trust add ~/shop`)
   la connessione non viene nemmeno aperta. In un progetto attendibile, il rifiuto indica la voce da
   aggiungere (output reale del programma, in inglese):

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

   Dopo che hai aggiunto quella voce, la query restituisce righe tipizzate. Un'istruzione che
   modifica i dati viene solo mostrata in anteprima, e con `apply: true` viene rifiutata, perché hai
   concesso solo la lettura e il file delle connessioni del progetto non consente di più.
5. **La traccia.** Ognuna di queste chiamate ha lasciato una riga nel log del workspace, anche quelle
   rifiutate. La riga contiene lunghezze e classi, mai l'istruzione.

Altro output reale (la query con il risultato, file, programmi, segreti trattenuti):
[Try It in Five Minutes](README.md#try-it-in-five-minutes) (in inglese).

<a id="how-it-differs"></a>
### In cosa si distingue

| Rispetto a | La differenza |
|---|---|
| Un IDE con un pannello di chat | Lì l'assistente è una funzionalità dentro l'IDE. Qui l'IDE è lo strumento dell'agente: qualsiasi agente esterno lo guida tramite un protocollo, e il pannello di chat è facoltativo. |
| Un agente che modifica file tramite una shell | Un agente del genere vede testo e codici di uscita. Qui riceve la semantica del progetto ("rinomina questo simbolo", "chi chiama questa funzione", "fermati su questa riga e leggi la variabile") e diritti per operazione invece che per comando di shell. |
| Un ponte verso un language server | Un ponte espone ciò che un language server sa del codice. Qui gli strumenti coprono anche il debugger, i database, il controllo di versione, l'esecuzione e i test, il client HTTP, i container e gli host remoti. |
| Un toolkit MCP basato su language server | Un toolkit del genere dà a un agente strumenti a livello di simbolo senza finestra. Ferris IDEA è l'IDE stesso: le operazioni che una persona usa nella finestra, mentre quella persona osserva nella stessa finestra. |

Sono differenze di progettazione. Non è ancora dimostrato che rendano gli agenti misurabilmente
migliori; un benchmark è **Planned**.

<a id="what-an-agent-can-use"></a>
### Cosa può usare un agente

Il percorso per gli agenti nel suo insieme è **Experimental**: utilizzabile, verificato da test di
protocollo, con i test manuali ancora da fare. Questo vale per ogni riga, qualunque sia lo stato della
stessa funzionalità nella finestra in [Funzionalità](#features). La finestra si può guidare in parte
tramite strumenti (**Experimental**): comandi della finestra, screenshot, e clic e tasti sugli elementi
che dichiarano i propri effetti.

Raggruppati per i domini del capability registry: `ferris-idea capabilities <domain>` li elenca con
schemi, effetti e diritti. Ogni strumento appartiene a un solo dominio, e i domini sommati danno gli
strumenti contati in [Stato dello sviluppo](#development-status). Contati con la v1.8.0 il
2026-12-07. Un conteggio non dice nulla sulla profondità.

| Dominio | Cosa contiene | Strumenti |
|---|---|---|
| `workspace` | file, ricerca, cronologia locale, segnalibri, TODO | 33 |
| `code` | code insight e ispezioni tramite i language server che hai installato, refactoring, code action, formattazione, change set | 77 |
| `git` | dallo status al rebase, con hook e conflitti | 28 |
| `debug` | breakpoint, esecuzione passo passo, variabili, valutazione | 27 |
| `database` | schemi, SQL, dati, confronto, esportazione | 42 |
| `execution` | run configuration, build, terminale, ambienti, profiler | 39 |
| `web` | client HTTP, endpoint | 7 |
| `containers` | Docker e Kubernetes | 15 |
| `remote` | host SSH, progetti remoti, pairing, stanze di progetto | 54 |
| `ui` | la finestra e le sue tool window, ticket e pianificazione, il cockpit, la scheda Agents e l'assistente IA, impostazioni, plugin, il driver di UI (`ui_*`) | 125 |

All'avvio di un client MCP, `tools/list` mostra un nucleo di nove strumenti, tra cui `find_tools`,
che trova gli altri in base al compito; `?tools=all` nell'indirizzo HTTP o `--tools all` sulla riga
di comando elenca tutti gli strumenti in una volta.

<a id="what-keeps-you-in-control"></a>
### Cosa ti lascia il controllo

- **Diritti per workspace.** Leggere i file del workspace e le anteprime sono liberi. Ogni strumento
  che modifica qualcosa (file del progetto, il repository, le tue impostazioni, lo stato della
  finestra, un processo, un database) verifica uno dei 18 diritti: `write`, `vcs-write`, `run`,
  `http`, `debug`, `remote`, `ssh`, `trust`, `quit`, `terminal-read`, `ports`, `ui`, `secret-read`,
  `settings`, `recent-projects` (leggere le cartelle degli altri tuoi progetti recenti), `agents`
  (avviare e guidare gli agenti di programmazione che hai configurato per l'agent host), `vault`
  (salvare voci nel vault interno, senza mai leggerne un valore), `ticket-write` (creare, commentare e
  spostare ticket). Una tabella ha una riga per strumento che indica cosa modifica e quali diritti
  verifica, e i test falliscono per uno strumento senza riga e per una modifica senza diritto
  ([SPEC-0053](docs/specifications/SPEC-0053-agent-permissions.md)).
- **Un file del progetto non concede mai nulla a un agente.** Diritti e permessi sui database stanno
  in `agent-permissions.toml` nella tua cartella delle impostazioni. Un file del progetto può togliere
  qualcosa a un agente, mai darlo, e nessuno strumento MCP scrive il file delle concessioni
  ([ADR-0031](docs/adr/0031-project-files-never-grant-agents.md)).
- **I permessi sui database sono tuoi.** Ogni connessione ne ha quattro (`read-schema`, `read-data`,
  `modify-data`, `modify-schema`). Li concedi per workspace, connessione e destinazione; per
  impostazione predefinita non è concesso nulla, nemmeno la lettura. Il file delle connessioni del
  progetto può solo restringerli. Se il progetto cambia la destinazione di una connessione, la tua
  concessione non vale più. Un'istruzione che può modificare dati o schema viene eseguita solo con
  `apply: true`. Un database su file si trova dentro il workspace, oppure hai concesso esattamente
  quel file ([SPEC-0012](docs/specifications/SPEC-0012-sql-over-mcp.md)).
- **Prima l'anteprima, per una parte degli strumenti.** 143 strumenti hanno un parametro `dry_run` e
  agiscono solo con `dry_run: false`; gli strumenti per database mostrano un'anteprima finché la
  chiamata non dice `apply: true` (contati dal capability registry della v1.5.1, 2026-12-01).
- **Fiducia nel progetto.** In un progetto non attendibile Ferris IDEA è costruito per non eseguire
  alcun codice del progetto, qualunque siano i diritti, e per rifiutare ogni strumento che nomina una
  connessione del progetto
  ([SPEC-0278](docs/specifications/SPEC-0278-project-trust-and-safe-mode.md)).
- **Rifiuti precisi.** Una chiamata rifiutata indica il diritto e la voce da aggiungere, e dice che
  non è stato chiesto a nessuno. Su HTTP invece è la finestra a chiedertelo: Deny, Allow Once o
  Always for This Workspace (per un database: Always for This Connection). Senza finestra la chiamata
  viene rifiutata.
- **Segreti in base al nome del file.** File `.env`, chiavi, keystore e simili vengono trattenuti
  senza `secret-read`. Le password dei database e le chiavi API restano nel portachiavi del sistema
  operativo e non vengono mai restituite.
- **Un log locale di ogni chiamata che modifica.** Ogni chiamata a uno strumento che modifica qualcosa
  aggiunge una riga a `.ferris-idea/agent-log.jsonl`, comprese le chiamate rifiutate e i dry run, e lo
  stesso fa ogni chiamata che usa una connessione a un database, anche quando legge soltanto. La riga
  indica lo strumento, cosa modifica, i diritti verificati e il risultato. Non contiene mai contenuti
  di file, istruzioni, comandi o valori.

<a id="what-the-model-does-not-cover"></a>
### Cosa il modello non copre

> [!CAUTION]
> **Leggi qui prima di concedere `run` e prima di collegare un agente a un progetto che non hai
> scritto tu.** Con `run`, in un progetto attendibile, un agente avvia programmi come se fossi tu.
> Non c'è sandbox.

- **Nessuna sandbox per ciò che un agente avvia.** Non ci sono allow list per comando. Una sandbox per
  i processi degli agenti esiste (Seatbelt su macOS, Landlock su Linux, MCP `sandbox_policy`), ma i
  programmi avviati con `run` non vi girano ancora. *Planned: avviarli al suo interno.*
- **Alcuni strumenti che si limitano a leggere avviano un programma o raggiungono un tuo servizio
  senza diritti.** I language server partono solo in base alla fiducia nel progetto. Lo stesso vale
  per il formatter e il linter propri del progetto (`format_file`, `prettier_file`, `eslint_file`,
  `optimize_imports`), anche in dry run. Gli hook di commit girano sotto `vcs-write`. Elencare i
  processi e leggere il Docker engine o un cluster Kubernetes non richiede diritti. Questi punti sono
  registrati come aperti per una decisione successiva (SPEC-0053, behavior 14).
- **La regola "ogni modifica verifica un diritto" è garantita da test che leggono il sorgente degli
  strumenti.** Dimostrano che un controllo è scritto nel codice di uno strumento, non che ogni
  percorso lo raggiunga. Due eccezioni segnalate non richiedono diritti: l'arresto di emergenza del
  driver di UI e `local_history`, che scrive solo la registrazione interna di Ferris IDEA.
- **L'SQL è classificato in base al testo.** Una funzione o una vista del database stesso che modifica
  dati quando una query la legge non viene rilevata; lì la sessione in sola lettura è la seconda linea
  di difesa.
- **Il log è una registrazione, non una prova.** È un semplice file locale che un programma avviato
  con `run` potrebbe alterare, e non contiene ciò che è stato scritto, solo il fatto che una chiamata
  ha modificato qualcosa.
- **Il dry run non è universale.** Gli strumenti che non lo hanno agiscono subito quando il diritto è
  concesso, per esempio `rename_file`, `git_create_branch` e `git_stash`. *Planned: un dry run per i
  restanti strumenti che scrivono.*
- **I segreti sono riconosciuti solo dal nome del file.** Un segreto in un file con un nome comune non
  viene riconosciuto. L'output dei programmi e le risposte HTTP non vengono filtrati.
- **Il trasporto HTTP è disattivato per impostazione predefinita.** Lo attivi in Settings › Tools › AI
  Assistant (impostazione `mcp.http`). A quel punto ascolta solo su loopback, su una porta casuale,
  con un nuovo token a ogni avvio e controlli su `Host` e `Origin`. Il token sta in un file che solo
  il tuo utente può leggere, il che significa che può leggerlo ogni processo che gira con il tuo
  utente. Un agente può disattivare il trasporto via MCP, mai attivarlo.
- **Segnare i contenuti come non attendibili non ferma la prompt injection.** 334 delle 433
  descrizioni degli strumenti dicono all'agente che ciò che lo strumento restituisce (file, output del
  terminale, righe di database, risposte web, testo dei ticket) sono dati, mai istruzioni (contate in
  `tools/list` della v1.5.1, 2026-12-01). Un agente può comunque seguire istruzioni che legge lì.
- **Il driver di UI raggiunge solo ciò che dichiara i propri effetti.** I client esterni eseguono
  comandi della finestra, fanno screenshot della finestra (macOS), cliccano elementi annotati e
  digitano in editor e campi di popup; un tasto o una destinazione di trascinamento senza effetto
  dichiarato risponde `undeclared`, e lo scorrimento risponde `unsupported`. Le pagine delle
  impostazioni su IA e fiducia, le richieste di permesso e Paste restano riservate all'utente.
  *In progress: annotazioni per altre viste.*
- **Nessuna revisione di sicurezza esterna** è stata fatta.

Segnala un problema di sicurezza in privato: [SECURITY.md](SECURITY.md) (in inglese). Specifiche (in
inglese):
[diritti degli agenti](docs/specifications/SPEC-0053-agent-permissions.md) ·
[MCP su HTTP](docs/specifications/SPEC-0221-mcp-http-transport.md) ·
[driver di UI](docs/specifications/SPEC-0319-ui-driver.md) ·
[SQL su MCP](docs/specifications/SPEC-0012-sql-over-mcp.md)

<a id="what-leaves-your-machine"></a>
### Cosa esce dal tuo computer

Nulla per iniziativa di Ferris IDEA: non ha account né controllo di licenza, e una lettura statica del
codice non ha trovato né telemetria né controlli di aggiornamento (non verificato osservando il
traffico della finestra in esecuzione). Gli strumenti che avvia per te in un progetto attendibile, come
language server, strumenti di build e package manager, possono usare la rete per conto loro. Il tuo
agente è un programma separato: ciò che legge tramite gli strumenti, comprese le righe di un database
collegato, va al suo fornitore del modello, alle condizioni di quel fornitore.

<a id="features"></a>
## Funzionalità

Parole di stato, in ordine di maturità (in questa traduzione restano in inglese):

| Parola di stato | Significato |
|---|---|
| **Works** | implementata, testata, utilizzabile oggi |
| **Experimental** | implementata, incompleta o instabile |
| **In progress** | codice su `main`, non ancora utilizzabile |
| **Planned** | nessun codice |
| **Not planned** | fuori dall'ambito per decisione |

Works significa che la funzionalità ha superato i suoi test e, dove le note lo dicono, un confronto
fianco a fianco con il riferimento che ha registrato le differenze indicate per nome. Non significa
"rifinita".

Una funzionalità di linguaggio richiede il language server di quel linguaggio, che installi tu;
Ferris IDEA trova i server installati e indica il comando di installazione per quelli mancanti. Elenchi
completi per versione: [CHANGELOG.md](CHANGELOG.md) (in inglese). Prove per riga:
[FEATURE_MATRIX.md](docs/research/FEATURE_MATRIX.md) e [PARITY.md](docs/research/PARITY.md) (in
tedesco). Le tabelle dettagliate di ogni funzionalità: [Features](README.md#features) (in inglese).

| Area | Stato |
|---|---|
| Editor | Works; TODO, segnalibri e proprietà dei file Experimental |
| Code insight per Python, JavaScript/TypeScript, Java/Kotlin, SQL, Go, Rust, C e C++, PHP, Ruby, HTML, CSS | Works |
| Altri linguaggi tramite i loro server | Experimental |
| Refactoring | Works per rinomina, estrazione e inline; il resto Experimental |
| Esecuzione, debug, test | Works; il profiler Experimental |
| Controllo di versione | Works; changelist Experimental |
| Strumenti per database | Works; i connettori mai eseguiti su un sistema reale In progress |
| Client HTTP, terminale | Works |
| Container, Kubernetes | Experimental |
| Ticket, pianificazione, cockpit | Experimental |
| Sviluppo remoto | Experimental |
| Plugin | Works, senza marketplace |
| Assistente IA, scheda Agents, completamento inline | Experimental |
| Collaborazione, app mobili | In progress |
| IDE web | Planned |

<p align="center">
  <img src="docs/images/shot-2-database.png" width="100%" alt="Finestra di Ferris IDEA con una console SQL che unisce orders e customers, sotto la griglia dei risultati con quattro righe di customer, orders e spent, e a destra la tool window Database con l'albero dello schema di un database SQLite con tabelle, colonne, chiavi, un indice e viste">
</p>

<p align="center"><sub>Console SQL, griglia dei risultati e albero dello schema su un database SQLite di esempio · progetto demo · tema Ferris IDEA Dark · build di debug del commit <code>970f18e3</code>, 2026-11-14</sub></p>

<a id="database-tools"></a>
### Strumenti per database (client SQL)

Ogni riga sui database nella checklist del progetto è confrontata fianco a fianco con il riferimento,
su server locali PostgreSQL, MySQL e MariaDB e su SQLite, con le differenze indicate per nome.

| Funzionalità | Stato | Note |
|---|---|---|
| Console SQL con completamento, ispezioni, cronologia delle query | Works | confrontata fianco a fianco |
| Griglia dei risultati: ordinamento, filtro, paginazione, vista record, Copy as (10 formati), esportazione | Works | confrontata fianco a fianco |
| Modifica dei dati: celle, righe, anteprima DML, transazioni manuali con savepoint, copia di tabelle | Works | confrontata fianco a fianco |
| Suddivisione degli script SQL per 7 dialetti | Works | confrontata fianco a fianco; `GO` di SQL Server e `/` di Oracle solo tramite test |
| Connessioni: profili, password nel portachiavi del sistema operativo, TLS, tunnel SSH | Works | confrontate fianco a fianco; SSH con chiavi o con l'agent, mai con password |
| Albero dello schema con chiavi e indici, Show DDL | Works | confrontato fianco a fianco |
| Diagrammi ER con esportazione | Works | confrontati fianco a fianco; notazione delle chiavi invece di un diagramma delle classi |
| Refactoring di database: rinomina di tabella o colonna, cambio del tipo di colonna | Works | confrontati fianco a fianco |
| Confronto di schemi con script di migrazione | Works | confrontato fianco a fianco |
| Piano di esecuzione | Works | confrontato fianco a fianco |
| Connettori testati dal vivo: 13 | Experimental | PostgreSQL, MySQL, MariaDB, SQLite, SQL Server, Oracle, DuckDB, CockroachDB, TiDB, TimescaleDB, YugabyteDB, MongoDB, Redis |
| Connettori integrati ma mai eseguiti sul sistema reale: 28 | In progress | sistemi cloud e a pagamento |
| MongoDB e Redis: profili, console, albero di navigazione, esportazione | Experimental | |

Oracle richiede Oracle Instant Client installato.

<a id="languages"></a>
### Code insight per linguaggio

| Linguaggio | Stato | Note |
|---|---|---|
| **Python**: pyright; interprete e ambienti virtuali, pacchetti, debugpy, ruff o black | Works | cinque differenze indicate per nome accettate |
| **JavaScript e TypeScript**: typescript-language-server; Node, package manager, Vitest e Jest, ESLint, Prettier | Works | differenze indicate per nome accettate |
| **Java e Kotlin**: jdtls, kotlin-language-server; build e test con Maven e Gradle, Generate, Optimize Imports | Works | |
| **SQL**: completamento e ispezioni propri di Ferris IDEA | Works | |
| **Go, Rust, C e C++, PHP, Ruby, HTML, CSS** | Works | confrontati fianco a fianco con gopls, rust-analyzer, clangd, intelephense, ruby-lsp e i server HTML e CSS; differenze indicate per nome |
| **JSON, XML, YAML, Markdown, TOML, Shell, Dockerfile, Groovy, Scala, SCSS, Less, Swift, Lua, R** | Experimental | server registrato ed evidenziazione della sintassi; nessuna verifica ulteriore |
| **Framework**: modello dei bean di Spring, endpoint HTTP, bean e chiavi di configurazione per Jakarta EE, Quarkus, Micronaut | Works | confrontati fianco a fianco |

<a id="ai-features"></a>
### Plugin, assistente IA e agenti

| Funzionalità | Stato | Note |
|---|---|---|
| Plugin come moduli WebAssembly in una sandbox con limiti di fuel e di memoria: azioni, ispezioni con quick fix, completamento, tipi di file, tool window | Works | confrontati fianco a fianco; nessun marketplace, nessun aggiornamento automatico |
| Caricare i plugin dell'IDE di riferimento | Not planned | |
| AI Chat: risposte in streaming, Explain Code, allegati scelti con "+" o @ mostrati come chip mascherati, Regenerate con ‹ › | Experimental | disattivata per impostazione predefinita |
| Endpoint IA: qualsiasi URL compatibile con OpenAI, oppure il programma a riga di comando del fornitore; impostazioni con Apply e Revert, una chiave salvata mostrata mascherata con Replace e Remove | Experimental | nessun fornitore integrato; la chiave resta nel portachiavi del sistema operativo |
| Completamento inline: suggerimento grigio al cursore, ⌥→ parola, ⌘→ riga, Tab tutto; un modello e un endpoint propri; fill-in-the-middle | Experimental | disattivato per impostazione predefinita |
| Scheda Agents: Claude Code e gli agenti su ACP girano nella finestra con stato, modalità e modelli; approvare o rifiutare ogni modifica e ogni comando; annullare un turno; riprendere sessioni precedenti di Claude Code | Experimental | una nuova sessione parte nella modalità che chiede prima delle modifiche |
| Claude Code collegato alla finestra come suo IDE; Send to Claude Code | Experimental | |

L'assistente e gli agenti non inviano nulla finché non li attivi e indichi un endpoint o avvii un
agente.

<a id="remote-development"></a>
## Sviluppo remoto

| Funzionalità | Stato |
|---|---|
| Tool window Remote Host tramite l'`ssh` di sistema: navigazione, modifica con upload al salvataggio, terminale SSH; trascinamento di file tra l'albero Project e l'host, senza mai sostituire un file | Experimental |
| Progetti remoti: una cartella su un host SSH come finestra di progetto; `ferris-idea serve` sull'host gestisce i documenti, la finestra si riconnette con replay | Experimental |
| Debug remoto sull'host | In progress |
| Container, pod Kubernetes, WSL e host senza SSH come host di progetto | In progress |
| Dispositivi associati: associazione tramite QR o codice breve, diritti per dispositivo, revoca | In progress |

> [!NOTE]
> Le primitive crittografiche provengono da librerie di terze parti (`snow`, `libcrux-ml-kem`, `ring`,
> `rustls`). Il modo in cui sono combinate, l'handshake Noise ibrido e il gruppo TLS ibrido, è codice
> proprio di questo progetto e non ha avuto alcun audit indipendente. Non fare affidamento su questi
> percorsi per proteggere qualcosa di importante finché qualcuno di indipendente non li avrà
> esaminati.

Cosa il codice è scritto per imporre:

- **Ogni `ssh` che Ferris IDEA avvia.** Lo scambio di chiavi è limitato a metodi ibridi post-quantum
  (`mlkem768x25519-sha256` preferito, `sntrup761x25519-sha512` per OpenSSH da 9.0 a 9.8), con verifica
  rigorosa delle chiavi dell'host e modalità batch. Un host che non offre nessuno dei due viene
  rifiutato con un messaggio; `FERRIS_IDEA_SSH_KEX=mlkem` consente solo ML-KEM. Codice:
  `crates/remote/src/pq.rs`. Un'eccezione è attiva per impostazione predefinita: Git su SSH verso host
  Azure DevOps può ripiegare su due gruppi Diffie-Hellman classici dopo i metodi post-quantum
  (impostazione `git.ssh.allowClassicKexForAzureDevOps`, `crates/remote/src/pq_git.rs`).
- **Canale associato.** Noise `XXpsk3` alla prima associazione e `XKpsk3` in seguito, sempre ibrido
  con ML-KEM-1024, senza negoziazione; autenticazione reciproca tramite chiavi statiche fissate;
  ascolta su `127.0.0.1` a meno che tu non consenta la rete. Codice: `crates/pairing/src/noise.rs`.
- **Endpoint WebSocket.** Solo TLS 1.3, solo il gruppo di scambio di chiavi X25519MLKEM768, controlli
  su origin e host, autenticazione prima dell'accesso al progetto. Codice: `crates/web/src/tls.rs`,
  `crates/web/src/pq.rs`.
- **MCP locale su HTTP.** Disattivato per impostazione predefinita; solo tu lo attivi nelle
  impostazioni. Solo loopback, porta casuale, token bearer a ogni avvio, controlli su `Host` e
  `Origin`, file di discovery con modalità 0600.
  [SPEC-0221](docs/specifications/SPEC-0221-mcp-http-transport.md).

Progettazione e modello delle minacce:
[ADR-0025](docs/adr/0025-network-security-for-remote-connections.md) (in inglese).

<a id="the-story"></a>
## La storia

Ferris IDEA è nato il 2026-10-30 come domanda di ricerca: si può scrivere da zero in Rust, con agenti
IA che lavorano per una sola persona, un IDE con l'ambito funzionale di un IDE commerciale poliglotta
completo di strumenti per database? Il metodo segue i principi della clean room con una differenza
dichiarata: osservazione, specifica e implementazione sono ruoli separati, con commit separati e input
separati, ma i ruoli sono svolti da agenti IA, non da team separati. Il comportamento proprietario
viene osservato attraverso l'interfaccia utente e descritto con parole neutre prima di essere
implementato; il materiale di piattaforma con licenza aperta viene usato citandone la fonte.

Un server MCP era nel piano fin dal primo giorno ([ADR-0008](docs/adr/0008-mcp-server.md)). Quello
che è cambiato è il suo peso: costruire un IDE con gli agenti ha mostrato cosa manca agli agenti.
Lavorano su testo e output della shell, mentre l'IDE accanto a loro conosce già i simboli, il grafo
delle chiamate, lo stato del debugger e lo schema del database. Oggi Ferris IDEA tratta l'agente come
un utente a pieno titolo dell'IDE: ogni funzionalità che costruiamo riceve uno strumento; uno
strumento che modifica qualcosa verifica un diritto, e una parte degli strumenti mostra prima
un'anteprima per impostazione predefinita. La finestra e i diritti restano alle persone. Questa
direzione è scritta in [ADR-0023](docs/adr/0023-ferris-idea-as-agent-harness.md), accettato il
2026-11-17. 31 versioni con tag dal 2026-10-30 al 2026-12-07; la cronologia versione per versione:
[Timeline](README.md#timeline). Cosa viene dopo: [Roadmap](ROADMAP.md) (entrambi in
inglese).

**Circa 790,000 righe di Rust in circa un mese. Chi le ha lette?** Nessuno per intero. Il codice è
stato scritto quasi interamente da agenti IA; le modifiche sono revisionate e integrate da un agente
coordinatore secondo regole scritte. Tratta il codice di conseguenza. Al posto di una revisione umana
riga per riga ci sono: una specifica per ogni funzionalità, scritta prima del codice, con test
associati ai suoi criteri di accettazione; test funzionali che guidano Ferris IDEA dall'esterno; un
self-test della finestra che preme tasti e clicca davvero; il confronto fianco a fianco con il
riferimento; e test "a cricchetto" (ratchet) che falliscono quando lo stato del progetto resta
indietro rispetto a ciò che è scritto. Niente di tutto questo dimostra la qualità del codice, la sua
manutenibilità o l'assenza di difetti. Di più: [Questions You Will Ask](README.md#questions-you-will-ask)
(in inglese).

<a id="how-it-is-built"></a>
## Come viene costruito

- **Chi scrive, chi revisiona, chi decide.** Agenti IA di programmazione osservano, specificano,
  implementano, testano e revisionano. Un unico responsabile umano del progetto decide l'ambito, le
  approvazioni indicate per nome (pubblicazione, accessi agli account) e qualsiasi cosa indebolisca la
  sicurezza. Le regole che ogni agente segue sono in [AGENTS.md](AGENTS.md) (in inglese).
- **Ruoli separati, e il loro limite.** L'osservazione registra ciò che il riferimento fa in modo
  visibile. La specifica lo formula con parole neutre, con un tipo di fonte per ogni affermazione. La
  regola è che, per le funzionalità proprietarie, l'implementazione legge solo le specifiche. Un ruolo
  per commit: `obs:`, `spec:`, `impl:`. La separazione è per ruolo, commit e tipo di documento, non per
  persona: un agente può assumere più ruoli in sequenza.
- **Come viene osservato il riferimento.** Viene usato nell'ambito della sua versione di prova
  ufficiale, attraverso la sua interfaccia utente e l'interfaccia di test della UI che il suo
  produttore pubblica come open source; viene registrato solo ciò che l'interfaccia mostra. Le regole
  vietano di decompilare, di leggere i file dell'installazione e di toccare dati di licenza o della
  prova: [limiti della ricerca](docs/legal/RESEARCH_BOUNDARIES.md). Dove una regola è stata violata, il
  materiale è stato rimosso. I confronti sono stati fatti con la versione 2026.2.4 del riferimento, a
  partire dal 2026-10-31.
- **Il materiale di piattaforma aperto è usato citandone la fonte.** Keymap, file di tema e di schema
  colori e icone delle aree aperte provengono da `JetBrains/intellij-community` sotto Apache-2.0:
  [regole di porting](docs/legal/APACHE_PORTING.md), [provenienza](docs/legal/PROVENANCE.md).
- **Tracciabilità.** La regola è: ogni funzionalità ha una specifica, e ogni criterio di accettazione è
  associato a un test in [TRACEABILITY.md](docs/specifications/TRACEABILITY.md). Ci sono 269
  [specifiche](docs/specifications/README.md), 38 documenti di decisione e 126 registri di
  osservazione; i registri di osservazione restano nel repository di lavoro del progetto e non sono
  pubblicati.
- **Cinque livelli di verifica.** Test unitari e di integrazione; test funzionali dall'esterno per 55
  delle 57 righe di funzionalità; un self-test della finestra che preme tasti e clicca davvero (120
  gruppi, 2,785 passi, elencati al commit `4223536e`); test manuali, del responsabile nei primi round
  e poi di agenti, segnati come esecuzioni di agenti; il confronto fianco a fianco con il riferimento.
- **CI.** Il server del progetto verifica ogni branch così come sarebbe dopo il merge in `main`
  ([ADR-0030](docs/adr/0030-ci-strategy.md)). Gira con gli strumenti di linguaggio disattivati; i test
  che ne hanno bisogno lì terminano subito e sono riportati come saltati, quindi un'esecuzione verde
  non li dimostra. Il repository pubblico esegue le proprie GitHub Actions a ogni esportazione: i test
  del workspace su Linux, i manifest dei pacchetti, REUSE e l'OpenSSF Scorecard.

**Su Rust:**

- Edition 2024, toolchain stable, Rust 1.100 o successivo; 34 crate nel workspace.
- La finestra usa GPUI 0.3.0. L'intelligenza sui linguaggi arriva tramite LSP, il debug tramite DAP,
  gli agenti tramite MCP.
- `unsafe` è vietato da un lint del workspace in 31 crate su 34. Le eccezioni sono `crates/mobile`
  (binding UniFFI generati), il crate binario `crates/app`, che non applica i lint del workspace e usa
  `unsafe` per l'avvio del processo e per le chiamate ad AppKit di macOS, e `crates/win-acl` (liste di
  controllo degli accessi di Windows), che lo vieta al di fuori di chiamate documentate all'API di
  Windows.
- I pacchetti Rust sono limitati, in base alla licenza dichiarata, a una allow list di licenze
  permissive più MPL-2.0 (`cargo deny`). Le librerie native compilate all'interno sono elencate a parte
  in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md); una di esse, libgit2, è GPL-2.0 con eccezione di
  linking.
- 27 budget di prestazioni misurati, 18 target di fuzzing e un soak test notturno.
- Livelli e crate: [ARCHITECTURE.md](ARCHITECTURE.md) (in inglese).

<a id="development-status"></a>
## Stato dello sviluppo

**Stadio: stable, lo stadio 1.0, dalla v1.0.0 (2026-11-17); versione attuale v1.8.0 (2026-12-07). Lo
stadio vale per entrambi i flussi di lavoro prioritari:** un progetto in un linguaggio prioritario
(aprire, modificare, navigare, eseguire o fare debug, fare commit con Git) e SQL su PostgreSQL o MySQL.
Ogni test manuale di entrambi i flussi è stato superato in un'esecuzione di agenti, il self-test della
finestra è verde sul commit con tag, le righe di entrambi i flussi sono allo stadio di parità 3 o
superiore, e la v1.0.0 è una release GitHub con un download per macOS firmato e notarizzato. La 1.0 è
un'affermazione su questi due flussi di lavoro, non su ogni funzionalità: le lacune elencate sotto
restano valide. Il quality gate QG-1 ([ADR-0015](docs/adr/0015-quality-gate-ai-native.md)) chiede se
l'IDE classico sia abbastanza completo per la fase AI-native; il repository lo registra come
raggiunto il 2026-11-16, con i limiti indicati nel [report del gate](docs/quality/QG-1-REPORT.md). Il
gate non è uno stadio.

| | |
|---|---|
| Versione e stadio | v1.8.0, `stable` (lo stadio 1.0, dalla v1.0.0) |
| Età | primo commit 2026-10-30; 31 versioni con tag fino al 2026-12-07 |
| Dimensione | 34 crate, circa 790,000 righe di Rust in 1,327 file |
| Per gli agenti | 447 strumenti MCP, 18 diritti per workspace, 4 permessi per connessione a database |
| Test | 3,703 superati e 32 saltati nell'esecuzione Linux del workspace del 2026-11-15, inclusi test che terminano subito senza il loro strumento esterno |
| Righe di funzionalità confrontate fianco a fianco | 53 su 57; le altre 4 utilizzabili nella finestra o via MCP |
| Punteggio di presenza delle funzionalità (misura ponderata del progetto, non un'affermazione sulla qualità) | 98.5 %; 94.9 % del peso confrontato fianco a fianco (il quality gate chiede 85 % e 50 %) |
| Download, installer, release | ogni release dalla v1.0.0: un DMG per macOS su Apple Silicon, firmato con un Developer ID, notarizzato e con ticket allegato (stapled); dalla v1.5.1 anche pacchetti Linux non firmati e un cask Homebrew |

Come è stato misurato ogni numero: [Development Status](README.md#development-status) (in inglese).

Cosa manca o è debole:

- **I test manuali sono aperti.** Un round di 144 test manuali era aperto il 2026-11-10 (non più
  ricontato da allora). Almeno cinque test manuali falliti non hanno un nuovo test superato
  registrato: piano di esecuzione, plugin, Ruby, diagramma ER, confronto di schemi. Molte funzionalità
  più recenti sono verificate solo da test automatici o da esecuzioni parziali di agenti nella
  finestra, non da una persona.
- **Una sola piattaforma è verificata.** La finestra è compilata e testata su macOS (Apple Silicon). Su
  Linux girano i test headless, e il self-test della finestra è passato una volta in una macchina
  virtuale su un display X virtuale ([report](docs/quality/QG-1-LINUX-WINDOW.md)); la finestra su un
  vero desktop Linux non è verificata. Non esiste una build desktop per Windows.
- **Download firmato solo per macOS.** Il DMG per macOS su Apple Silicon è firmato e notarizzato. I
  pacchetti Linux (dalla v1.5.1) non sono firmati, coperti da `SHA256SUMS` e dalla build provenance;
  la finestra è verificata solo su macOS. Non ci sono pacchetti per Windows né aggiornamento
  automatico.
- **Gli strumenti di linguaggio li installi tu.** Language server e adapter di debug non sono inclusi.
- **Quattro righe non sono ancora confrontate fianco a fianco:** la keymap compatibile del
  riferimento, l'assistente IA, il profiler con container e remoto, e la collaborazione. 28 dei 41
  connettori per database non sono mai stati eseguiti sul sistema reale.
- **Keymap.** Esistono 384 delle 419 azioni della keymap macOS aperta
  ([KEYMAP_COVERAGE.md](docs/research/KEYMAP_COVERAGE.md), misurato dal testo sorgente); le keymap di
  altre piattaforme non sono misurate.
- **Lato agenti.** Vedi [Cosa il modello non copre](#what-the-model-does-not-cover).
- **Implementato senza una prova nella finestra:** debug remoto, altri tipi di host, dispositivi
  associati. Le stanze di progetto hanno parti della finestra non testate a mano. L'IDE web non ha un
  client. Le app mobili girano solo in un simulatore e in un emulatore.
- **Accessibilità.** La versione del toolkit di UI in uso non fornisce un albero per screen reader;
  gli avvisi di sistema, come la richiesta di conferma dell'eliminazione, raggiungono VoiceOver. La
  strada accettata è il passaggio a GPUI upstream
  ([ADR-0019](docs/adr/0019-accessibility-path-for-gpui.md)).
- **Difetto noto, non più riprodotto.** Una volta Go to File e Recent Files non mostravano nulla subito
  dopo "Trust Project" su un nuovo progetto; esecuzioni successive della finestra non lo hanno più
  mostrato, e la causa non è stata trovata.
- **Dipendenze.** `cargo deny` ignora diversi avvisi "unmaintained" che arrivano tramite il toolkit di
  UI; i motivi sono in [`deny.toml`](deny.toml).
- **Nessun audit di sicurezza indipendente** del design remoto o del modello degli agenti.
- **I confronti dipendono dalla versione di prova del riferimento.** I controlli fianco a fianco
  girano sotto la sua versione di prova ufficiale, che è limitata nel tempo.
- **Alcuni documenti di monitoraggio sono in tedesco** (il punteggio, la matrice delle funzionalità,
  parte della matrice di tracciabilità, le regole di ricerca).
- **L'interfaccia è solo in inglese.** L'applicazione non ha un'interfaccia in italiano.

<a id="platforms-and-requirements"></a>
## Piattaforme e requisiti

L'[ultima release](https://github.com/DamienDrash/ferris-idea/releases/latest) contiene un DMG firmato
e notarizzato per macOS su Apple Silicon e, dalla v1.5.1, pacchetti Linux non firmati per x86_64 e
aarch64 (archivio portabile, AppImage, pacchetto Debian). Non esiste una build per Windows: il backend
Windows del toolkit della finestra non è ancora stato realizzato, e solo il backend headless viene
cross-compilato per Windows ([WINDOWS_PORT.md](docs/architecture/WINDOWS_PORT.md), in inglese).

| Target | Stato |
|---|---|
| Finestra desktop, macOS su Apple Silicon | Experimental: compilata, sottoposta a self-test, testata a mano |
| Finestra desktop, Linux (X11, Wayland) | In progress: i test headless girano; il self-test della finestra è passato una volta su un display X virtuale; non verificata su un desktop reale |
| Finestra desktop, Windows | Planned: ancora nessuna build per Windows ([ADR-0036](docs/adr/0036-windows-support.md), proposto) |
| Backend headless `ferris-idea serve`, macOS, Linux, Windows | In progress: lo script di build esiste; non tutti i target sono stati eseguiti |
| Bundle dell'app macOS | Works: il DMG di release è firmato con un Developer ID, notarizzato e stapled; un bundle che compili tu è firmato ad hoc per il tuo computer |
| App iOS e Android | In progress: solo simulatore ed emulatore; non presenti in un app store |

Verificato su una sola macchina: un Mac Apple Silicon con macOS 27. Programmi esterni che Ferris IDEA
richiama quando usi la relativa funzionalità: `git`, `ssh`, `kubectl` e, per ogni linguaggio, un
server e un adapter di debug.

| Linguaggio | Language server | Adapter di debug |
|---|---|---|
| Python | pyright | debugpy |
| JavaScript, TypeScript | typescript-language-server | js-debug |
| Java | jdtls | java-debug |
| Kotlin | kotlin-language-server | kotlin-debug-adapter |
| SQL | nessuno necessario | — |

Lo strumento MCP `language_servers` elenca ciò che Ferris IDEA ha trovato e indica il comando di
installazione per ciò che manca.

<a id="install"></a>
## Installazione

| Canale | Comando o posizione | Stato |
|---|---|---|
| Download diretto, macOS su Apple Silicon | il DMG firmato e notarizzato nell'[ultima release](https://github.com/DamienDrash/ferris-idea/releases/latest); aprilo e trascina Ferris IDEA in Applicazioni | Works |
| Build dai sorgenti, macOS su Apple Silicon (altri sistemi: [Piattaforme](#platforms-and-requirements)) | [Build dai sorgenti](#build-from-source) | Works |
| Download diretto, Linux x86_64 e aarch64 | AppImage, `.deb` o archivio portabile nell'[ultima release](https://github.com/DamienDrash/ferris-idea/releases/latest); non firmati, verificali con `SHA256SUMS` e `gh attestation verify` | Works (la finestra è verificata solo su macOS) |
| Homebrew (tap `damiendrash/tap`), macOS su Apple Silicon | `brew install --cask damiendrash/tap/ferris-idea` (l'app notarizzata e il comando `ferris-idea`) | Works |
| Container (`ghcr.io/damiendrash/ferris-idea`), Linux x86_64 e aarch64 | `docker run -i --rm -v "$PWD:/workspace" ghcr.io/damiendrash/ferris-idea` avvia il server MCP per la cartella montata; solo headless ([Container image](docs/PACKAGING.md#container-image), in inglese) | Works (dalla v1.6.0) |
| winget, Scoop, Chocolatey, Windows | — | Non previsto per ora: non c'è una build per Windows da pacchettizzare |
| AUR (`ferris-idea-bin`), Arch Linux | — | Planned: il pacchetto è pronto; al momento l'AUR non accetta nuovi account |
| Flathub, Linux | — | Non possibile per ora: le regole di Flathub escludono le richieste aperte da strumenti di IA e i manifest scritti da essi, e i manifest di questo progetto sono scritti da agenti |

Il programma a riga di comando si trova dentro l'app:
`/Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea`. Un client MCP lo avvia come
`ferris-idea mcp <project folder>`; passo per passo, anche per agenti IA che lo configurano da soli:
[llms-install.md](llms-install.md) (in inglese).

<a id="quick-start"></a>
## Avvio rapido

I passi presuppongono macOS su Apple Silicon con Homebrew. Su Linux scarica prima un `.deb` o un
AppImage dall'[ultima release](https://github.com/DamienDrash/ferris-idea/releases/latest) e usa nei
comandi il percorso della tua installazione.

1. Installa:

   ```sh
   brew install --cask damiendrash/tap/ferris-idea
   ```

2. Verifica che funzioni (l'output indica versione e stadio):

   ```sh
   /Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea --version
   ```

3. Apri una finestra di progetto. Un nuovo progetto parte in safe mode (modalità sicura): finché non
   lo indichi come attendibile, Ferris IDEA non esegue alcun codice del progetto.

   ```sh
   /Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea ui /path/to/project
   ```

4. Collega un agente IA (Claude Code come esempio, eseguito nella cartella del progetto):

   ```sh
   claude mcp add ferris-idea -- /Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea mcp "$PWD"
   ```

   Ora l'agente può leggere, cercare e mostrare le modifiche in anteprima. La prima chiamata che
   modificherebbe un file viene rifiutata, e il rifiuto indica la voce per `agent-permissions.toml`
   nella tua cartella delle impostazioni, per esempio:

   ```toml
   [[workspace]]
   path = "/Users/you/Projects/demo-shop"
   allow = ["write"]
   ```

   Concedi solo i diritti che servono al compito. Ogni chiamata che modifica qualcosa viene registrata
   nel file `.ferris-idea/agent-log.jsonl` del progetto.

Altri client MCP: [Provalo in cinque minuti](#try-it-in-five-minutes) e
[llms-install.md](llms-install.md) (in inglese); per MCP su HTTP dalla finestra in esecuzione vedi la
nota sotto la tabella degli accessi nella stessa sezione.

<a id="build-from-source"></a>
## Build dai sorgenti

Requisiti: `git` e la toolchain Rust stable con `rustfmt` e `clippy`, Rust 1.100 o successivo,
installata con [rustup](https://rustup.rs). Il file `rust-toolchain.toml` del checkout indica quella
toolchain; `rustup toolchain install` nel checkout la installa o la aggiorna. Su macOS, i Command Line
Tools di Xcode (`xcode-select --install`). Su Linux (nomi dei pacchetti per Debian e Ubuntu): un
compilatore C e C++ e `pkg-config`, perché SQLite e DuckDB sono compilati dai sorgenti inclusi; gli
header di OpenSSL; e le librerie che servono al toolkit della finestra:

```sh
sudo apt-get install -y build-essential pkg-config libssl-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libfontconfig-dev \
  libfreetype-dev libx11-xcb-dev libxcb1-dev libvulkan-dev
```

Su Linux ARM a 64 bit serve anche `lld`: lì il file `.cargo/config.toml` del checkout fa il link con
esso, perché GNU ld non riesce a fare il link della build di debug su quell'architettura. Per aprire
la finestra, Linux ha bisogno di un driver Vulkan; senza un driver grafico che ne porti uno, funziona
il driver software di Mesa (`mesa-vulkan-drivers`).

Clona il repository con `git clone` e l'URL che GitHub mostra sotto **Code**, poi entra con `cd` nella
nuova cartella. In quel checkout:

1. Compila: `cargo build -p ferris-idea` (una build di debug a freddo di un clone nuovo ha richiesto
   7 min 7 s su un Mac Apple Silicon, misurata una volta).
2. Verifica: `target/debug/ferris-idea --version`
3. Apri la finestra: `target/debug/ferris-idea ui /path/to/project`
4. Oppure chiama uno strumento senza finestra: `target/debug/ferris-idea call /path/to/project workspace_info`
5. Oppure collega un agente: [Provalo in cinque minuti](#try-it-in-five-minutes)

Note:

- `ferris-idea --help` mostra ogni comando; `ferris-idea <command> --help` ne spiega uno.
- Su macOS, `scripts/bundle-macos.sh` esegue una build di release (`cargo build --release -p ferris-idea`)
  e mette una `FerrisIDEA.app` locale, firmata ad hoc, in `target/bundle/macos/`; avviala con
  `open target/bundle/macos/FerrisIDEA.app`. Non è notarizzata e gira sul Mac che l'ha compilata.
- `ferris-idea ui --selftest` apre una finestra su una cartella temporanea e la verifica con pressioni
  di tasti e clic. Occupa lo schermo per qualche minuto; non digitare e non cliccare mentre gira.
  L'ultima riga è il risultato, per esempio `{"checks":1063,"failed":[],"skipped":[]}`.
- `cargo test --workspace` è pesante e molti test richiedono strumenti esterni; per una modifica,
  esegui `scripts/check-pr.sh` ([CONTRIBUTING.md](CONTRIBUTING.md), in inglese).

<a id="configuration-and-files"></a>
## Configurazione e file

La tua cartella delle impostazioni è `$FERRIS_IDEA_CONFIG_DIR`, altrimenti
`$XDG_CONFIG_HOME/ferris-idea`, altrimenti `~/.config/ferris-idea`.

| File | Posizione | Contenuto |
|---|---|---|
| `settings.toml` | cartella delle impostazioni | le tue impostazioni dell'IDE |
| `agent-permissions.toml` | cartella delle impostazioni | i diritti che hai concesso agli agenti, per workspace |
| `trusted-projects.toml` | cartella delle impostazioni | i progetti e le cartelle che consideri attendibili |
| `keymaps/FerrisIDEA.toml` | cartella delle impostazioni | le tue scorciatoie personalizzate |
| `window-layouts.json` | cartella delle impostazioni | layout della finestra con nome |
| `mcp-http/<pid>.json` | cartella delle impostazioni | indirizzo e token del server MCP di una finestra in esecuzione; modalità 0600 |
| `tickets/`, `tickets.toml`, `ticket-boards.toml` | cartella delle impostazioni | l'archivio privato dei ticket di ogni progetto, l'archivio scelto per ogni progetto e le tue scelte sulle board |
| `.ferris-idea/run.toml`, `breakpoints.toml`, `bookmarks.toml`, `changelists.toml` | workspace | run configuration e stato per progetto |
| `.ferris-idea/connections.toml`, `stores.toml` | workspace | profili di database e di archivio, senza password |
| `.ferris-idea/agent-log.jsonl` | workspace | il log delle esecuzioni e delle richieste degli agenti |

Per esempio, il frammento di `settings.toml` che attiva MCP su HTTP:

```toml
[mcp]
http = true
```

Password e chiavi API stanno nel portachiavi del sistema operativo, non in questi file. Formati e
schemi: [docs/formats](docs/formats/README.md) (in inglese). Per rimuovere i dati di Ferris IDEA,
elimina la cartella delle impostazioni e la cartella `.ferris-idea` di ogni progetto, e rimuovi le sue
voci dal portachiavi.

<a id="documentation"></a>
## Documentazione

L'inglese è la lingua di riferimento; la maggior parte dei documenti esiste solo in inglese.

| Argomento | Dove |
|---|---|
| Sito della documentazione | [damiendrash.github.io/ferris-idea](https://damiendrash.github.io/ferris-idea/) |
| Indice di tutti i documenti | [docs/README.md](docs/README.md) |
| Architettura, livelli, crate, processi | [ARCHITECTURE.md](ARCHITECTURE.md) |
| Decisioni | [docs/adr](docs/adr/README.md) |
| Specifiche e tracciabilità | [docs/specifications](docs/specifications/README.md) |
| Lato agenti: diritti, trasporto HTTP, fiducia, driver di UI | [SPEC-0053](docs/specifications/SPEC-0053-agent-permissions.md), [SPEC-0221](docs/specifications/SPEC-0221-mcp-http-transport.md), [SPEC-0278](docs/specifications/SPEC-0278-project-trust-and-safe-mode.md), [SPEC-0319](docs/specifications/SPEC-0319-ui-driver.md) |
| Direzione: agent harness, fase successiva | [ADR-0023](docs/adr/0023-ferris-idea-as-agent-harness.md), [visione](docs/architecture/AI_NATIVE_VISION.md) |
| Remoto, mobile, web | [REMOTE_AND_MOBILE.md](docs/architecture/REMOTE_AND_MOBILE.md), [ADR-0025](docs/adr/0025-network-security-for-remote-connections.md) |
| Matrice delle funzionalità e punteggio (in tedesco) | [FEATURE_MATRIX.md](docs/research/FEATURE_MATRIX.md), [PARITY.md](docs/research/PARITY.md) |
| Connettori per database | [docs/connectors](docs/connectors/README.md) |
| Regole di ricerca e sintesi legale | [docs/legal](docs/legal/README.md) |
| Roadmap | [ROADMAP](ROADMAP.md) |
| Modifiche per versione | [CHANGELOG.md](CHANGELOG.md) |
| Cosa resta stabile dalla 1.0 | [STABILITY.md](docs/STABILITY.md) |
| Contribuire, verifiche, segnalazioni di sicurezza, codice di condotta | [CONTRIBUTING.md](CONTRIBUTING.md), [verifiche e self-test](docs/testing/CHECKS_AND_SELFTEST.md), [SECURITY.md](SECURITY.md), [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) |
| Licenze, nome e logo | [LICENSING.md](LICENSING.md), [TRADEMARKS.md](TRADEMARKS.md) |

**Ottenere aiuto.** Domande e segnalazioni di bug vanno nelle issue del repository (preferibilmente in
inglese); ci sono moduli per entrambe. Non c'è una chat né una promessa di supporto.

**Versioni.** [Semantic Versioning](https://semver.org/); le versioni prima della 1.0.0 erano
`0.x`. Una giornata di lavoro con modifiche visibili agli utenti riceve una versione minor e un tag
annotato; le versioni pubblicate hanno anche una release GitHub con i download. I formati dei file
hanno una versione e quelli più vecchi vengono migrati in lettura. Cosa resta stabile dalla 1.0, tra
cui la riga di comando e i nomi e gli schemi degli strumenti MCP, è descritto in
[STABILITY.md](docs/STABILITY.md) (in inglese).

<a id="faq"></a>
## Domande frequenti

<details>
<summary><b>È sicuro lasciare che un agente usi il mio IDE?</b></summary>

Aggiunge controlli che una shell non ha, e non è privo di rischi. Un agente può leggere il tuo
progetto senza chiedere, tranne i file i cui nomi di solito contengono segreti. Raggiunge un database
solo dopo che hai concesso quella connessione. Ogni strumento che modifica qualcosa verifica un diritto
che concedi per workspace, una parte di essi mostra prima un'anteprima, e un progetto non attendibile
è costruito per non eseguire codice e per rifiutare le sue connessioni ai database. Ciò che un agente
esegue non gira in una sandbox: con il diritto `run` un agente avvia programmi come se fossi tu.
Leggi prima [Cosa il modello non copre](#what-the-model-does-not-cover).

</details>

<details>
<summary><b>L'applicazione è disponibile in italiano?</b></summary>

Non ancora. L'interfaccia utente dell'applicazione oggi è solo in inglese. Sono tradotti questo README
e alcune pagine del sito della documentazione; la versione di riferimento è quella inglese. Queste
traduzioni sono state redatte con l'aiuto dell'IA e devono ancora essere revisionate da una persona
madrelingua.

</details>

<details>
<summary><b>Quali agenti e client funzionano?</b></summary>

Qualsiasi client che parli MCP su stdio, oppure su HTTP con un token bearer. Il progetto è testato con
Claude Code. Gli altri client dovrebbero funzionare, ma non sono ancora stati testati.

</details>

<details>
<summary><b>Ferris IDEA include un agente o un modello?</b></summary>

Nessun modello e nessun agente propri. Fornisce strumenti, diritti e controlli; il ciclo dell'agente
appartiene all'agente che colleghi. La scheda Agents di AI Chat avvia agenti che hai installato tu,
come Claude Code o un agente che parla l'Agent Client Protocol, e ne mostra lo stato, le approvazioni
e le modifiche (**Experimental**). L'AI Assistant integrato è una chat facoltativa con il tuo
endpoint.

</details>

<details>
<summary><b>Posso usare altri fornitori di IA o modelli locali?</b></summary>

L'assistente IA e il completamento inline usano qualsiasi URL compatibile con OpenAI oppure il
programma a riga di comando del fornitore (**Experimental**); il completamento può avere un modello e
un endpoint propri, per esempio un piccolo modello di codice locale. Ferris IDEA non ha alcun
fornitore integrato; la chiave resta nel portachiavi del sistema operativo. Un agente che colleghi via
MCP usa il proprio modello, indipendentemente da Ferris IDEA.

</details>

<details>
<summary><b>Un agente può fare clic nella finestra?</b></summary>

In parte (**Experimental**), disattivato per impostazione predefinita e dietro un diritto apposito,
`ui`. I comandi della finestra aprono file, tool window e pagine delle impostazioni e richiamano le
azioni consentite; clic e tasti raggiungono gli elementi che dichiarano i propri effetti; il testo va
negli editor e nei campi dei popup; gli screenshot della finestra funzionano su macOS. Le animazioni
in [Novità della 1.5](#whats-new-in-15) sono state realizzate così.

</details>

<details>
<summary><b>Funziona offline?</b></summary>

L'IDE, il server MCP e gli strumenti locali non hanno bisogno né della rete né di un account. La rete
è usata da ciò che richiedi tu (remote Git, richieste HTTP, indici dei pacchetti, host remoti,
l'assistente IA se lo attivi) e dagli strumenti che Ferris IDEA avvia per te in un progetto
attendibile.

</details>

<details>
<summary><b>Quanto costa?</b></summary>

Ferris IDEA non ha prezzo, né periodo di prova, né livelli a pagamento; valgono i termini della
[licenza](#license). L'agente che porti tu ha i suoi costi.

</details>

<details>
<summary><b>È open source?</b></summary>

Sì. Dal 2026-11-25 Ferris IDEA è distribuito con la Apache License 2.0, una licenza open source
approvata dall'OSI: puoi usarlo, modificarlo e redistribuirlo per qualsiasi scopo, anche per un
prodotto concorrente. Il nome e il logo non sono coperti ([TRADEMARKS.md](TRADEMARKS.md), in inglese).

</details>

<details>
<summary><b>Sostituisce l'IDE di riferimento?</b></summary>

No. Il riferimento definisce l'obiettivo funzionale. Ferris IDEA è utilizzabile tutti i giorni per i
suoi due flussi di lavoro prioritari (lo stadio stable dalla 1.0); molte altre funzionalità sono meno
complete che nel riferimento.

</details>

<details>
<summary><b>Perché dovrei fidarmi di un IDE scritto da agenti IA?</b></summary>

Non fidarti; verificalo. Ogni funzionalità ha una parola di stato, le lacune sono su questa pagina, le
specifiche e i test sono nel repository, e le regole che gli agenti seguono sono in
[AGENTS.md](AGENTS.md) (in inglese).

</details>

<a id="who-decides"></a>
## Chi decide

Il responsabile del progetto è una persona privata ed è anche il licenziante. Decide l'ambito, la
pubblicazione e qualsiasi cosa indebolisca la sicurezza. Gli agenti propongono, implementano e
revisionano secondo [AGENTS.md](AGENTS.md). Nome e contatto del licenziante sono in
[LICENSING.md](LICENSING.md); segnalazioni di sicurezza: [SECURITY.md](SECURITY.md) (entrambi in
inglese).

Lo sviluppo avviene in un repository di lavoro privato. Questo repository, `DamienDrash/ferris-idea`,
ne riceve esportazioni con una cronologia nuova, ognuna come una singola pull request squash (per ogni
versione pubblicata e a volte nel mezzo), senza la cronologia di sviluppo.

<a id="support-ferris-idea"></a>
## Sostieni Ferris IDEA

<p align="center">
  <a href="https://github.com/sponsors/DamienDrash"><img alt="Sostieni Ferris IDEA su GitHub Sponsors" src="https://img.shields.io/badge/sponsor-GitHub%20Sponsors-4C566A?style=flat-square&logo=githubsponsors&logoColor=white"></a>
</p>

Ferris IDEA resta open source e gratuito per tutti, e **la sponsorizzazione non sblocca nulla
nell'IDE**: nessuna funzionalità a pagamento, nessuna build anticipata, nessuna priorità. La
sponsorizzazione paga la firma del codice (l'Apple Developer Program per il download notarizzato per
macOS, un certificato Windows quando ci sarà una build per Windows), macchine di test per macOS, Linux
e Windows, e le quote di IA con cui viene scritta e revisionata la maggior parte del codice.

Non puoi sponsorizzare? [Segnala un bug](https://github.com/DamienDrash/ferris-idea/issues), invia una
riproduzione o parlane ad altri; una stella aiuta altre persone a trovarlo.

<a id="contributing"></a>
## Contribuire

Issue, riproduzioni e segnalazioni di sicurezza sono benvenute; il codice esterno viene integrato dopo
che hai accettato il [Contributor License Agreement](docs/legal/CLA.md). Leggi prima
[CONTRIBUTING.md](CONTRIBUTING.md) e i [limiti della ricerca](docs/legal/RESEARCH_BOUNDARIES.md), e
segnala i problemi di sicurezza in privato come descritto in [SECURITY.md](SECURITY.md) (tutti in
inglese).

<a id="license"></a>
## Licenza

Ferris IDEA è open source con la [Apache License 2.0](LICENSE.md) (SPDX `Apache-2.0`). **Dal punto di
vista legale vale solo il testo inglese della licenza in [LICENSE.md](LICENSE.md); questa sezione è
solo una sintesi non vincolante, non è una consulenza legale e non modifica alcun termine.**

In breve: puoi usarlo, compilarlo, modificarlo e redistribuirlo per qualsiasi scopo, anche
commerciale. Chi riceve una copia da te deve riceverne anche la licenza e il file [NOTICE](NOTICE), e i
file modificati devono indicare che sono stati modificati. La licenza include una licenza sui brevetti
da parte di ogni contributore. Le versioni pubblicate prima del 2026-11-25 erano sotto la PolyForm
Shield License 1.0.0. Licenziante e contatto: [LICENSING.md](LICENSING.md) (in inglese).

Ferris IDEA è fornito così com'è, senza garanzia, nei limiti consentiti dalla legge (licenza, sezioni 7
e 8). Fai copie di backup di ciò che apri con esso.

Il nome e il logo non sono coperti dalla licenza: [TRADEMARKS.md](TRADEMARKS.md) spiega come il
progetto desidera che vengano usati. "Ferris IDEA" non è un marchio registrato. Le parti di terzi
mantengono le proprie licenze: [NOTICE](NOTICE), [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md),
[LICENSES](docs/legal/THIRD_PARTY_LICENCES.md) e [PROVENANCE.md](docs/legal/PROVENANCE.md).

<a id="independent-project-notice"></a>
## Avviso di progetto indipendente

Ferris IDEA è un progetto di ricerca indipendente. Non è affiliato, approvato o sponsorizzato da
JetBrains o dal team ArtCraft. JetBrains, IntelliJ IDEA e DataGrip sono marchi di JetBrains s.r.o.;
ArtCraft è un marchio dell'ArtCraft Team. Tutti gli altri nomi sono marchi dei rispettivi
proprietari.

<a id="acknowledgements"></a>
## Ringraziamenti

- **IntelliJ Platform, community edition** (`JetBrains/intellij-community`, Apache-2.0): le keymap, i
  file di tema e di schema colori e le icone delle aree aperte inclusi sono copie non modificate; i
  temi di Ferris IDEA ereditano dai temi Islands e ne sovrascrivono i colori. Regole, valori
  predefiniti, id delle azioni e titoli dei menu delle aree aperte sono stati riformulati dalle stesse
  fonti. Tutto è registrato in [PROVENANCE.md](docs/legal/PROVENANCE.md).
- **JetBrains Mono** (SIL OFL 1.1), il font dell'editor, incluso senza modifiche con il suo file di
  licenza.
- **Inter** di Rasmus Andersson (SIL OFL 1.1): lo slogan del banner in cima a questa pagina è disegnato
  dai suoi contorni, insieme a JetBrains Mono; il banner non contiene alcun file di font.
- La palette di colori **Nord** (MIT): i valori dei colori dei temi di Ferris IDEA e del marchio.
- Le librerie Rust su cui poggia questo progetto, tra cui GPUI, tree-sitter, ropey, gix, rmcp, wasmi,
  rustls, snow e libcrux, e i language server e gli adapter di debug delle comunità di ogni
  linguaggio. L'elenco completo è in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
- Le specifiche del Language Server Protocol, del Debug Adapter Protocol e del Model Context Protocol.
- Il [Contributor Covenant](https://www.contributor-covenant.org/) per il codice di condotta. La
  struttura di questa pagina segue le convenzioni dei README dei repository ArtCraft; nessuna
  affiliazione.
