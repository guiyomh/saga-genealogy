# Doublons

État : décrit ce que Saga fait aujourd'hui. Les changements de comportement sont dans « Évolutions ».

## Besoin

Saga propose des doublons, il ne fusionne jamais seul. Une proposition absente ne se voit pas : on doit savoir ce qu'il cherche.

## Comportement

- **Personnes** : Saga compare les personnes de même sexe dont le nom se prononce pareil. Le nom, les dates et lieux de naissance et de décès, les parents et les conjoints donnent une note ; un prénom, une date, un lieu ou des parents qui se contredisent écartent la paire. Les seuils « Bas », « Moyen » et « Haut » proposent à partir de 0,25, 1 et 2. Toutes les paires qui atteignent le seuil sont proposées, la plus ressemblante en premier.
- **Lieux** : les majuscules, les accents, les tirets, « St » et ce qui suit le nom ne comptent pas. Une lettre de différence est proposée pour un nom long. Le même nom dans deux départements est deux lieux.
- **Actes** : dans une même source, Saga rapproche les citations de même vue et de même numéro, les vues qui se suivent pour un même événement, et les pages d'un site au même lien.

Les exemples sont dans [examples/duplicates.toml](examples/duplicates.toml). En changer une réponse, c'est demander un changement de comportement.

## Cas limites

- Deux lieux absents comptent comme deux lieux identiques : deux homonymes dont on ne sait rien ont 3, au-dessus du seuil « Haut ».
- « Élise » et « Elise », « Jean-Baptiste » et « Jean Baptiste » s'écartent.
- « vers 1850 » et « 1851 » s'écartent, « avant 1850 » et « 1840 » aussi.
- Le baptême n'est pas comparé, ni la naissance de l'un avec le décès de l'autre.
- Une fiche de sexe inconnu est comparée aux femmes, jamais aux hommes.

## Critères de réussite

- [x] Étant donné deux personnes de `duplicates.toml`, quand Saga les compare, dans un ordre ou dans l'autre, alors la note et les seuils qui les proposent sont ceux attendus.
- [x] Étant donné une liste de personnes, de lieux ou de citations, quand Saga cherche les doublons, alors il propose exactement ce qui est attendu.

## Évolutions

- 31 décembre 2026 : toutes les paires qui atteignent le seuil sont proposées. Chaque personne ne retenait qu'une autre fiche, la moins ressemblante, et les vrais doublons pouvaient manquer.

## Hors sujet

Les médias en double.

## Choix techniques

`crates/saga-usecases/tests/duplicates_examples_test.rs` lit les exemples.
