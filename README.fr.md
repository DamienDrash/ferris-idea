<!-- translation-of: README.md blob: edcbeb48c95d8aeec79b135ffc3de690bc31ad5d review: needed -->
<!-- Ce fichier est une traduction française de README.md. En cas de divergence, la version anglaise fait foi. -->
<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/design/assets/ferris-idea-banner.svg">
    <img src="docs/design/assets/ferris-idea-banner-light.svg" width="100%" alt="Ferris IDEA. Your IDE. Your database. Your model. (Votre IDE. Votre base de données. Votre modèle.) IDE native en Rust avec client SQL intégré, l'IA est celle que vous apportez. À côté du texte, le symbole en forme de crabe de Ferris IDEA devant une fenêtre d'éditeur schématique.">
  </picture>
</p>

<h1 align="center">Ferris IDEA</h1>

<p align="center">
  Une IDE open source écrite en Rust, avec un client SQL intégré.<br>
  Les agents IA que vous connectez utilisent les mêmes opérations, avec les droits que vous accordez.
</p>

<p align="center">
  <b>Objectif : le périmètre d'IntelliJ IDEA Ultimate. 53 domaines fonctionnels sur 57 vérifiés côte à côte.</b>
</p>

<p align="center">
  <a href="https://github.com/DamienDrash/ferris-idea/releases/latest"><img alt="Dernière version publiée" src="https://img.shields.io/github/v/release/DamienDrash/ferris-idea?style=flat-square&label=release&color=88C0D0"></a>
  <a href="https://github.com/DamienDrash/ferris-idea/actions/workflows/ci.yml"><img alt="CI du dépôt public" src="https://github.com/DamienDrash/ferris-idea/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="#license"><img alt="Licence : Apache-2.0" src="https://img.shields.io/badge/license-Apache--2.0-4C566A?style=flat-square"></a>
  <a href="#install"><img alt="Fenêtre de bureau vérifiée sur macOS, Apple Silicon" src="https://img.shields.io/badge/verified%20on-macOS%20(Apple%20Silicon)-4C566A?style=flat-square"></a>
  <a href="#connect-your-agent"><img alt="Serveur MCP" src="https://img.shields.io/badge/MCP-server-4C566A?style=flat-square"></a>
</p>

<p align="center">
  <a href="#try-it-in-the-browser">Essayer</a> ·
  <a href="#install"><b>Installer</b></a> ·
  <a href="https://damiendrash.github.io/ferris-idea/"><b>Documentation</b></a> ·
  <a href="#status">État</a> ·
  <a href="#connect-your-agent">Connecter un agent</a> ·
  <a href="#contributing">Contribuer</a> ·
  <a href="#support-ferris-idea">Soutenir</a>
</p>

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

> [!NOTE]
> Ceci est une traduction du [README.md](README.md) anglais ; en cas de divergence, la version anglaise
> fait foi. Cette traduction a été rédigée par une machine, avec l'aide d'une IA, et doit encore être
> relue par une personne de langue maternelle française ; les corrections sont bienvenues sous forme de
> pull request ([CONTRIBUTING.md](CONTRIBUTING.md)).

> [!WARNING]
> **Stable pour deux flux de travail seulement :** un projet en Python, JavaScript, TypeScript, Java ou
> SQL, et le travail SQL sur PostgreSQL ou MySQL. La fenêtre n'est vérifiée que sur macOS avec Apple
> Silicon. Le code a été écrit presque entièrement par des agents IA, et personne ne l'a lu en entier. Il
> n'y a eu aucun audit de sécurité externe. [Ce qui fonctionne et ce qui manque](#status)

<p align="center">
  <img src="docs/images/hero-dark.webp" width="100%" alt="Fenêtre de Ferris IDEA sur un petit projet Python : l'arborescence Project à gauche, l'éditeur arrêté sur un point d'arrêt dans pricing.py avec les valeurs de discount et goods à côté du code, l'AI Chat à droite avec la demande d'un agent de démonstration de modifier un fichier, son diff et les boutons Don't allow, Don't allow, tell why… et Allow once, et en dessous la fenêtre d'outils Debug avec trois cadres de pile et les variables discount, goods et lines">
</p>

<p align="center"><sub>Un programme Python arrêté sur un point d'arrêt, et la modification d'un agent qui attend votre réponse. Dessiné hors écran le 2026-12-27 avec un build de débogage des sources v1.16.0. Le projet et l'agent sont inventés.</sub></p>

Ferris IDEA est une IDE de bureau : éditeur, analyse de code (code insight), refactoring, débogueur, Git,
outils de base de données, client HTTP et terminal dans une seule fenêtre native. Elle n'a ni prix, ni
compte, ni vérification de licence.

Les mêmes opérations sont des outils [MCP](https://modelcontextprotocol.io/). Un agent tel que Claude Code
peut renommer un symbole, s'arrêter sur un point d'arrêt ou exécuter du SQL via l'IDE plutôt que via un
shell. Chaque outil qui modifie quelque chose vérifie un droit que vous accordez.

<sub>Projet indépendant : il n'est ni affilié à JetBrains, ni approuvé ou sponsorisé par JetBrains. Mention complète : <a href="#independent-project-notice">Mention de projet indépendant</a>.</sub>

<a id="try-it-in-the-browser"></a>

## Essayer dans le navigateur

[Ouvrez l’éditeur avec un projet d’exemple](https://damiendrash.github.io/ferris-idea/try/) (en anglais) : sans installation, sans compte.
Modifiez des fichiers Java, Python et autres, faites des recherches dans le projet et exécutez du SQL sur une base SQLite dans la page.
Ce n’est pas l’IDE complet : il n’y a ni terminal, ni compilation, ni débogueur, ni serveur de langage, ni Git, ni agent IA, et vous ne pouvez pas
ouvrir vos propres fichiers. Ce que vous saisissez disparaît à la fermeture de la page.

<a id="install-in-one-line"></a><a id="platforms-and-requirements"></a><a id="install"></a>

## Installation

macOS sur Apple Silicon et sur Intel, signé et notarié. Le téléchargement pour les Mac Intel est au stade
Expérimental : un contributeur en a testé une version d'essai sur un MacBook Pro (15,1) sous
macOS 15.8.5 ; il n'est pas testé sur notre propre matériel.

```sh
brew install --cask damiendrash/tap/ferris-idea
```

| Système | Ce que vous obtenez |
|---|---|
| macOS sans Homebrew | le DMG de la [dernière version publiée](https://github.com/DamienDrash/ferris-idea/releases/latest) |
| Linux, x86_64 et aarch64 | AppImage, paquet Debian ou archive dans la [dernière version publiée](https://github.com/DamienDrash/ferris-idea/releases/latest) ; non signés ; la fenêtre n'est pas vérifiée sur un vrai bureau Linux |
| Windows 11, x64 | un ZIP non signé, [une préversion](https://damiendrash.github.io/ferris-idea/start/windows-preview/) (en anglais) sans programme d'installation |
| Conteneur, sans fenêtre | `docker run -i --rm -v "$PWD:/workspace" ghcr.io/damiendrash/ferris-idea` démarre le serveur MCP pour le dossier |
| Téléphone et tablette | des applications qui se connectent à votre ordinateur, [Expérimental](https://damiendrash.github.io/ferris-idea/guides/remote/phone-and-tablet/) (en anglais); [bêta pour iPhone](https://damiendrash.github.io/ferris-idea/fr/start/install/#iphone) |

Les commandes pour chaque système et la façon de vérifier un téléchargement :
[Installer Ferris IDEA](https://damiendrash.github.io/ferris-idea/fr/start/install/). Suivez ensuite
[Vos dix premières minutes](https://damiendrash.github.io/ferris-idea/start/first-ten-minutes/) (en anglais).
Les serveurs de langage et les adaptateurs de débogage ne sont pas inclus ; Ferris IDEA indique la
commande d'installation de celui qui manque.

<a id="whats-new"></a><a id="whats-new-in-15"></a>

## Nouveautés de la 1.20

Publiée le 2026-12-30.

- Un nouvel onglet, Overview, présente vos projets avec les tâches de leurs agents : état, dernier message,
  modifications, vérifications et coût.
- La vue d'ensemble commence par chaque demande qui vous attend ; une commande peut y être autorisée une fois.
- Rollback, dans la fenêtre Commit, nomme les fichiers et conserve d'abord leur texte dans Local History.
- Un fichier supprimé garde sa ligne dans l'arborescence du projet, barrée, avec un bouton qui le rétablit.
- La fenêtre Commit, le journal Git, les branches et les conteneurs parlent allemand, chinois simplifié et bulgare.
- Les raccourcis, les plugins et les emplacements approuvés ont des boutons sur leurs lignes, à la souris et au clavier.
- Un clic ouvre un résultat de Search Everywhere.

En clair : [What's new](https://damiendrash.github.io/ferris-idea/whats-new/) (en anglais). Toutes les
modifications : [CHANGELOG.md](CHANGELOG.md) (en anglais).

<a id="development-status"></a><a id="status"></a>

## État

**Fonctionne** (Works) signifie implémenté, testé et utilisable aujourd'hui, sans être peaufiné.
**Expérimental** (Experimental) signifie implémenté, mais incomplet ou instable. **En cours** (In progress) signifie que des éléments existent : ne comptez pas encore dessus.

La fenêtre sous Linux, le serveur auto-hébergé, les salles de projet et les applications pour téléphone et tablette
sont au stade **Expérimental** (Experimental). Ne comptez pas encore dessus lorsque vos données ou votre sécurité en
dépendent : la fenêtre sous Linux n'a été vue que sur des écrans virtuels et dans des machines virtuelles, le serveur
n'a fait l'objet d'aucun audit de sécurité indépendant, et les fichiers publiés des applications n'ont pas été installés
sur un appareil réel.

Seules certaines parties de la fenêtre sont décrites aux lecteurs d'écran. Ce qui a été ajouté depuis la
version 1.6 n'a pas encore été comparé côte à côte. Toutes les lacunes connues :
[État et limites connues](https://damiendrash.github.io/ferris-idea/start/status-and-limits/) (en anglais).

<a id="highlights"></a><a id="features"></a>

## Ce que vous pouvez faire

**Écrire du code.** Complétion, inspections, correctifs rapides (quick fixes), et renommage ou extraction
à travers plusieurs fichiers, pour Python, JavaScript, TypeScript, Java, Kotlin, SQL, Go, Rust, C, C++,
PHP, Ruby, HTML et CSS. **Fonctionne.**
[Refactoriser et formater le code](https://damiendrash.github.io/ferris-idea/guides/project/edit-and-refactor/) (en anglais)

**Travailler avec des données.** Une console SQL, l'édition dans la grille de résultats, des diagrammes ER,
des plans d'exécution et une comparaison de deux schémas qui écrit le script de migration. **Fonctionne** sur
PostgreSQL, MySQL, MariaDB et SQLite.
[Utiliser Ferris IDEA comme client SQL](https://damiendrash.github.io/ferris-idea/guides/databases/sql-client/) (en anglais) ·
[Autres systèmes](https://damiendrash.github.io/ferris-idea/guides/databases/systems/) (en anglais)

<p align="center">
  <img src="docs/images/database.webp" width="100%" alt="Fenêtre de Ferris IDEA avec un fichier SQL qui joint customers et orders, en dessous la grille de résultats avec cinq lignes de customer, city, orders et spent, et à droite la fenêtre d'outils Database avec l'arborescence d'un schéma SQLite : quatre tables, les colonnes, clés et index d'orders, et une vue">
</p>

<p align="center"><sub>SQL, grille de résultats et arborescence du schéma sur une base SQLite inventée. Dessiné hors écran le 2026-12-27 avec un build de débogage des sources v1.16.0.</sub></p>

**Déboguer et tester.** Points d'arrêt conditionnels, valeurs à côté du code, remplacement à chaud
(hot swap) pour Java et arbre des résultats de test. **Fonctionne.**
[Déboguer un programme](https://damiendrash.github.io/ferris-idea/guides/run-debug/debug/) (en anglais)

**Utiliser Git.** Du commit avec un diff jusqu'au rebase et aux conflits en trois volets : **Fonctionne.** Voir
quel agent a écrit une ligne : **Expérimental.**
[Valider des modifications](https://damiendrash.github.io/ferris-idea/guides/vcs/git/) (en anglais) ·
[Voir les lignes écrites par un agent](https://damiendrash.github.io/ferris-idea/guides/vcs/line-authors/) (en anglais)

**Aller plus loin.** Un client HTTP et un terminal : **Fonctionne.** Conteneurs, Kubernetes, projets via SSH et
un profileur : **Expérimental.**
[Travailler via SSH](https://damiendrash.github.io/ferris-idea/guides/remote/ssh/) (en anglais) ·
[Conteneurs](https://damiendrash.github.io/ferris-idea/guides/remote/containers/) (en anglais)

**Travailler avec des agents.** Sous macOS, exécutez Claude Code et d'autres agents dans la fenêtre et
relisez ce qu'ils ont écrit bloc par bloc (hunk). Planifiez avec eux dans les mêmes tickets.
**Expérimental.**
[Agents](https://damiendrash.github.io/ferris-idea/guides/ai/agents/) (en anglais) ·
[Relire les modifications](https://damiendrash.github.io/ferris-idea/guides/ai/review-changes/) (en anglais) ·
[Tickets](https://damiendrash.github.io/ferris-idea/guides/planning/tickets/) (en anglais)

<a id="what-an-agent-can-do-with-it"></a><a id="try-it-in-five-minutes"></a><a id="what-an-agent-can-use"></a><a id="connect-your-agent"></a>

## Connectez votre agent

Avec Ferris IDEA installé sous macOS, ajoutez-le à Claude Code. Aucune fenêtre n'a besoin d'être ouverte :

```sh
claude mcp add ferris-idea -- /Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea mcp /path/to/project
```

Autres systèmes et clients MCP :
[Connecter un agent IA](https://damiendrash.github.io/ferris-idea/fr/start/connect-an-agent/). Le projet
est testé avec Claude Code ; les autres clients devraient fonctionner.

<a id="what-keeps-you-in-control"></a>

La lecture est permise dès le départ, sauf pour les fichiers dont le nom contient habituellement des
secrets. Une modification demande un droit, et un refus indique lequel :

```console
$ ferris-idea call ~/shop copy_file '{"path":"app.py","target_dir":".","new_name":"copy.py","dry_run":false}'
error: not granted: this workspace does not grant agents the `write` right (create, change, move or
delete files of the workspace); nobody was asked. Only the user can grant it: …
```

Vous l'accordez dans votre propre dossier de réglages. Un fichier du projet n'accorde jamais rien à un
agent. Il existe 21 droits pour un projet et 4 pour une connexion de base de données, et chaque appel qui
modifie quelque chose laisse une ligne dans un journal local.
[Accorder des droits à un agent](https://damiendrash.github.io/ferris-idea/guides/ai/rights/) (en anglais)

<a id="what-the-model-does-not-cover"></a><a id="what-leaves-your-machine"></a>

> [!CAUTION]
> **Lisez ceci avant d'accorder `run`.** Dans un projet auquel vous faites confiance, un agent avec `run`
> lance des programmes en votre nom, sans bac à sable (sandbox). Les secrets ne sont reconnus qu'au nom
> du fichier. Ce qu'un agent lit, lignes d'une base de données comprises, est transmis au fournisseur de
> son modèle.
> [Toutes les limites connues](https://damiendrash.github.io/ferris-idea/explanation/security-and-privacy/#known-limits) (en anglais)

Ferris IDEA offre 508 outils MCP. Comptés avec la v1.20.0 le 2026-12-30. Un nombre ne dit rien de la
profondeur : [tous les outils avec leurs droits](https://damiendrash.github.io/ferris-idea/reference/mcp-tools/) (en anglais).

## L'utiliser, ou pas encore

**Essayez Ferris IDEA si**

- vous voulez la façon IntelliJ de travailler avec le code et les bases de données dans une seule fenêtre
  native et open source ;
- vous développez avec des agents et voulez qu'ils utilisent un débogueur, une session de base de données
  et des refactorings plutôt qu'un shell ;
- vous voulez lire une base de code écrite par des agents à partir de spécifications ;
- vous travaillez sous macOS sur Apple Silicon, ou sous Linux en acceptant une fenêtre qui n'y est pas
  encore vérifiée.

**Ne l'utilisez pas encore si**

- vous avez besoin d'une IDE éprouvée par des années d'usage quotidien, ou d'un langage hors des deux flux
  de travail stables sans aspérités ;
- vous êtes sous Windows et avez besoin de plus qu'une préversion non signée ;
- vous avez besoin d'une prise en charge complète des lecteurs d'écran ;
- vous avez besoin d'une frontière de sécurité auditée entre un agent et votre machine.

<a id="parity-and-beyond"></a><a id="ferris-idea-and-openidea"></a><a id="what-it-costs-compared"></a>

## La comparaison

Le périmètre d'IntelliJ IDEA Ultimate est consigné sous forme d'une liste de domaines fonctionnels. Le
nombre en haut de cette page correspond aux domaines pour lesquels Ferris IDEA a été utilisé à côté de
l'original et les différences ont été notées :
[Parité avec IntelliJ IDEA](https://damiendrash.github.io/ferris-idea/explanation/parity/) (en anglais).
Prix, conditions et autres IDE open source :
[Comparaison](https://damiendrash.github.io/ferris-idea/explanation/comparison/) (en anglais), avec toutes
les sources dans [docs/COMPARISON.md](docs/COMPARISON.md) (en anglais).

<a id="configuration-and-files"></a><a id="faq"></a>

## Documentation

- **Commencer :** [installer](https://damiendrash.github.io/ferris-idea/fr/start/install/), [dix premières minutes](https://damiendrash.github.io/ferris-idea/start/first-ten-minutes/) (en anglais), [mettre à jour et désinstaller](https://damiendrash.github.io/ferris-idea/start/update-and-uninstall/) (en anglais)
- **Bases de données :** [se connecter](https://damiendrash.github.io/ferris-idea/guides/databases/connect/) (en anglais), [interroger et modifier](https://damiendrash.github.io/ferris-idea/guides/databases/query-and-edit/) (en anglais)
- **Héberger pour une équipe :** [installer le serveur](https://damiendrash.github.io/ferris-idea/guides/self-hosting/install-the-server/) (en anglais)
- **Consulter :** [raccourcis](https://damiendrash.github.io/ferris-idea/reference/keyboard-shortcuts/), [ligne de commande](https://damiendrash.github.io/ferris-idea/reference/cli/), [fichiers de configuration](https://damiendrash.github.io/ferris-idea/reference/file-formats/) (en anglais)
- **Demander :** [questions et réponses](https://damiendrash.github.io/ferris-idea/fr/faq/), ou [une issue](https://github.com/DamienDrash/ferris-idea/issues). Il n'y a ni chat ni promesse d'assistance.
- **Pour les développeurs :** [ARCHITECTURE.md](ARCHITECTURE.md), [tous les documents](docs/README.md), [feuille de route](ROADMAP.md), [ce qui reste stable depuis la 1.0](docs/STABILITY.md) (en anglais)

<a id="the-story"></a><a id="who-decides"></a>

## Comment il est construit

Des agents IA écrivent les spécifications, le code et les tests, et les relisent. La personne qui maintient le projet, à titre privé, décide du périmètre, de la publication et de tout ce qui affaiblirait
la sécurité. La règle : chaque fonctionnalité a d'abord une spécification, et une fonctionnalité
propriétaire est construite uniquement à partir de la spécification. Le fonctionnement, ses limites,
l'histoire et les chiffres mesurés : [How Ferris IDEA is made](docs/HOW_IT_IS_MADE.md) (en anglais).

Le développement se fait dans un dépôt de travail privé. Ce dépôt en reçoit des exports, sans l'historique
de développement. Contact pour tout ce qui n'est pas une issue publique : la personne qui maintient le projet (adresse
e-mail dans le [README anglais](README.md#who-decides)). Signalements de sécurité :
[SECURITY.md](SECURITY.md).

<a id="build-from-source"></a><a id="contributing"></a>

## Contribuer

Les issues, les reproductions, les traductions et les signalements de sécurité sont les bienvenus. Le code
venant de l'extérieur est intégré après acceptation du [Contributor License Agreement](docs/legal/CLA.md).
Lisez d'abord [CONTRIBUTING.md](CONTRIBUTING.md) et les
[limites de la recherche](docs/legal/RESEARCH_BOUNDARIES.md). Comment compiler le programme :
[Build from source](CONTRIBUTING.md#build-from-source) (en anglais).

<a id="support-ferris-idea"></a>

## Soutenir Ferris IDEA

Ferris IDEA reste open source et gratuit pour tout le monde, et **le parrainage ne débloque rien dans
l'IDE**. [GitHub Sponsors](https://github.com/sponsors/DamienDrash) finance la signature du code, les
machines de test et les quotas d'IA avec lesquels la plupart du code est écrit et relu. Une étoile ou un
rapport de bug aide aussi.

<a id="license"></a>

## Licence

Ferris IDEA est open source sous la [licence Apache 2.0](LICENSE.md) (SPDX `Apache-2.0`). En bref : vous
pouvez l'utiliser, le compiler, le modifier et le redistribuer à toutes fins, usage commercial compris.
Toute personne qui reçoit une copie de votre part doit recevoir avec elle la licence et le fichier
[NOTICE](NOTICE), et les fichiers modifiés doivent indiquer qu'ils l'ont été. La licence inclut une licence
de brevet de chaque contributeur. Le concédant est nommé dans [LICENSING.md](LICENSING.md) ; contact : voir le
[README anglais](README.md#license). Ce paragraphe est un
résumé, pas les conditions : c'est le texte de la licence qui fait foi. Les versions publiées avant le
2026-11-25 étaient sous la PolyForm Shield License 1.0.0.

Ferris IDEA est fourni tel quel, sans garantie, dans les limites permises par la loi (licence, sections 7
et 8). Conservez des sauvegardes de ce que vous ouvrez avec lui.

Le nom et le logo ne sont pas couverts par la licence : [TRADEMARKS.md](TRADEMARKS.md) indique comment le
projet souhaite qu'ils soient utilisés. « Ferris IDEA » n'est pas une marque déposée. Les composants tiers
conservent leurs propres licences : [NOTICE](NOTICE), [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md),
[LICENSES](docs/legal/THIRD_PARTY_LICENCES.md) et [PROVENANCE.md](docs/legal/PROVENANCE.md).

<a id="independent-project-notice"></a>

## Mention de projet indépendant

Ferris IDEA est un projet de recherche indépendant. Il n'est ni affilié à JetBrains ou à l'équipe
ArtCraft, ni approuvé ou sponsorisé par eux. JetBrains, IntelliJ IDEA et DataGrip sont des marques de
JetBrains s.r.o. ; ArtCraft est une marque de l'ArtCraft Team. Tous les autres noms sont des marques de
leurs propriétaires respectifs.

## Remerciements

Les keymaps, les fichiers de thèmes et les icônes des domaines ouverts proviennent de l'IntelliJ Platform,
édition communautaire (Apache-2.0), la police de l'éditeur est JetBrains Mono, et les couleurs sont celles
de Nord. La liste complète : [Acknowledgements](docs/HOW_IT_IS_MADE.md#acknowledgements) (en anglais).
