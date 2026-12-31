# Ne rien perdre

État : décrit ce que Saga fait aujourd'hui. Aucun changement de comportement.

## Besoin

Un arbre enregistré puis rouvert, ou exporté puis réimporté, doit dire la même chose. Quand un format ne sait pas tout garder, ce qu'il perd doit être connu.

## Comportement

- Un arbre fermé puis rouvert est identique, fiche par fiche.
- Un arbre exporté en `.gramps` puis réimporté est identique lui aussi, avec sa personne principale. Seul le texte tapé pour une date que Saga a comprise n'est pas gardé.
- Un arbre exporté en GEDCOM puis réimporté garde les personnes, les unions, les enfants, les événements, les lieux, les notes et les sources, mais pas tout : voir les cas limites.

Les exemples sont dans [examples/lose-nothing.toml](examples/lose-nothing.toml). En changer une réponse, c'est demander un changement de comportement.

## Cas limites

- **À corriger** : l'export GEDCOM oublie les marques « privé », sans le dire. Une fiche privée revient publique.
- **À corriger** : une date du calendrier islamique ou persan passée par GEDCOM revient avec les mêmes chiffres dans notre calendrier.
- GEDCOM perd aussi la personne principale, les étiquettes, la particule du deuxième nom de famille, « estimé » devant « vers » ou « de … à », et l'année double (1826/7).
- Au retour d'un GEDCOM, l'adresse d'une personne et une adoption deviennent aussi des événements, et un lieu dont le nom contient une virgule est coupé en deux.

## Critères de réussite

- [x] Étant donné un arbre de `lose-nothing.toml`, quand on l'enregistre ou qu'on l'exporte en `.gramps`, alors il revient identique ; en GEDCOM, il revient comme attendu.
- [x] Étant donné l'arbre d'exemple de Gramps, qui a des fiches de toutes sortes, quand il passe par `.gramps`, alors chaque fiche revient identique ; par GEDCOM, seules changent les pertes connues.
- [x] Étant donné un arbre tiré au hasard, quand on l'enregistre ou qu'on l'exporte, alors rien ne se perd, sauf les pertes connues.

## Hors sujet

Ce qu'un export cache des personnes vivantes, décrit dans [confidentialite.md](confidentialite.md), et la lecture d'un GEDCOM venu d'un autre programme, décrite dans [import-gedcom.md](import-gedcom.md).

## Choix techniques

`crates/saga-usecases/tests/lose_nothing_examples_test.rs` lit les exemples. `common/drawn.rs` tire les arbres au hasard, toujours les mêmes.
