# Ne rien perdre

État : décrit ce que Saga fait aujourd'hui. Les changements de comportement sont dans « Évolutions ».

## Besoin

Un arbre enregistré puis rouvert, ou exporté puis réimporté, doit dire la même chose. Quand un format ne sait pas tout garder, ce qu'il perd doit être connu.

## Comportement

- Un arbre fermé puis rouvert est identique, fiche par fiche.
- Un arbre exporté en `.gramps` puis réimporté est identique lui aussi, avec sa personne principale. Seul le texte tapé pour une date que Saga a comprise n'est pas gardé.
- Un arbre exporté en GEDCOM puis réimporté garde les personnes, les unions, les enfants, les événements, les lieux, les notes, les sources et les marques « privé », mais pas tout : voir les cas limites.

Les exemples sont dans [examples/lose-nothing.toml](examples/lose-nothing.toml). En changer une réponse, c'est demander un changement de comportement.

## Cas limites

- GEDCOM ne connaît ni le calendrier islamique ni le calendrier persan : une telle date y est écrite en toutes lettres, « (12 Khordad 1230 (Persian)) ». Saga la relit ; un autre logiciel n'y voit qu'un texte.
- GEDCOM perd aussi la personne principale, les étiquettes, la particule du deuxième nom de famille, « estimé » devant « vers » ou « de … à », l'année double (1826/7) et le jour où l'année commençait (25 mars).
- GEDCOM n'a pas de marque « privé » pour le lien vers un événement : c'est l'événement qui devient privé. Les attributs d'une source, d'une citation ou d'un média n'y sont pas écrits, privés ou non, sauf quelques numéros d'autres logiciels (`_APID`, `RIN`, `RFN`, `REFN`), écrits sans leur marque « privé ». La marque « Ce n'est pas l'acte » d'un événement ou d'une citation n'y est pas écrite non plus : une mention y redevient l'acte, et l'« Arbre de… » que la personne avait dit être l'acte redevient une mention.
- Au retour d'un GEDCOM, l'adresse d'une personne et une adoption deviennent aussi des événements, et un lieu dont le nom contient une virgule est coupé en deux.

## Critères de réussite

- [x] Étant donné un arbre de `lose-nothing.toml`, quand on l'enregistre ou qu'on l'exporte en `.gramps`, alors il revient identique ; en GEDCOM, il revient comme attendu.
- [x] Étant donné l'arbre d'exemple de Gramps, qui a des fiches de toutes sortes, quand il passe par `.gramps`, alors chaque fiche revient identique ; par GEDCOM, seules changent les pertes connues.
- [x] Étant donné un arbre tiré au hasard, quand on l'enregistre ou qu'on l'exporte, alors rien ne se perd, sauf les pertes connues.
- [x] Étant donné l'arbre d'exemple de Gramps dont une sorte de données sur deux est privée, quand il passe par GEDCOM, alors ce qui est privé le reste, et rien d'autre ne le devient.

## Évolutions

- 31 décembre 2026 : un export GEDCOM dit ce qui est privé (`RESN confidential` pour une personne, une famille ou un événement, `_PRIV Y` pour le reste), et l'import le relit. Une fiche privée revenait publique.
- 31 décembre 2026 : une date du calendrier islamique ou persan revient telle quelle d'un GEDCOM. Elle revenait avec les mêmes chiffres dans notre calendrier, à des siècles de là.

## Hors sujet

Ce qu'un export cache des personnes vivantes, décrit dans [confidentialite.md](confidentialite.md), et la lecture d'un GEDCOM venu d'un autre programme, décrite dans [import-gedcom.md](import-gedcom.md).

## Choix techniques

`crates/saga-usecases/tests/lose_nothing_examples_test.rs` lit les exemples, `private_marks_test.rs` suit les marques « privé ». `common/drawn.rs` tire les arbres au hasard, toujours les mêmes.
