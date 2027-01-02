# Exporter un arbre

État : validée le 2 janvier 2027. Codée.

## Besoin

Le fichier exporté est lu par un autre programme, ou gardé comme sauvegarde. Il doit suivre exactement son format, et dire tout ce que ce format permet.

## Comportement

- Saga écrit deux formats : GEDCOM (`.ged`) et Gramps (`.gramps`). Il n'écrit pas de fichier GeneWeb.
- Avec **GEDCOM**, on choisit aussi la **Version de GEDCOM** : 5.5.1, choisie au départ, ou 7.0. Une ligne sous le choix dit à quoi sert chacune. **Témoins en associations (Geneanet)** n'est proposé qu'en 5.5.1 : en 7.0, la norme a une place pour les témoins, et ils sont toujours écrits.
- Avec **Gramps**, on choisit s'il est compressé. Au premier affichage, Gramps est choisi, comme aujourd'hui.
- En ligne de commande, `saga export` prend `--gedcom-version 5.5.1` ou `7.0` (5.5.1 sans rien dire), et refuse cette option avec `.gramps`.

Maquette : https://claude.ai/artifact/WaeyeQ36wThAPxmrV8SHS7
- Chaque personne, famille, fait, note et source est écrit dans les mots du format, avec ses liens et sa marque « privé ». Les dates incertaines et celles des autres calendriers aussi.
- Avec « Ancêtres de », seuls la personne, ses parents et leurs ascendants sont écrits.
- Un fichier Gramps est compressé, sauf si on demande le contraire. Un GEDCOM ne l'est jamais.
- Le fichier prend l'extension de son format, et remplace celui du même nom.
- Quand le dossier n'existe pas, Saga le dit et n'écrit rien.
- Quel que soit l'arbre, aucun lien du fichier ne mène nulle part et chaque ligne d'un GEDCOM est bien formée (255 caractères au plus, sauf un très long chemin de fichier). Réimporté dans l'arbre d'où il vient, le fichier ajoute tout le monde et ne change personne.

### GEDCOM : la norme d'abord

Dans les deux versions, chaque donnée va à la place que la norme lui donne. Ce qui n'y a pas de place est écrit dans une balise maison, qui commence par « _ » comme la norme l'autorise : Saga la relit, un autre logiciel l'ignore ou la garde telle quelle.

En 5.5.1, à la place prévue par la norme :

- **La transcription d'un acte** est un texte de la source (`SOUR.DATA.TEXT`), comme les notes « Texte de la source ». Il peut y en avoir plusieurs dans une citation, chacune avec sa marque « privé ».
- **La traduction** est une note de la citation. La transcription gardée sur une image est une note de cette image.
- Les notes et les sources d'une profession ou d'un nombre d'enfants saisis en attribut (le nombre d'enfants d'une famille n'a que sa valeur dans la norme : le reste est en balise maison).
- La note du lien entre un enfant et sa famille, et chaque surnom saisi en attribut, même quand le nom en a déjà un.
- Un attribut de famille est un événement nommé (`EVEN` et `TYPE`), car la norme n'a pas d'attribut de famille.
- Une date en texte libre est entre parenthèses : `(vers la Saint-Jean)`.
- Un événement dont on ne sait rien dit « Y » quand la norme l'admet, sinon son type ; une profession ou un titre sans texte, que la norme n'admet pas, est un événement nommé (`EVEN` et `TYPE`).
- Un lien web a son adresse, son format et son titre à leur place. L'image d'un site a toujours un format.
- Chaque « @ » d'un texte est doublé. Sans nom de propriétaire, l'en-tête dit « Inconnu » et n'a pas de ligne de droits ; une ligne `_NONE` dit à Saga que ce mot n'est là que pour la norme.

En 5.5.1, en balise maison :

- **Le type d'une note** (`_TYPE`), dont « Transcription » et « Traduction », pour qu'elles reviennent comme telles.
- **Les attributs** d'un événement, d'un lien vers un événement, d'une citation, d'une source, d'un média et d'une image liée (`_ATTR` et `TYPE`), avec leurs notes, leurs sources et leur marque « privé ». L'heure d'un événement et un âge que la norme ne prévoit pas à cet endroit en font partie.
- **Le type d'union** (`_REL`), **le cadre** d'une personne ou d'un acte sur une image (`_CROP`, en pourcentage) et la date d'un média (`_DATE`).
- La description d'une adresse web ou d'un courriel (`_TITL`), la date d'un nom (`_DATE`), et les notes et sources pour lesquelles la norme n'a pas de place (`_NOTE`, `_SOUR`).
- Un lien de beau-fils ou belle-fille, ou d'un type libre, entre un enfant et ses parents (`_FREL`, `_MREL`).

Une note dont le texte est déjà écrit dans ses citations, et que rien d'autre ne cite, n'est pas écrite une seconde fois.

En 5.5.1, trois écarts sont voulus, parce que la forme stricte perdrait l'information chez ceux qui la lisent : les témoins sous leur événement (la forme de Geneanet), le sexe « X » (admis par GEDCOM 7.0), et le téléphone, le courriel ou le site web d'une personne (comme Gramps).

En 7.0, le contenu est le même, avec ces différences :

- La norme a une place pour les attributs de famille (`FACT`), les témoins (`ASSO` et `ROLE`), le sexe « X », l'heure d'un événement, les liens de beau-fils ou d'un type libre (`PEDI OTHER`) et les cadres (`CROP`). Elle compte un cadre en pixels : quand la taille de l'image n'est pas connue, parce que le fichier manque, le cadre va en balise maison.
- La transcription est un texte de la source, la traduction une note de la citation, toutes deux avec leur type en balise maison : la 7.0 n'a pas non plus de mot pour dire « transcription ». Leur langue n'est pas écrite, car Saga ne la connaît pas.
- Un texte n'est jamais coupé, les notes partagées sont des fiches `SNOTE`, le format d'une image est son type MIME, PNG compris.
- Chaque balise maison est déclarée dans l'en-tête (`SCHMA`), comme la norme le demande, avec l'adresse de la page qui l'explique : [docs/gedcom.md](../gedcom.md), en anglais.
- L'en-tête ne dit ni le dossier ni le nom du fichier : la 7.0 n'a pas de place pour eux. L'adresse de chaque image, elle, est complète.
- Un numéro de fiche que la 7.0 n'admet pas (elle veut des majuscules, des chiffres et « _ ») est remplacé, et l'ancien est gardé en balise maison : il revient à l'import.
- Aucun écart à la norme : le téléphone, le courriel et le site web d'une personne vont en balise maison.

Les exemples sont dans [examples/export.toml](examples/export.toml). En changer une réponse, c'est demander un changement de comportement.

## Cas limites

Comportements connus, laissés tels quels.

- L'en-tête d'un GEDCOM donne le dossier de l'ordinateur où il a été écrit, et chaque image son chemin complet. Ces chemins contiennent souvent le nom de l'utilisateur de l'ordinateur.
- GEDCOM n'a pas de fiche de citation : une citation partagée par trois événements est écrite trois fois, avec sa transcription. Au retour, elle devient trois citations, comme aujourd'hui, mais la transcription reste une seule note.
- Un texte identique venu d'un autre logiciel, sans `_TYPE`, n'est pas réuni.
- La marque « Ce n'est pas l'acte » posée sur une citation est un attribut de la citation, donc écrite. Celle posée sur un événement désigne une citation : elle est écrite sous cette citation, à cet événement.
- Ne sont pas écrits : les étiquettes ; les autres noms, le type, le code, les sources et les liens web d'un lieu ; le surnom de la famille, le nom de regroupement, l'origine d'un nom et la particule du deuxième ; le type d'un dépôt et l'adresse de son catalogue. `.gramps` les garde.
- Un lien web sans adresse n'est pas écrit.
- Deux notes de même type et de même texte, chacune dans sa citation, reviennent en une seule note.
- Une image sans titre prend son chemin pour titre au retour.
- Une image peut citer une source, qui a elle-même des images : au-delà de deux niveaux, leurs attributs, leurs notes et leurs sources ne sont pas répétés.
- La norme ne nomme que quelques formats d'image, sans PNG : Saga écrit le vrai format.
- La page d'une citation est coupée à 248 caractères dans un GEDCOM.
- GEDCOM n'a qu'un mot pour « estimé vers » et ne connaît pas le calendrier persan : voir [ne-rien-perdre.md](ne-rien-perdre.md).

## Critères de réussite

- [x] Étant donné un arbre ou une date de `export.toml`, quand on l'exporte, alors le fichier contient exactement les lignes attendues.
- [x] Étant donné « Ancêtres de » dans les exemples, quand on exporte, alors les personnes attendues sont écrites, et elles seules.
- [x] Étant donné un arbre tiré au hasard, quand on l'exporte, alors le fichier est bien formé, et son import ne change rien de ce qui est déjà dans l'arbre.
- [x] Étant donné une citation avec une transcription, une traduction et deux textes de la source, quand on l'exporte, alors transcription et textes sont dans `DATA.TEXT`, la traduction en note, et tout revient avec son type et sa marque « privé ».
- [x] Étant donné une transcription longue, sur plusieurs lignes, citée par trois événements, quand elle revient d'un GEDCOM, alors le texte est identique et n'est qu'une seule note.
- [x] Étant donné une transcription gardée sur une image, quand elle revient d'un GEDCOM, alors elle est toujours une transcription de cette image.
- [x] Étant donné un arbre où chaque champ est rempli, quand on l'exporte, alors chaque ligne suit la grammaire de la norme, balises maison et trois écarts voulus mis à part.
- [x] Étant donné ce même arbre, quand il revient d'un GEDCOM, alors seules manquent les pertes connues, et le rapport d'import ne dit rien des balises de Saga.
- [x] Étant donné ce même arbre exporté en 7.0, alors chaque ligne suit la grammaire de la 7.0, sans aucun écart, et il revient avec les mêmes pertes, ou moins, qu'en 5.5.1.
- [x] Étant donné **GEDCOM** choisi, alors la version se choisit, et le fichier écrit annonce cette version ; avec **Gramps**, le choix de la version n'est pas montré.
- [x] Étant donné `saga export --gedcom-version 7.0`, alors le fichier est en 7.0 ; avec `.gramps`, c'est refusé avec la raison.
- [ ] Les écrans sont conformes à la maquette : GEDCOM 5.5.1, GEDCOM 7.0, Gramps (à vérifier à l'œil).
- [x] Étant donné une marque « Ce n'est pas l'acte » sur une citation ou sur un événement, quand l'arbre revient d'un GEDCOM, alors l'acte est toujours à trouver.
- [x] Étant donné « Ne pas inclure les données privées », quand on exporte, alors aucune balise maison n'écrit ce qui est privé.
- [x] Étant donné un dossier qui n'existe pas, quand on exporte, alors Saga donne une erreur et ne crée rien.

## Évolutions

- 2 janvier 2027 : deux formats, GEDCOM et Gramps, et le choix de la version de GEDCOM, 5.5.1 ou 7.0.
- 2 janvier 2027 : le GEDCOM suit la norme de plus près et dit plus de choses : transcriptions, attributs, types d'union, cadres. Les attributs des événements et des citations se perdaient, et une transcription revenait en note ordinaire.

## Hors sujet

Le fichier `.gdz` de la version 7.0, qui réunit l'arbre et ses images : à faire ensuite, si le besoin est là. La langue d'une transcription.

Ce que l'export cache des personnes vivantes et des données privées, décrit dans [confidentialite.md](confidentialite.md), et ce qui revient d'un fichier exporté, décrit dans [ne-rien-perdre.md](ne-rien-perdre.md).

## Choix techniques

Écriture dans `saga_gedcom::exportgedcom`, lecture dans `saga_gedcom::libgedcom`. Deux pull requests : la 5.5.1 et sa relecture, puis la 7.0, à l'export et à l'import, avec le choix à l'écran. Le format `.saga` et l'export `.gramps` ne changent pas. Il n'y a qu'un écrivain et qu'un lecteur, ceux de la 5.5.1 : `saga_gedcom::seven` change leurs lignes en celles de la 7.0, et l'inverse. Les nouveautés passent par `GedcomOptions` : les tests venus de Gramps comparent toujours l'ancienne écriture. Les mots de `_TYPE`, `_ATTR` et `_REL` sont en anglais pour les types connus, comme dans `.gramps`, pour se relire dans toutes les langues. La marque « Ce n'est pas l'acte » d'un événement suit `source-ou-acte.md`. `import-gedcom.md`, `ne-rien-perdre.md`, le guide et les nouveautés changent en même temps.

`crates/saga-usecases/tests/export_examples_test.rs` lit les exemples et tire les arbres au hasard.

`crates/saga-usecases/tests/gedcom_complete_test.rs` exporte un arbre inventé où chaque champ est rempli, et vérifie chaque ligne avec la grammaire de la 5.5.1 (`common/standard551.rs`) et celle de la 7.0 (`common/standard70.rs`).
