# Personnes vivantes et données privées

État : décrit ce que Saga fait aujourd'hui. Aucun changement de comportement.

## Besoin

Quand on demande d'exclure les personnes vivantes ou les données privées, rien d'elles ne doit sortir de l'arbre. Une erreur ici ne se voit pas : le fichier est déjà envoyé. Le comportement est donc écrit en exemples lisibles, « telle donnée en entrée, tel résultat en sortie », que les tests exécutent.

L'exclusion des données privées était déjà bien vérifiée. Le jugement « vivante ou décédée », lui, ne l'était que par comparaison avec Gramps.

## Comportement

### Qui est présumé vivant

La même réponse sert à l'export, à l'assistant IA, aux rapports, à l'écran Arbre et à la recherche sur les sites.

1. **Naissance et décès connus** : le décès décide. Une inhumation, une crémation, une cause de décès ou une succession remplacent un décès absent ; un baptême remplace une naissance absente.
2. **Naissance connue, sans décès** : la personne est présumée vivante jusqu'à ses 110 ans. Un décès enregistré sans date la dit décédée.
3. **Dates imprécises** : « vers » couvre 50 ans de part et d'autre, « après » 50 ans ensuite, « entre » va jusqu'à la seconde date.
4. **Sans naissance** : Saga l'estime d'après les parents, les frères et sœurs, le conjoint, les descendants, puis les ancêtres, à raison de 20 ans par génération, et compte 110 ans à partir de là.
5. **Aucun indice** : la personne est présumée vivante.

Les exemples sont dans [exemples/personne-vivante.toml](exemples/personne-vivante.toml), que les tests lisent. En changer une réponse, c'est demander un changement de comportement.

### Ce qui sort d'un export

- **« Ne pas inclure les individus vivants »** retire la personne, les liens vers elle et ce qui ne menait qu'à elle. L'union d'une personne vivante perd ses événements.
- **« Ne pas inclure les données privées »** retire chaque fiche privée, chaque partie privée d'une fiche publique et les liens vers elles.
- Le reste de l'arbre sort entier.

## Cas limites

Comportements connus, laissés tels quels. Les premiers sont écrits dans le fichier d'exemples, sous « Connu, laissé tel quel ».

- Un décès sans date, quand la naissance est inconnue aussi, ne suffit pas : la personne est présumée vivante. De même pour un décès récent et imprécis (« après 1990 »).
- Les événements de la personne autres que la naissance et le décès, un métier daté par exemple, ne comptent pas. Un mariage ne compte que si le conjoint est dans l'arbre.
- Une personne sans date dont seul un ancêtre lointain est daté peut être dite décédée alors qu'elle vit peut-être.
- La note, l'image, l'attribut et la source de l'union d'une personne vivante restent dans l'export si l'autre membre du couple est montré.
- Avec les deux cases cochées, l'union d'une personne à la fois vivante et privée garde ses événements, un mariage et sa date par exemple, si l'autre membre du couple ou un enfant est montré. Avec la seule case des vivants, elle les perd.
- Le nom d'une personne vivante écrit dans la note d'un ancêtre, ou visible sur une image, n'est pas reconnu. Le guide le dit déjà.

## Critères de réussite

- [x] Étant donné une personne de `personne-vivante.toml`, quand Saga la juge à la date du fichier, alors la réponse est celle attendue.
- [x] Étant donné une naissance quelconque, quand il n'y a pas de décès, alors la personne est vivante jusqu'à la veille de ses 110 ans et décédée ensuite ; avec un décès, daté ou non, elle est décédée.
- [x] Étant donné un arbre inventé au hasard, quand on exporte sans les vivants, sans les données privées ou sans les deux, alors aucun texte caché n'est dans le fichier, aucun lien ne mène à une fiche absente et aucune personne à montrer ne manque, en GEDCOM comme en `.gramps`.

Les tests fixent la date du jour, la langue et le hasard, et n'utilisent pas le réseau.

## Hors sujet

Tout changement de ces règles. Les livres, qui contiennent tout l'arbre.

## Choix techniques

- `crates/saga-calc/tests/alive_examples_test.rs` lit les exemples ; `crates/saga-usecases/tests/export_random_test.rs` invente les arbres. `proptest` et `toml` ne servent qu'aux tests.
- Les comparaisons avec Gramps restent, comme filet de sécurité.

## Évolutions

- 2026-12-31 : première version, qui décrit l'existant.
