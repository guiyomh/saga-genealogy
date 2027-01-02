# Fusionner deux personnes

État : décrit ce que Saga fait aujourd'hui.

## Besoin

Une fusion efface une fiche. Rien de ce qu'elle disait ne doit disparaître sans que l'utilisateur l'ait choisi.

## Comportement

- La fiche gardée reçoit ce que l'autre a de plus : événements, notes, sources, parents, unions. Le nom de l'autre devient un autre nom, et son numéro un attribut.
- Deux naissances n'en font qu'une, de même pour deux décès : la date la plus précise reste, sinon celle de la fiche gardée ; ce qui lui manque et ses sources viennent de l'autre. On peut choisir l'autre, ou garder les deux.
- Un événement que l'autre fiche répète n'est pas gardé deux fois, sauf s'il porte une source, une note ou une marque « privé » que l'autre n'a pas. On peut laisser de côté un événement, une note, une source ou une image de la fiche qui disparaît, mais pas ses parents ni ses unions.
- Deux unions avec la même fiche de conjoint n'en font qu'une, avec tous les enfants. Un enfant des deux garde cette famille à la première des deux places : la première famille de parents est la principale, que suivent l'arbre et les numéros Sosa.
- Deux conjoints, ou un parent et son enfant, ne se fusionnent pas.

Les exemples sont dans [examples/person-merge.toml](examples/person-merge.toml). En changer une réponse, c'est demander un changement de comportement.

## Cas limites

- Une naissance contredite par l'autre fiche disparaît, avec sa date et son lieu, si on ne choisit pas de garder les deux.
- Si les deux fiches ont deux conjoints en commun, seules les unions avec le premier n'en font qu'une. Les autres restent en double, et Saga conseille de les regarder.
- Le même mariage, écrit sur les deux unions, est gardé deux fois ; de même pour une note ou une source saisie deux fois.
- Le sexe inconnu de la fiche gardée reste, même si l'autre fiche le connaît.
- Deux fiches des parents donnent deux couples de parents : il faut fusionner les parents aussi.

## Critères de réussite

- [x] Étant donné deux fiches de `person-merge.toml`, quand on les fusionne, alors la fiche gardée dit exactement ce qui est attendu.
- [x] Étant donné deux conjoints, ou un parent et son enfant, quand on les fusionne, alors Saga refuse et rien ne change.
- [x] Étant donné deux fiches tirées au hasard, quand on les fusionne comme Saga le propose, alors rien n'est perdu, sauf l'une des deux naissances et l'un des deux décès (le sexe, lui, est celui de la fiche gardée), et plus rien ne mène à la fiche disparue.

## Hors sujet

Annuler une fusion, et fusionner deux familles.

## Choix techniques

`crates/saga-usecases/tests/merge_examples_test.rs` lit les exemples. `common/invented.rs` écrit les personnes inventées dans un arbre, puis dit tout ce que l'arbre en sait, dans les mêmes mots. `parents_order_test.rs` vérifie l'ordre des parents d'un enfant, aussi quand on enregistre ou fusionne une famille.

## Évolutions

- 2027-01-02 : réunir deux unions ne change plus les parents principaux d'un enfant qui a plusieurs familles de parents. La place de l'union disparue était perdue.
