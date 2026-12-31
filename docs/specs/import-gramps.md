# Importer un fichier Gramps

État : décrit ce que Saga fait aujourd'hui. Les changements de comportement sont dans « Évolutions ».

## Besoin

Un utilisateur de Gramps arrive dans Saga par ce fichier, et Saga l'écrit aussi pour ses propres sauvegardes. Rien ne doit s'y perdre sans qu'il le sache.

## Comportement

- Les personnes, familles, événements, lieux, notes, sources, citations, images et marques « privé » du fichier arrivent dans l'arbre, ainsi que la personne principale.
- Toutes les dates de Gramps sont comprises, incertaines ou d'un autre calendrier. Une date en toutes lettres reste telle qu'écrite.
- Une image garde le chemin écrit dans le fichier, même si elle n'est pas sur l'ordinateur.
- Un lien que la famille est seule à écrire est réparé, et une fiche citée mais absente du fichier est créée « Unknown » ; le rapport dit les deux.
- Un import dans un arbre ajoute, sans fusionner personne ni changer ce qui s'y trouve : le même fichier importé deux fois donne chaque personne deux fois.
- Un fichier coupé, d'un format plus récent que celui que Saga connaît, sans numéro de version ou avec un lien vide est refusé, et l'arbre ne change pas.

Les exemples sont dans [examples/gramps-import.toml](examples/gramps-import.toml). En changer une réponse, c'est demander un changement de comportement.

## Cas limites

Comportements connus, laissés tels quels.

- Un fichier vide, ou qui n'est pas un fichier Gramps (une page web enregistrée par erreur, par exemple), est « importé » sans rien ajouter et sans rien dire.
- Ce que Saga ne connaît pas dans le fichier est perdu, et le rapport ne le dit pas.
- Une date impossible (31 février) est gardée avec le code du fichier : `<dateval val="1850-02-31"/>`.
- Deux personnes de même numéro sont gardées sous le même numéro. Deux personnes de même identifiant interne n'en font qu'une, la seconde. Gramps n'écrit pas de tels fichiers.

## Critères de réussite

- [x] Étant donné une date de `gramps-import.toml`, quand Saga l'importe, alors il la montre comme attendu, ou garde le texte sans année.
- [x] Étant donné un fichier des exemples, quand Saga l'importe, alors chaque personne dit exactement ce qui est attendu, et le rapport aussi.
- [x] Étant donné un fichier refusé, quand Saga l'importe, alors l'arbre ne change pas.

## Évolutions

Aucune depuis le 31 décembre 2026, date de cette page.

## Hors sujet

L'aller-retour complet d'un arbre, décrit dans [ne-rien-perdre.md](ne-rien-perdre.md), et ce que Saga écrit, décrit dans [exporter.md](exporter.md). Les fichiers des anciennes versions de Gramps sont vérifiés par comparaison.

## Choix techniques

`crates/saga-usecases/tests/gramps_examples_test.rs` lit les exemples.
