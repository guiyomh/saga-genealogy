# Supprimer

État : décrit ce que Saga fait aujourd'hui. Aucun changement de comportement.

## Besoin

Supprimer une fiche ne doit emporter que ce que l'utilisateur a voulu supprimer. Le reste de l'arbre reste entier, et rien n'y mène plus à une fiche disparue.

## Comportement

- Supprimer une personne laisse ses proches, son union et ses enfants. L'union part seulement quand elle n'a plus ni conjoint ni enfant.
- Supprimer une famille laisse toutes les personnes, sans le lien entre elles.
- Supprimer un événement, une note, une citation, une image ou un lieu les retire de partout où ils servaient. L'événement qui avait eu lieu dans un lieu supprimé reste, sans lieu.
- Supprimer une source supprime aussi ses citations.
- Un lieu qui en contient d'autres ne se supprime pas : Saga demande de retirer d'abord les lieux qu'il contient.

Les exemples sont dans [examples/delete.toml](examples/delete.toml). En changer une réponse, c'est demander un changement de comportement.

## Cas limites

- Ce qui n'appartenait qu'à la fiche supprimée reste dans l'arbre sans servir à rien : la naissance, la note et la citation d'une personne, le mariage d'une famille, la source d'une citation, le lieu d'un événement. L'outil qui retire les fiches inutilisées les trouve.

## Critères de réussite

- [x] Étant donné un arbre de `delete.toml`, quand on supprime la fiche nommée, alors l'arbre dit exactement ce qui est attendu, et les fiches qui ne servent plus sont celles attendues.
- [x] Étant donné un arbre tiré au hasard, quand on supprime une fiche au hasard, alors rien ne mène plus à elle, aucun lien ne mène nulle part, et personne d'autre ne disparaît.

## Hors sujet

Les questions que Saga pose avant de supprimer, et l'annulation, décrite dans [annuler.md](annuler.md).

## Choix techniques

`crates/saga-usecases/tests/delete_examples_test.rs` lit les exemples. `common/actions.rs` fait ce qu'un exemple nomme.
