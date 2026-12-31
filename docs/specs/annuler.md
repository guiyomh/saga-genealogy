# Annuler et rétablir

État : décrit ce que Saga fait aujourd'hui. Aucun changement de comportement.

## Besoin

Annuler doit rendre l'arbre exactement tel qu'il était avant la dernière action, pour qu'on puisse essayer sans crainte.

## Comportement

- Annuler défait la dernière action en entier : une fusion, une suppression ou un ajout se défont d'un coup, avec tout ce qu'ils avaient touché.
- On annule autant d'actions qu'on en a fait, de la dernière à la première, et on les rétablit dans l'ordre.
- Une nouvelle action ne fait pas oublier celles qui avaient été annulées : elles restent à rétablir.
- Enregistrer une fiche sans rien y changer n'est pas une action.
- Un import ne s'annule pas, et ce qui avait été fait avant lui non plus. Saga fait d'abord une copie de l'arbre.
- Fermer l'arbre fait oublier ce qu'on pouvait annuler.

Les exemples sont dans [examples/undo.toml](examples/undo.toml). En changer une réponse, c'est demander un changement de comportement.

## Cas limites

- **À corriger** : rétablir après une nouvelle action écrit par-dessus. Si les deux touchent la même fiche, la nouvelle est effacée sans rien dire. Sur un arbre ouvert à plusieurs, Saga le refuse.
- **À corriger** : après l'outil « Vérifier et réparer », Saga propose d'annuler la réparation, mais l'annulation ne change rien.
- Choisir la personne principale n'est pas une action : annuler défait celle d'avant. La personne principale supprimée puis rendue par une annulation n'est plus la personne principale.

## Critères de réussite

- [x] Étant donné un arbre et des actions de `undo.toml`, quand on les fait, alors l'arbre dit exactement ce qui est attendu, et les menus proposent ce qui est attendu.
- [x] Étant donné un arbre et des actions tirés au hasard, quand on annule tout puis qu'on rétablit tout, alors chaque pas rend l'arbre identique, fiche par fiche et lien par lien.

## Hors sujet

L'annulation sur un arbre ouvert par plusieurs personnes, décrite dans [plusieurs.md](plusieurs.md).

## Choix techniques

`crates/saga-usecases/tests/undo_examples_test.rs` lit les exemples. `common/actions.rs` fait ce qu'un exemple nomme.
