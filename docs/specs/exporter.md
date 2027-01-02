# Exporter un arbre

État : la partie « GEDCOM » est à valider et n'est pas encore codée ; le reste décrit ce que Saga fait aujourd'hui.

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

### GEDCOM : la norme d'abord

Saga écrit la version 5.5.1. Chaque donnée va à la place que la norme lui donne. Ce qui n'y a pas de place est écrit dans une balise maison, qui commence par « _ » comme la norme l'autorise : Saga la relit, un autre logiciel l'ignore ou la garde telle quelle.

À la place prévue par la norme :

- **La transcription d'un acte** est un texte de la source (`SOUR.DATA.TEXT`), comme les notes « Texte de la source ». Il peut y en avoir plusieurs dans une citation, chacune avec sa marque « privé ».
- **La traduction** est une note de la citation. La transcription gardée sur une image est une note de cette image.
- Les notes et les sources d'une profession ou d'un nombre d'enfants saisis en attribut (le nombre d'enfants d'une famille n'a que sa valeur dans la norme : le reste est en balise maison).
- La note du lien entre un enfant et sa famille, et chaque surnom saisi en attribut, même quand le nom en a déjà un.
- Un attribut de famille est un événement nommé (`EVEN` et `TYPE`), car la norme n'a pas d'attribut de famille.
- Une date en texte libre est entre parenthèses : `(vers la Saint-Jean)`.
- Un lien web a son adresse, son format et son titre à leur place. L'image d'un site a toujours un format.
- Chaque « @ » d'un texte est doublé. Sans nom de propriétaire, l'en-tête dit « Inconnu » et n'a pas de ligne de droits.

En balise maison :

- **Le type d'une note** (`_TYPE`), dont « Transcription » et « Traduction », pour qu'elles reviennent comme telles.
- **Les attributs** d'un événement, d'un lien vers un événement, d'une citation, d'une source, d'un média et d'une image liée (`_ATTR` et `TYPE`), avec leurs notes, leurs sources et leur marque « privé ». L'heure d'un événement et un âge que la norme ne prévoit pas à cet endroit en font partie.
- **Le type d'union** (`_REL`), **le cadre** d'une personne ou d'un acte sur une image (`_CROP`, en pourcentage) et la date d'un média (`_DATE`).
- Un lien de beau-fils ou belle-fille, ou d'un type libre, entre un enfant et ses parents (`_FREL`, `_MREL`).

Une note dont le texte est déjà écrit dans ses citations, et que rien d'autre ne cite, n'est pas écrite une seconde fois.

Trois écarts sont voulus, parce que la forme stricte perdrait l'information chez ceux qui la lisent : les témoins sous leur événement (la forme de Geneanet), le sexe « X » (admis par GEDCOM 7.0), et le téléphone, le courriel ou le site web d'une personne (comme Gramps).

Les exemples sont dans [examples/export.toml](examples/export.toml). En changer une réponse, c'est demander un changement de comportement.

## Cas limites

Comportements connus, laissés tels quels.

- L'en-tête d'un GEDCOM donne le dossier de l'ordinateur où il a été écrit, et chaque image son chemin complet. Ces chemins contiennent souvent le nom de l'utilisateur de l'ordinateur.
- GEDCOM n'a pas de fiche de citation : une citation partagée par trois événements est écrite trois fois, avec sa transcription. Au retour, elle devient trois citations, comme aujourd'hui, mais la transcription reste une seule note.
- Un texte identique venu d'un autre logiciel, sans `_TYPE`, n'est pas réuni.
- La marque « Pas l'acte » posée sur une citation est un attribut de la citation, donc écrite. Celle posée sur un événement désigne une citation : elle est écrite sous cette citation, à cet événement.
- Ne sont pas écrits : les étiquettes, les autres noms, le type et le code d'un lieu, le surnom de la famille et le nom de regroupement, le type d'un dépôt et l'adresse de son catalogue. `.gramps` les garde.
- La norme ne nomme que quelques formats d'image, sans PNG : Saga écrit le vrai format.
- La page d'une citation est coupée à 248 caractères dans un GEDCOM.
- GEDCOM n'a qu'un mot pour « estimé vers » et ne connaît pas le calendrier persan : voir [ne-rien-perdre.md](ne-rien-perdre.md).

## Critères de réussite

- [x] Étant donné un arbre ou une date de `export.toml`, quand on l'exporte, alors le fichier contient exactement les lignes attendues.
- [x] Étant donné « Ancêtres de » dans les exemples, quand on exporte, alors les personnes attendues sont écrites, et elles seules.
- [x] Étant donné un arbre tiré au hasard, quand on l'exporte, alors le fichier est bien formé, et son import ne change rien de ce qui est déjà dans l'arbre.
- [ ] Étant donné une citation avec une transcription, une traduction et deux textes de la source, quand on l'exporte, alors transcription et textes sont dans `DATA.TEXT`, la traduction en note, et tout revient avec son type et sa marque « privé ».
- [ ] Étant donné une transcription longue, sur plusieurs lignes, citée par trois événements, quand elle revient d'un GEDCOM, alors le texte est identique et n'est qu'une seule note.
- [ ] Étant donné une transcription gardée sur une image, quand elle revient d'un GEDCOM, alors elle est toujours une transcription de cette image.
- [ ] Étant donné un arbre où chaque champ est rempli, quand on l'exporte, alors chaque ligne suit la grammaire de la norme, balises maison et trois écarts voulus mis à part.
- [ ] Étant donné ce même arbre, quand il revient d'un GEDCOM, alors seules manquent les pertes connues, et le rapport d'import ne dit rien des balises de Saga.
- [ ] Étant donné une marque « Pas l'acte » sur une citation ou sur un événement, quand l'arbre revient d'un GEDCOM, alors l'acte est toujours à trouver.
- [ ] Étant donné « Ne pas inclure les données privées », quand on exporte, alors aucune balise maison n'écrit ce qui est privé.
- [x] Étant donné un dossier qui n'existe pas, quand on exporte, alors Saga donne une erreur et ne crée rien.

## Évolutions

- 2 janvier 2027 (à valider) : le GEDCOM suit la norme de plus près et dit plus de choses : transcriptions, attributs, types d'union, cadres. Les attributs des événements et des citations se perdaient, et une transcription revenait en note ordinaire.

## Hors sujet

Ce que l'export cache des personnes vivantes et des données privées, décrit dans [confidentialite.md](confidentialite.md), et ce qui revient d'un fichier exporté, décrit dans [ne-rien-perdre.md](ne-rien-perdre.md).

## Choix techniques

Écriture dans `saga_gedcom::exportgedcom`, lecture dans `saga_gedcom::libgedcom`. Le format `.saga` et l'export `.gramps` ne changent pas. Les nouveautés passent par `GedcomOptions` : les tests venus de Gramps comparent toujours l'ancienne écriture. Les mots de `_TYPE`, `_ATTR` et `_REL` sont en anglais pour les types connus, comme dans `.gramps`, pour se relire dans toutes les langues. La marque « Pas l'acte » d'un événement dépend de `source-ou-acte.md`, à fusionner avant. `import-gedcom.md`, `ne-rien-perdre.md`, le guide et les nouveautés changent en même temps.

`crates/saga-usecases/tests/export_examples_test.rs` lit les exemples et tire les arbres au hasard.

## Questions ouvertes

- Où écrire la transcription ? Recommandé : dans le texte de la source, la place que la norme donne à la copie mot à mot d'un acte. Sinon : en note de la citation, comme aujourd'hui, avec son type en plus.
