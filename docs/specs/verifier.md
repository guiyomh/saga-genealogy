# Vérifier l'arbre

État : décrit ce que Saga fait aujourd'hui. Aucun changement de comportement.

## Besoin

L'outil « Vérifier les données » doit montrer les fiches qui se contredisent, sans crier au loup sur une vie ordinaire.

## Comportement

- Une erreur est une impossibilité : mourir avant de naître, se marier après sa mort, naître après le décès de sa mère, ou un ordre d'événements ou d'enfants qui contredit les dates.
- Un avertissement est une situation rare : un très grand âge, un mariage très jeune, un grand écart entre époux ou entre enfants, un sexe inconnu, deux couples de parents, quelqu'un sans aucun parent ni conjoint.
- Les limites d'âge et d'écart sont proposées par l'outil et peuvent être changées.
- L'outil ne change rien dans l'arbre.

Les exemples sont dans [examples/verify.toml](examples/verify.toml). En changer une réponse, c'est demander un changement de comportement.

## Cas limites

- **À corriger** : les deux limites du nombre d'enfants n'ont aucun effet. Trop d'enfants n'est jamais signalé.
- Une date sans jour ni mois n'est pas comparée. L'option des dates estimées compare les âges et les dates d'une famille, mais pas les événements d'une même personne : un décès en 1840 pour une naissance en 1850 n'est jamais signalé.
- Un mariage dont on ne sait que l'année compte au 1er janvier.
- Un enfant né jusqu'à 294 jours après la mort de son père est normal.
- Une même contradiction peut être dite deux fois : un décès avant la naissance est aussi un ordre d'événements incorrect.

## Critères de réussite

- [x] Étant donné un arbre de `verify.toml`, quand on le vérifie le 31 décembre 2026, alors Saga trouve exactement ce qui est attendu, et rien d'autre.
- [x] Étant donné un arbre tiré au hasard, quand on élargit les limites, alors Saga ne trouve rien de plus.

## Hors sujet

L'outil « Vérifier et réparer », qui cherche les liens cassés de la base et les corrige.

## Choix techniques

`crates/saga-usecases/tests/verify_examples_test.rs` lit les exemples.
