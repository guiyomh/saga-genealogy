# Filtrer

État : décrit ce que Saga fait aujourd'hui. Les changements de comportement sont dans « Évolutions ».

## Besoin

Ne garder d'une longue liste que ce qui compte, et choisir les personnes d'un rapport.

## Comportement

- Les listes des événements, des lieux, des sources, des médias et des notes se filtrent par le texte, par les règles et, sauf celles des citations et des dépôts, par des boutons. Ces façons s'ajoutent.
- Les boutons répondent à une question courante : les naissances, les événements sans source, les lieux inutilisés, les images à récupérer.
- Le texte cherche dans toutes les colonnes, même cachées : tous les mots, dans n'importe quel ordre, sans tenir compte des accents ni des majuscules.
- Une règle regarde un seul champ. Dans les événements, la règle sur le lieu prend aussi les lieux plus petits qu'il contient.
- Dans l'arbre des lieux, un lieu trouvé vient avec ceux qui le contiennent.
- Plusieurs étiquettes choisies dans les médias gardent ceux qui en ont au moins une.
- Un rapport qui laisse choisir les personnes prend tout l'arbre, les ascendants de quelqu'un, ses descendants, ses descendants avec leurs conjoints, ou tous ceux qui partagent un ancêtre avec lui. La personne choisie en fait toujours partie. Le rapport individuel complet peut aussi la prendre seule.

Les exemples sont dans [examples/filters.toml](examples/filters.toml). En changer une réponse, c'est demander un changement de comportement.

## Cas limites

Comportements connus, laissés tels quels.

- Une règle veut les accents (« epernay » ne trouve pas Épernay), alors que le texte s'en passe.
- La règle « Partie de » d'un lieu attend son numéro. Avec son nom, elle ne garde rien.
- Une règle sur un type, une étiquette ou un numéro de lieu attend le mot entier, avec ses majuscules : « naissance » ne garde rien, « Naissance » si. Saga ne dit pas pourquoi la liste est vide.
- Dans les médias, la règle « Type » est celui du fichier (« pdf »), pas une photo ou un acte.
- Dans les sources rangées en arbre, les règles portent sur les citations.
- L'étoile de la recherche n'existe pas dans les listes.

## Critères de réussite

- [x] Étant donné les fiches et un filtre de `filters.toml`, quand on l'applique à la liste, alors elle montre exactement ce qui est attendu.
- [x] Étant donné un choix de personnes de `filters.toml`, quand un rapport le prend, alors il garde exactement les personnes attendues.

## Évolutions

Aucune depuis le 1er janvier 2027, date de cette page.

## Hors sujet

L'écran Recherche et la liste des personnes, décrits dans [rechercher.md](rechercher.md). Les personnes vivantes ou privées d'un export, décrites dans [confidentialite.md](confidentialite.md) et [exporter.md](exporter.md). Les filtres enregistrés par l'utilisateur, proposés eux aussi par les rapports, et les choix de familles du rapport familial, vérifiés par comparaison.

## Choix techniques

`crates/saga-app/tests/filter_examples_test.rs` lit les exemples, dans un arbre inventé et en anglais. L'ouverture des lignes et le tri sont vérifiés par `lists_test.rs`.
