<!-- translation-of: README.md blob: 9aaaf267d51ca5b8f81f50021c4860d08433c3e3 review: needed -->
<!-- Ce fichier est une traduction française de README.md. En cas de divergence, la version anglaise fait foi. La ligne ci-dessus indique quelle version anglaise (blob Git) a été traduite. -->
<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/design/assets/ferris-idea-banner.svg">
    <img src="docs/design/assets/ferris-idea-banner-light.svg" width="100%" alt="Bannière de Ferris IDEA : Your IDE. Your database. Your model. (Votre IDE. Votre base de données. Votre modèle.) IDE native en Rust avec client SQL intégré, l'IA est celle que vous apportez. À côté du texte, le symbole en forme de crabe de Ferris IDEA devant une fenêtre d'éditeur schématique.">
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
  <b>Français</b> ·
  <a href="README.it.md" lang="it">Italiano</a> ·
  <a href="README.ru.md" lang="ru">Русский</a> ·
  <a href="README.tr.md" lang="tr">Türkçe</a> ·
  <a href="README.zh-CN.md" lang="zh-CN">简体中文</a>
</p>
<!-- /language-switcher -->

<p align="center">
  Une IDE native en Rust avec un client SQL intégré, dans laquelle vous et l'IA de votre choix construisez des logiciels ensemble.
</p>

<p align="center">
  <a href="#development-status"><img alt="Stade : stable" src="https://img.shields.io/badge/stage-stable-A3BE8C?style=flat-square"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/actions/workflows/ci.yml"><img alt="CI du dépôt public" src="https://github.com/DamienDrash/ferris-idea/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/releases/latest"><img alt="Dernière version publiée" src="https://img.shields.io/github/v/release/DamienDrash/ferris-idea?style=flat-square&label=release&color=88C0D0"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/releases"><img alt="Téléchargements de toutes les versions" src="https://img.shields.io/github/downloads/DamienDrash/ferris-idea/total?style=flat-square&label=downloads&color=88C0D0"></a>
  <a href="#license"><img alt="Licence : Apache-2.0" src="https://img.shields.io/badge/license-Apache--2.0-4C566A?style=flat-square"></a>
  <a href="#platforms-and-requirements"><img alt="Fenêtre de bureau vérifiée sur macOS, Apple Silicon" src="https://img.shields.io/badge/desktop-macOS%20(Apple%20Silicon)-4C566A?style=flat-square"></a>
  <a href="#what-an-agent-can-do-with-it"><img alt="Serveur MCP" src="https://img.shields.io/badge/MCP-server-4C566A?style=flat-square"></a>
  <br>
  <a href="https://registry.modelcontextprotocol.io/v0/servers?search=io.github.DamienDrash/ferris-idea"><img alt="Registre MCP officiel : io.github.DamienDrash/ferris-idea" src="https://img.shields.io/badge/MCP%20Registry-io.github.DamienDrash%2Fferris--idea-4C566A?style=flat-square"></a>
  <a href="https://lobehub.com/mcp/damiendrash-ferris-idea"><img alt="Référencé sur LobeHub MCP" src="https://lobehub.com/badge/mcp/damiendrash-ferris-idea"></a>
  <a href="https://glama.ai/mcp/servers/DamienDrash/ferris-idea"><img alt="Serveur MCP DamienDrash/ferris-idea sur Glama" src="https://glama.ai/mcp/servers/DamienDrash/ferris-idea/badges/score.svg"></a>
  <a href="https://mcpservers.org/servers/damiendrash/ferris-idea"><img alt="Référencé sur mcpservers.org" src="https://mcpservers.org/badge.svg"></a>
  <a href="https://github.com/jaywcjlove/awesome-mac#ide"><img alt="Référencé dans Awesome Mac, IDE" src="https://img.shields.io/badge/Awesome%20Mac-listed-4C566A?style=flat-square"></a>
  <a href="https://github.com/zed-industries/awesome-gpui#developer-tools"><img alt="Référencé dans Awesome GPUI, outils de développement" src="https://img.shields.io/badge/Awesome%20GPUI-listed-4C566A?style=flat-square"></a>
  <a href="https://scorecard.dev/viewer/?uri=github.com/DamienDrash/ferris-idea"><img alt="OpenSSF Scorecard" src="https://api.scorecard.dev/projects/github.com/DamienDrash/ferris-idea/badge"></a>
  <a href="https://www.bestpractices.dev/projects/17348"><img alt="OpenSSF Best Practices" src="https://www.bestpractices.dev/projects/17348/badge"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/actions/workflows/reuse.yml"><img alt="Vérification de conformité REUSE" src="https://github.com/DamienDrash/ferris-idea/actions/workflows/reuse.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/DamienDrash/ferris-idea"><img alt="Étoiles GitHub" src="https://img.shields.io/github/stars/DamienDrash/ferris-idea?style=flat-square&color=4C566A"></a>
  <a href="https://github.com/sponsors/DamienDrash"><img alt="Soutenir sur GitHub Sponsors" src="https://img.shields.io/github/sponsors/DamienDrash?style=flat-square&label=sponsor&color=4C566A"></a>
</p>

<p align="center">
  <a href="#what-an-agent-can-do-with-it">Harnais IA</a> ·
  <a href="#install">Installation</a> ·
  <a href="#try-it-in-five-minutes">Essayer</a> ·
  <a href="#features">Fonctionnalités</a> ·
  <a href="#development-status">État</a> ·
  <a href="docs/COMPARISON.md">Comparaison (anglais)</a> ·
  <a href="#the-story">Histoire</a> ·
  <a href="#build-from-source">Compiler</a> ·
  <a href="https://damiendrash.github.io/ferris-idea/">Site web</a> ·
  <a href="docs/README.md">Docs (anglais)</a> ·
  <a href="#support-ferris-idea"><b>Soutenir</b></a>
</p>

<p align="center">
  <img src="docs/images/shot-1-hero-dark.png" width="100%" alt="Fenêtre de Ferris IDEA sur un petit projet Java : l'arborescence Project à gauche, l'éditeur arrêté sur un point d'arrêt dans Warehouse.java avec les valeurs des variables affichées à côté du code, et en dessous la fenêtre d'outils Debug avec deux cadres de pile et les variables batch, ordered, item, fresh, this et items">
</p>

<p align="center"><sub>Un programme Java arrêté sur un point d'arrêt, avec les valeurs en ligne et la fenêtre d'outils Debug · projet de démonstration · thème Ferris IDEA Dark · build de débogage du commit <code>970f18e3</code>, 2026-11-14</sub></p>

Ferris IDEA est une IDE de bureau écrite en Rust : éditeur, analyse de code (code insight) via des
serveurs de langage, débogueur, Git, outils de base de données, client HTTP et terminal dans une
seule fenêtre. C'est aussi ce que nous appelons un **IDE AI harness** (harnais IA pour l'IDE) : plus
de 400 de ses opérations sont des outils MCP typés. Un agent que vous apportez peut donc renommer un
symbole, s'arrêter sur un point d'arrêt ou exécuter du SQL via l'IDE plutôt que via un shell, et
chaque outil qui modifie quelque chose vérifie l'un des 18 droits que vous accordez par espace de
travail (workspace), ou une permission de base de données que vous accordez par connexion. Le premier
commit date du 2026-10-30 ; le code a été écrit presque entièrement par des agents IA, et personne ne
l'a lu en entier. Un seul responsable de projet humain décide du périmètre et des validations. L'objectif
fonctionnel est le périmètre d'IntelliJ IDEA Ultimate, outils de base de données compris ; aujourd'hui,
Ferris IDEA ne remplace pas IntelliJ IDEA, et les lacunes sont listées sous
[État du développement](#development-status).

<sub>Projet indépendant : il n'est ni affilié à JetBrains, ni approuvé ou sponsorisé par JetBrains. Mention complète : <a href="#independent-project-notice">Mention de projet indépendant</a>.</sub>

> [!NOTE]
> Ceci est une traduction du [README.md](README.md) anglais ; en cas de divergence, la version anglaise
> fait foi. La traduction peut être en retard ; les chiffres et les versions suivent la version
> anglaise. Cette traduction a été rédigée par une machine, avec l'aide d'une IA, et doit encore être
> relue par une personne de langue maternelle française ; les corrections sont bienvenues sous forme de
> pull request ([CONTRIBUTING.md](CONTRIBUTING.md)).

> [!WARNING]
> **Stade stable (le stade 1.0, depuis v1.0.0), pour deux flux de travail ; version actuelle v1.8.0.**
> Un téléchargement signé et notarié pour macOS sur Apple Silicon se trouve dans la
> [dernière version publiée](https://github.com/DamienDrash/ferris-idea/releases/latest) ; on y trouve
> aussi des paquets Linux non signés ; il n'existe pas de build Windows. La fenêtre n'est vérifiée que
> sur macOS sur Apple Silicon. Sur 57 lignes de fonctionnalités, 53 sont vérifiées par comparaison côte
> à côte avec la référence ; beaucoup de fonctionnalités plus récentes, dont toutes les nouveautés de
> 1.5 à 1.8, n'ont que des tests automatisés. Aucun audit de sécurité externe. Toutes les lacunes
> connues : [État du développement](#development-status).

> [!TIP]
> **Ferris IDEA est open source et gratuit, et le restera : pas d'abonnement, pas de compte, pas de
> vérification de licence.** Une licence IntelliJ IDEA Ultimate pour une organisation coûte au tarif
> catalogue €719 par développeur et par an, soit €21,570 sur trois ans pour une équipe de dix
> ([comparaison](docs/COMPARISON.md), en anglais). Si Ferris IDEA vous est utile, pensez à
> [soutenir le projet](https://github.com/sponsors/DamienDrash).

<a id="highlights"></a>
## Points forts

Chaque ligne porte un mot de statut ; ces mots sont définis sous [Fonctionnalités](#features).

- Renommer, extraire une variable, une constante ou une méthode, et inliner, à travers plusieurs fichiers : **Works**
- Complétion, diagnostics, correctifs rapides (quick fixes) et navigation pour Python, JavaScript et
  TypeScript, Java et Kotlin, via des serveurs de langage que vous installez : **Works**
- Débogueur via DAP avec six adaptateurs ; lanceur de tests avec arbre de résultats : **Works**
- Git, du statut au rebase, avec les hooks : **Works**
- Console SQL, grille de résultats, édition des données, arbre de schéma, diagrammes ER, comparaison
  de schémas et plan d'exécution, comparés côte à côte : **Works** ; 13 connecteurs de base de données
  testés en conditions réelles : **Experimental**
- Tout ce qui précède sous forme d'outils MCP pour un agent, soumis à des droits : **Experimental**
- Projets distants via SSH avec un backend sur l'hôte : **Experimental**
- Tickets avec des tableaux List, Kanban, Scrum, Gantt et Eisenhower, partagés entre personnes et
  agents : **Experimental**
- Un onglet Agents qui exécute Claude Code et d'autres agents dans la fenêtre, en demandant par défaut
  avant toute modification : **Experimental**
- Aucun compte ni vérification de licence dans le produit ; une lecture statique du code n'a trouvé ni
  télémétrie ni vérification de mises à jour

<a id="use-it-or-not-yet"></a>
## L'utiliser, ou pas encore

**Essayez Ferris IDEA si**

- vous construisez des agents et voulez voir ce qu'ils font d'un débogueur, d'une session de base de
  données et de refactorings plutôt que d'un shell ;
- vous voulez lire une base de code écrite par des agents à partir de spécifications ;
- vous travaillez sous macOS sur Apple Silicon (téléchargement signé ou Homebrew), ou sous Linux en
  acceptant une fenêtre qui n'y est pas encore vérifiée.

**Ne l'utilisez pas encore si**

- vous avez besoin d'une IDE pour le travail quotidien ;
- vous êtes sous Windows (il n'y a pas de build Windows), ou sous Linux et avez besoin d'une fenêtre
  vérifiée ;
- vous avez besoin d'un lecteur d'écran ;
- vous avez besoin d'une frontière de sécurité auditée entre un agent et votre machine.

<a id="what-it-costs-compared"></a>
## Ce que cela coûte, en comparaison

| | Ferris IDEA | IntelliJ IDEA Ultimate | DataGrip | VS Code avec Copilot | Grok Build (anciennement Cursor) | Zed |
|---|---|---|---|---|---|---|
| Prix | **gratuit** | €199 par an pour les particuliers (puis €159, €119) ; €719 par utilisateur et par an pour les organisations | €109 par an pour les particuliers ; €259 pour les organisations ; gratuit pour un usage non commercial | éditeur gratuit ; Copilot Pro $10, Business $19 par siège et par mois | Plus $8 à Ultra $200 par mois ; Teams à partir de $30 par siège | Personal $0 ; Pro $10 ; Business $30 par siège et par mois |
| Trois ans, un développeur | **€0** | €477 | €261 | $360 | $288 à $1,080 | $0 à $360 |
| Trois ans, équipe de dix | **€0** | €21,570 | €7,770 | $6,840 | $10,800 | $0 à $10,800 |
| Open source | **Apache-2.0** | non | non | code source MIT, produit sous une licence Microsoft ; Copilot non | non | GPL-3.0-or-later |
| Compte | **aucun** | pour l'abonnement | pour l'abonnement | pour Copilot | oui | pour l'IA hébergée |
| Télémétrie | **aucune trouvée** dans le code | désactivée par défaut, sauf les rapports d'erreur | collectée sous la licence non commerciale | activée jusqu'à désactivation | *inconnu* | désactivable |
| IA | l'agent ou le modèle que vous apportez, via 447 outils MCP ou votre propre point d'accès | JetBrains AI (AI Pro €100 par an), clés personnelles, agents | comme IntelliJ IDEA | Copilot, hébergé | hébergée | hébergée ou clés personnelles |
| Outils de base de données | intégrés ; SQL sur PostgreSQL et MySQL **Works** | intégrés | raison d'être du produit | *non vérifié* | *non vérifié* | *non vérifié* |

Prix, offres et conditions tels que les éditeurs les ont publiés le 3 décembre 2026 : JetBrains en
euros hors TVA, tels que sa boutique les affichait en Allemagne, les autres en dollars US hors taxes ;
trois ans au prix catalogue avec facturation annuelle, sans les prix annoncés par JetBrains à partir du
1er février 2027. Les colonnes n'achètent pas la même chose : le prix de Ferris IDEA n'inclut pas le
fournisseur d'IA que vous payez vous-même. Reconstruire le périmètre fonctionnel d'IntelliJ IDEA
Ultimate est l'objectif du projet, pas un fait accompli ([État du développement](#development-status)).
Ferris IDEA n'a pas de build Windows, une fenêtre vérifiée uniquement sur macOS, pas de prise en charge
des lecteurs d'écran, pas l'écosystème de plugins des IDE établies, pas de support privé, et un code que
personne n'a lu en entier. Chaque prix avec sa source, l'All Products Pack, JetBrains AI, Eclipse et
Fleet : **[docs/COMPARISON.md](docs/COMPARISON.md)** (en anglais).

<a id="whats-new-in-15"></a>
## Nouveautés de la 1.5

Les versions 1.3.0 à 1.5.1 (2026-11-24 à 2026-12-01) ont ajouté les fonctionnalités ci-dessous. Chacune
a des tests automatisés ; aucune ne fait encore partie de la comparaison côte à côte, c'est pourquoi
chacune est **Experimental**. Listes complètes : [CHANGELOG.md](CHANGELOG.md) (en anglais).

Les animations ont été enregistrées avec le build de publication notarié de v1.5.1 sur un projet de
démonstration. Un script a piloté la fenêtre via son propre pilote d'interface, et chaque image est un
`ferris-idea drive screenshot` de la fenêtre ; rien n'a été dessiné ni retouché après coup. Comment
elles ont été réalisées : [docs/media/demos](docs/media/demos/README.md) (en anglais).

<p align="center">
  <img src="docs/media/demos/tickets-boards.webp" width="100%" alt="Animation de la fenêtre d'outils Tickets sur un projet de boutique de démonstration : la liste des tickets, puis le tableau Kanban avec les colonnes proposed, ready, assigned et in progress, le tableau Scrum avec le backlog, les groupes sprint-3, le burndown et les barres de vélocité, le diagramme de Gantt avec le chemin critique et des barres marquées en retard, et la matrice d'Eisenhower avec les quadrants Do now, Plan, Hand off et Later ; les champs du ticket sélectionné restent visibles à droite">
</p>

<p align="center"><sub>List, Kanban, Scrum, Gantt et Eisenhower sur les mêmes 18 tickets de démonstration · <code>ferris-idea drive click id=tickets-view-…</code> · build de publication v1.5.1, Ferris IDEA Dark, zoom de l'IDE 80 %, 2026-12-01</sub></p>

- **Tickets et tableaux :** View › Tool Windows › Tickets conserve les tickets du projet sous forme de
  fichiers texte et les affiche en liste ou sur quatre tableaux : Kanban avec une colonne par état,
  Scrum avec le backlog, l'itération, un burndown et la vélocité, Gantt avec le chemin critique et les
  éléments en retard, et une matrice d'Eisenhower par priorité et urgence. Les agents lisent et
  modifient les mêmes tickets via MCP (`ticket_board`, `ticket_scrum`, `gantt_schedule`,
  `ticket_eisenhower`) ; un changement de priorité ou d'un champ de planification par un agent attend
  votre confirmation dans la fenêtre.
- **Déplacer un ticket :** Move to, dans le détail du ticket, ne propose que les états que la table des
  états autorise depuis la position actuelle du ticket ; sur le tableau Kanban, une carte peut aussi
  être glissée vers une autre colonne, et un déplacement refusé en donne la raison. Les colonnes
  acceptent une limite WIP avec − et +.
- **Suggestions IA en ligne, mot par mot :** ⌥→ accepte le mot suivant, ⌘→ le reste de la ligne, Tab
  le tout. La complétion peut utiliser son propre modèle et son propre point d'accès, par exemple un
  petit modèle de code local, ainsi que la forme fill-in-the-middle de l'API de complétions. Rien n'est
  envoyé tant que vous n'avez pas activé l'assistant et indiqué un point d'accès.
- **Zoom IDE :** ⌃⌥= et ⌃⌥- zooment chaque fenêtre dans son ensemble par paliers de 50 à 200 %, ⌃⌥0
  rétablit la taille ; la barre d'état affiche le zoom tant qu'il n'est pas à 100 %.
- **Onglet Agents** dans AI Chat : Claude Code et des agents via ACP s'exécutent dans la fenêtre avec
  leur état, leurs modes et leurs modèles ; les sessions Claude Code antérieures reprennent avec
  Continue. Une nouvelle session démarre dans le mode de l'agent qui demande avant toute modification ;
  un mode sans questions relève uniquement de votre choix.
- **Send to Claude Code** envoie les lignes sélectionnées à Claude Code connecté au projet.
- **AI Chat :** « + » et @ joignent des fichiers, la déclaration d'un symbole, un commit ou la
  structure du projet sous forme de pastilles visibles ; Regenerate pose à nouveau la question et ‹ ›
  fait défiler les réponses.
- **Run Anything** (Control deux fois), les **commandes de Search Everywhere** (`/fi` Tab ouvre Files)
  et le **cockpit du projet** (View › Tool Windows › Cockpit).
- **Registre des capacités (capability registry) :** `ferris-idea capabilities` et l'outil MCP
  `capabilities` listent chaque opération avec un identifiant stable, des schémas, des effets et des
  droits.
- **Installation :** cask Homebrew pour macOS et paquets Linux (AppImage, paquet Debian, archive) à
  chaque version publiée.

Autres nouveautés, avec animations : [What's New in 1.5](README.md#whats-new-in-15) (en anglais).

<a id="what-an-agent-can-do-with-it"></a>
## Ce qu'un agent peut en faire

**IDE AI harness** est notre terme pour une IDE qui offre ses propres opérations aux agents IA sous
forme d'outils typés : les refactorings, le débogueur, les sessions de base de données, le contrôle de
version, les configurations d'exécution, la fenêtre elle-même.

Dans Ferris IDEA, chaque outil qui modifie quelque chose vérifie un droit que vous accordez, une partie
des outils montre d'abord un aperçu par défaut, et chaque appel qui modifie quelque chose laisse une
ligne dans un journal local. La boucle de l'agent et son modèle restent à l'extérieur : Ferris IDEA ne
fournit ni agent ni modèle. Il fournit les outils, les vérifications et leurs limites, et la fenêtre
dans laquelle vous observez et vérifiez.

```mermaid
flowchart TB
    agent["Agent IA<br/>n'importe quel client MCP, votre modèle"]
    you["Vous"]
    subgraph ide["Ferris IDEA"]
        mcp["Serveur MCP<br/>stdio, ou HTTP sur 127.0.0.1"]
        gate{"Droit ou permission<br/>de base de données accordé ?<br/>Projet de confiance ?"}
        svc["Services de l'IDE<br/>analyse de code · refactoring · débogueur<br/>bases de données · Git · exécution · terminal"]
        win["Fenêtre<br/>éditeurs et fenêtres d'outils"]
        log[("Journal des appels modifiants<br/>.ferris-idea/agent-log.jsonl")]
    end
    agent <-->|"appel d'outil, résultat ou refus"| mcp
    mcp --> gate
    gate -->|"oui"| svc
    gate -.->|"non : nomme le droit manquant"| mcp
    svc --> win
    mcp -.->|"chaque appel modifiant, refusés compris"| log
    you -->|"accorde des droits, fait confiance aux projets"| gate
    you <-->|"observe, édite, vérifie"| win
```

<sub>Le trajet d'un appel d'outil. Lire des fichiers et obtenir des aperçus ne demande aucun droit. Un outil doté d'une simulation (dry run) montre un aperçu sauf si l'appel dit le contraire. Lignes pointillées : tous les appels ne les empruntent pas. Ce que le contrôle ne couvre pas est listé sous <a href="#what-the-model-does-not-cover">Ce que le modèle ne couvre pas</a>.</sub>

<a id="try-it-in-five-minutes"></a>
### Essayer en cinq minutes

Compiler depuis les sources et connecter à Claude Code :

```sh
cargo build -p ferris-idea
claude mcp add ferris-idea -- "$PWD/target/debug/ferris-idea" mcp /path/to/project
```

Pour tout autre client MCP, le même serveur sous forme d'entrée de configuration :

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
> Le projet est développé et testé à la main avec Claude Code. La ligne `claude mcp add` est la syntaxe
> de ce client. Les autres clients devraient fonctionner avec l'entrée ci-dessus, mais ne sont pas
> encore testés.

| Point d'entrée | Commande ou adresse | Statut |
|---|---|---|
| MCP via stdio, sans fenêtre | `ferris-idea mcp <directory> [--trust]` | Works |
| Un appel d'outil depuis un shell | `ferris-idea call <directory> <tool> ['<json>']` | Works |
| Banc d'essai d'agents à partir de scripts d'outils enregistrés, rapport en JSON | `ferris-idea agent-bench [<tasks folder>] [--out <file>]` | Experimental |
| MCP via HTTP depuis la fenêtre en cours d'exécution, avec le texte non enregistré de votre éditeur | `http://127.0.0.1:<port>/mcp`, jeton bearer par démarrage | Experimental |
| Piloter la fenêtre depuis un shell : commandes de fenêtre, clics sur des éléments annotés, saisie dans les éditeurs et les popups, captures de la fenêtre sous macOS | `ferris-idea drive <verb> …` | Experimental |

MCP via HTTP est désactivé par défaut. Activez-le dans Settings › Tools › AI Assistant › « Serve MCP to
local agents over HTTP » ; il démarre aussitôt, sans redémarrage. La fenêtre en cours d'exécution écrit
alors l'adresse HTTP et le jeton dans `mcp-http/<pid>.json` dans votre dossier de réglages. Ne collez
pas ce jeton dans une issue ou dans un chat. Le serveur ne propose que des outils : pas de ressources,
de prompts, de sampling ni d'elicitation MCP.

Ce qu'un agent en fait, en cinq étapes. Chaque outil peut être essayé depuis un shell avec
`ferris-idea call`.

1. **Un aperçu sémantique.** `rename_symbol` répond avec les modifications qu'il ferait dans plusieurs
   fichiers ; la simulation (dry run) est son comportement par défaut.
2. **Le contrôle.** Le même appel avec `"dry_run":false` et sans le droit `write` est refusé, et le
   refus nomme l'entrée à ajouter.
3. **Le débogueur.** `set_breakpoint`, `debug_start` et `debug_evaluate` arrêtent un programme sur une
   ligne et renvoient la valeur d'une variable.
4. **Une base de données.** Une connexion décrite par le projet ne donne rien à un agent tant que vous
   ne l'avez pas accordée. Dans un projet auquel vous n'avez pas fait confiance
   (`ferris-idea trust add ~/shop`), la connexion n'est même pas ouverte. Dans un projet de confiance,
   le refus nomme l'entrée à ajouter (sortie réelle du programme, en anglais) :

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

   Une fois cette entrée ajoutée, la requête renvoie des lignes typées. Une instruction qui modifie des
   données n'est montrée qu'en aperçu, et avec `apply: true` elle est refusée, parce que vous n'avez
   accordé que la lecture et que le fichier de connexions du projet n'autorise pas davantage.
5. **La trace.** Chacun de ces appels a laissé une ligne dans le journal de l'espace de travail, les
   appels refusés aussi. La ligne contient des longueurs et des catégories, jamais l'instruction
   elle-même.

D'autres sorties réelles (la requête avec son résultat, des fichiers, des programmes, des secrets
retenus) : [Try It in Five Minutes](README.md#try-it-in-five-minutes) (en anglais).

<a id="how-it-differs"></a>
### En quoi il se distingue

| Comparé à | La différence |
|---|---|
| Une IDE avec un panneau de chat | Là, l'assistant est une fonctionnalité de l'IDE. Ici, l'IDE est l'instrument de l'agent : n'importe quel agent externe la pilote via un protocole, et le panneau de chat est facultatif. |
| Un agent qui modifie des fichiers via un shell | Un tel agent voit du texte et des codes de sortie. Ici, il obtient la sémantique du projet (« renomme ce symbole », « qui appelle ceci », « arrête-toi à cette ligne et lis la variable ») et des droits par opération plutôt que par commande shell. |
| Une passerelle vers un serveur de langage | Une passerelle expose ce qu'un serveur de langage sait du code. Ici, les outils couvrent aussi le débogueur, les bases de données, le contrôle de version, l'exécution et les tests, le client HTTP, les conteneurs et les hôtes distants. |
| Une boîte à outils MCP fondée sur des serveurs de langage | Une telle boîte à outils donne à un agent des outils au niveau des symboles, sans fenêtre. Ferris IDEA est l'IDE elle-même : les opérations qu'une personne utilise dans la fenêtre, pendant que cette personne observe dans cette même fenêtre. |

Ce sont des différences de conception. Qu'elles rendent les agents mesurablement meilleurs n'est pas
encore démontré ; un banc d'essai est **Planned**.

<a id="what-an-agent-can-use"></a>
### Ce qu'un agent peut utiliser

Le parcours des agents dans son ensemble est **Experimental** : utilisable, testé par des tests de
protocole, avec des tests manuels encore ouverts. Cela vaut pour chaque ligne, quel que soit le statut
de la même fonctionnalité dans la fenêtre sous [Fonctionnalités](#features). La fenêtre peut être
pilotée en partie par des outils (**Experimental**) : commandes de fenêtre, captures d'écran, et clics
et touches sur les éléments qui déclarent leurs effets.

Regroupés selon les domaines du registre des capacités : `ferris-idea capabilities <domain>` les liste
avec leurs schémas, leurs effets et leurs droits. Chaque outil appartient à un domaine, et la somme des
domaines donne le nombre d'outils indiqué sous [État du développement](#development-status). Compté
avec v1.8.0 le 2026-12-07. Un nombre ne dit rien de la profondeur.

| Domaine | Contenu | Outils |
|---|---|---|
| `workspace` | fichiers, recherche, historique local, signets, TODO | 33 |
| `code` | analyse de code et inspections via les serveurs de langage que vous avez installés, refactoring, actions de code, formatage, ensembles de modifications | 77 |
| `git` | du statut au rebase, avec hooks et conflits | 28 |
| `debug` | points d'arrêt, pas à pas, variables, évaluation | 27 |
| `database` | schémas, SQL, données, comparaison, export | 42 |
| `execution` | configurations d'exécution, build, terminal, environnements, profileur | 39 |
| `web` | client HTTP, points d'accès | 7 |
| `containers` | Docker et Kubernetes | 15 |
| `remote` | hôtes SSH, projets distants, appairage, salles de projet | 54 |
| `ui` | la fenêtre et ses fenêtres d'outils, tickets et planification, le cockpit, l'onglet Agents et l'assistant IA, les réglages, les plugins, le pilote d'interface (`ui_*`) | 125 |

Quand un client MCP démarre, `tools/list` montre un noyau de neuf outils, dont `find_tools`, qui trouve
les autres selon la tâche ; `?tools=all` dans l'adresse HTTP ou `--tools all` sur la ligne de commande
liste tous les outils d'un coup.

<a id="what-keeps-you-in-control"></a>
### Ce qui vous laisse le contrôle

- **Des droits par espace de travail.** Lire les fichiers de l'espace de travail et obtenir des aperçus
  est libre. Chaque outil qui modifie quelque chose (fichiers du projet, dépôt, vos réglages, état de
  la fenêtre, un processus, une base de données) vérifie l'un des 18 droits : `write`, `vcs-write`,
  `run`, `http`, `debug`, `remote`, `ssh`, `trust`, `quit`, `terminal-read`, `ports`, `ui`,
  `secret-read`, `settings`, `recent-projects` (lire les dossiers de vos autres projets récents),
  `agents` (démarrer et piloter les agents de code que vous avez configurés pour l'hôte d'agents),
  `vault` (enregistrer des entrées du coffre interne, sans jamais lire une valeur), `ticket-write`
  (créer, commenter et déplacer des tickets). Une table comporte une ligne par outil qui indique ce
  qu'il modifie et quels droits il vérifie, et des tests échouent pour un outil sans ligne et pour une
  modification sans droit ([SPEC-0053](docs/specifications/SPEC-0053-agent-permissions.md)).
- **Un fichier du projet n'accorde jamais rien à un agent.** Les droits et les permissions de base de
  données sont conservés dans `agent-permissions.toml` dans votre dossier de réglages. Un fichier du
  projet peut retirer quelque chose à un agent, jamais en donner, et aucun outil MCP n'écrit le fichier
  des autorisations ([ADR-0031](docs/adr/0031-project-files-never-grant-agents.md)).
- **Les permissions de base de données vous appartiennent.** Chaque connexion en a quatre
  (`read-schema`, `read-data`, `modify-data`, `modify-schema`). Vous les accordez par espace de
  travail, connexion et cible ; rien n'est accordé par défaut, pas même la lecture. Le fichier de
  connexions du projet ne peut que les restreindre. Quand le projet change la destination d'une
  connexion, votre autorisation ne s'applique plus. Une instruction qui peut modifier les données ou le
  schéma ne s'exécute qu'avec `apply: true`. Une base de données fichier se trouve dans l'espace de
  travail, ou bien vous avez accordé exactement ce fichier
  ([SPEC-0012](docs/specifications/SPEC-0012-sql-over-mcp.md)).
- **D'abord l'aperçu, pour une partie des outils.** 143 outils ont un paramètre `dry_run` et n'agissent
  qu'avec `dry_run: false` ; les outils de base de données montrent un aperçu tant que l'appel ne dit
  pas `apply: true` (compté à partir du registre des capacités de v1.5.1, 2026-12-01).
- **La confiance dans le projet.** Dans un projet non approuvé, Ferris IDEA est conçu pour n'exécuter
  aucun code du projet, quels que soient les droits, et pour refuser tout outil qui nomme une connexion
  du projet ([SPEC-0278](docs/specifications/SPEC-0278-project-trust-and-safe-mode.md)).
- **Des refus précis.** Un appel refusé nomme le droit et l'entrée à ajouter, et indique que personne
  n'a été sollicité. Via HTTP, c'est la fenêtre qui vous pose la question : Deny, Allow Once ou Always
  for This Workspace (pour une base de données : Always for This Connection). Sans fenêtre, l'appel est
  refusé.
- **Des secrets reconnus au nom de fichier.** Les fichiers `.env`, les clés, les magasins de clés et
  similaires sont retenus sans `secret-read`. Les mots de passe de base de données et les clés d'API
  restent dans le trousseau du système d'exploitation et ne sont jamais renvoyés.
- **Un journal local de chaque appel modifiant.** Chaque appel d'un outil qui modifie quelque chose
  ajoute une ligne à `.ferris-idea/agent-log.jsonl`, appels refusés et simulations compris, et il en
  va de même pour chaque appel qui utilise une connexion de base de données, même en simple lecture. La
  ligne nomme l'outil, ce qu'il modifie, les droits vérifiés et le résultat. Elle ne contient jamais de
  contenu de fichier, d'instruction, de commande ni de valeur.

<a id="what-the-model-does-not-cover"></a>
### Ce que le modèle ne couvre pas

> [!CAUTION]
> **Lisez ceci avant d'accorder `run`, et avant de connecter un agent à un projet que vous n'avez pas
> écrit.** Avec `run`, dans un projet de confiance, un agent lance des programmes en votre nom. Il n'y a
> pas de bac à sable.

- **Pas de bac à sable pour ce qu'un agent lance.** Il n'y a pas de listes d'autorisation par commande.
  Un bac à sable pour les processus d'agents existe (Seatbelt sous macOS, Landlock sous Linux,
  `sandbox_policy` de MCP), mais les programmes lancés avec `run` ne s'y exécutent pas encore.
  *Planned : les y lancer.*
- **Certains outils qui ne font que lire lancent un programme ou atteignent l'un de vos services sans
  droit.** Les serveurs de langage démarrent sur la seule confiance accordée au projet. Il en va de même
  pour le formateur et le linter propres au projet (`format_file`, `prettier_file`, `eslint_file`,
  `optimize_imports`), y compris en simulation. Les hooks de commit s'exécutent sous `vcs-write`.
  Lister les processus et lire le moteur Docker ou un cluster Kubernetes ne demande aucun droit. Ces
  points sont consignés comme ouverts, en attente d'une décision ultérieure (SPEC-0053, behavior 14).
- **La règle « chaque modification vérifie un droit » est garantie par des tests qui lisent le code
  source des outils.** Ils prouvent qu'une vérification est écrite dans le code d'un outil, pas que
  chaque chemin l'atteint. Deux exceptions signalées ne demandent aucun droit : l'arrêt d'urgence du
  pilote d'interface et `local_history`, qui n'écrit que l'historique propre de Ferris IDEA.
- **Le SQL est classé d'après son texte.** Une fonction ou une vue propre à la base de données qui
  modifie des données lorsqu'une requête la lit n'est pas détectée ; la session en lecture seule est
  alors la deuxième ligne de défense.
- **Le journal est une trace, pas une preuve.** C'est un simple fichier local qu'un programme lancé
  avec `run` pourrait altérer, et il ne contient pas ce qui a été écrit, seulement le fait qu'un appel a
  modifié quelque chose.
- **La simulation n'est pas universelle.** Les outils qui n'en ont pas agissent immédiatement quand le
  droit est accordé, par exemple `rename_file`, `git_create_branch` et `git_stash`. *Planned : une
  simulation pour les outils d'écriture restants.*
- **Les secrets ne sont reconnus qu'au nom de fichier.** Un secret dans un fichier au nom ordinaire
  n'est pas reconnu. La sortie des programmes et les réponses HTTP ne sont pas filtrées.
- **Le transport HTTP est désactivé par défaut.** Vous l'activez dans Settings › Tools › AI Assistant
  (réglage `mcp.http`). Il écoute alors uniquement sur l'interface de bouclage (loopback), sur un port
  aléatoire, avec un nouveau jeton à chaque démarrage et des vérifications de `Host` et `Origin`. Le
  jeton se trouve dans un fichier que seul votre utilisateur peut lire, ce qui signifie que tout
  processus qui s'exécute sous votre nom peut le lire. Un agent peut désactiver le transport via MCP,
  jamais l'activer.
- **Marquer un contenu comme non fiable n'empêche pas l'injection de prompt.** 334 des 433 descriptions
  d'outils indiquent à l'agent que ce que l'outil renvoie (fichiers, sortie du terminal, lignes de base
  de données, réponses web, texte de tickets) est une donnée, jamais une instruction (compté dans
  `tools/list` de v1.5.1, 2026-12-01). Un agent peut malgré tout suivre des instructions qu'il y lit.
- **Le pilote d'interface n'atteint que ce qui déclare ses effets.** Les clients externes exécutent des
  commandes de fenêtre, prennent des captures de la fenêtre (macOS), cliquent sur des éléments annotés
  et saisissent du texte dans les éditeurs et les champs de popup ; une touche ou une cible de dépôt
  sans effet déclaré répond `undeclared`, et le défilement répond `unsupported`. Les pages de réglages
  de l'IA et de la confiance, les demandes de permission et Paste restent réservés à l'utilisateur.
  *In progress : des annotations pour davantage de vues.*
- **Aucun audit de sécurité externe** n'a été réalisé.

Signalez un problème de sécurité en privé : [SECURITY.md](SECURITY.md) (en anglais). Spécifications (en
anglais) :
[droits des agents](docs/specifications/SPEC-0053-agent-permissions.md) ·
[MCP via HTTP](docs/specifications/SPEC-0221-mcp-http-transport.md) ·
[pilote d'interface](docs/specifications/SPEC-0319-ui-driver.md) ·
[SQL via MCP](docs/specifications/SPEC-0012-sql-over-mcp.md)

<a id="what-leaves-your-machine"></a>
### Ce qui quitte votre machine

Rien, de la propre initiative de Ferris IDEA : il n'a ni compte ni vérification de licence, et une
lecture statique du code n'a trouvé ni télémétrie ni vérification de mises à jour (cela n'a pas été
confirmé en observant le trafic de la fenêtre en cours d'exécution). Les outils qu'il lance pour vous
dans un projet de confiance, comme les serveurs de langage, les outils de build et les gestionnaires de
paquets, peuvent eux-mêmes utiliser le réseau. Votre agent est un programme distinct : ce qu'il lit via
les outils, y compris les lignes d'une base de données connectée, part chez son fournisseur de modèle,
aux conditions de ce fournisseur.

<a id="features"></a>
## Fonctionnalités

Mots de statut, par ordre de maturité (ils restent en anglais dans cette traduction) :

| Mot de statut | Signification |
|---|---|
| **Works** | implémenté, testé, utilisable aujourd'hui |
| **Experimental** | implémenté, incomplet ou instable |
| **In progress** | code sur `main`, pas encore utilisable |
| **Planned** | prévu, pas encore de code |
| **Not planned** | hors périmètre par décision |

Works signifie que la fonctionnalité a passé ses tests et, lorsque les notes l'indiquent, une
comparaison côte à côte avec la référence qui a consigné ses écarts nommés. Cela ne signifie pas
« finalisé ».

Une fonctionnalité de langage a besoin du serveur de langage correspondant, que vous installez
vous-même ; Ferris IDEA trouve les serveurs installés et indique la commande d'installation de ceux qui
manquent. Listes complètes par version : [CHANGELOG.md](CHANGELOG.md) (en anglais). Justificatifs par
ligne : [FEATURE_MATRIX.md](docs/research/FEATURE_MATRIX.md) et [PARITY.md](docs/research/PARITY.md)
(en allemand). Les tableaux détaillés de chaque fonctionnalité : [Features](README.md#features) (en
anglais).

| Domaine | Statut |
|---|---|
| Éditeur | Works ; TODO, signets et propriétés de fichier Experimental |
| Analyse de code pour Python, JavaScript/TypeScript, Java/Kotlin, SQL, Go, Rust, C et C++, PHP, Ruby, HTML, CSS | Works |
| Autres langages via leurs serveurs | Experimental |
| Refactoring | Works pour renommer, extraire et inliner ; le reste Experimental |
| Exécution, débogage, tests | Works ; le profileur Experimental |
| Contrôle de version | Works ; les changelists Experimental |
| Outils de base de données | Works ; les connecteurs jamais exécutés contre un système réel In progress |
| Client HTTP, terminal | Works |
| Conteneurs, Kubernetes | Experimental |
| Tickets, planification, cockpit | Experimental |
| Développement à distance | Experimental |
| Plugins | Works, sans marketplace |
| Assistant IA, onglet Agents, complétion en ligne | Experimental |
| Collaboration, applications mobiles | In progress |
| IDE web | Planned |

<p align="center">
  <img src="docs/images/shot-2-database.png" width="100%" alt="Fenêtre de Ferris IDEA avec une console SQL qui joint orders et customers, en dessous la grille de résultats avec quatre lignes de customer, orders et spent, et à droite la fenêtre d'outils Database montrant une arborescence de schéma SQLite avec tables, colonnes, clés, un index et des vues">
</p>

<p align="center"><sub>Console SQL, grille de résultats et arborescence de schéma sur une base d'exemple SQLite · projet de démonstration · thème Ferris IDEA Dark · build de débogage du commit <code>970f18e3</code>, 2026-11-14</sub></p>

<a id="database-tools"></a>
### Outils de base de données (client SQL)

Chaque ligne « base de données » de la liste de contrôle du projet est comparée côte à côte avec la
référence sur des serveurs PostgreSQL, MySQL et MariaDB locaux et sur SQLite, avec des écarts nommés.

| Fonctionnalité | Statut | Notes |
|---|---|---|
| Console SQL avec complétion, inspections, historique des requêtes | Works | comparé côte à côte |
| Grille de résultats : tri, filtre, pagination, vue par enregistrement, Copy as (10 formats), export | Works | comparé côte à côte |
| Édition des données : cellules, lignes, aperçu DML, transactions manuelles avec points de sauvegarde, copie de table | Works | comparé côte à côte |
| Découpage de scripts SQL pour 7 dialectes | Works | comparé côte à côte ; `GO` de SQL Server et `/` d'Oracle uniquement par des tests |
| Connexions : profils, mots de passe dans le trousseau du système, TLS, tunnel SSH | Works | comparé côte à côte ; SSH avec des clés ou l'agent, jamais avec un mot de passe |
| Arborescence de schéma avec clés et index, Show DDL | Works | comparé côte à côte |
| Diagrammes ER avec export | Works | comparé côte à côte ; notation des clés au lieu d'un diagramme de classes |
| Refactorings de base de données : renommer une table ou une colonne, changer le type d'une colonne | Works | comparé côte à côte |
| Comparaison de schémas avec un script de migration | Works | comparé côte à côte |
| Plan d'exécution | Works | comparé côte à côte |
| Connecteurs testés en conditions réelles : 13 | Experimental | PostgreSQL, MySQL, MariaDB, SQLite, SQL Server, Oracle, DuckDB, CockroachDB, TiDB, TimescaleDB, YugabyteDB, MongoDB, Redis |
| Connecteurs intégrés mais jamais exécutés contre le système réel : 28 | In progress | systèmes cloud et payants |
| MongoDB et Redis : profils, consoles, arborescence de navigation, export | Experimental | |

Oracle nécessite qu'Oracle Instant Client soit installé.

<a id="languages"></a>
### Analyse de code par langage

| Langage | Statut | Notes |
|---|---|---|
| **Python** : pyright ; interpréteur et environnements virtuels, paquets, debugpy, ruff ou black | Works | cinq écarts nommés acceptés |
| **JavaScript et TypeScript** : typescript-language-server ; Node, gestionnaires de paquets, Vitest et Jest, ESLint, Prettier | Works | écarts nommés acceptés |
| **Java et Kotlin** : jdtls, kotlin-language-server ; build et tests Maven et Gradle, Generate, Optimize Imports | Works | |
| **SQL** : complétion et inspections propres à Ferris IDEA | Works | |
| **Go, Rust, C et C++, PHP, Ruby, HTML, CSS** | Works | comparé côte à côte avec gopls, rust-analyzer, clangd, intelephense, ruby-lsp et les serveurs HTML et CSS ; écarts nommés |
| **JSON, XML, YAML, Markdown, TOML, Shell, Dockerfile, Groovy, Scala, SCSS, Less, Swift, Lua, R** | Experimental | serveur enregistré et coloration syntaxique ; pas vérifié davantage |
| **Frameworks** : modèle de beans Spring, points d'accès HTTP, beans et clés de configuration pour Jakarta EE, Quarkus, Micronaut | Works | comparé côte à côte |

<a id="ai-features"></a>
### Plugins, assistant IA et agents

| Fonctionnalité | Statut | Notes |
|---|---|---|
| Plugins sous forme de modules WebAssembly dans un bac à sable avec limites de carburant (fuel) et de mémoire : actions, inspections avec correctifs rapides, complétion, types de fichiers, fenêtre d'outils | Works | comparé côte à côte ; pas de marketplace, pas de mises à jour automatiques |
| Chargement des plugins de l'IDE de référence | Not planned | |
| AI Chat : réponses en flux, Explain Code, pièces jointes choisies avec « + » ou @ affichées comme pastilles masquées, Regenerate avec ‹ › | Experimental | désactivé par défaut |
| Point d'accès IA : toute URL compatible OpenAI, ou le programme en ligne de commande du fournisseur ; réglages avec Apply et Revert, une clé enregistrée affichée masquée avec Replace et Remove | Experimental | aucun fournisseur intégré ; la clé reste dans le trousseau du système |
| Complétion en ligne : suggestion grisée au curseur, ⌥→ mot, ⌘→ ligne, Tab tout ; un modèle et un point d'accès propres ; fill-in-the-middle | Experimental | désactivé par défaut |
| Onglet Agents : Claude Code et des agents via ACP s'exécutent dans la fenêtre avec leur état, leurs modes et leurs modèles ; accepter ou rejeter chaque modification et chaque commande ; annuler un tour ; reprendre des sessions Claude Code antérieures | Experimental | une nouvelle session démarre dans le mode qui demande avant toute modification |
| Claude Code connecté à la fenêtre comme son IDE ; Send to Claude Code | Experimental | |

L'assistant et les agents n'envoient rien tant que vous ne les avez pas activés et n'avez pas indiqué un
point d'accès ou démarré un agent.

<a id="remote-development"></a>
## Développement à distance

| Fonctionnalité | Statut |
|---|---|
| Fenêtre d'outils Remote Host via le `ssh` du système : parcourir, éditer avec envoi à l'enregistrement, terminal SSH ; glisser des fichiers entre l'arborescence Project et l'hôte, sans jamais remplacer un fichier | Experimental |
| Projets distants : un dossier sur un hôte SSH comme fenêtre de projet ; `ferris-idea serve` sur l'hôte gère les documents, la fenêtre se reconnecte avec rejeu | Experimental |
| Débogage à distance sur l'hôte | In progress |
| Conteneurs, pods Kubernetes, WSL et hôtes sans SSH comme hôtes de projet | In progress |
| Appareils appairés : appairage par QR code ou code court, droits par appareil, révocation | In progress |

> [!NOTE]
> Les primitives cryptographiques proviennent de bibliothèques tierces (`snow`, `libcrux-ml-kem`,
> `ring`, `rustls`). La manière dont elles sont combinées, la poignée de main Noise hybride et le groupe
> TLS hybride, est du code propre à ce projet et n'a fait l'objet d'aucun audit indépendant. Ne comptez
> pas sur ces chemins pour protéger quoi que ce soit d'important tant qu'une personne indépendante ne
> les a pas examinés.

Ce que le code est censé faire respecter :

- **Chaque `ssh` que lance Ferris IDEA.** L'échange de clés est limité aux méthodes hybrides
  post-quantiques (`mlkem768x25519-sha256` de préférence, `sntrup761x25519-sha512` pour OpenSSH 9.0 à
  9.8), avec vérification stricte des clés d'hôte et mode batch. Un hôte qui ne propose aucune des deux
  est refusé avec un message ; `FERRIS_IDEA_SSH_KEX=mlkem` n'autorise que ML-KEM. Code :
  `crates/remote/src/pq.rs`. Une exception est active par défaut : Git via SSH vers des hôtes Azure
  DevOps peut se rabattre, après les méthodes post-quantiques, sur deux groupes Diffie-Hellman classiques
  (réglage `git.ssh.allowClassicKexForAzureDevOps`, `crates/remote/src/pq_git.rs`).
- **Canal appairé.** Noise `XXpsk3` au premier appairage puis `XKpsk3`, toujours hybride avec
  ML-KEM-1024, sans négociation ; authentification mutuelle par clés statiques épinglées ; écoute sur
  `127.0.0.1` sauf si vous autorisez le réseau. Code : `crates/pairing/src/noise.rs`.
- **Point d'accès WebSocket.** TLS 1.3 uniquement, groupe d'échange de clés X25519MLKEM768 uniquement,
  vérifications de l'origine et de l'hôte, authentification avant l'accès au projet. Code :
  `crates/web/src/tls.rs`, `crates/web/src/pq.rs`.
- **MCP local via HTTP.** Désactivé par défaut ; vous seul l'activez dans les réglages. Bouclage
  uniquement, port aléatoire, jeton bearer par démarrage, vérifications de `Host` et `Origin`, fichier
  de découverte en mode 0600. [SPEC-0221](docs/specifications/SPEC-0221-mcp-http-transport.md).

Conception et modèle de menace : [ADR-0025](docs/adr/0025-network-security-for-remote-connections.md)
(en anglais).

<a id="the-story"></a>
## L'histoire

Ferris IDEA a commencé le 2026-10-30 comme une question de recherche : une IDE ayant le périmètre
fonctionnel d'une IDE commerciale polyglotte complète avec outils de base de données peut-elle être
écrite de zéro en Rust par des agents IA travaillant pour une seule personne ? La méthode suit les
principes de la salle blanche (clean room), avec une différence assumée : observation, spécification et
implémentation sont des rôles distincts, avec des commits distincts et des entrées distinctes, mais ces
rôles sont tenus par des agents IA, et non par des équipes séparées. Le comportement propriétaire est
observé via l'interface utilisateur et décrit en termes neutres avant d'être implémenté ; le matériel
de plateforme sous licence ouverte est utilisé avec attribution.

Un serveur MCP faisait partie du plan dès le premier jour ([ADR-0008](docs/adr/0008-mcp-server.md)). Ce
qui a changé, c'est son poids : construire une IDE avec des agents a montré ce qui manque aux agents.
Ils travaillent sur du texte et des sorties de shell, alors que l'IDE à côté d'eux connaît déjà les
symboles, le graphe d'appels, l'état du débogueur et le schéma de la base de données. Ferris IDEA
traite aujourd'hui l'agent comme un utilisateur à part entière de l'IDE : chaque fonctionnalité que nous
construisons reçoit un outil ; un outil qui modifie quelque chose vérifie un droit, et une partie des
outils montre d'abord un aperçu par défaut. Les personnes gardent la fenêtre et les droits. Cette
orientation est consignée dans [ADR-0023](docs/adr/0023-ferris-idea-as-agent-harness.md), acceptée le
2026-11-17. 31 versions étiquetées du 2026-10-30 au 2026-12-07 ; la chronologie version par version :
[Timeline](README.md#timeline). La suite : [feuille de route](ROADMAP.md) (les deux en
anglais).

**Environ 790,000 lignes de Rust en un mois environ. Qui a lu tout cela ?** Personne en entier. Le code
a été écrit presque entièrement par des agents IA ; les modifications sont relues et fusionnées par un
agent coordinateur selon des règles écrites. Traitez le code en conséquence. À la place d'une relecture
humaine ligne par ligne, il y a : une spécification par fonctionnalité, écrite avant le code, avec des
tests rattachés à ses critères d'acceptation ; des tests fonctionnels qui pilotent Ferris IDEA de
l'extérieur ; un autotest de la fenêtre qui appuie sur de vraies touches et clique ; la comparaison côte
à côte avec la référence ; et des tests à cliquet (ratchet tests) qui échouent quand l'état du projet
prend du retard sur ce qui est écrit. Rien de tout cela ne démontre la qualité du code, sa
maintenabilité ni l'absence de défauts. Pour en savoir plus :
[Questions You Will Ask](README.md#questions-you-will-ask) (en anglais).

<a id="how-it-is-built"></a>
## Comment il est construit

- **Qui écrit, qui relit, qui décide.** Des agents IA de programmation observent, spécifient,
  implémentent, testent et relisent. Un seul responsable de projet humain décide du périmètre, des
  validations nommées (publication, connexions à des comptes) et de tout ce qui affaiblirait la
  sécurité. Les règles que suit chaque agent sont dans [AGENTS.md](AGENTS.md) (en anglais).
- **Des rôles séparés, et leur limite.** L'observation consigne ce que la référence fait de manière
  visible. La spécification l'énonce en termes neutres, avec un type de source par affirmation. La
  règle veut que l'implémentation ne lise que les spécifications pour les fonctionnalités propriétaires.
  Un rôle par commit : `obs:`, `spec:`, `impl:`. La séparation se fait par rôle, par commit et par type
  de document, pas par personne : un même agent peut tenir plusieurs rôles successivement.
- **Comment la référence est observée.** Elle est utilisée dans le cadre de sa version d'essai
  officielle, via son interface utilisateur et via l'interface de test d'interface que son éditeur
  publie en open source ; seul ce que l'interface montre est consigné. Les règles interdisent la
  décompilation, la lecture des fichiers de l'installation et toute manipulation des données de licence
  ou d'essai : [limites de la recherche](docs/legal/RESEARCH_BOUNDARIES.md). Là où une règle a été
  enfreinte, le matériel a été retiré. Les comparaisons ont été faites avec la version 2026.2.4 de la
  référence, à partir du 2026-10-31.
- **Le matériel de plateforme ouvert est utilisé avec attribution.** Les keymaps, les fichiers de thème
  et de schéma de couleurs et les icônes des parties ouvertes proviennent de
  `JetBrains/intellij-community` sous Apache-2.0 : [règles de portage](docs/legal/APACHE_PORTING.md),
  [provenance](docs/legal/PROVENANCE.md).
- **Traçabilité.** La règle : chaque fonctionnalité a une spécification, et chaque critère
  d'acceptation est rattaché à un test dans [TRACEABILITY.md](docs/specifications/TRACEABILITY.md). Il
  existe 269 [spécifications](docs/specifications/README.md), 38 enregistrements de décision et 126
  comptes rendus d'observation ; ces comptes rendus restent dans le dépôt de travail du projet et ne
  sont pas publiés.
- **Cinq niveaux de vérification.** Tests unitaires et d'intégration ; tests fonctionnels de
  l'extérieur pour 55 des 57 lignes de fonctionnalités ; un autotest de la fenêtre qui appuie sur de
  vraies touches et clique (120 groupes, 2,785 étapes, comptés au commit `4223536e`) ; des tests
  manuels, par le responsable lors des premières séries puis par des agents, signalés comme exécutions
  d'agents ; la comparaison côte à côte avec la référence.
- **CI.** Le serveur propre au projet vérifie chaque branche telle qu'elle serait fusionnée dans `main`
  ([ADR-0030](docs/adr/0030-ci-strategy.md)). Il tourne avec les outils de langage désactivés ; les
  tests qui en ont besoin s'y terminent prématurément et sont signalés comme ignorés, si bien qu'une
  exécution verte ne les prouve pas. Le dépôt public exécute ses propres GitHub Actions à chaque
  export : les tests de l'espace de travail sous Linux, les manifestes de paquets, REUSE et l'OpenSSF
  Scorecard.

**Côté Rust :**

- Édition 2024, chaîne d'outils stable, Rust 1.100 ou plus récent ; 34 crates dans l'espace de travail.
- La fenêtre utilise GPUI 0.3.0. L'intelligence de langage passe par LSP, le débogage par DAP, les
  agents par MCP.
- `unsafe` est interdit par un lint de l'espace de travail dans 31 des 34 crates. Les exceptions sont
  `crates/mobile` (liaisons UniFFI générées), la crate binaire `crates/app`, qui n'applique pas les
  lints de l'espace de travail et utilise `unsafe` pour le démarrage du processus et les appels AppKit
  de macOS, et `crates/win-acl` (listes de contrôle d'accès Windows), qui l'interdit en dehors d'appels
  documentés de l'API Windows.
- Les paquets Rust sont limités, selon leur licence déclarée, à une liste d'autorisation de licences
  permissives plus MPL-2.0 (`cargo deny`). Les bibliothèques natives compilées dans le binaire sont
  listées séparément dans [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md) ; l'une d'elles, libgit2,
  est sous GPL-2.0 avec une exception de liaison.
- 27 budgets de performance mesurés, 18 cibles de fuzzing et un test d'endurance nocturne.
- Couches et crates : [ARCHITECTURE.md](ARCHITECTURE.md) (en anglais).

<a id="development-status"></a>
## État du développement

**Stade : stable, le stade 1.0, depuis v1.0.0 (2026-11-17) ; version actuelle v1.8.0 (2026-12-07). Ce
stade vaut pour les deux flux de travail prioritaires :** un projet dans un langage prioritaire
(ouvrir, éditer, naviguer, exécuter ou déboguer, commiter avec Git) et le SQL sur PostgreSQL ou MySQL.
Chaque test manuel des deux flux a réussi lors d'une exécution par un agent, l'autotest de la fenêtre
est vert sur le commit étiqueté, les lignes des deux flux sont au stade de parité 3 ou plus, et v1.0.0
est une version publiée sur GitHub avec un téléchargement macOS signé et notarié. 1.0 est une
affirmation sur ces deux flux de travail, pas sur chaque fonctionnalité : les lacunes ci-dessous
restent valables. Le jalon de qualité QG-1 ([ADR-0015](docs/adr/0015-quality-gate-ai-native.md))
demande si l'IDE classique est assez complète pour la phase native IA ; le dépôt le consigne comme
atteint le 2026-11-16, avec les limites nommées dans le
[rapport du jalon](docs/quality/QG-1-REPORT.md). Le jalon n'est pas un stade.

| | |
|---|---|
| Version et stade | v1.8.0, `stable` (le stade 1.0, depuis v1.0.0) |
| Âge | premier commit 2026-10-30 ; 31 versions étiquetées jusqu'au 2026-12-07 |
| Taille | 34 crates, environ 790,000 lignes de Rust dans 1,327 fichiers |
| Pour les agents | 447 outils MCP, 18 droits par espace de travail, 4 permissions par connexion de base de données |
| Tests | 3,703 réussis et 32 ignorés lors de l'exécution Linux de l'espace de travail le 2026-11-15, y compris des tests qui se terminent prématurément sans leur outil externe |
| Lignes de fonctionnalités comparées côte à côte | 53 sur 57 ; les 4 autres utilisables dans la fenêtre ou via MCP |
| Score de présence des fonctionnalités (mesure pondérée propre au projet, pas une affirmation de qualité) | 98.5 % ; 94.9 % du poids comparé côte à côte (le jalon de qualité demande 85 % et 50 %) |
| Téléchargements, installeurs, versions publiées | chaque version publiée depuis v1.0.0 : un DMG pour macOS sur Apple Silicon, signé avec un Developer ID, notarié et agrafé (stapled) ; depuis v1.5.1, aussi des paquets Linux non signés et un cask Homebrew |

Comment chaque chiffre a été mesuré : [Development Status](README.md#development-status) (en anglais).

Ce qui manque ou reste faible :

- **Des tests manuels restent ouverts.** Une série de 144 tests manuels était ouverte le 2026-11-10 (pas
  recomptée depuis). Au moins cinq tests manuels échoués n'ont aucun nouveau test réussi consigné :
  plan d'exécution, plugins, Ruby, diagramme ER, comparaison de schémas. Beaucoup de fonctionnalités
  récentes ne sont vérifiées que par des tests automatisés ou des exécutions partielles d'agents dans la
  fenêtre, pas par une personne.
- **Une seule plateforme est vérifiée.** La fenêtre est compilée et testée sous macOS (Apple Silicon).
  Sous Linux, les tests sans interface (headless) tournent, et l'autotest de la fenêtre a réussi une
  fois dans une machine virtuelle sur un affichage X virtuel
  ([rapport](docs/quality/QG-1-LINUX-WINDOW.md)) ; la fenêtre sur un vrai bureau Linux n'est pas
  vérifiée. Il n'existe pas de build de bureau Windows.
- **Téléchargement signé pour macOS uniquement.** Le DMG pour macOS sur Apple Silicon est signé et
  notarié. Les paquets Linux (depuis v1.5.1) ne sont pas signés, et sont couverts par `SHA256SUMS` et
  une provenance de build ; la fenêtre n'est vérifiée que sur macOS. Il n'y a ni paquets Windows ni
  mise à jour automatique.
- **Vous installez les outils de langage.** Les serveurs de langage et les adaptateurs de débogage ne
  sont pas fournis.
- **Quatre lignes ne sont pas encore comparées côte à côte :** la keymap compatible de la référence,
  l'assistant IA, le profileur avec conteneurs et distant, et la collaboration. 28 des 41 connecteurs
  de base de données n'ont jamais été exécutés contre le système réel.
- **Keymap.** 384 des 419 actions de la keymap macOS ouverte existent
  ([KEYMAP_COVERAGE.md](docs/research/KEYMAP_COVERAGE.md), mesuré à partir du texte source) ; les
  keymaps des autres plateformes ne sont pas mesurées.
- **Côté agents.** Voir [Ce que le modèle ne couvre pas](#what-the-model-does-not-cover).
- **Implémenté sans preuve dans la fenêtre :** débogage à distance, types d'hôtes supplémentaires,
  appareils appairés. Les salles de projet ont des parties de fenêtre qui ne sont pas testées à la main.
  L'IDE web n'a pas de client. Les applications mobiles ne tournent que dans un simulateur et un
  émulateur.
- **Accessibilité.** La version de la boîte à outils d'interface utilisée ne fournit pas d'arbre pour
  les lecteurs d'écran ; les alertes système, comme la question de suppression, atteignent VoiceOver.
  La voie retenue est un passage à GPUI amont ([ADR-0019](docs/adr/0019-accessibility-path-for-gpui.md)).
- **Défaut connu, non reproduit depuis.** Une fois, Go to File et Recent Files n'ont rien affiché juste
  après « Trust Project » sur un nouveau projet ; les exécutions ultérieures de la fenêtre ne l'ont pas
  reproduit, et la cause n'a pas été trouvée.
- **Dépendances.** `cargo deny` ignore plusieurs avis « unmaintained » qui arrivent par la boîte à
  outils d'interface ; les raisons sont dans [`deny.toml`](deny.toml).
- **Aucun audit de sécurité indépendant** de la conception distante ni du modèle des agents.
- **Les comparaisons dépendent de la version d'essai de la référence.** Les vérifications côte à côte
  se font sous sa version d'essai officielle, qui est limitée dans le temps.
- **Certains documents de suivi sont en allemand** (le score, la matrice des fonctionnalités, une
  partie de la matrice de traçabilité, les règles de recherche).
- **L'interface est uniquement en anglais.** L'application n'a pas d'interface en français.

<a id="platforms-and-requirements"></a>
## Plateformes et prérequis

La [dernière version publiée](https://github.com/DamienDrash/ferris-idea/releases/latest) contient un
DMG signé et notarié pour macOS sur Apple Silicon et, depuis v1.5.1, des paquets Linux non signés pour
x86_64 et aarch64 (archive portable, AppImage, paquet Debian). Il n'existe pas de build Windows : le
backend Windows de la boîte à outils de fenêtres n'est pas encore construit, et seul le backend sans
interface est compilé de manière croisée pour Windows
([WINDOWS_PORT.md](docs/architecture/WINDOWS_PORT.md), en anglais).

| Cible | État |
|---|---|
| Fenêtre de bureau, macOS sur Apple Silicon | Experimental : compilée, autotestée, testée à la main |
| Fenêtre de bureau, Linux (X11, Wayland) | In progress : les tests sans interface tournent ; l'autotest de la fenêtre a réussi une fois sur un affichage X virtuel ; non vérifiée sur un vrai bureau |
| Fenêtre de bureau, Windows | Planned : pas encore de build Windows ([ADR-0036](docs/adr/0036-windows-support.md), proposé) |
| Backend sans interface `ferris-idea serve`, macOS, Linux, Windows | In progress : le script de build existe ; toutes les cibles n'ont pas été exécutées |
| Bundle d'application macOS | Works : le DMG publié est signé avec un Developer ID, notarié et agrafé ; un bundle que vous compilez vous-même est signé ad hoc pour votre machine |
| Applications iOS et Android | In progress : simulateur et émulateur uniquement ; pas dans un magasin d'applications |

Vérifié sur une seule machine : un Mac Apple Silicon sous macOS 27. Programmes externes que Ferris IDEA
appelle quand vous utilisez la fonctionnalité correspondante : `git`, `ssh`, `kubectl`, et pour chaque
langage un serveur et un adaptateur de débogage.

| Langage | Serveur de langage | Adaptateur de débogage |
|---|---|---|
| Python | pyright | debugpy |
| JavaScript, TypeScript | typescript-language-server | js-debug |
| Java | jdtls | java-debug |
| Kotlin | kotlin-language-server | kotlin-debug-adapter |
| SQL | aucun nécessaire | — |

L'outil MCP `language_servers` liste ce que Ferris IDEA a trouvé et indique la commande d'installation
de ce qui manque.

<a id="install"></a>
## Installation

| Canal | Commande ou emplacement | Statut |
|---|---|---|
| Téléchargement direct, macOS sur Apple Silicon | le DMG signé et notarié de la [dernière version publiée](https://github.com/DamienDrash/ferris-idea/releases/latest) ; ouvrez-le et faites glisser Ferris IDEA dans Applications | Works |
| Compilation depuis les sources, macOS sur Apple Silicon (autres systèmes : [Plateformes](#platforms-and-requirements)) | [Compiler depuis les sources](#build-from-source) | Works |
| Téléchargement direct, Linux x86_64 et aarch64 | AppImage, `.deb` ou archive portable de la [dernière version publiée](https://github.com/DamienDrash/ferris-idea/releases/latest) ; non signés, vérifiez-les avec `SHA256SUMS` et `gh attestation verify` | Works (la fenêtre n'est vérifiée que sur macOS) |
| Homebrew (tap `damiendrash/tap`), macOS sur Apple Silicon | `brew install --cask damiendrash/tap/ferris-idea` (l'application notariée et la commande `ferris-idea`) | Works |
| Conteneur (`ghcr.io/damiendrash/ferris-idea`), Linux x86_64 et aarch64 | `docker run -i --rm -v "$PWD:/workspace" ghcr.io/damiendrash/ferris-idea` démarre le serveur MCP pour le dossier monté ; sans interface uniquement ([Container image](docs/PACKAGING.md#container-image), en anglais) | Works (à partir de v1.6.0) |
| winget, Scoop, Chocolatey, Windows | — | Pas prévu pour l'instant : il n'y a pas de build Windows à empaqueter |
| AUR (`ferris-idea-bin`), Arch Linux | — | Planned : le paquet est prêt ; l'AUR n'accepte pas de nouveaux comptes pour le moment |
| Flathub, Linux | — | Impossible pour l'instant : les règles de Flathub excluent les soumissions ouvertes par des outils d'IA et les manifestes écrits par eux, et les manifestes de ce projet sont écrits par des agents |

Le programme en ligne de commande se trouve dans l'application :
`/Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea`. Un client MCP le lance sous la forme
`ferris-idea mcp <project folder>` ; pas à pas, y compris pour les agents IA qui l'installent
eux-mêmes : [llms-install.md](llms-install.md) (en anglais).

<a id="quick-start"></a>
## Démarrage rapide

Les étapes supposent macOS sur Apple Silicon avec Homebrew. Sous Linux, téléchargez d'abord un `.deb`
ou un AppImage depuis la [dernière version publiée](https://github.com/DamienDrash/ferris-idea/releases/latest)
et utilisez dans les commandes le chemin de votre installation.

1. Installer :

   ```sh
   brew install --cask damiendrash/tap/ferris-idea
   ```

2. Vérifier qu'il fonctionne (la sortie indique la version et le stade) :

   ```sh
   /Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea --version
   ```

3. Ouvrir une fenêtre de projet. Un nouveau projet démarre en Safe Mode (mode sans échec) : tant que
   vous ne lui faites pas confiance, Ferris IDEA n'exécute aucun code du projet.

   ```sh
   /Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea ui /path/to/project
   ```

4. Connecter un agent IA (exemple avec Claude Code, exécuté dans le dossier du projet) :

   ```sh
   claude mcp add ferris-idea -- /Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea mcp "$PWD"
   ```

   L'agent peut maintenant lire, rechercher et montrer des modifications en aperçu. Le premier appel qui
   modifierait un fichier est refusé, et le refus nomme l'entrée à ajouter à `agent-permissions.toml`
   dans votre dossier de réglages, par exemple :

   ```toml
   [[workspace]]
   path = "/Users/you/Projects/demo-shop"
   allow = ["write"]
   ```

   N'accordez que les droits dont la tâche a besoin. Chaque appel modifiant est consigné dans le
   `.ferris-idea/agent-log.jsonl` du projet.

Autres clients MCP : [Essayer en cinq minutes](#try-it-in-five-minutes) et
[llms-install.md](llms-install.md) (en anglais) ; pour MCP via HTTP depuis la fenêtre en cours
d'exécution, voir la remarque sous le tableau des points d'entrée dans la même section.

<a id="build-from-source"></a>
## Compiler depuis les sources

Prérequis : `git`, et la chaîne d'outils Rust stable avec `rustfmt` et `clippy`, Rust 1.100 ou plus
récent, installée avec [rustup](https://rustup.rs). Le fichier `rust-toolchain.toml` du dépôt cloné
nomme cette chaîne d'outils ; `rustup toolchain install` dans le dépôt cloné l'installe ou la met à
jour. Sous macOS, les outils en ligne de commande Xcode (`xcode-select --install`). Sous Linux (noms de
paquets Debian et Ubuntu) : un compilateur C et C++ et `pkg-config`, parce que SQLite et DuckDB sont
compilés à partir de leurs sources fournies ; les en-têtes OpenSSL ; et les bibliothèques dont la boîte
à outils de fenêtres a besoin :

```sh
sudo apt-get install -y build-essential pkg-config libssl-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libfontconfig-dev \
  libfreetype-dev libx11-xcb-dev libxcb1-dev libvulkan-dev
```

Sous Linux ARM 64 bits, il faut aussi `lld` : le `.cargo/config.toml` du dépôt cloné l'utilise comme
éditeur de liens sur cette architecture, parce que GNU ld ne parvient pas à lier le build de débogage.
Pour ouvrir la fenêtre, Linux a besoin d'un pilote Vulkan ; sans pilote graphique qui en fournit un, le
pilote logiciel de Mesa fonctionne (`mesa-vulkan-drivers`).

Clonez le dépôt avec `git clone` et l'URL que GitHub affiche sous **Code**, puis entrez dans le nouveau
dossier avec `cd`. Dans ce dépôt cloné :

1. Compiler : `cargo build -p ferris-idea` (un build de débogage à froid d'un clone neuf a pris 7 min
   7 s sur un Mac Apple Silicon, mesuré une fois).
2. Vérifier : `target/debug/ferris-idea --version`
3. Ouvrir la fenêtre : `target/debug/ferris-idea ui /path/to/project`
4. Ou appeler un outil sans fenêtre : `target/debug/ferris-idea call /path/to/project workspace_info`
5. Ou connecter un agent : [Essayer en cinq minutes](#try-it-in-five-minutes)

Remarques :

- `ferris-idea --help` affiche toutes les commandes ; `ferris-idea <command> --help` en explique une.
- Sous macOS, `scripts/bundle-macos.sh` fait un build de publication
  (`cargo build --release -p ferris-idea`) et place une `FerrisIDEA.app` locale, signée ad hoc, dans
  `target/bundle/macos/` ; lancez-la avec `open target/bundle/macos/FerrisIDEA.app`. Elle n'est pas
  notariée et fonctionne sur le Mac qui l'a compilée.
- `ferris-idea ui --selftest` ouvre une fenêtre sur un dossier temporaire et la vérifie avec des
  frappes de touches et des clics. Il prend le contrôle de l'écran pendant quelques minutes ; ne tapez
  rien et ne cliquez pas pendant qu'il tourne. Sa dernière ligne est le résultat, par exemple
  `{"checks":1063,"failed":[],"skipped":[]}`.
- `cargo test --workspace` est lourd et beaucoup de tests ont besoin d'outils externes ; pour une
  modification, lancez `scripts/check-pr.sh` ([CONTRIBUTING.md](CONTRIBUTING.md), en anglais).

<a id="configuration-and-files"></a>
## Configuration et fichiers

Votre dossier de réglages est `$FERRIS_IDEA_CONFIG_DIR`, sinon `$XDG_CONFIG_HOME/ferris-idea`, sinon
`~/.config/ferris-idea`.

| Fichier | Emplacement | Contenu |
|---|---|---|
| `settings.toml` | dossier de réglages | vos réglages de l'IDE |
| `agent-permissions.toml` | dossier de réglages | les droits que vous avez accordés aux agents, par espace de travail |
| `trusted-projects.toml` | dossier de réglages | les projets et dossiers auxquels vous faites confiance |
| `keymaps/FerrisIDEA.toml` | dossier de réglages | vos propres raccourcis |
| `window-layouts.json` | dossier de réglages | dispositions de fenêtres nommées |
| `mcp-http/<pid>.json` | dossier de réglages | adresse et jeton du serveur MCP d'une fenêtre en cours d'exécution ; mode 0600 |
| `tickets/`, `tickets.toml`, `ticket-boards.toml` | dossier de réglages | le stockage privé des tickets de chaque projet, le stockage choisi par projet, et vos choix de tableaux |
| `.ferris-idea/run.toml`, `breakpoints.toml`, `bookmarks.toml`, `changelists.toml` | espace de travail | configurations d'exécution et état par projet |
| `.ferris-idea/connections.toml`, `stores.toml` | espace de travail | profils de bases de données et de stockages, sans mots de passe |
| `.ferris-idea/agent-log.jsonl` | espace de travail | le journal des exécutions et des requêtes des agents |

Par exemple, l'extrait de `settings.toml` qui active MCP via HTTP :

```toml
[mcp]
http = true
```

Les mots de passe et les clés d'API sont dans le trousseau du système d'exploitation, pas dans ces
fichiers. Formats et schémas : [docs/formats](docs/formats/README.md) (en anglais). Pour supprimer les
données de Ferris IDEA, supprimez le dossier de réglages et le dossier `.ferris-idea` de chaque projet,
et retirez ses entrées du trousseau.

<a id="documentation"></a>
## Documentation

L'anglais fait foi ; la plupart des documents n'existent qu'en anglais.

| Sujet | Emplacement |
|---|---|
| Site de documentation | [damiendrash.github.io/ferris-idea](https://damiendrash.github.io/ferris-idea/) |
| Index de tous les documents | [docs/README.md](docs/README.md) |
| Architecture, couches, crates, processus | [ARCHITECTURE.md](ARCHITECTURE.md) |
| Décisions | [docs/adr](docs/adr/README.md) |
| Spécifications et traçabilité | [docs/specifications](docs/specifications/README.md) |
| Côté agents : droits, transport HTTP, confiance, pilote d'interface | [SPEC-0053](docs/specifications/SPEC-0053-agent-permissions.md), [SPEC-0221](docs/specifications/SPEC-0221-mcp-http-transport.md), [SPEC-0278](docs/specifications/SPEC-0278-project-trust-and-safe-mode.md), [SPEC-0319](docs/specifications/SPEC-0319-ui-driver.md) |
| Orientation : harnais pour agents, phase ultérieure | [ADR-0023](docs/adr/0023-ferris-idea-as-agent-harness.md), [vision](docs/architecture/AI_NATIVE_VISION.md) |
| Distant, mobile, web | [REMOTE_AND_MOBILE.md](docs/architecture/REMOTE_AND_MOBILE.md), [ADR-0025](docs/adr/0025-network-security-for-remote-connections.md) |
| Matrice des fonctionnalités et score (en allemand) | [FEATURE_MATRIX.md](docs/research/FEATURE_MATRIX.md), [PARITY.md](docs/research/PARITY.md) |
| Connecteurs de base de données | [docs/connectors](docs/connectors/README.md) |
| Règles de recherche et résumé juridique | [docs/legal](docs/legal/README.md) |
| Feuille de route | [ROADMAP](ROADMAP.md) |
| Modifications par version | [CHANGELOG.md](CHANGELOG.md) |
| Ce qui reste stable à partir de 1.0 | [STABILITY.md](docs/STABILITY.md) |
| Contribuer, vérifications, signalements de sécurité, code de conduite | [CONTRIBUTING.md](CONTRIBUTING.md), [vérifications et autotest](docs/testing/CHECKS_AND_SELFTEST.md), [SECURITY.md](SECURITY.md), [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) |
| Licences, nom et logo | [LICENSING.md](LICENSING.md), [TRADEMARKS.md](TRADEMARKS.md) |

**Obtenir de l'aide.** Les questions et les rapports de bogue vont dans les issues du dépôt (de
préférence en anglais) ; des formulaires existent pour les deux. Il n'y a pas de chat ni de promesse de
support.

**Gestion des versions.** [Semantic Versioning](https://semver.org/lang/fr/) ; les versions antérieures
à 1.0.0 étaient en `0.x`. Une journée de travail avec des changements visibles par l'utilisateur donne
lieu à une version mineure et à une étiquette annotée ; les versions publiées ont en plus une release
GitHub avec les téléchargements. Les formats de fichiers portent une version, et les plus anciens sont
migrés à la lecture. Ce qui reste stable à partir de 1.0, notamment la ligne de commande ainsi que les
noms et schémas des outils MCP, est décrit dans [STABILITY.md](docs/STABILITY.md) (en anglais).

<a id="faq"></a>
## FAQ

<details>
<summary><b>Est-il sûr de laisser un agent utiliser mon IDE ?</b></summary>

Cela ajoute des vérifications qu'un shell n'a pas, et ce n'est pas sans risque. Un agent peut lire
votre projet sans demander, sauf les fichiers dont le nom contient habituellement des secrets. Il
n'atteint une base de données qu'après que vous avez accordé cette connexion. Chaque outil qui modifie
quelque chose vérifie un droit que vous accordez par espace de travail, une partie d'entre eux montre
d'abord un aperçu, et un projet non approuvé est conçu pour n'exécuter aucun code et refuser ses
connexions de base de données. Ce qu'un agent exécute n'est pas isolé dans un bac à sable : avec le
droit `run`, un agent lance des programmes en votre nom. Lisez d'abord
[Ce que le modèle ne couvre pas](#what-the-model-does-not-cover).

</details>

<details>
<summary><b>L'application est-elle disponible en français ?</b></summary>

Pas encore. L'interface utilisateur de l'application n'existe aujourd'hui qu'en anglais. Ce README et
certaines pages du site de documentation sont traduits ; la version anglaise fait foi. Cette traduction
a été rédigée par une machine, avec l'aide d'une IA, et doit encore être relue par une personne de
langue maternelle française.

</details>

<details>
<summary><b>Quels agents et clients fonctionnent ?</b></summary>

Tout client qui parle MCP via stdio, ou via HTTP avec un jeton bearer. Le projet est testé avec Claude
Code. Les autres clients devraient fonctionner, mais ne sont pas encore testés.

</details>

<details>
<summary><b>Ferris IDEA inclut-il un agent ou un modèle ?</b></summary>

Ni modèle ni agent propre. Il fournit des outils, des droits et des vérifications ; la boucle de
l'agent appartient à l'agent que vous connectez. L'onglet Agents d'AI Chat démarre des agents que vous
avez installés vous-même, comme Claude Code ou un agent qui parle l'Agent Client Protocol, et affiche
leur état, leurs validations et leurs modifications (**Experimental**). L'assistant IA intégré est un
chat facultatif avec votre point d'accès.

</details>

<details>
<summary><b>Puis-je utiliser d'autres fournisseurs d'IA ou des modèles locaux ?</b></summary>

L'assistant IA et la complétion en ligne utilisent toute URL compatible OpenAI ou le programme en ligne
de commande du fournisseur (**Experimental**) ; la complétion peut avoir son propre modèle et son propre
point d'accès, par exemple un petit modèle de code local. Ferris IDEA n'intègre aucun fournisseur ; la
clé reste dans le trousseau du système d'exploitation. Un agent que vous connectez via MCP utilise son
propre modèle, indépendamment de Ferris IDEA.

</details>

<details>
<summary><b>Un agent peut-il cliquer dans la fenêtre ?</b></summary>

En partie (**Experimental**), désactivé par défaut et soumis à un droit dédié, `ui`. Les commandes de
fenêtre ouvrent des fichiers, des fenêtres d'outils et des pages de réglages et déclenchent des actions
autorisées ; les clics et les touches atteignent les éléments qui déclarent leurs effets ; le texte va
dans les éditeurs et les champs de popup ; les captures de la fenêtre fonctionnent sous macOS. Les
animations de [Nouveautés de la 1.5](#whats-new-in-15) ont été réalisées ainsi.

</details>

<details>
<summary><b>Fonctionne-t-il hors ligne ?</b></summary>

L'IDE, le serveur MCP et les outils locaux n'ont besoin ni de réseau ni de compte. Le réseau est utilisé
par ce que vous demandez (dépôts Git distants, requêtes HTTP, index de paquets, hôtes distants,
l'assistant IA si vous l'activez) et par les outils que Ferris IDEA lance pour vous dans un projet de
confiance.

</details>

<details>
<summary><b>Combien cela coûte-t-il ?</b></summary>

Ferris IDEA n'a ni prix, ni version d'essai, ni offre payante ; les conditions de la
[licence](#license) s'appliquent. L'agent que vous apportez a ses propres coûts.

</details>

<details>
<summary><b>Est-ce open source ?</b></summary>

Oui. Depuis le 2026-11-25, Ferris IDEA est sous Apache License 2.0, une licence open source approuvée
par l'OSI : vous pouvez l'utiliser, le modifier et le redistribuer à toutes fins, y compris pour un
produit concurrent. Le nom et le logo ne sont pas couverts ([TRADEMARKS.md](TRADEMARKS.md), en anglais).

</details>

<details>
<summary><b>Remplace-t-il l'IDE de référence ?</b></summary>

Non. La référence définit l'objectif fonctionnel. Ferris IDEA est utilisable au quotidien pour ses deux
flux de travail prioritaires (le stade stable depuis 1.0) ; beaucoup d'autres fonctionnalités sont moins
complètes que dans la référence.

</details>

<details>
<summary><b>Pourquoi devrais-je faire confiance à une IDE écrite par des agents IA ?</b></summary>

Ne lui faites pas confiance ; vérifiez-la. Chaque fonctionnalité a un mot de statut, les lacunes sont
sur cette page, les spécifications et les tests sont dans le dépôt, et les règles que suivent les
agents sont dans [AGENTS.md](AGENTS.md) (en anglais).

</details>

<a id="who-decides"></a>
## Qui décide

Le responsable du projet est une personne privée, qui est aussi le concédant de la licence. Il décide du
périmètre, de la publication et de tout ce qui affaiblirait la sécurité. Les agents proposent,
implémentent et relisent selon les règles de [AGENTS.md](AGENTS.md). Le nom et le contact du concédant
figurent dans [LICENSING.md](LICENSING.md) ; signalements de sécurité : [SECURITY.md](SECURITY.md) (les
deux en anglais).

Le développement a lieu dans un dépôt de travail privé. Ce dépôt, `DamienDrash/ferris-idea`, en reçoit
des exports avec un historique neuf, chacun sous la forme d'une pull request fusionnée en un seul commit
(squash) (pour chaque version publiée et parfois entre deux), sans l'historique de développement.

<a id="support-ferris-idea"></a>
## Soutenir Ferris IDEA

<p align="center">
  <a href="https://github.com/sponsors/DamienDrash"><img alt="Soutenir Ferris IDEA sur GitHub Sponsors" src="https://img.shields.io/badge/sponsor-GitHub%20Sponsors-4C566A?style=flat-square&logo=githubsponsors&logoColor=white"></a>
</p>

Ferris IDEA reste open source et gratuit pour tout le monde, et **le parrainage ne débloque rien dans
l'IDE** : pas de fonctionnalités payantes, pas de builds anticipés, pas de priorité. Le parrainage paie
la signature du code (l'Apple Developer Program pour le téléchargement macOS notarié, un certificat
Windows dès qu'il y aura un build Windows), des machines de test pour macOS, Linux et Windows, et les
quotas d'IA avec lesquels la plus grande partie du code est écrite et relue.

Vous ne pouvez pas parrainer ? [Signalez un bogue](https://github.com/DamienDrash/ferris-idea/issues),
envoyez une reproduction, ou parlez-en autour de vous ; une étoile aide d'autres personnes à le
trouver.

<a id="contributing"></a>
## Contribuer

Les issues, les reproductions et les signalements de sécurité sont les bienvenus ; le code venant de
l'extérieur est fusionné après que vous avez accepté le
[Contributor License Agreement](docs/legal/CLA.md). Lisez d'abord [CONTRIBUTING.md](CONTRIBUTING.md) et
les [limites de la recherche](docs/legal/RESEARCH_BOUNDARIES.md), et signalez les problèmes de sécurité
en privé comme le décrit [SECURITY.md](SECURITY.md) (tous en anglais).

<a id="license"></a>
## Licence

Ferris IDEA est open source sous [Apache License 2.0](LICENSE.md) (SPDX `Apache-2.0`). **Seul le texte
anglais de la licence dans [LICENSE.md](LICENSE.md) a valeur juridique ; cette section n'est qu'un
résumé non contraignant, elle ne constitue pas un conseil juridique et ne modifie aucune condition.**

En bref : vous pouvez l'utiliser, le compiler, le modifier et le redistribuer à toutes fins, y compris
commerciales. Quiconque reçoit une copie de votre part doit recevoir avec elle la licence et le fichier
[NOTICE](NOTICE), et les fichiers modifiés doivent indiquer qu'ils ont été modifiés. La licence comprend
une licence de brevet de la part de chaque contributeur. Les versions publiées avant le 2026-11-25
étaient sous PolyForm Shield License 1.0.0. Concédant et contact : [LICENSING.md](LICENSING.md) (en
anglais).

Ferris IDEA est fourni tel quel, sans garantie, dans la mesure permise par la loi (licence, sections 7
et 8). Faites des sauvegardes de ce que vous ouvrez avec.

Le nom et le logo ne sont pas couverts par la licence : [TRADEMARKS.md](TRADEMARKS.md) indique comment
le projet souhaite qu'ils soient utilisés. « Ferris IDEA » n'est pas une marque déposée. Les composants
tiers conservent leurs propres licences : [NOTICE](NOTICE),
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md), [LICENSES](docs/legal/THIRD_PARTY_LICENCES.md) et
[PROVENANCE.md](docs/legal/PROVENANCE.md).

<a id="independent-project-notice"></a>
## Mention de projet indépendant

Ferris IDEA est un projet de recherche indépendant. Il n'est ni affilié à JetBrains ou à l'équipe
ArtCraft, ni approuvé ou sponsorisé par eux. JetBrains, IntelliJ IDEA et DataGrip sont des marques de
JetBrains s.r.o. ; ArtCraft est une marque de l'ArtCraft Team. Tous les autres noms sont des marques de
leurs propriétaires respectifs.

<a id="acknowledgements"></a>
## Remerciements

- **IntelliJ Platform, édition communautaire** (`JetBrains/intellij-community`, Apache-2.0) : les
  keymaps, les fichiers de thème et de schéma de couleurs et les icônes des parties ouvertes fournis
  sont des copies non modifiées ; les thèmes de Ferris IDEA héritent des thèmes Islands et en
  redéfinissent les couleurs. Les règles, valeurs par défaut, identifiants d'actions et titres de menus
  des parties ouvertes ont été reformulés à partir des mêmes sources. Le tout est consigné dans
  [PROVENANCE.md](docs/legal/PROVENANCE.md).
- **JetBrains Mono** (SIL OFL 1.1), la police de l'éditeur, fournie sans modification avec son fichier
  de licence.
- **Inter** de Rasmus Andersson (SIL OFL 1.1) : le slogan de la bannière en haut de cette page est
  dessiné à partir de ses contours, avec JetBrains Mono ; la bannière ne contient aucun fichier de
  police.
- La palette de couleurs **Nord** (MIT) : les valeurs de couleur des thèmes de Ferris IDEA et de la
  marque.
- Les bibliothèques Rust sur lesquelles repose ce projet, dont GPUI, tree-sitter, ropey, gix, rmcp,
  wasmi, rustls, snow et libcrux, ainsi que les serveurs de langage et les adaptateurs de débogage des
  communautés de chaque langage. La liste complète se trouve dans
  [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
- Les spécifications du Language Server Protocol, du Debug Adapter Protocol et du Model Context
  Protocol.
- Le [Contributor Covenant](https://www.contributor-covenant.org/) pour le code de conduite. La
  structure de cette page suit les conventions de README des dépôts ArtCraft ; sans affiliation.
