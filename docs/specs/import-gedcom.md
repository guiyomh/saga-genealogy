# Importer un fichier GEDCOM

État : validée le 2 janvier 2027. Codée. Elle décrit ce que Saga fait aujourd'hui. Les changements de comportement sont dans « Évolutions ».

## Besoin

Un import mal lu abîme l'arbre dès le départ, et l'utilisateur ne compare pas son fichier ligne à ligne.

## Comportement

- Les personnes, familles, événements, notes, sources et témoins du fichier arrivent dans l'arbre.
- Saga lit les versions 5.5.1 et 7.0. Il reconnaît la version dans l'en-tête : il n'y a rien à choisir. Le rapport d'un fichier 7.0 ne dit plus « version non prise en charge ».
- Ce que Saga écrit en balise maison est relu : type d'une note, attributs, type d'union, cadres, dates des médias. Une transcription et une traduction reviennent comme telles.
- D'un fichier 7.0, Saga lit aussi les notes partagées, les témoins et leur rôle, les attributs de famille, les cadres, les numéros d'autres logiciels et les précisions en texte libre (`PHRASE`). La traduction d'une note devient une note de type « Traduction ». Ce que Saga ne sait pas ranger, comme la langue d'un texte ou un événement qui n'a pas eu lieu (`NO`), est gardé dans une note, et le rapport le dit.
- Les dates de la norme sont comprises, ainsi que « ABOUT 1850 » et « 1850-03-12 ». Celles que Saga ne comprend pas restent telles qu'écrites, sans année.
- Une date en texte libre, que la norme met entre parenthèses, est gardée sans elles : « (au printemps) » est « au printemps ».
- Le type d'un événement écrit en anglais (`EVEN` et `TYPE Military Service`) est reconnu. Les notes, les sources et les attributs d'un témoin sont gardés.
- Une date en chiffres, que la norme n'admet pas, est lue le jour d'abord : « 12/03/1850 » est le 12 mars 1850. Quand ce n'est pas possible, le mois vient d'abord : « 03/25/1850 » est le 25 mars, et l'autre date de la même ligne est lue de même.
- Huit chiffres à la suite sont un jour, un mois et une année : « 03121850 » est le 3 décembre 1850. Quand l'année peut venir d'abord, elle vient d'abord : « 18500312 » est le 12 mars 1850. Sinon, le texte reste tel qu'écrit, sans année.
- Ce que le fichier dit confidentiel (`RESN confidential`) ou privé (`_PRIV Y`) arrive privé : une personne, une famille, un événement, une source… Le même lieu, privé sous un événement et public sous un autre, fait deux lieux.
- Deux personnes de même numéro dans le fichier sont gardées toutes les deux, la seconde sous un nouveau numéro, et le rapport le dit. Ce qui cite ce numéro désigne la première. Il en va de même des familles, des sources, des notes, des médias et des dépôts.
- Une rubrique inconnue sur une personne devient un événement, sans que le rapport le dise. Une ligne inconnue plus loin est gardée dans une note, et le rapport le dit. Une ligne qui n'est pas du GEDCOM est passée.
- Un lien que la famille est seule à écrire est réparé, une personne absente du fichier est créée ; le rapport le dit.
- Les accents sont lus dans l'encodage que le fichier annonce : UTF-8, UTF-16, ANSI ou ANSEL.
- Une personne dite décédée sans date est décédée.
- Un import dans un arbre ajoute, sans fusionner personne. Un lieu de même nom est repris.
- Un fichier vide, coupé ou qui n'est pas un GEDCOM est refusé, et l'arbre ne change pas.

Les exemples sont dans [examples/gedcom-import.toml](examples/gedcom-import.toml). En changer une réponse, c'est demander un changement de comportement.

## Cas limites

- Une date en chiffres d'un fichier américain (« 03/12/1850 » pour le 12 mars) est lue le jour d'abord, donc le 3 décembre : rien dans le fichier ne dit l'ordre.
- « 12 MARS 1850 » et « vers 1850 » ne sont pas compris.
- Un nom sans barres obliques (`Jean Martin`) devient un prénom.
- Quand un fichier UTF-8 n'annonce pas son encodage, ou quand un fichier se trompe sur le sien, les accents sont abîmés (« LefÃ¨vre »), sans que le rapport le dise.
- La rue d'une adresse ne va que dans une note ; le rapport le dit.
- Les mots du format écrits en minuscules (`name`) ne sont pas compris : le nom de la personne devient un événement.
- Une famille que les personnes nomment et que le fichier ne décrit pas est perdue ; le rapport ne le dit que pour les parents.

- Un cadre d'un fichier 7.0 est compté en pixels : sans le fichier de l'image, Saga ne peut pas le placer, et le garde dans une note.
- Ce que Saga ne sait pas ranger d'un événement ou d'une personne privés va dans une note privée, avec les autres lignes non comprises de la même fiche.
- Un âge ou un rôle d'un fichier 7.0 qui a aussi une précision en texte libre garde les deux : « 52y (dans sa 53e année) ». Plusieurs prénoms ou noms, chacun sur sa ligne, sont réunis.

## Critères de réussite

- [x] Étant donné une date de `gedcom-import.toml`, quand Saga l'importe, alors il la montre comme attendu, ou garde le texte sans année.
- [x] Étant donné un encodage annoncé et un encodage réel de `gedcom-import.toml`, quand Saga importe le fichier, alors les accents sont lus comme attendu.
- [x] Étant donné un fichier des exemples, quand Saga l'importe, alors chaque personne dit exactement ce qui est attendu, et le rapport compte les erreurs attendues.
- [x] Étant donné un fichier 7.0 écrit par Saga, quand Saga l'importe, alors rien n'est signalé, et l'arbre revient comme le dit [exporter.md](exporter.md).
- [x] Étant donné un fichier 7.0 d'un autre programme, avec des notes partagées, des témoins, des cadres et un événement qui n'a pas eu lieu, quand Saga l'importe, alors chaque donnée arrive à sa place ou dans une note que le rapport signale.
- [x] Étant donné un fichier refusé, quand Saga l'importe, alors l'arbre ne change pas.

## Évolutions

- 2 janvier 2027 : d'un fichier 5.5.1 aussi, une ligne non comprise sous un événement privé va dans une note privée, et non plus publique.
- 2 janvier 2027 : huit chiffres à la suite, comme « 03121850 », sont lus comme une date. Saga en faisait l'an 3121850, sans le signaler.
- 2 janvier 2027 : Saga relit ses propres balises, et une date en texte libre perd ses parenthèses. Il lit GEDCOM 7.0, dont il perdait les notes partagées.
- 31 décembre 2026 : ce que le fichier dit confidentiel arrive privé, au lieu d'arriver public.
- 31 décembre 2026 : de deux fiches de même numéro, aucune n'est perdue ; Saga ne gardait que la dernière.
- 31 décembre 2026 : une date en chiffres est lue le jour d'abord, et non plus le mois d'abord.

## Hors sujet

Les exports de chaque logiciel, vérifiés par comparaison. Le fichier `.gdz` de la version 7.0.

## Choix techniques

`crates/saga-usecases/tests/gedcom_examples_test.rs` lit les exemples, et `gedcom_complete_test.rs` relit ce que Saga écrit. Les balises de Saga sont lues dans `saga_gedcom::libgedcom::own`.
