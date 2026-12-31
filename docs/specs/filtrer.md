# Filtrer

État : décrit ce que Saga fait aujourd'hui. Les changements de comportement sont dans « Évolutions ».

## Besoin

Ne garder d'une longue liste que ce qui compte, et choisir les personnes d'un rapport.

## Comportement

- Les listes des événements, des lieux, des sources, des médias et des notes ont trois façons de filtrer, qui s'ajoutent : les boutons, le texte et les règles.
- Les boutons répondent à une question courante : les naissances, les événements sans source, les lieux inutilisés, les images à récupérer.
- Le texte cherche dans toutes les colonnes, même cachées : tous les mots, dans n'importe quel ordre, sans tenir compte des accents ni des majuscules.
- Une règle regarde un seul champ. Un lieu répond aussi pour le lieu plus grand qui le contient.
- Dans l'arbre des lieux, un lieu trouvé vient avec ceux qui le contiennent.
- Plusieurs étiquettes choisies dans les médias gardent ceux qui en ont au moins une.
- Un rapport prend une personne seule, tout l'arbre, les ascendants, les descendants, les descendants avec leurs conjoints, ou tous ceux qui partagent un ancêtre avec elle. La personne en fait toujours partie.

Les exemples sont dans [examples/filters.toml](examples/filters.toml). En changer une réponse, c'est demander un changement de comportement.

## Cas limites

Comportements connus, laissés tels quels.

- Une règle veut les accents (« epernay » ne trouve pas Épernay), alors que le texte s'en passe.
- La règle « Partie de » d'un lieu attend son numéro. Avec son nom, elle ne garde rien.
- La règle sur une étiquette attend son nom entier, et une règle sur un type mal écrit ne garde rien, sans dire pourquoi.
- L'étoile de la recherche n'existe pas dans les listes.

## Critères de réussite

- [x] Étant donné les fiches et un filtre de `filters.toml`, quand on l'applique à la liste, alors elle montre exactement ce qui est attendu.
- [x] Étant donné un choix de personnes de `filters.toml`, quand un rapport le prend, alors il garde exactement les personnes attendues.

## Évolutions

Aucune depuis le 1er janvier 2027, date de cette page.

## Hors sujet

L'écran Recherche et la liste des personnes, décrits dans [rechercher.md](rechercher.md). Les personnes vivantes ou privées d'un export, décrites dans [confidentialite.md](confidentialite.md) et [exporter.md](exporter.md). Les filtres écrits par Gramps, vérifiés par comparaison.

## Choix techniques

`crates/saga-app/tests/filter_examples_test.rs` lit les exemples, dans un arbre inventé et en anglais. L'ouverture des lignes et le tri sont vérifiés par `lists_test.rs`.
