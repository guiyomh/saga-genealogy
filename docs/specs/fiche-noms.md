# Les noms sur la fiche d'une personne

État : validée le 1er janvier 2027

## Besoin

Voir les alias d'une personne dès le haut de sa fiche, sans descendre jusqu'à un panneau qui répète d'abord le nom déjà écrit en titre.

## Comportement attendu

- Les autres noms (alias, nom marital, type libre) s'affichent en haut de la fiche, sous les étiquettes et au-dessus de la naissance, une ligne par nom : le type, le nom, puis la date et la source s'il y en a. Une source longue est coupée à une ligne ; la souris dessus la montre en entier. Il n'y a plus de panneau « Noms ».
- **+ Autre nom**, à côté de **+ Étiquette**, ouvre le formulaire sous ces lignes, avec « Alias » déjà choisi.
- Le crayon d'une ligne ouvre le même formulaire à sa place : type, prénom, nom, date, **Supprimer**, **Annuler**, **Enregistrer**.
- Au-delà de trois noms, la fiche en montre trois, puis « Voir les 2 autres noms » ; « Voir moins de noms » les replie.
- Sur la page **Modifier**, « + Surnom, autre nom, titre, particule, date » donne aussi le type et la date du nom de la personne.

Maquette : <https://claude.ai/artifact/HSZctEoCwkrN3g5RWNJEvL>, proposition A.

## Cas limites

- Sans autre nom : aucune ligne, seulement **+ Autre nom**.
- Le nom du titre n'a une ligne que s'il porte une date, une source, ou un autre type que « Nom de naissance » (un type inconnu ne compte pas). Son crayon ne propose pas **Supprimer**.
- « Nom marital (nom de l'époux) » s'écrit « Nom marital » sur la ligne, et en entier dans le formulaire.
- Un nom qu'on vient d'ajouter est toujours visible : la liste se déplie. Elle se replie quand on passe à une autre personne.
- Sans assez de place à droite du portrait, le formulaire s'ouvre dessous, sur toute la largeur.
- Arbre en lecture seule, ou fiche qu'une autre personne modifie : les noms restent, sans crayon ni **+ Autre nom**.
- Enregistrer la page **Modifier** sans toucher au type ni à la date les laisse tels quels, même une date que Saga n'a pas comprise.

## Critères de réussite

- [x] Étant donné une personne avec deux alias, quand sa fiche s'ouvre, alors ils sont sous les étiquettes, et le nom du titre n'est pas répété.
- [x] Étant donné ces alias, quand on clique sur le crayon du premier, alors le formulaire prend sa place.
- [x] Étant donné une personne sans autre nom, quand sa fiche s'ouvre, alors il n'y a aucune ligne, et **+ Autre nom** est là.
- [x] Étant donné le nom du titre, quand il reçoit une date ou un autre type, alors il a sa ligne, et la perd avec eux.
- [x] Étant donné cinq alias, quand la fiche s'ouvre, alors trois se voient ; le lien montre les cinq, puis les replie ; un sixième ajouté se voit.
- [x] Étant donné **+ Autre nom**, quand on enregistre sans choisir de type, alors le nom est un alias.
- [x] Étant donné la page **Modifier**, quand on y change le type ou la date du nom, alors ils sont enregistrés ; sinon ils restent tels quels.
- [x] Les écrans sont conformes à la maquette : deux noms, aucun, cinq, formulaire ouvert (à vérifier à l'œil).

## Hors sujet

Les sources et les notes d'un nom se gardent, mais ne se modifient pas ici, comme avant.

## Choix techniques

`crates/saga-app/src/person/` : `sheet/components/names.rs`, `name_form.rs`, `person_editor.rs`. Rien ne change dans le format des fichiers.

## Questions ouvertes

Aucune.

## Évolutions

- 1er janvier 2027 : le panneau « Noms » du bas de la fiche laisse la place aux lignes sous les étiquettes, pour voir les alias sans descendre.
