# Rechercher

État : décrit ce que Saga fait aujourd'hui. Les changements de comportement sont dans « Évolutions ».

## Besoin

Retrouver quelqu'un, un lieu ou un acte dans un grand arbre, avec les quelques mots dont on se souvient.

## Comportement

- L'écran Recherche cherche partout à la fois : personnes, familles, événements, lieux, sources et notes.
- Tous les mots tapés doivent s'y trouver, dans n'importe quel ordre, sans tenir compte des accents ni des majuscules. Un morceau de mot suffit.
- Quelqu'un se trouve par ses prénoms et ses noms, son numéro, et le type, l'année, le lieu et la description de ses événements, un métier par exemple. Saga dit lequel de ces événements l'a fait trouver.
- Un lieu se trouve aussi par le lieu plus grand qui le contient.
- Une étoile à la fin cherche les mots qui commencent ainsi : `187*` donne les années 1870 à 1879.
- « Se prononce comme » trouve d'autres orthographes d'un nom de personne, comme Lefebvre pour Lefèvre. La première lettre doit être la même.
- Une règle ne garde que les personnes qui lui répondent : un nom, un lieu ou des dates. Plusieurs règles doivent toutes être vraies.
- La case au-dessus de la liste des personnes cherche dans leur nom et leur numéro.

Les exemples sont dans [examples/search.toml](examples/search.toml). En changer une réponse, c'est demander un changement de comportement.

## À corriger

Erreurs trouvées en écrivant les exemples, laissées telles quelles tant que leur correction n'est pas demandée.

- La liste des personnes ne trouve pas un nom par sa particule : « de la tour » n'y donne rien, « tour » si. L'écran Recherche trouve les deux.
- L'écran Recherche ne regarde ni le surnom, ni le prénom usuel, ni la particule d'un autre nom. La règle « Nom contient » les regarde.
- « Se prononce comme » ne compare pas chaque mot d'un nom composé : « jan » trouve Jean, mais pas Jean Paul ni Marie-Jeanne. « oevrard » ne trouve pas non plus Œuvrard.

## Cas limites

Comportements connus, laissés tels quels.

- Les règles ne lisent pas comme la recherche : elles veulent les accents (« lefevre » ne trouve pas Lefèvre), et « Jean Lefèvre » ne trouve personne, car elles regardent le prénom et le nom séparément.
- Les règles sur un lieu ou des dates ne voient pas les mariages, que l'arbre range avec la famille.
- Une règle ne limite que les personnes : avec des mots en plus, les familles et les événements des autres restent dans les résultats.
- Pour une règle, « vers 1855 » couvre 50 ans avant et après : quelqu'un né vers 1855 répond à une recherche sur 1875.
- D'une date, la recherche ne connaît que l'année : ni le jour, ni le mois, ni le mot « vers ». « Entre 1878 et 1880 » se trouve par 1878 ou 1880, pas par 1879.
- « Se prononce comme » laisse de côté des orthographes proches : « thibaud » ne trouve pas Thibault.
- Les lettres avant une étoile ne peuvent pas contenir de trait d'union.
- « Lefèvre Laon 1911 » trouve quelqu'un né à Laon et mort en 1911 ailleurs. Une règle sur un lieu et une sur des dates font de même.
- Les autres noms de quelqu'un se cherchent dans l'écran Recherche, pas dans la liste des personnes.

## Critères de réussite

- [x] Étant donné l'arbre et une recherche de `search.toml`, quand on la lance, alors Saga trouve exactement ce qui est attendu, et rien d'autre.
- [x] Étant donné l'arbre et un texte de `search.toml`, quand on le tape au-dessus de la liste des personnes, alors elle montre exactement ce qui est attendu.

## Évolutions

Aucune depuis le 1er janvier 2027, date de cette page.

## Hors sujet

Les listes des autres écrans, décrites dans [filtrer.md](filtrer.md), et la recherche sur d'autres sites.

## Choix techniques

`crates/saga-app/tests/search_examples_test.rs` lit les exemples, dans un arbre inventé et en anglais. L'écran lui-même, le choix des sortes de résultats, le numéro tapé seul et « Enregistrer comme filtre » sont vérifiés par `search_test.rs`. Les événements où quelqu'un n'est que témoin comptent comme les siens ; aucun exemple ne le montre.
