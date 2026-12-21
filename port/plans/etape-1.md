# Étape 1 : fondations du dépôt

Statut : terminée le 2026-12-21 (premier commit), sauf la relecture par l'utilisateur de `CLAUDE.md`, `NOTICE` et du classement des unités `n/a`. `BRIEF.md` est devenu `docs/cadrage.md`.

Plan de travail pour la session qui réalise l'étape 1 de la feuille de route de `BRIEF.md`. Lire `BRIEF.md` en entier avant de commencer : il contient le cadrage et les décisions prises. Ce fichier sera déplacé dans `port/plans/etape-1.md` pendant l'étape, puis marqué terminé.

## Décisions déjà prises (ne pas rediscuter)

- Gramps est la référence fonctionnelle, portée 1:1 en Rust ; l'interface est nouvelle, inspirée de l'ergonomie de Heredis, sans reprendre son code ni son apparence.
- Version figée : Gramps 6.0.8, étiquette `v6.0.8` de `https://github.com/gramps-project/gramps` (sortie le 9 avril 2026, format XML 1.7.2).
- Licence : AGPL v3. Gramps est en GPL v2 ou ultérieure ; on prend la v3, que l'article 13 permet de combiner avec l'AGPL v3.
- Le moteur (crates du cœur) ne dépend d'aucune interface ; une version web viendra plus tard, sa forme (serveur ou WebAssembly) reste ouverte.
- Le framework d'interface n'est pas choisi : aucune crate d'interface à l'étape 1.
- Les documents du dépôt ne citent pas RSCode.

## Question à poser à l'utilisateur au début

- Langue du dépôt : le code, les commentaires, les noms de tests et les messages de commit en anglais (usage du monde Rust et de la communauté Gramps), et la documentation en français, en anglais, ou dans les deux ? La réponse fixe la langue de `README.md`, `CLAUDE.md`, du ledger et des notes.

## Ce que l'étape produit

1. Dépôt git : `git init` sur la branche `main`, avec un `.gitignore` qui exclut `/upstream`, `/target` et `/private` (les arbres réels de l'utilisateur, comme son export Geneanet, ne vont jamais dans le dépôt public). Aucun dépôt distant n'est créé et rien n'est poussé : c'est à l'utilisateur de le faire.
2. `upstream/` : un clone superficiel de Gramps à l'étiquette `v6.0.8`, jamais modifié et ignoré par git. Un script `port/tools/fetch-upstream.sh` le recrée (`git clone --branch v6.0.8 --depth 1`) et vérifie que le commit obtenu est celui noté dans `port/upstream.md`, qui donne la version, l'étiquette, le commit et la date.
3. Licence : `LICENSE` contient le texte officiel et complet de l'AGPL v3, téléchargé depuis `https://www.gnu.org/licenses/agpl-3.0.txt` et non réécrit. `NOTICE` crédite Gramps et ses auteurs, rappelle que Gramps est sous GPL v2 ou ultérieure et que les parties qui en dérivent sont reprises sous GPL v3 et combinées sous AGPL v3.
4. `README.md` court : ce qu'est Saga, son état (début du portage), la licence, comment récupérer `upstream/` et lancer les tests.
5. `CLAUDE.md` court, avec les règles du projet :
   - ne jamais modifier `upstream/` ;
   - porter 1:1 : chaque module Rust cite dans son en-tête le fichier Gramps qu'il porte et reprend ses cas de test sous leur nom ;
   - tout écart avec Gramps est une décision dans `port/notes.md` ou une ligne du ledger qui n'est pas `verified` ;
   - le ledger est la seule source de vérité de l'avancement ;
   - pas de correction sans un test qui échoue sans elle ;
   - pas de `unsafe` dans les crates du cœur (`#![forbid(unsafe_code)]`) ;
   - aucune donnée personnelle ni arbre réel dans le dépôt ;
   - Markdown à un paragraphe par ligne ;
   - les documents citent le code par chemin et symbole, jamais par numéro de ligne.
6. Espace de travail Cargo : un `Cargo.toml` à la racine et un dossier `crates/` avec seulement les crates de l'étape 2, `saga-model` et `saga-date`, vides mais compilables, chacune avec `#![forbid(unsafe_code)]` et un test trivial. Les autres crates du brief seront créées à leur étape.
7. Vérification des licences : un `deny.toml` pour `cargo deny` qui n'accepte que les licences compatibles avec l'AGPL v3 (MIT, BSD, Apache 2.0, ISC, Zlib, MPL 2.0, LGPL, GPL v3, AGPL v3, Unicode).
8. Ledger :
   - `port/ledger.md` : la légende des statuts (`todo`, `partial`, `ported`, `verified`, `removed`, `n/a`), le tableau Work avec les décisions ci-dessus (une ligne `decided` chacune) et les jalons M1 à M10 de la feuille de route, chacun avec sa condition « terminé quand » ;
   - `port/ledger/units/<zone>.md` : une ligne par unité de Gramps 6.0.8 avec son identifiant (chemin sous `gramps/`), le jalon, le statut, les écarts et la preuve. Une unité est un module Python ou un dossier cohérent ; viser le même grain que les crates du brief ;
   - un script `port/tools/gen-ledger.py` produit les lignes depuis `upstream/` sans jamais écraser le statut, les écarts ou la preuve d'une ligne existante ;
   - un script `port/tools/ledger-check.py` vérifie que chaque unité de `upstream/` a une ligne, qu'aucune ligne ne vise une unité disparue, et que chaque ligne `verified` a une preuve.
9. Premier classement des unités :
   - `gramps/gen/lib`, `gramps/gen/datehandler`, les importeurs et exporteurs GEDCOM et XML, `gramps/gen/relationship.py`, `gramps/gen/filters`, `gramps/gen/merge`, les outils de vérification et la lecture GeneWeb (utile aux arbres venus de Geneanet) sont `todo`, rattachés à leur jalon ;
   - `gramps/gui` est `n/a` (interface remplacée), sauf la logique non graphique qu'on y trouverait, à signaler comme écart dans les notes ;
   - les greffons sans intérêt pour la première version sont `todo` au jalon « plus tard », jamais `removed` sans décision de l'utilisateur.
10. `port/notes.md` : une section par jalon, et une première section « Décisions de cadrage » qui reprend les écarts avec Gramps déjà décidés (interface nouvelle, licence, version web plus tard).
11. Intégration continue : un workflow GitHub Actions (`.github/workflows/ci.yml`) qui lance `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, `cargo deny check licenses` et `ledger-check.py`, sur macOS et Linux. Il ne tourne qu'une fois le dépôt poussé par l'utilisateur ; en local, les mêmes commandes doivent passer.
12. `BRIEF.md` devient `docs/cadrage.md`, sans changement de fond, et `README.md` y renvoie.
13. Un premier commit qui contient tout cela, sans `upstream/`.

## Hors de l'étape 1

- Aucun code de portage : il commence à l'étape 2.
- Pas d'installation de Gramps comme oracle de test : c'est l'étape 3.
- Pas de choix du framework d'interface, de réservation de domaine ni de création du dépôt GitHub.

## Terminé quand

- `cargo test`, `cargo clippy -- -D warnings`, `cargo fmt --check` et `cargo deny check licenses` passent en local.
- `port/tools/fetch-upstream.sh` recrée `upstream/` au commit noté dans `port/upstream.md`.
- `python3 port/tools/ledger-check.py` passe : chaque unité de Gramps 6.0.8 a une ligne avec un statut.
- `git status` est propre après le premier commit, et `git ls-files` ne montre ni `upstream/`, ni `private/`, ni de donnée personnelle.
- L'utilisateur a relu `CLAUDE.md`, `NOTICE` et le classement des unités `n/a`.
