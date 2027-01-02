# Saga Genealogy : brief du projet

Version de travail du 2026-12-21. Ce document résume le cadrage du projet. Il sera remplacé, une fois validé, par les documents du dépôt (README, ARCHITECTURE, ledger et notes de décisions).

## En une phrase

Saga Genealogy est un logiciel de généalogie libre et open source. Il reprend à l'identique le fond de Gramps (données, formats, calculs, tests) et lui donne une interface entièrement nouvelle, moderne et agréable, inspirée de l'ergonomie de Heredis.

## Vision et positionnement

Le constat de départ : les généalogistes doivent aujourd'hui choisir entre un logiciel libre, rigoureux mais austère, et un logiciel commercial agréable mais fermé. Saga veut réunir les deux.

| | Gramps | Gramps Web | Heredis | Saga Genealogy |
|---|---|---|---|---|
| Nature | Application de bureau | Application web (serveur + navigateur) | Application de bureau commerciale | Application de bureau |
| Licence | Libre (GPL v2 ou ultérieure) | Libre (AGPL v3) | Propriétaire, payant | Libre (AGPL v3) |
| Point fort | Modèle de données très riche, rigueur, outils de vérification, nombreux rapports | Travail à plusieurs, accès depuis n'importe où | Ergonomie soignée, prise en main rapide | Le fond de Gramps avec une interface moderne |
| Point faible | Interface GTK datée, installation laborieuse sur macOS et Windows | Demande d'héberger un serveur | Code et format fermés, dépendance à un éditeur | Tout est à construire |
| Données | Locales | Sur le serveur | Locales, format propriétaire | Locales, formats ouverts (GEDCOM, XML Gramps) |

Ce que Saga promet à l'utilisateur : ses données restent chez lui, dans des formats ouverts ; un fichier qui passe de Gramps à Saga, puis de Saga à Gramps, ne perd rien ; l'application est rapide, s'installe en un clic et se prend en main sans lire de manuel.

Geneanet, le grand site de généalogie en ligne, est le point de départ de beaucoup d'utilisateurs, dont le porteur du projet. Saga doit donc importer sans perte un arbre exporté de Geneanet (en GEDCOM) et, si possible, préparer un fichier que Geneanet accepte en retour. Geneanet repose historiquement sur GeneWeb, un logiciel libre dont Gramps sait déjà lire le format : cet import fait partie de ce qui est porté.

Saga s'adresse au généalogiste seul sur son ordinateur. Le moteur (données, formats, calculs) est séparé de l'interface, pour être testé sans fenêtre et servir aussi à la ligne de commande.

Décision (2026-12-22) : il n'y aura pas de version web. Saga reste une application de bureau ; l'ancienne étape 10 de la feuille de route est abandonnée. Le moteur reste séparé de l'interface, ce qui laisse la porte ouverte sans rien coûter aujourd'hui.

## Ce qui est porté 1:1 depuis Gramps

Décision (2026-12-31) : le portage est terminé, et Saga ne suit plus Gramps. En cas de doute, c'est le porteur du projet qui décide, pas Gramps (`.claude/rules/porting.md`). L'échange de fichiers sans perte avec Gramps, la licence et le crédit à ses auteurs restent. Cette partie et « La méthode » décrivent comment le cœur de Saga a été construit.

« Porter 1:1 » veut dire réécrire en Rust le comportement de Gramps à l'identique, module par module, en reprenant ses cas de test. Le code Python de Gramps est la spécification : quand on se demande comment un cas doit se comporter, la réponse est dans Gramps.

- Le modèle de données : personnes, familles, événements, lieux (avec leur hiérarchie), sources, citations, dépôts, médias, notes, étiquettes, et les attributs, associations et niveaux de confiance qui les accompagnent (`gramps/gen/lib`).
- Les dates : dates exactes, approximatives (« vers 1820 »), intervalles (« entre 1820 et 1825 »), bornes (« avant 1820 »), dates textuelles, et les calendriers grégorien, julien, hébreu, républicain français, persan et islamique (`gramps/gen/lib/date.py`, `gramps/gen/lib/calendar.py`, `gramps/gen/datehandler`).
- L'import et l'export : GEDCOM et XML Gramps en priorité, puis les autres formats que Gramps sait lire ou écrire (CSV, vCard, GeneWeb…) (`gramps/plugins/lib/libgedcom.py`, `gramps/plugins/importer`, `gramps/plugins/export`).
- Les calculs : calcul de parenté et formulation du lien (« cousin issu de germain »), affichage des noms, tri, filtres, détection des doublons, fusion de fiches, vérification de cohérence (« né après la mort de sa mère »), contrôle et réparation de la base (`gramps/gen/relationship.py`, `gramps/gen/filters`, `gramps/gen/merge`, `gramps/plugins/tool`).
- Les rapports : le contenu des rapports texte et graphiques de Gramps (descendance, ascendance, fiche individuelle, statistiques…), dont la mise en page pourra être modernisée.

Décision (2026-12-22, étape 8) : les graphiques sont l'endroit où Saga se démarque de Gramps. Saga calcule lui-même le placement et le dessin de ses arbres et graphes, avec un rendu soigné dans le style de l'application ; il n'utilise ni Graphviz ni le format `.dot`, et n'exporte pas de `.dot`. Ce qui est porté de Gramps, c'est le choix des personnes, des liens et des informations affichées ; le dessin est réinventé. L'utilisateur choisit la forme des branches (droites, coudées, courbes…) et celle des feuilles, c'est-à-dire des cases de chaque personne (rectangle, coins arrondis, médaillon, feuille…). Un graphique s'imprime en grand sur plusieurs feuilles A4 ou A3, découpé en pages avec une marge de recouvrement et des repères d'assemblage (traits de coupe, numéros de ligne et de colonne), pour être collé en un seul grand arbre.
- Les traductions : les fichiers de traduction de Gramps, pour les termes de généalogie et la formulation des liens de parenté dans chaque langue.
- Les tests : les tests unitaires de Gramps et ses fichiers d'exemple (`example.gramps`, fichiers GEDCOM de test) deviennent des tests de Saga.

## Ce qui est réinventé : l'interface

L'interface ne reprend ni le code ni la disposition de Gramps. Elle s'inspire de l'ergonomie de Heredis : une fiche individu centrale, la navigation par la famille proche, la saisie rapide, des vues d'arbre lisibles, une recherche immédiate. On ne copie ni le code ni l'apparence de Heredis, qui est un logiciel fermé : on s'inspire des usages, on dessine notre propre interface.

Décision (2026-12-21, étape 6) : l'interface est écrite avec GPUI, le framework natif de l'éditeur Zed, complété par gpui-component. Les deux sont sous licence Apache 2.0. Tauri et une application web pure ont été écartés. Sur un prototype (liste des personnes avec recherche, fiche individu, arbre d'ascendants), GPUI tient 60 images par seconde au défilement d'un arbre de 100 000 personnes, avec moins de 210 Mo de mémoire. Les mesures et les points à traiter à l'étape 7 sont dans `port/plans/etape-6-framework.md`.

Chaque fois que Saga s'écarte de Gramps (un comportement simplifié, un écran fusionné, un réglage supprimé), l'écart est une décision écrite dans le fichier de notes, avec sa raison. Un écart non écrit est un bug.

## La licence AGPL v3, expliquée simplement

Décision : Saga est publié sous licence AGPL v3 (GNU Affero General Public License, version 3).

Pourquoi une licence de la famille GPL est obligatoire : Gramps est publié sous licence GPL « version 2 ou ultérieure ». Comme Saga reprend son comportement, ses tests, ses traductions et, de fait, sa structure, Saga est juridiquement une œuvre dérivée de Gramps. Il doit donc rester sous une licence de cette famille. La mention « ou ultérieure » nous autorise à prendre la GPL v3, et la GPL v3 autorise expressément (son article 13) à combiner son code avec du code sous AGPL v3. Gramps Web fait exactement cela : son serveur, sous AGPL v3, s'appuie sur Gramps.

Ce que l'AGPL v3 permet, à tout le monde : utiliser Saga librement, y compris pour un usage commercial ; lire, modifier et redistribuer son code ; vendre des copies ou des services autour de Saga.

Ce que l'AGPL v3 impose, à quiconque distribue Saga (nous compris) : fournir le code source avec le programme, ou le rendre accessible ; garder la même licence pour toute version modifiée ; conserver les mentions de droits d'auteur, dont celles de Gramps. En pratique, personne ne pourra faire une version fermée de Saga, ni nous, ni un concurrent.

Ce que l'AGPL ajoute à la GPL : une seule règle. Quelqu'un qui fait tourner une version modifiée de Saga sur un serveur, pour que des gens l'utilisent en ligne, doit aussi leur donner le code source de sa version. Avec la GPL seule, une entreprise pourrait prendre le moteur de Saga, l'améliorer et le proposer en ligne sans jamais rien publier, puisqu'elle ne « distribue » aucun programme. Pour une application de bureau, l'AGPL ne change presque rien ; elle empêche seulement qu'un service en ligne bâti sur le moteur de Saga garde ses modifications fermées. Saga n'a pas de version web prévue, mais cette protection ne coûte rien et reste en place.

Pourquoi la v3 : elle est compatible avec la licence Apache 2.0, très répandue dans l'écosystème Rust (GPUI, par exemple, est sous Apache 2.0), alors que la GPL v2 seule ne l'est pas. Elle protège aussi mieux contre les brevets et le verrouillage matériel.

Conséquences pratiques : chaque dépendance doit avoir une licence compatible avec l'AGPL v3 (MIT, BSD, Apache 2.0, MPL 2.0, LGPL, GPL v3, AGPL v3 : oui ; licences propriétaires ou « non commerciales » : non), et un outil vérifiera la liste. Le dépôt contiendra un fichier `LICENSE` (texte de l'AGPL v3) et un fichier `NOTICE` qui crédite Gramps et ses auteurs et rappelle que les parties issues de Gramps viennent d'un code sous GPL. Les contributeurs publient leur code sous la même licence. Gramps Web étant lui aussi sous AGPL v3, reprendre une partie de son code serait permis par la licence ; ce serait alors une décision écrite dans les notes. On ne reprend rien de Heredis.

Ceci est une explication de bonne foi, pas un avis juridique.

## La méthode

Porter un logiciel existant à l'identique demande une discipline stricte : savoir à tout moment ce qui est fait, ce qui ne l'est pas, et le prouver par un test.

- `upstream/` : une copie de Gramps à une version précise, figée, jamais modifiée. Décision du 2026-12-21 : on fige Gramps 6.0.8 (étiquette `v6.0.8` du dépôt `gramps-project/gramps`), la dernière version stable, sortie le 9 avril 2026. La série 6.1, encore en bêta, est écartée. C'est la référence de tout le projet : le code à porter, les tests à reprendre, les fichiers d'exemple. Changer de version de Gramps est une décision écrite, jamais un effet de bord.
- Le ledger (`port/ledger.md` et `port/ledger/units/`) : le registre unique de l'avancement. Une ligne par unité de Gramps (un module ou un dossier) avec son jalon, son statut (`todo`, `partial`, `ported`, `verified`, `out-of-scope`), ses écarts restants et le test le plus précis qui prouve qu'elle est portée. Une unité n'est `verified` que si ce test existe et passe.
- Les notes (`port/notes.md`) : les décisions, les pièges et les constats, rangés par jalon. Chaque écart avec Gramps y est justifié, et chaque ligne du ledger qui n'est pas conforme y renvoie.
- Le test de référence, par aller-retour : Gramps sert d'oracle. Un même fichier (GEDCOM ou XML Gramps) est importé dans Gramps, en ligne de commande et sans interface, puis dans Saga ; les deux exports sont comparés après normalisation. Mêmes personnes, mêmes liens, mêmes dates, mêmes sources : sinon, c'est un écart à corriger ou à justifier. Les rapports texte se comparent de la même manière.
- Les tests de Gramps portés sous leur nom : un module de Saga reprend les cas de test du module Gramps correspondant, et son en-tête cite le fichier Gramps qu'il porte.
- Un cœur sans interface : toute la logique (données, formats, calculs) vit dans des crates Rust qui ignorent l'interface. Leurs tests tournent en quelques millisecondes, sans fenêtre, et le cœur sert aussi à la ligne de commande et pourrait servir à une autre interface.
- Un `CLAUDE.md` court qui fixe les règles pour les agents : ne jamais modifier `upstream/`, porter 1:1 en citant le fichier Gramps, écrire chaque écart dans les notes, pas de correction sans test qui échoue sans elle, Markdown à un paragraphe par ligne.

## Architecture Rust indicative

Un seul espace de travail Cargo, découpé en crates dont les dépendances vont dans un seul sens. Les noms et le découpage sont indicatifs et seront arrêtés à l'étape 1.

| Crate | Rôle | Équivalent Gramps |
|---|---|---|
| `saga-model` | Les objets généalogiques et leurs règles | `gramps/gen/lib` |
| `saga-date` | Dates, calendriers, analyse et affichage des dates dans chaque langue | `gramps/gen/lib/date.py`, `calendar.py`, `gramps/gen/datehandler` |
| `saga-db` | Stockage de l'arbre (SQLite), transactions, annuler/rétablir | `gramps/gen/db`, `gramps/plugins/db` |
| `saga-xml` | Import et export du XML Gramps (`.gramps`) | `gramps/plugins/importer/importxml.py`, `gramps/plugins/export/exportxml.py` |
| `saga-gedcom` | Import et export GEDCOM | `gramps/plugins/lib/libgedcom.py`, `importgedcom.py`, `exportgedcom.py` |
| `saga-calc` | Parenté, affichage des noms, tri, filtres | `gramps/gen/relationship.py`, `gramps/gen/display`, `gramps/gen/filters`, `gramps/gen/sort.py` |
| `saga-tools` | Doublons, fusion, vérification, contrôle et réparation | `gramps/gen/merge`, `gramps/plugins/tool` |
| `saga-reports` | Contenu des rapports, indépendant de leur rendu | `gramps/plugins/textreport`, `gramps/plugins/drawreport` |
| `saga-i18n` | Traductions, à partir des fichiers de Gramps | `po/` |
| `saga-usecases` | Les actions de l'utilisateur sur un arbre : ouvrir, créer, enregistrer, supprimer, fusionner, importer et exporter | aucun : couche propre à Saga, avec les règles des éditeurs de Gramps |
| `saga-net` | Les accès à Internet : Wikidata, images des actes et des médias, tuiles d'OpenStreetMap | aucun |
| `saga-cli` | Ligne de commande : conversion, vérification, comparaison avec Gramps | `gramps/cli` |
| `saga-app` | L'application et son interface, avec GPUI | aucun : interface nouvelle |

Deux règles tiennent partout. Seule `saga-app` dépend du framework d'interface. Le code `unsafe` est interdit dans les crates du cœur.

Décision (2026-12-23) : une couche de cas d'usage, `saga-usecases`, se place entre les interfaces (application et ligne de commande) et le cœur, pour que chaque règle n'existe qu'une fois. À terme, Saga se différencie de Gramps : une partie dont le portage est terminé peut s'en détacher, sur décision écrite, et les erreurs de Gramps sont corrigées au lieu d'être reprises. L'échange sans perte avec Gramps reste garanti. Le plan est dans `port/plans/usecases.md`.

Décision (2026-12-21, étape 5) : un arbre est un fichier `.saga`, ouvert et enregistré là où l'utilisateur le choisit. Ce fichier est directement une base SQLite, avec un schéma propre à Saga, dérivé de celui de Gramps et versionné. Il contient toutes les données et tous les réglages de l'arbre, sauf les médias, rangés dans un dossier choisi pour chaque arbre. Une liste de fichiers récents remplace le dossier des arbres de Gramps. Saga n'ouvre pas les bases de Gramps : pour passer de Gramps à Saga, on exporte en XML Gramps, et un export XML Gramps depuis Saga reste toujours fidèle.

## Questions ouvertes

- Plateformes visées : macOS, Windows et Linux dès la première version, ou macOS d'abord. Les deux premiers sont ceux où Gramps est le moins confortable, donc ceux où Saga apporte le plus.
- GEDCOM 7 : Gramps travaille surtout en GEDCOM 5.5.1. Faut-il viser aussi GEDCOM 7, et si oui, est-ce un écart assumé avec Gramps ? Oui (2 janvier 2027) : Saga écrit et lit les deux versions, au choix à l'export.
- Domaine : `sagagenealogy.org` est le choix recommandé (libre le 2026-12-21), avec éventuellement `sagagenealogy.com` et `saga-genealogy.org` pour se protéger. Rien n'est réservé.
- Nom et marque : vérifier qu'aucun logiciel de généalogie existant n'utilise déjà « Saga » avant de communiquer.

## Feuille de route

Chaque étape se termine quand ses tests de conformité passent et que les lignes du ledger correspondantes sont `verified`.

1. Fondations : dépôt git, `upstream/` avec Gramps 6.0.8, `LICENSE` et `NOTICE`, `CLAUDE.md`, ledger initial listant toutes les unités de Gramps avec leur priorité, intégration continue qui lance les tests.
2. Modèle et dates : `saga-model` et `saga-date`, avec les tests de Gramps sur les objets et les dates.
3. XML Gramps : import et export fidèles, vérifiés par aller-retour contre Gramps sur `example.gramps`. Gramps devient l'oracle de tous les tests suivants.
4. GEDCOM : import et export, vérifiés par aller-retour sur les fichiers de test de Gramps puis sur de vrais arbres anonymisés, en commençant par un export Geneanet.
5. Stockage : `saga-db`, transactions, annuler/rétablir, ouverture rapide de gros arbres (100 000 personnes et plus).
6. Calculs : parenté, noms, filtres, doublons, fusion, vérifications, chacun comparé à Gramps. En parallèle : choix du framework d'interface sur un prototype (fiche individu, navigation, arbre).
7. Interface v1 : fiche individu, famille, saisie d'événements et de sources, vue d'arbre, recherche, import et export.
8. Rapports et graphiques : contenu identique à Gramps, mise en page modernisée ; graphiques dessinés par Saga, avec formes de branches et de feuilles au choix et impression en grand sur plusieurs feuilles A4 ou A3 avec repères d'assemblage.
9. Première version publique : paquets pour les plateformes choisies, site, documentation, traductions.
