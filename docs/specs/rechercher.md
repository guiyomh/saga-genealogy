# Rechercher

État : décrit ce que Saga fait aujourd'hui. Les changements de comportement sont dans « Évolutions ».

## Besoin

Retrouver quelqu'un, un lieu ou un acte dans un grand arbre, avec les quelques mots dont on se souvient.

## Comportement

- L'écran Recherche cherche partout à la fois : personnes, familles, événements, lieux, sources et notes.
- Tous les mots tapés doivent s'y trouver, dans n'importe quel ordre, sans tenir compte des accents ni des majuscules. Un morceau de mot suffit.
- Quelqu'un se trouve par ses noms, son numéro, et le type, l'année et le lieu de ses événements. Saga dit lequel de ces événements l'a fait trouver.
- Un lieu se trouve aussi par le lieu plus grand qui le contient.
- Une étoile à la fin cherche les mots qui commencent ainsi : `187*` donne les années 1870 à 1879.
- « Se prononce comme » trouve les autres orthographes d'un nom de personne, si la première lettre est la même.
- Une règle ne garde que les personnes qui lui répondent : un nom, un lieu ou des dates. Plusieurs règles doivent toutes être vraies.
- La case au-dessus de la liste des personnes cherche dans leur nom et leur numéro.

Les exemples sont dans [examples/search.toml](examples/search.toml). En changer une réponse, c'est demander un changement de comportement.

## Cas limites

Comportements connus, laissés tels quels.

- Les règles ne lisent pas comme la recherche : elles veulent les accents (« lefevre » ne trouve pas Lefèvre), et « Jean Lefèvre » ne trouve personne, car elles regardent le prénom et le nom séparément.
- Les règles sur un lieu ou des dates ne voient pas les mariages, que l'arbre range avec la famille.
- Une règle ne limite que les personnes : avec des mots en plus, les familles et les événements des autres restent dans les résultats.
- Pour une règle, « vers 1855 » couvre 50 ans avant et après : quelqu'un né vers 1855 répond à une recherche sur 1875.
- D'une date, la recherche ne connaît que l'année : ni le jour, ni le mois, ni « vers ».
- « Lefèvre Laon 1911 » trouve quelqu'un né à Laon et mort en 1911 ailleurs.
- Les autres noms de quelqu'un se cherchent dans l'écran Recherche, pas dans la liste des personnes.

## Critères de réussite

- [x] Étant donné l'arbre et une recherche de `search.toml`, quand on la lance, alors Saga trouve exactement ce qui est attendu, et rien d'autre.
- [x] Étant donné l'arbre et un texte de `search.toml`, quand on le tape au-dessus de la liste des personnes, alors elle montre exactement ce qui est attendu.

## Évolutions

Aucune depuis le 1er janvier 2027, date de cette page.

## Hors sujet

Les listes des autres écrans, décrites dans [filtrer.md](filtrer.md), et la recherche sur d'autres sites.

## Choix techniques

`crates/saga-app/tests/search_examples_test.rs` lit les exemples, dans un arbre inventé et en anglais. L'écran lui-même est vérifié par `search_test.rs`.
