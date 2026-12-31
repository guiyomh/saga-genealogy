# Importer un fichier GeneWeb

État : décrit ce que Saga fait aujourd'hui. Les changements de comportement sont dans « Évolutions ».

## Besoin

Un arbre tenu dans GeneWeb, le logiciel derrière Geneanet, arrive dans Saga par un fichier `.gw`. Saga sait le lire, pas l'écrire.

## Comportement

- Les couples, leurs enfants, les naissances, baptêmes, décès, inhumations, crémations, professions, titres, surnoms, notes et sources du fichier arrivent dans l'arbre, avec les témoins des mariages et les parrains.
- Un enfant porte le nom de son père, sauf si le fichier en donne un autre. Le lieu et la source écrits une fois pour tous les enfants vont à chacun.
- Les dates sont comprises, avec « vers », « avant » et « après », et dans les calendriers républicain et julien.
- Un parent inconnu devient une personne nommée « ? ».
- Ce que le fichier dit privé arrive privé.
- Un import dans un arbre ajoute, sans fusionner personne.

Les exemples sont dans [examples/geneweb-import.toml](examples/geneweb-import.toml). En changer une réponse, c'est demander un changement de comportement.

## Cas limites

Comportements connus, laissés tels quels. Aucun n'est dit par le rapport d'import, sauf le refus d'un fichier.

Ce qui est perdu :

- le décès sans date (`0`) : la personne peut passer pour vivante ;
- tout ce qui suit, sur la même personne, un signe que Saga ne lit pas : `?1850` (peut-être) ou `od` (sûrement décédé) ;
- les événements des versions récentes de GeneWeb (`gwplus`), écrits à part ;
- le lieu d'une inhumation ou d'une crémation sans date, l'image d'une personne, le second parent adoptif, le second parrain, et le nom public d'une personne que le fichier nomme deux fois.

Ce qui est mal lu :

- dans un fichier `gwplus`, le témoin d'un baptême devient témoin du mariage du couple précédent ;
- la date des fiançailles, ou d'une union sans mariage, devient celle d'un mariage ;
- une séparation devient des fiançailles ;
- le lieu écrit pour tous les enfants remplace celui de l'enfant né ailleurs ;
- « entre 1850 et 1855 » devient « de 1850 à 1855 », et « 1850 ou 1851 » devient « 1850 » ;
- une date du calendrier hébraïque reste un texte ;
- la note d'une famille commence par « comm », un mot du format, et la mort d'un enfant jeune s'écrit « Died joung » ;
- le numéro qui distingue deux homonymes reste dans le prénom (« Jean.1 »).

Un fichier dans l'ancien encodage (Latin-1) est refusé dès qu'il contient un accent, même s'il annonce cet encodage. Un fichier vide, ou qui n'est pas un fichier GeneWeb, est « importé » sans rien ajouter et sans rien dire. Un fichier coupé est lu jusqu'où il va, sans le dire non plus.

## Critères de réussite

- [x] Étant donné une date de `geneweb-import.toml`, quand Saga l'importe, alors il la montre comme attendu, ou garde le texte sans année.
- [x] Étant donné un fichier des exemples, quand Saga l'importe, alors chaque personne dit exactement ce qui est attendu.
- [x] Étant donné un fichier refusé, quand Saga l'importe, alors l'arbre ne change pas.
- [x] Étant donné un fichier abîmé au hasard, quand Saga l'importe, alors il le lit ou le refuse, sans s'arrêter ni en laisser une partie dans l'arbre.

## Évolutions

Aucune depuis le 31 décembre 2026, date de cette page.

## Hors sujet

L'écriture d'un fichier GeneWeb, que Saga ne fait pas, et le GEDCOM de Geneanet, décrit dans [import-gedcom.md](import-gedcom.md).

## Choix techniques

`crates/saga-usecases/tests/geneweb_examples_test.rs` lit les exemples ; `crates/saga-gedcom/tests/damaged_files.rs` abîme les fichiers.
