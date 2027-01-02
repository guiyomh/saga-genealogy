# Vérifier l'arbre

État : décrit ce que Saga fait aujourd'hui. Les changements de comportement sont dans « Évolutions ».

## Besoin

L'outil « Chercher les incohérences » doit montrer les fiches qui se contredisent, sans crier au loup sur une vie ordinaire.

## Comportement

- Une erreur est une impossibilité : mourir avant de naître, se marier après sa mort, naître après le décès de sa mère, ou un ordre d'événements ou d'enfants qui contredit les dates.
- Un avertissement est une situation rare : un très grand âge, un mariage très jeune, un grand écart entre époux ou entre enfants, un sexe inconnu, deux couples de parents, beaucoup d'enfants, quelqu'un sans aucun parent ni conjoint.
- Les limites d'âge et d'écart sont proposées par l'outil et peuvent être changées. Celles du nombre d'enfants, 15 pour un homme et 12 pour une femme, comptent les enfants de toutes ses unions.
- L'outil ne change rien dans l'arbre.

Les exemples sont dans [examples/verify.toml](examples/verify.toml). En changer une réponse, c'est demander un changement de comportement.

## Cas limites

- Pour une même personne, naissance, baptême, décès et inhumation se comparent aussi avec le mois ou l'année seuls, quand l'ordre est sûr : un décès en 1840 pour une naissance en 1850 est une erreur, deux dates de la même année ne disent rien. « Vers », « avant », « après », « estimée » et une période ne se comparent pas à un mois ou à une année seuls ; entre deux dates complètes, seul le jour écrit compte.
- Les âges, les dates d'une famille et l'ordre des événements ne regardent que les dates complètes. L'option des dates estimées y ajoute les autres, sauf pour l'ordre des événements.
- Un mariage dont on ne sait que l'année compte au 1er janvier.
- Un enfant né jusqu'à 294 jours après la mort de son père est normal.
- Une même contradiction peut être dite deux fois : un décès avant la naissance est aussi un ordre d'événements incorrect.

## Critères de réussite

- [x] Étant donné un arbre de `verify.toml`, quand on le vérifie le 31 décembre 2026, alors Saga trouve exactement ce qui est attendu, et rien d'autre.
- [x] Étant donné un arbre tiré au hasard, quand on élargit les limites, alors Saga ne trouve rien de plus.

## Évolutions

- 31 décembre 2026 : trop d'enfants est signalé. Les deux limites n'avaient aucun effet.
- 2 janvier 2027 : un décès avant la naissance, ou un autre désordre entre naissance, baptême, décès et inhumation, est signalé avec les seules années. Il ne l'était qu'avec des dates complètes.

## Hors sujet

L'outil « Réparer l'arbre », qui cherche les liens cassés de la base et les corrige : voir [Réparer l'arbre](reparer.md).

## Choix techniques

`crates/saga-usecases/tests/verify_examples_test.rs` lit les exemples.
