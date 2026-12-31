# Importer un fichier GEDCOM

État : décrit ce que Saga fait aujourd'hui. Aucun changement de comportement.

## Besoin

Un import mal lu abîme l'arbre dès le départ, et l'utilisateur ne compare pas son fichier ligne à ligne.

## Comportement

- Les personnes, familles, événements, notes, sources et témoins du fichier arrivent dans l'arbre.
- Les dates de la norme sont comprises, ainsi que « ABOUT 1850 » et « 1850-03-12 ». Celles que Saga ne comprend pas restent telles qu'écrites, sans année.
- Une rubrique inconnue sur une personne devient un événement, sans que le rapport le dise. Une ligne inconnue plus loin est gardée dans une note, et le rapport le dit. Une ligne qui n'est pas du GEDCOM est passée.
- Un lien que la famille est seule à écrire est réparé, une personne absente du fichier est créée ; le rapport le dit.
- Un import dans un arbre ajoute, sans fusionner personne.
- Un fichier vide, coupé ou qui n'est pas un GEDCOM est refusé, et l'arbre ne change pas.

Les exemples sont dans [examples/gedcom-import.toml](examples/gedcom-import.toml). En changer une réponse, c'est demander un changement de comportement.

## Cas limites

- **À corriger** : une personne marquée confidentielle dans le fichier (`RESN confidential`) arrive publique, et le mot est perdu. Un export sans les données privées la montrerait.
- **À corriger** : « 12/03/1850 » est lu le 3 décembre 1850, le mois avant le jour, sans avertissement.
- « 12 MARS 1850 » et « vers 1850 » ne sont pas compris.
- **À corriger** : de deux personnes de même numéro dans le fichier, seule la dernière est gardée, sans avertissement.
- Un nom sans barres obliques (`Jean Martin`) devient un prénom.
- Une famille que les personnes nomment et que le fichier ne décrit pas est perdue ; le rapport ne le dit que pour les parents.

## Critères de réussite

- [x] Étant donné une date de `gedcom-import.toml`, quand Saga l'importe, alors il la montre comme attendu, ou garde le texte sans année.
- [x] Étant donné un fichier des exemples, quand Saga l'importe, alors chaque personne dit exactement ce qui est attendu, et le rapport compte les erreurs attendues.
- [x] Étant donné un fichier refusé, quand Saga l'importe, alors l'arbre ne change pas.

## Hors sujet

L'encodage des fichiers et les exports de chaque logiciel, vérifiés par comparaison.

## Choix techniques

`crates/saga-usecases/tests/gedcom_examples_test.rs` lit les exemples.
