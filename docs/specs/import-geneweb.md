# Importer un fichier GeneWeb

État : décrit ce que Saga fait aujourd'hui. Les changements de comportement sont dans « Évolutions ».

## Besoin

Un arbre tenu dans GeneWeb, le logiciel derrière Geneanet, arrive dans Saga par un fichier `.gw`. Saga sait le lire, pas l'écrire.

## Comportement

- Les couples, leurs enfants, les naissances, baptêmes, décès, inhumations, crémations, professions, titres, surnoms, images, notes et sources du fichier arrivent dans l'arbre, avec les témoins des mariages.
- Un enfant porte le nom de son père, sauf si le fichier en donne un autre. Le lieu et la source écrits une fois pour tous les enfants vont à chacun, sauf à celui qui a les siens.
- Les dates sont comprises, avec « vers », « peut-être », « avant », « après », « entre deux dates » et « l'une ou l'autre », et dans les calendriers républicain, julien et hébraïque. « 1850 ou 1851 » devient « entre 1850 et 1851 », et « peut-être 1850 » devient « estimé 1850 ». Une date qui n'existe pas reste telle qu'elle est écrite.
- Quelqu'un que le fichier dit mort l'est aussi dans Saga, même sans date.
- Un couple est marié, fiancé, séparé, divorcé ou non marié comme le fichier le dit. La date d'une union sans mariage est celle d'un évènement « Union ».
- Les évènements que les versions récentes de GeneWeb (`gwplus`) écrivent à part arrivent avec leurs témoins, leurs notes et leur cause. Celui que le fichier dit deux fois, sur la ligne de la personne et à part, n'est écrit qu'une fois.
- Les parents adoptifs, les parrains et marraines et les autres personnes liées arrivent tous deux, chacun avec son rôle en toutes lettres.
- Le numéro qui distingue deux homonymes (« Jean.1 ») les distingue, sans entrer dans le prénom.
- Un parent inconnu devient une personne nommée « ? ».
- Ce que le fichier dit privé arrive privé.
- Un fichier se lit dans le nouvel encodage (UTF-8) comme dans l'ancien (Latin-1), même s'il ne dit pas lequel.
- Un import dans un arbre ajoute, sans fusionner personne.

Le rapport d'import dit ce qui n'est pas dans l'arbre : les mots non compris, avec leur numéro de ligne, une liste que le fichier n'a pas fermée parce qu'il est coupé, et les images introuvables. Un fichier où Saga ne trouve personne, vide ou d'une autre sorte, est refusé.

Les exemples sont dans [examples/geneweb-import.toml](examples/geneweb-import.toml). En changer une réponse, c'est demander un changement de comportement.

## Cas limites

- Quand la ligne de la personne et un évènement écrit à part ne donnent pas la même date, Saga garde deux évènements. Quand c'est le lieu qui diffère, il garde celui de la ligne et met l'autre en note.
- Un couple dont le fichier ne donne ni date, ni lieu, ni source garde un type d'union « inconnu », comme un couple fiancé.
- Un parent dont le nom manque sur la ligne d'une famille reste vide, et le rapport cite la ligne.
- Une image introuvable garde sa place dans l'arbre, avec le nom donné par le fichier.
- Les pages de notes d'un arbre deviennent des notes, liées à personne. Ce que les utilisateurs d'un site GeneWeb écrivent sur eux-mêmes (`wizard-note`) n'est pas repris.
- Les rôles des témoins propres aux versions récentes sont lus pour le parrain et l'officier d'état civil ; les autres deviennent « témoin ».
- Les règles des versions récentes viennent de la description publique du format, sans fichier réel pour les vérifier.

## Critères de réussite

- [x] Étant donné une date de `geneweb-import.toml`, quand Saga l'importe, alors il la montre comme attendu, ou garde le texte sans année.
- [x] Étant donné un fichier des exemples, quand Saga l'importe, alors chaque personne dit exactement ce qui est attendu.
- [x] Étant donné un fichier refusé, quand Saga l'importe, alors il dit pourquoi et l'arbre ne change pas.
- [x] Étant donné quelqu'un né en 1950 et mort à une date inconnue, quand Saga l'importe, alors il ne passe pas pour vivant.
- [x] Étant donné Saga en français, quand il importe un fichier, alors ce qu'il écrit en toutes lettres est en français.
- [x] Étant donné un fichier abîmé au hasard, quand Saga l'importe, alors il le lit ou le refuse, sans s'arrêter ni en laisser une partie dans l'arbre.

## Évolutions

- 31 décembre 2026 : ce que l'import perdait ou lisait mal est corrigé, et le rapport dit ce qui n'est pas compris.

## Hors sujet

L'écriture d'un fichier GeneWeb, que Saga ne fait pas, et le GEDCOM de Geneanet, décrit dans [import-gedcom.md](import-gedcom.md).

## Choix techniques

`crates/saga-usecases/tests/geneweb_examples_test.rs` lit les exemples, et `geneweb_french_test.rs` vérifie les mots français ; `crates/saga-gedcom/tests/damaged_files.rs` abîme les fichiers. Les règles du format sont celles du lecteur de GeneWeb 6.08 (`gwcomp.ml`) et, pour `gwplus`, celles de la description du format sur le wiki de GeneWeb.
