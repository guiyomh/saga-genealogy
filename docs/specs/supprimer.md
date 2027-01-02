# Supprimer

État : décrit ce que Saga fait aujourd'hui. Les changements de comportement sont dans « Évolutions ».

## Besoin

Supprimer une fiche ne doit emporter que ce que l'utilisateur a voulu supprimer. Le reste de l'arbre reste entier, et rien n'y mène plus à une fiche disparue.

## Comportement

- Supprimer une personne laisse ses proches, son union et ses enfants. L'union part seulement quand elle n'a plus ni conjoint ni enfant.
- Supprimer une famille laisse toutes les personnes, sans le lien entre elles.
- Supprimer un événement, une note, une citation, une image ou un lieu les retire de partout où ils servaient, y compris une citation de l'adresse d'un dépôt ou de l'image d'une source ou d'une autre citation. L'événement qui avait eu lieu dans un lieu supprimé reste, sans lieu.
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

`crates/saga-usecases/tests/delete_examples_test.rs` lit les exemples. `common/actions.rs` fait ce qu'un exemple nomme. `delete_links_test.rs` vérifie les liens qu'un exemple ne sait pas écrire.

## Évolutions

- 2 janvier 2027 : une citation supprimée quitte aussi l'adresse d'un dépôt et l'image d'une source, et une famille supprimée quitte l'ordonnance mormone d'une autre famille. Il restait un lien cassé.
- 2 janvier 2027 : supprimer une personne dont la fiche cite par erreur une famille qui n'est pas la sienne ne retire plus la mère de cette famille.
