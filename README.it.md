<!-- translation-of: README.md blob: 21e114fb9717165a1e8b293ba9000b9d3d171666 review: needed -->
<!-- Questo file è una traduzione italiana di README.md. In caso di divergenza fa fede la versione inglese. -->
<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/design/assets/ferris-idea-banner.svg">
    <img src="docs/design/assets/ferris-idea-banner-light.svg" width="100%" alt="Ferris IDEA. Your IDE. Your database. Your model. (Il tuo IDE. Il tuo database. Il tuo modello.) IDE nativo in Rust, client SQL integrato e l'IA che porti tu. Accanto al testo il simbolo del granchio di Ferris IDEA davanti a una finestra di editor schematica.">
  </picture>
</p>

<h1 align="center">Ferris IDEA</h1>

<p align="center">
  Un IDE open source scritto in Rust, con un client SQL integrato.<br>
  Gli agenti IA che colleghi usano le stesse operazioni, con i diritti che concedi.
</p>

<p align="center">
  <b>Obiettivo: l'ambito di IntelliJ IDEA Ultimate. 53 aree funzionali su 57 verificate fianco a fianco.</b>
</p>

<p align="center">
  <a href="https://github.com/DamienDrash/ferris-idea/releases/latest"><img alt="Ultima versione pubblicata" src="https://img.shields.io/github/v/release/DamienDrash/ferris-idea?style=flat-square&label=release&color=88C0D0"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/actions/workflows/ci.yml"><img alt="CI del repository pubblico" src="https://github.com/DamienDrash/ferris-idea/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="#license"><img alt="Licenza: Apache-2.0" src="https://img.shields.io/badge/license-Apache--2.0-4C566A?style=flat-square"></a>
  <a href="#install"><img alt="Finestra desktop verificata su macOS, Apple Silicon" src="https://img.shields.io/badge/verified%20on-macOS%20(Apple%20Silicon)-4C566A?style=flat-square"></a>
  <a href="#connect-your-agent"><img alt="Server MCP" src="https://img.shields.io/badge/MCP-server-4C566A?style=flat-square"></a>
</p>

<p align="center">
  <a href="#try-it-in-the-browser">Prova</a> ·
  <a href="#install"><b>Installa</b></a> ·
  <a href="https://damiendrash.github.io/ferris-idea/"><b>Documentazione</b></a> ·
  <a href="#status">Stato</a> ·
  <a href="#connect-your-agent">Collega un agente</a> ·
  <a href="#contributing">Contribuisci</a> ·
  <a href="#support-ferris-idea">Sostieni</a>
</p>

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

> [!NOTE]
> Questa è una traduzione del [README.md](README.md) inglese; in caso di divergenza fa fede la versione
> inglese. La traduzione è stata redatta da una macchina, con l'aiuto di un'IA, e deve ancora essere
> rivista da una persona di madrelingua italiana; le correzioni sono benvenute come pull request
> ([CONTRIBUTING.md](CONTRIBUTING.md)).

> [!WARNING]
> **Stabile solo per due flussi di lavoro:** un progetto in Python, JavaScript, TypeScript, Java o SQL, e
> SQL su PostgreSQL o MySQL. La finestra è verificata solo su macOS con Apple Silicon. Il codice è stato
> scritto quasi interamente da agenti IA, e nessuna persona lo ha letto tutto. Non c'è stata alcuna
> revisione di sicurezza esterna. [Che cosa funziona e che cosa manca](#status)

<p align="center">
  <img src="docs/images/hero-dark.webp" width="100%" alt="Finestra di Ferris IDEA su un piccolo progetto Python: l'albero Project a sinistra, l'editor fermo su un punto di interruzione in pricing.py con i valori di discount e goods accanto al codice, l'AI Chat a destra con la richiesta di un agente dimostrativo di modificare un file, il suo diff e i pulsanti Don't allow, Don't allow, tell why… e Allow once, e sotto la finestra degli strumenti Debug con tre frame dello stack e le variabili discount, goods e lines">
</p>

<p align="center"><sub>Un programma Python fermo su un punto di interruzione, e la modifica di un agente che aspetta la tua risposta. Disegnato fuori schermo il 2026-12-27 con una build di debug dei sorgenti v1.16.0. Il progetto e l'agente sono inventati.</sub></p>

Ferris IDEA è un IDE desktop: editor, analisi del codice (code insight), refactoring, debugger, Git,
strumenti per database, client HTTP e terminale in un'unica finestra nativa. Non ha un prezzo, né un
account, né un controllo di licenza.

Le stesse operazioni sono strumenti [MCP](https://modelcontextprotocol.io/). Un agente come Claude Code può
rinominare un simbolo, fermarsi su un punto di interruzione o eseguire SQL tramite l'IDE anziché tramite
una shell. Ogni strumento che modifica qualcosa verifica un diritto che concedi.

<sub>Progetto indipendente: non affiliato, approvato o sponsorizzato da JetBrains. Avviso completo: <a href="#independent-project-notice">Avviso di progetto indipendente</a>.</sub>

<a id="try-it-in-the-browser"></a>

## Provalo nel browser

[Apri l’editor con un progetto di esempio](https://damiendrash.github.io/ferris-idea/try/) (in inglese): senza installazione e senza account.
Modifica file Java, Python e altri, cerca nel progetto ed esegui SQL su un database SQLite dentro la pagina.
Non è l’IDE completo: non ci sono terminale, build, debugger, language server, Git né agenti IA, e non puoi
aprire i tuoi file. Quello che scrivi va perso quando chiudi la pagina.

<a id="install-in-one-line"></a><a id="platforms-and-requirements"></a><a id="install"></a>

## Installazione

macOS su Apple Silicon e su Intel, firmato e notarizzato. Il download per i Mac Intel è a livello
Sperimentale: un collaboratore ne ha provato una build di prova su un MacBook Pro (15,1) con macOS 15.8.5;
non è provato su hardware nostro.

```sh
brew install --cask damiendrash/tap/ferris-idea
```

| Sistema | Che cosa ottieni |
|---|---|
| macOS senza Homebrew | il DMG dell'[ultima versione pubblicata](https://github.com/DamienDrash/ferris-idea/releases/latest) |
| Linux, x86_64 e aarch64 | AppImage, pacchetto Debian o archivio nell'[ultima versione pubblicata](https://github.com/DamienDrash/ferris-idea/releases/latest); non firmati; la finestra non è verificata su un vero desktop Linux |
| Windows 11, x64 | uno ZIP non firmato, [un'anteprima](https://damiendrash.github.io/ferris-idea/start/windows-preview/) (in inglese) senza programma di installazione |
| Contenitore, senza finestra | `docker run -i --rm -v "$PWD:/workspace" ghcr.io/damiendrash/ferris-idea` avvia il server MCP per la cartella |
| Telefono e tablet | app che si collegano al tuo computer, [Sperimentale](https://damiendrash.github.io/ferris-idea/guides/remote/phone-and-tablet/) (in inglese); [beta per iPhone](https://damiendrash.github.io/ferris-idea/it/start/install/#iphone) |

I comandi per ogni sistema e come verificare un download:
[Installare Ferris IDEA](https://damiendrash.github.io/ferris-idea/it/start/install/). Poi segui
[I tuoi primi dieci minuti](https://damiendrash.github.io/ferris-idea/start/first-ten-minutes/) (in
inglese). I language server e gli adattatori di debug non sono inclusi; Ferris IDEA indica il comando di
installazione di quello mancante.

<a id="whats-new"></a><a id="whats-new-in-15"></a>

## Novità della 1.20

Pubblicata il 2026-12-30.

- Una nuova scheda, Overview, mostra i tuoi progetti con le attività dei loro agenti: stato, ultimo messaggio, modifiche,
  controlli e costo.
- La panoramica inizia da ogni richiesta che ti aspetta; lì un comando può essere consentito una volta.
- Rollback nella finestra Commit nomina i file e prima ne conserva il testo nella Local History.
- Un file eliminato mantiene la sua riga nell'albero del progetto, barrata, con un pulsante che lo ripristina.
- La finestra Commit, il log di Git, i branch e i container parlano tedesco, cinese semplificato e bulgaro.
- Scorciatoie, plugin e posizioni attendibili hanno pulsanti sulle loro righe, per mouse e tastiera.
- Un clic apre un risultato di Search Everywhere.

In parole semplici: [What's new](https://damiendrash.github.io/ferris-idea/whats-new/) (in inglese). Tutte
le modifiche: [CHANGELOG.md](CHANGELOG.md) (in inglese).

<a id="development-status"></a><a id="status"></a>

## Stato

**Funziona** (Works) significa implementato, testato e utilizzabile oggi, non rifinito. **Sperimentale** (Experimental) significa implementato, ma incompleto o instabile. **In corso** (In progress) significa che
ne esistono delle parti: non farci ancora affidamento.

La finestra su Linux, il server self-hosted, le stanze di progetto e le app per telefono e tablet sono a livello
**Sperimentale** (Experimental). Non farci ancora affidamento quando ne dipendono i tuoi dati o la tua sicurezza: la
finestra su Linux è stata vista solo su schermi virtuali e in macchine virtuali, il server non ha avuto alcuna revisione
di sicurezza indipendente e i file di rilascio delle app non sono stati installati su un dispositivo reale.

Solo alcune parti della finestra sono descritte ai lettori di schermo. Quanto è stato aggiunto dalla
versione 1.6 non è ancora stato confrontato fianco a fianco. Tutte le lacune note:
[Stato e limiti noti](https://damiendrash.github.io/ferris-idea/start/status-and-limits/) (in inglese).

<a id="highlights"></a><a id="features"></a>

## Che cosa puoi fare

**Scrivere codice.** Completamento, ispezioni, correzioni rapide (quick fixes) e rinomina o estrazione su
più file, per Python, JavaScript, TypeScript, Java, Kotlin, SQL, Go, Rust, C, C++, PHP, Ruby, HTML e CSS.
**Funziona.**
[Refactoring e formattazione del codice](https://damiendrash.github.io/ferris-idea/guides/project/edit-and-refactor/) (in inglese)

**Lavorare con i dati.** Una console SQL, modifica nella griglia dei risultati, diagrammi ER, piani di
esecuzione e un confronto tra due schemi che scrive lo script di migrazione. **Funziona** su PostgreSQL,
MySQL, MariaDB e SQLite.
[Usare Ferris IDEA come client SQL](https://damiendrash.github.io/ferris-idea/guides/databases/sql-client/) (in inglese) ·
[Altri sistemi](https://damiendrash.github.io/ferris-idea/guides/databases/systems/) (in inglese)

<p align="center">
  <img src="docs/images/database.webp" width="100%" alt="Finestra di Ferris IDEA con un file SQL che unisce customers e orders, sotto la griglia dei risultati con cinque righe di customer, city, orders e spent, e a destra la finestra degli strumenti Database con l'albero di uno schema SQLite: quattro tabelle, le colonne, le chiavi e gli indici di orders e una vista">
</p>

<p align="center"><sub>SQL, griglia dei risultati e albero dello schema su un database SQLite inventato. Disegnato fuori schermo il 2026-12-27 con una build di debug dei sorgenti v1.16.0.</sub></p>

**Eseguire debug e test.** Punti di interruzione con condizioni, valori accanto al codice, hot swap per
Java e un albero dei risultati dei test. **Funziona.**
[Eseguire il debug di un programma](https://damiendrash.github.io/ferris-idea/guides/run-debug/debug/) (in inglese)

**Usare Git.** Dal commit con un diff al rebase e ai conflitti in tre riquadri: **Funziona.** Vedere quale
agente ha scritto una riga: **Sperimentale.**
[Eseguire il commit delle modifiche](https://damiendrash.github.io/ferris-idea/guides/vcs/git/) (in inglese) ·
[Vedere quali righe ha scritto un agente](https://damiendrash.github.io/ferris-idea/guides/vcs/line-authors/) (in inglese)

**Andare oltre.** Un client HTTP e un terminale: **Funziona.** Contenitori, Kubernetes, progetti via SSH e un
profiler: **Sperimentale.**
[Lavorare via SSH](https://damiendrash.github.io/ferris-idea/guides/remote/ssh/) (in inglese) ·
[Contenitori](https://damiendrash.github.io/ferris-idea/guides/remote/containers/) (in inglese)

**Lavorare con gli agenti.** Su macOS, esegui Claude Code e altri agenti nella finestra e rivedi per
blocchi (hunk) ciò che hanno scritto. Pianifica con loro negli stessi ticket. **Sperimentale.**
[Agenti](https://damiendrash.github.io/ferris-idea/guides/ai/agents/) (in inglese) ·
[Rivedere le modifiche](https://damiendrash.github.io/ferris-idea/guides/ai/review-changes/) (in inglese) ·
[Ticket](https://damiendrash.github.io/ferris-idea/guides/planning/tickets/) (in inglese)

<a id="what-an-agent-can-do-with-it"></a><a id="try-it-in-five-minutes"></a><a id="what-an-agent-can-use"></a><a id="connect-your-agent"></a>

## Collega il tuo agente

Con Ferris IDEA installato su macOS, aggiungilo a Claude Code. Non serve alcuna finestra aperta:

```sh
claude mcp add ferris-idea -- /Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea mcp /path/to/project
```

Altri sistemi e client MCP:
[Collegare un agente IA](https://damiendrash.github.io/ferris-idea/it/start/connect-an-agent/). Il progetto
è testato con Claude Code; gli altri client dovrebbero funzionare.

<a id="what-keeps-you-in-control"></a>

La lettura è consentita fin dall'inizio, tranne per i file i cui nomi di solito contengono segreti. Una
modifica richiede un diritto, e un rifiuto dice quale:

```console
$ ferris-idea call ~/shop copy_file '{"path":"app.py","target_dir":".","new_name":"copy.py","dry_run":false}'
error: not granted: this workspace does not grant agents the `write` right (create, change, move or
delete files of the workspace); nobody was asked. Only the user can grant it: …
```

Lo concedi nella tua cartella delle impostazioni. Un file del progetto non concede mai nulla a un agente.
Ci sono 21 diritti per un progetto e 4 per una connessione a un database, e ogni chiamata che modifica
qualcosa lascia una riga in un registro locale.
[Concedere diritti a un agente](https://damiendrash.github.io/ferris-idea/guides/ai/rights/) (in inglese)

<a id="what-the-model-does-not-cover"></a><a id="what-leaves-your-machine"></a>

> [!CAUTION]
> **Leggi questo prima di concedere `run`.** In un progetto di cui ti fidi, un agente con `run` avvia
> programmi come se fossi tu, senza sandbox. I segreti sono riconosciuti solo dal nome del file. Ciò che un
> agente legge, righe di un database comprese, arriva al fornitore del suo modello.
> [Tutti i limiti noti](https://damiendrash.github.io/ferris-idea/explanation/security-and-privacy/#known-limits) (in inglese)

Ferris IDEA offre 508 strumenti MCP. Contati con la v1.20.1 il 2026-12-31. Un numero non dice nulla sulla
profondità: [tutti gli strumenti con i loro diritti](https://damiendrash.github.io/ferris-idea/reference/mcp-tools/) (in inglese).

## Usarlo, o non ancora

**Prova Ferris IDEA se**

- vuoi il modo di IntelliJ di lavorare con codice e database in un'unica finestra nativa e open source;
- sviluppi con gli agenti e vuoi che usino un debugger, una sessione di database e i refactoring anziché una
  shell;
- vuoi leggere una base di codice scritta da agenti a partire da specifiche;
- lavori su macOS con Apple Silicon, o su Linux e accetti una finestra che lì non è ancora verificata.

**Non usarlo ancora se**

- ti serve un IDE collaudato da anni di uso quotidiano, o un linguaggio fuori dai due flussi di lavoro
  stabili senza spigoli;
- usi Windows e ti serve più di un'anteprima non firmata;
- ti serve il pieno supporto dei lettori di schermo;
- ti serve un confine di sicurezza sottoposto ad audit tra un agente e il tuo computer.

<a id="parity-and-beyond"></a><a id="ferris-idea-and-openidea"></a><a id="what-it-costs-compared"></a>

## Il confronto

L'ambito di IntelliJ IDEA Ultimate è annotato come un elenco di aree funzionali. Il conteggio in cima a
questa pagina indica le aree in cui Ferris IDEA è stato usato accanto all'originale e le differenze sono
state registrate:
[Parità con IntelliJ IDEA](https://damiendrash.github.io/ferris-idea/explanation/parity/) (in inglese).
Prezzi, condizioni e altri IDE open source:
[Confronto](https://damiendrash.github.io/ferris-idea/explanation/comparison/) (in inglese), con tutte le
fonti in [docs/COMPARISON.md](docs/COMPARISON.md) (in inglese).

<a id="configuration-and-files"></a><a id="faq"></a>

## Documentazione

- **Iniziare:** [installare](https://damiendrash.github.io/ferris-idea/it/start/install/), [primi dieci minuti](https://damiendrash.github.io/ferris-idea/start/first-ten-minutes/) (in inglese), [aggiornare e disinstallare](https://damiendrash.github.io/ferris-idea/start/update-and-uninstall/) (in inglese)
- **Database:** [connettersi](https://damiendrash.github.io/ferris-idea/guides/databases/connect/) (in inglese), [interrogare e modificare](https://damiendrash.github.io/ferris-idea/guides/databases/query-and-edit/) (in inglese)
- **Ospitarlo per un team:** [installare il server](https://damiendrash.github.io/ferris-idea/guides/self-hosting/install-the-server/) (in inglese)
- **Consultare:** [scorciatoie](https://damiendrash.github.io/ferris-idea/reference/keyboard-shortcuts/), [riga di comando](https://damiendrash.github.io/ferris-idea/reference/cli/), [file di configurazione](https://damiendrash.github.io/ferris-idea/reference/file-formats/) (in inglese)
- **Chiedere:** [domande e risposte](https://damiendrash.github.io/ferris-idea/it/faq/), o [una issue](https://github.com/DamienDrash/ferris-idea/issues). Non ci sono chat né promesse di assistenza.
- **Per gli sviluppatori:** [ARCHITECTURE.md](ARCHITECTURE.md), [tutti i documenti](docs/README.md), [roadmap](ROADMAP.md), [che cosa resta stabile dalla 1.0](docs/STABILITY.md) (in inglese)

<a id="the-story"></a><a id="who-decides"></a>

## Come è costruito

Gli agenti IA scrivono le specifiche, il codice e i test, e li rivedono. Chi mantiene il progetto, a titolo privato, decide l'ambito, la pubblicazione e tutto ciò che indebolirebbe la
sicurezza. La regola è che ogni funzione ha prima una specifica, e che una funzione proprietaria viene
costruita solo a partire dalla specifica. Come funziona, i suoi limiti, la storia e i numeri misurati:
[How Ferris IDEA is made](docs/HOW_IT_IS_MADE.md) (in inglese).

Lo sviluppo avviene in un repository di lavoro privato. Questo repository ne riceve delle esportazioni,
senza la cronologia di sviluppo. Contatto per tutto ciò che non è una issue pubblica: chi mantiene il progetto
(indirizzo e-mail nel [README inglese](README.md#who-decides)). Segnalazioni di sicurezza:
[SECURITY.md](SECURITY.md).

<a id="build-from-source"></a><a id="contributing"></a>

## Contribuire

Issue, riproduzioni, traduzioni e segnalazioni di sicurezza sono benvenute. Il codice esterno viene
integrato dopo che hai accettato il [Contributor License Agreement](docs/legal/CLA.md). Leggi prima
[CONTRIBUTING.md](CONTRIBUTING.md) e i [limiti della ricerca](docs/legal/RESEARCH_BOUNDARIES.md). Come
compilare il programma: [Build from source](CONTRIBUTING.md#build-from-source) (in inglese).

<a id="support-ferris-idea"></a>

## Sostenere Ferris IDEA

Ferris IDEA resta open source e gratuito per tutti, e **la sponsorizzazione non sblocca nulla nell'IDE**.
[GitHub Sponsors](https://github.com/sponsors/DamienDrash) paga la firma del codice, le macchine di test e
le quote di IA con cui viene scritta e rivista la maggior parte del codice. Anche una stella o una
segnalazione di bug aiutano.

<a id="license"></a>

## Licenza

Ferris IDEA è open source con la [licenza Apache 2.0](LICENSE.md) (SPDX `Apache-2.0`). In breve: puoi
usarlo, compilarlo, modificarlo e ridistribuirlo per qualsiasi scopo, uso commerciale compreso. Chi riceve
una copia da te deve ricevere con essa la licenza e il file [NOTICE](NOTICE), e i file modificati devono
indicare che sono stati modificati. La licenza include una licenza di brevetto da parte di ogni
contributore. Il licenziante è indicato in [LICENSING.md](LICENSING.md); contatto: vedi il
[README inglese](README.md#license). Questo paragrafo è un
riassunto, non le condizioni: decide il testo della licenza. Le versioni pubblicate prima del 2026-11-25
erano sotto la PolyForm Shield License 1.0.0.

Ferris IDEA è fornito così com'è, senza garanzia, nei limiti consentiti dalla legge (licenza, sezioni 7 e
8). Conserva copie di backup di ciò che apri con esso.

Il nome e il logo non sono coperti dalla licenza: [TRADEMARKS.md](TRADEMARKS.md) indica come il progetto
vuole che vengano usati. «Ferris IDEA» non è un marchio registrato. Le parti di terzi mantengono le proprie
licenze: [NOTICE](NOTICE), [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md),
[LICENSES](docs/legal/THIRD_PARTY_LICENCES.md) e [PROVENANCE.md](docs/legal/PROVENANCE.md).

<a id="independent-project-notice"></a>

## Avviso di progetto indipendente

Ferris IDEA è un progetto di ricerca indipendente. Non è affiliato a JetBrains né al team ArtCraft, e non è
approvato o sponsorizzato da loro. JetBrains, IntelliJ IDEA e DataGrip sono marchi di JetBrains s.r.o.;
ArtCraft è un marchio dell'ArtCraft Team. Tutti gli altri nomi sono marchi dei rispettivi proprietari.

## Ringraziamenti

Le mappe dei tasti, i file dei temi e le icone delle aree aperte provengono dalla IntelliJ Platform,
community edition (Apache-2.0), il font dell'editor è JetBrains Mono e i colori sono quelli di Nord.
L'elenco completo: [Acknowledgements](docs/HOW_IT_IS_MADE.md#acknowledgements) (in inglese).
