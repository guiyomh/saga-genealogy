# Exporter un arbre

État : décrit ce que Saga fait aujourd'hui. Les changements de comportement sont dans « Évolutions ».

## Besoin

Le fichier exporté est lu par un autre programme, ou gardé comme sauvegarde. Il doit suivre exactement son format, et dire tout ce que ce format permet.

## Comportement

- Saga écrit deux formats : Gramps (`.gramps`) et GEDCOM 5.5.1 (`.ged`). Il n'écrit pas de fichier GeneWeb.
- Chaque personne, famille, fait, note et source est écrit dans les mots du format, avec ses liens et sa marque « privé ». Les dates incertaines et celles des autres calendriers aussi.
- Avec « Ancêtres de », seuls la personne, ses parents et leurs ascendants sont écrits.
- Un fichier Gramps est compressé, sauf si on demande le contraire. Un GEDCOM ne l'est jamais.
- Le fichier prend l'extension de son format, et remplace celui du même nom.
- Quand le dossier n'existe pas, Saga le dit et n'écrit rien.
- Quel que soit l'arbre, aucun lien du fichier ne mène nulle part et chaque ligne d'un GEDCOM est bien formée (255 caractères au plus, sauf un très long chemin de fichier). Réimporté dans l'arbre d'où il vient, le fichier ajoute tout le monde et ne change personne.

Les exemples sont dans [examples/export.toml](examples/export.toml). En changer une réponse, c'est demander un changement de comportement.

## Cas limites

Comportements connus, laissés tels quels.

- L'en-tête d'un GEDCOM donne le dossier de l'ordinateur où il a été écrit, et chaque image son chemin complet. Ces chemins contiennent souvent le nom de l'utilisateur de l'ordinateur.
- Dans une note qui contient « @# », les « @ » ne sont pas protégés comme le veut GEDCOM ; un autre programme peut mal la lire.
- La page d'une citation est coupée à 248 caractères dans un GEDCOM.
- GEDCOM n'a qu'un mot pour « estimé vers » et ne connaît pas le calendrier persan : voir [ne-rien-perdre.md](ne-rien-perdre.md).

## Critères de réussite

- [x] Étant donné un arbre ou une date de `export.toml`, quand on l'exporte, alors le fichier contient exactement les lignes attendues.
- [x] Étant donné « Ancêtres de » dans les exemples, quand on exporte, alors les personnes attendues sont écrites, et elles seules.
- [x] Étant donné un arbre tiré au hasard, quand on l'exporte, alors le fichier est bien formé, et son import ne change rien de ce qui est déjà dans l'arbre.
- [x] Étant donné un dossier qui n'existe pas, quand on exporte, alors Saga donne une erreur et ne crée rien.

## Évolutions

Aucune depuis le 31 décembre 2026, date de cette page.

## Hors sujet

Ce que l'export cache des personnes vivantes et des données privées, décrit dans [confidentialite.md](confidentialite.md), et ce qui revient d'un fichier exporté, décrit dans [ne-rien-perdre.md](ne-rien-perdre.md).

## Choix techniques

`crates/saga-usecases/tests/export_examples_test.rs` lit les exemples et tire les arbres au hasard.
