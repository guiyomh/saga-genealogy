# Dates

État : décrit ce que Saga fait aujourd'hui. Les changements de comportement sont dans « Évolutions ».

## Besoin

Une date mal lue ne se voit pas : la personne se retrouve au mauvais endroit dans une liste, ou reçoit un mauvais âge. Ce que Saga lit, montre et range est donc écrit en exemples que les tests exécutent.

## Comportement

- **Lire** : une date complète, un mois et une année, ou une année seule, en lettres ou en chiffres, le jour avant le mois. « 1er », « le 12 mars », « 12 janv. » et « 12 aout » sont compris. « vers », « avant », « après », « estimée », « calculée », « entre… et… » et « de… à… » sont compris.
- **Garder** : un texte que Saga ne comprend pas reste tel qu'on l'a tapé, sans année. Un jour qui n'existe pas n'est pas corrigé.
- **Montrer** : dans chacun des neuf formats des préférences, Saga relit les dates qu'il écrit sans rien perdre. L'année seule porte un signe quand elle est incertaine.
- **Ranger** : une date se range par son début. Une année, même incertaine, se range au 1er janvier, et ce qui n'est pas compris se range avant tout le reste.

Les exemples sont dans [examples/dates.toml](examples/dates.toml). En changer une réponse, c'est demander un changement de comportement.

## Cas limites

Comportements connus, laissés tels quels, écrits sous « Known, left as is ».

- « dimanche 12 mars 1850 », « 12-03-1850 », « depuis 1850 », « 1850-1855 » et « 12 brumaire an III » ne sont pas compris.
- « 12 brumaire an III (Républicain) » n'est pas compris non plus, et perd « (Républicain) ».
- « 4 mars 44 av. JC » est lu comme l'an 44 de notre ère, sans avertissement.
- « 12 mars 1850 (estimée) » perd « estimée ». « 12/03/50 » est l'an 50. « entre 1855 et 1850 » n'est pas remis dans l'ordre.

## Critères de réussite

- [x] Étant donné un texte de `dates.toml`, quand Saga le lit en français, alors il montre la date et l'année attendues, ou garde le texte sans année.
- [x] Étant donné les listes « order » et « same_place », quand Saga range les dates, alors l'ordre est celui attendu.
- [x] Étant donné une date tirée au hasard, quand Saga la montre dans l'un des neuf formats, alors il la relit à l'identique.

## Hors sujet

Les autres langues, vérifiées par comparaison. Les dates d'un fichier GEDCOM : [import-gedcom.md](import-gedcom.md).

## Choix techniques

`crates/saga-date/tests/date_examples_test.rs` lit les exemples. La langue et le hasard sont fixés.

## Évolutions

- 2 janvier 2027 : Saga comprend « 1er mars 1850 », « le 12 mars 1850 », un mois abrégé avec un point (« 12 janv. 1850 ») et un mois sans son accent (« 12 aout 1850 »). Ces dates restaient du texte, sans année. Celles déjà écrites ainsi dans un arbre ne changent pas.
- 2 janvier 2027 : un âge compté avec une date « estimée entre 1968 et 1978 » va d'une année à l'autre. Saga ajoutait 50 ans de chaque côté.
