# Travailler à plusieurs sur un arbre

État : décrit ce que Saga fait aujourd'hui. Aucun changement de comportement.

## Besoin

Deux personnes changent le même arbre en même temps. Le travail de l'une ne doit jamais effacer celui de l'autre sans qu'on le sache.

## Comportement

- Quand deux personnes changent des choses différentes d'une même fiche, les deux changements sont gardés, sans question.
- Quand elles changent la même chose de la même façon, il n'y a rien à demander.
- Quand elles changent la même chose autrement, la deuxième qui enregistre choisit, point par point. Rien n'est écrit avant son choix, et le reste des deux est gardé.
- Ce qu'une personne a supprimé ne revient pas quand l'autre enregistre, et on ne supprime pas une fiche que l'autre vient de changer : l'enregistrement est refusé, et l'arbre reste comme il est.
- Annuler ne défait que son propre changement. Si l'autre a changé la même fiche depuis, l'annulation est refusée.

Les exemples sont dans [examples/together.toml](examples/together.toml). En changer une réponse, c'est demander un changement de comportement.

## Cas limites

- **À corriger** : quand l'autre a supprimé un événement de la fiche ouverte, plus rien de ce qu'on y a tapé ne peut être enregistré, avec un message d'erreur technique.
- Supprimer une personne dont l'autre n'a changé que la naissance est accepté : la date qu'il venait de taper ne sert plus à personne.
- La même note ajoutée par les deux est là deux fois.

## Critères de réussite

- [x] Étant donné deux personnes qui enregistrent la même fiche comme dans `together.toml`, alors l'arbre dit exactement ce qui est attendu, et Saga ne pose que les questions attendues.
- [x] Étant donné un changement de l'autre, quand j'annule le mien, alors le sien reste.
- [x] Étant donné des changements différents tirés au hasard, dans un ordre ou dans l'autre, alors l'arbre est celui qu'une seule personne aurait écrit.

## Hors sujet

La connexion entre les ordinateurs, et les fiches réservées à celui qui les modifie, vérifiées par les tests de `saga-net` et de `saga-app`.

## Choix techniques

`crates/saga-usecases/tests/together_examples_test.rs` lit les exemples. Les fiches passent par le formulaire que l'application enregistre (`person_form::save`).
