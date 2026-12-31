# Travailler à plusieurs sur un arbre

État : décrit ce que Saga fait aujourd'hui. Aucun changement de comportement.

## Besoin

Deux personnes changent le même arbre en même temps. Le travail de l'une ne doit jamais effacer celui de l'autre sans qu'on le sache.

## Comportement

- Quand deux personnes changent des choses différentes d'une même fiche, les deux changements sont gardés, sans question.
- Quand elles changent la même chose de la même façon, il n'y a rien à demander.
- Quand elles changent la même chose autrement, la deuxième qui enregistre choisit, point par point. Rien n'est écrit avant son choix, et le reste des deux est gardé.
- Ce qu'une personne a supprimé ne revient pas quand l'autre enregistre, et une fiche que l'autre a changée au même moment n'est pas supprimée : l'enregistrement est refusé, et l'arbre reste comme il est.
- Annuler ne défait que son propre changement. Elle est refusée si l'autre a changé depuis ce qu'elle devrait remettre. Un autre changement sur la même page ne la bloque pas toujours : la personne et chacun de ses événements sont enregistrés à part.

Les exemples sont dans [examples/together.toml](examples/together.toml). En changer une réponse, c'est demander un changement de comportement.

## Cas limites

- **À corriger** : quand l'autre a supprimé une profession, ou un autre événement que la naissance, le baptême, le décès et l'inhumation, sur la fiche ouverte, plus rien de ce qu'on y a tapé ne peut être enregistré, avec un message d'erreur technique.
- Quand le changement de l'autre est déjà arrivé sur mon ordinateur, supprimer la personne est accepté, sans dire qu'elle vient de changer.
- La même note ajoutée par les deux est là deux fois.

## Critères de réussite

- [x] Étant donné deux personnes qui enregistrent la même fiche comme dans `together.toml`, alors l'arbre dit exactement ce qui est attendu, et Saga ne pose que les questions attendues.
- [x] Étant donné un changement de l'autre, quand j'annule le mien, alors le sien reste.
- [x] Étant donné des changements différents tirés au hasard, dans un ordre ou dans l'autre, alors l'arbre est celui qu'une seule personne aurait écrit.

## Hors sujet

La connexion entre les ordinateurs, et les fiches réservées à celui qui les modifie, vérifiées par les tests de `saga-net` et de `saga-app`.

## Choix techniques

`crates/saga-usecases/tests/together_examples_test.rs` lit les exemples. Les fiches passent par le formulaire que l'application enregistre (`person_form::save`).
