# Liens de parenté

État : décrit ce que Saga fait aujourd'hui. Les changements de comportement sont dans « Évolutions ».

## Besoin

Saga dit ce qu'une personne est pour une autre sur sa fiche, dans l'arbre et dans les rapports. Un mot faux est une erreur de généalogie.

## Comportement

- Saga nomme les ancêtres, les descendants, les frères et sœurs, les oncles et tantes, les cousins et les conjoints.
- Un demi-frère est « consanguin » quand le père est le même, « utérin » quand c'est la mère.
- Il passe par l'ancêtre commun le plus proche. Le chemin est le même vu de chacune des deux personnes.
- Il cherche sur quinze générations, sauf autre choix dans les préférences.
- Quand deux personnes ont plusieurs liens, il les donne tous, le plus proche d'abord.
- La parenté par alliance (beau-père, belle-sœur) n'est pas nommée.

Les exemples sont dans [examples/kinship.toml](examples/kinship.toml), sur une famille inventée. En changer une réponse, c'est demander un changement de comportement.

## Cas limites

- Un enfant adopté est « la fille » de ses parents, mais « la demi-sœur » de leurs autres enfants.
- Une union libre donne « la conjointe », un pacs « le compagnon », une union dont on ne sait rien « le concubin ». Les époux sont « mari » et « femme », sans article.
- Un cousin germain est « le premier cousin », et un arrière-arrière-petit-fils « le descendant lointain (5ème génération) ».

## Critères de réussite

- [x] Étant donné deux personnes de `kinship.toml`, quand Saga nomme leur lien, alors le mot est celui attendu.
- [x] Étant donné une famille tirée au hasard, quand deux personnes ne forment pas un couple, alors Saga leur trouve un lien si et seulement si elles ont un ancêtre commun ou que l'une descend de l'autre, par le plus court chemin, le même des deux côtés.

## Évolutions

- 31 décembre 2026 : « utérin » et « consanguin » ne sont plus inversés.
- 1er janvier 2027 : en néerlandais, le pluriel des cousins de générations différentes a ses mots. Le calcul s'arrêtait sur une erreur.

## Hors sujet

Les autres langues, vérifiées par comparaison.

## Choix techniques

`crates/saga-calc/tests/kinship_examples_test.rs` lit les exemples. La langue et le hasard sont fixés.
