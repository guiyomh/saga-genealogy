# Réparer l'arbre

État : décrit ce que Saga fait aujourd'hui. Les changements de comportement sont dans « Évolutions ».

## Besoin

Un import, un autre logiciel ou une panne peut laisser dans l'arbre des fiches qui se contredisent sur leurs liens, ou qui citent une fiche disparue. « Réparer l'arbre » montre ce qui ne va pas, puis le corrige en une fois, sans perdre ce que les fiches disent.

## Comportement

- Saga annonce d'abord ce qu'il corrigerait, sur une copie : l'arbre ne change pas. La réparation fait ensuite ce qui était annoncé, en une seule étape, qu'« Annuler » reprend.
- Entre une personne et une famille, c'est la famille qui fait foi. Une personne qu'elle cite comme parent ou enfant et dont la fiche ne le dit pas est complétée ; une fiche qui cite une famille qui ne la connaît pas perd ce lien.
- Un lien vers un parent, un enfant ou une famille qui n'existe pas est retiré. Une famille où il ne reste ni parent ni enfant est supprimée.
- Toute autre fiche citée et introuvable (événement, lieu, source, citation, dépôt, média, note, étiquette, personne associée, famille d'une ordonnance) est créée avec le nom « Inconnu », et une note en donne l'origine, sauf pour une étiquette. Une naissance reste une naissance, un décès un décès.
- Une naissance ou un décès enregistré avec un autre type reprend le bon type.
- Un père enregistré comme femme ou une mère enregistrée comme homme change de place avec l'autre parent, même s'il n'y en a pas. Deux parents du même sexe ne bougent pas.
- Un parent cité aussi comme enfant de la même famille n'en est plus l'enfant. Un enfant, des parents ou un couple cités deux fois ne le sont plus qu'une.
- Deux fiches de même numéro : la seconde en reçoit un autre.
- Une fiche qui ne dit rien est supprimée, quel que soit son numéro.
- Les caractères invisibles d'une note deviennent des espaces, et un lien vers une fiche disparue s'en va, le texte reste. Les autres noms d'un lieu ne sont ni vides, ni répétés, ni égaux à son nom.
- Un nom affiché selon un format supprimé reprend le format par défaut, et un rôle personnalisé qui porte le nom d'un rôle de Saga devient ce rôle.
- Si la table interne des liens ne correspond plus aux fiches, Saga la refait.
- Un média dont le fichier manque est seulement signalé, et garde son empreinte, qui permet de reconnaître le fichier.
- Un média dont le fichier n'est plus celui que la fiche connaissait est annoncé dans le compte rendu de la réparation, et la fiche prend l'empreinte du fichier actuel. Une empreinte qui n'a jamais été écrite l'est alors, sans être annoncée : rien n'était faux.

Les exemples sont dans [examples/repair.toml](examples/repair.toml), sauf pour les formats de nom, les rôles et la table interne, que tient `crates/saga-calc/tests/check_oracle.rs`, et les empreintes, que tient `check_test.rs`. En changer une réponse, c'est demander un changement de comportement.

## Cas limites

- Le média créé pour un média introuvable n'a pas de fichier : il est signalé à la vérification suivante.
- Une fiche introuvable citée par plusieurs autres n'est créée et annoncée qu'une fois, avec la première qui la cite.
- Un lien vide, qui ne cite rien, reçoit une fiche « Inconnu » pour un événement, une personne associée, un lieu englobant, la source d'une citation ou un dépôt. Il est laissé tel quel, sans rien annoncer, pour une note, une citation, un média ou une étiquette.
- Un même événement servant à la fois de naissance et de décès prend le type « Décès », et les deux corrections sont annoncées de nouveau à chaque vérification.
- La vérification ne dit pas quels fichiers ont changé : il faudrait les lire tous, et la fenêtre resterait figée pendant ce temps. Seule la réparation les lit, comme avant, et l'annonce après coup.
- Une famille sans personne reste quand une ordonnance la cite.

## Critères de réussite

- [x] Étant donné un arbre de `repair.toml`, quand on le vérifie, alors Saga annonce exactement ce qui est attendu et ne change rien.
- [x] Étant donné le même arbre, quand on le répare, alors Saga corrige ce qui était annoncé et l'arbre est celui qui est attendu.
- [x] Étant donné un arbre réparé, quand on le vérifie à nouveau, alors il ne reste rien à corriger, sauf un fichier introuvable et un événement servant à la fois de naissance et de décès (« Cas limites »).

## Évolutions

- 1er janvier 2027 : une personne qui cite plusieurs familles de parents introuvables les perd toutes en une seule réparation. Il en fallait plusieurs.
- 1er janvier 2027 : un média garde son empreinte quand son fichier est introuvable, et un fichier qui a changé est annoncé. Les deux se faisaient sans rien dire.
- 1er janvier 2027 : corriger le type d'une naissance ou d'un décès n'ajoute plus de note que rien ne cite.
- 1er janvier 2027 : la ligne de commande compte aussi les liens retirés vers des familles de parents introuvables. Elle pouvait répondre qu'il n'y avait pas d'erreur.

## Hors sujet

- Les dates et les âges impossibles : voir [Vérifier l'arbre](verifier.md).
- La commande `check` de la ligne de commande, qui garde le compte rendu de Gramps, à cette ligne près. Il ne parle pas des fichiers qui ont changé.

## Choix techniques

`crates/saga-calc/tests/repair_examples_test.rs` lit les exemples. L'annonce et la réparation suivent les mêmes étapes, l'annonce sur une copie.
