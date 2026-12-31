# Ranger les lieux et les sources

État : décrit ce que Saga fait aujourd'hui. Aucun changement de comportement.

## Besoin

Ces deux outils réécrivent beaucoup de fiches d'un coup. Ce qu'ils en font doit être connu d'avance.

## Comportement

- **Lire un lieu** : la commune, son code, ce qui l'entoure et le lieu-dit qui la précède.
- **Ranger les lieux** : un lieu écrit d'un bloc devient une hiérarchie (lieu-dit, commune, département, région, pays). Les écritures d'une même commune sont réunies. Ce qui est inconnu ou ambigu reste tel quel ; ce qui est douteux est montré sans être coché.
- **Lire un lien** : le site, le registre et la vue.
- **Ranger les sources** : une source dont le titre est un lien devient son registre, et la vue la page de la citation. Une page déjà écrite reste. Aucun lien n'est perdu.

Les exemples sont dans [examples/tidy-places.toml](examples/tidy-places.toml) et [examples/tidy-sources.toml](examples/tidy-sources.toml). En changer une réponse, c'est demander un changement de comportement.

## Cas limites

- Un département seul n'est pas rangé : Saga cherche des communes.
- Une commune inconnue n'est proposée dans son département que si un autre lieu de l'arbre y est.
- De deux lieux-dits à une lettre près, un seul est rangé, l'autre reste douteux.
- Les liens de FamilySearch, de Gallica et de Filae ne sont pas reconnus.

## Critères de réussite

- [x] Étant donné un titre ou un lien des exemples, quand Saga le lit, alors il y trouve ce qui est attendu.
- [x] Étant donné un arbre des exemples, quand on range ce que Saga coche, alors chaque événement mène au lieu attendu et chaque citation à la source attendue.

## Hors sujet

La recherche sur Wikidata elle-même : un répertoire inventé, dans le fichier d'exemples, la remplace. Aucun site n'est interrogé.

## Choix techniques

`crates/saga-calc/tests/tidy_examples_test.rs` lit les exemples.
