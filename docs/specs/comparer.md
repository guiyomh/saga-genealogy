# Comparer avec un autre arbre

État : décrit ce que Saga fait aujourd'hui. Aucun changement de comportement.

## Besoin

Un cousin envoie son arbre. Saga dit ce qu'il a de plus, et n'en prend que ce que l'utilisateur choisit, sans rien perdre du sien.

## Comportement

- Saga reconnaît une personne à son nom, à ses dates et à ses proches. Quand elle hésite, elle pose la question. Deux dates éloignées font deux personnes.
- Pour chaque personne des deux arbres, elle montre ce que l'autre arbre dit de plus : une date, un lieu, un événement, une note, une source, un proche. Ce qui est seulement dans mon arbre n'est pas montré.
- Est coché d'avance ce qui remplit un vide ou précise une date. N'est pas coché ce qui contredit mon arbre, ni un nom écrit autrement.
- Une date plus précise prend la place de la mienne.
- Une personne nouvelle est proposée quand elle est proche de quelqu'un que j'ai. Elle est reliée à sa famille quand je la prends.
- Ce que je prends cite l'arbre d'où il vient, et ce que l'autre avait marqué « privé » le reste.

Les exemples sont dans [examples/compare.toml](examples/compare.toml). En changer une réponse, c'est demander un changement de comportement.

## Cas limites

- Deux personnes du même nom, sans aucune date ni proche en commun, sont deux personnes, et Saga ne pose pas la question.
- Une personne que rien ne relie aux miennes n'est pas montrée du tout.
- Un autre père ou une autre mère que les miens n'est pas proposé sur la fiche de l'enfant ; il apparaît seulement comme nouveau conjoint de l'autre parent.

## Critères de réussite

- [x] Étant donné deux arbres de `compare.toml`, quand on les compare, alors Saga dit exactement ce qui est attendu, et l'arbre où l'on a pris ce qui est coché dit exactement ce qui est attendu.
- [x] Étant donné un arbre tiré au hasard, quand on le compare avec lui-même, alors il n'a rien à apprendre et personne n'est pris pour un autre.
- [x] Étant donné deux arbres tirés au hasard, quand on prend tout ce qui est proposé, alors rien du mien n'est perdu, sauf une date devenue plus précise, et une deuxième comparaison ne propose plus rien.

## Hors sujet

Les images, et les réponses données aux questions, vérifiées par `crates/saga-usecases/tests/comparetrees_test.rs`.

## Choix techniques

`crates/saga-usecases/tests/compare_examples_test.rs` lit les exemples. L'autre arbre passe par un fichier `.gramps`, comme celui qu'on reçoit.
