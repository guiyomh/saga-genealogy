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
- Une femme enregistrée comme père et un homme comme mère changent de place. Deux parents du même sexe ne bougent pas.
- Deux fiches de même numéro : la seconde en reçoit un autre.
- Une fiche qui ne dit rien est supprimée, quel que soit son numéro.
- Un média dont le fichier manque est seulement signalé.

Les exemples sont dans [examples/repair.toml](examples/repair.toml). En changer une réponse, c'est demander un changement de comportement.

## Cas limites

- Le média créé pour un média introuvable n'a pas de fichier : il est signalé à la vérification suivante.
- Une fiche introuvable citée par plusieurs autres n'est créée et annoncée qu'une fois, avec la première qui la cite, pour les citations, médias, notes et étiquettes ; pour les autres, chaque fiche qui la cite est annoncée.
- Corriger le type d'une naissance ou d'un décès ajoute aussi à l'arbre la note d'origine, que rien ne cite.
- Une famille sans personne reste quand une ordonnance la cite.

## Critères de réussite

- [x] Étant donné un arbre de `repair.toml`, quand on le vérifie, alors Saga annonce exactement ce qui est attendu et ne change rien.
- [x] Étant donné le même arbre, quand on le répare, alors Saga corrige ce qui était annoncé et l'arbre est celui qui est attendu.
- [x] Étant donné un arbre réparé, quand on le vérifie à nouveau, alors il ne reste rien à corriger.

## Évolutions

- 1er janvier 2027 : une personne qui cite plusieurs familles de parents introuvables les perd toutes en une seule réparation. Il en fallait plusieurs.

## Hors sujet

- Les dates et les âges impossibles : voir [Vérifier l'arbre](verifier.md).
- La commande `check` de la ligne de commande, qui garde le compte rendu de Gramps.

## Choix techniques

`crates/saga-calc/tests/repair_examples_test.rs` lit les exemples. L'annonce et la réparation suivent les mêmes étapes, l'annonce sur une copie.
