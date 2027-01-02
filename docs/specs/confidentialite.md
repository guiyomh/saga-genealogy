# Personnes vivantes et données privées

État : décrit ce que Saga fait aujourd'hui. Les changements de comportement sont dans « Évolutions ».

## Besoin

Quand on demande d'exclure les personnes vivantes ou les données privées, rien d'elles ne doit sortir de l'arbre. Une erreur ici ne se voit pas : le fichier est déjà envoyé. Le comportement est donc écrit en exemples lisibles, « telle donnée en entrée, tel résultat en sortie », que les tests exécutent.

L'exclusion des données privées était déjà bien vérifiée. Le jugement « vivante ou décédée », lui, ne l'était que par comparaison avec Gramps.

## Comportement

### Qui est présumé vivant

La même réponse sert à l'export, à l'assistant IA, aux rapports, à l'écran Arbre et à la recherche sur les sites.

1. **Naissance et décès connus** : le décès décide. Une inhumation, une crémation, une cause de décès ou une succession remplacent un décès absent ; un baptême remplace une naissance absente. Une date sans son année (« 12 mars ») ne dit rien de l'époque : Saga fait comme si la date manquait.
2. **Naissance connue, sans décès** : la personne est présumée vivante jusqu'à ses 110 ans. Un décès enregistré sans date la dit décédée.
3. **Dates imprécises** : « vers » couvre 50 ans de part et d'autre, « après » 50 ans ensuite, « avant » s'arrête à la date, « entre » va jusqu'à la seconde date.
4. **Sans naissance** : Saga l'estime, puis compte 110 ans. Il cherche d'abord du côté des parents (née au moins 13 ans après eux, et au plus tard l'année de la mort de sa mère ou celle qui suit la mort de son père) et des frères et sœurs (20 ans d'écart au plus), puis du conjoint (20 ans d'écart au plus) ou du mariage, puis des descendants et des ancêtres plus lointains, à raison de 20 ans par génération.
5. **Aucun indice** : la personne est présumée vivante.

Ces durées (110, 50, 20 et 13 ans) sont les valeurs de départ des préférences, celles des exemples ; les changer change qui est présumé vivant.

Les exemples sont dans [examples/living-person.toml](examples/living-person.toml), que les tests lisent. Les tableaux « estimate » y donnent aussi la naissance et le décès que Saga estime, et pourquoi. En changer une réponse, c'est demander un changement de comportement.

### Ce qui sort d'un export

- **« Ne pas inclure les individus vivants »** retire la personne, les liens vers elle et ce qui ne menait qu'à elle. L'union d'une personne vivante perd ses événements, même si cette personne est aussi privée et que les deux cases sont cochées.
- **« Ne pas inclure les données privées »** retire chaque fiche privée, chaque partie privée d'une fiche publique et les liens vers elles.
- Le reste de l'arbre sort entier.

## Cas limites

Comportements connus, laissés tels quels. Les premiers sont écrits dans le fichier d'exemples, sous « Known, left as is ».

- Un décès sans date, ne suffit pas quand la naissance est inconnue aussi, sauf si la date d'un parent, d'un frère ou d'une sœur permet de l'estimer : la personne est présumée vivante. De même pour un décès récent et imprécis (« après 1990 »).
- Les événements de la personne autres que la naissance et le décès, un métier daté par exemple, ne comptent pas. Un mariage ne compte que si le conjoint est dans l'arbre.
- Une personne sans date dont seul un ancêtre lointain est daté peut être dite décédée alors qu'elle vit peut-être.
- La note, l'image, l'attribut et la source de l'union d'une personne vivante restent dans l'export si l'autre membre du couple ou un enfant est montré.
- Le nom d'une personne vivante écrit dans la note d'un ancêtre, ou visible sur une image, n'est pas reconnu. Le guide le dit déjà.

## Critères de réussite

- [x] Étant donné une personne de `living-person.toml`, quand Saga la juge à la date du fichier, alors la réponse est celle attendue.
- [x] Étant donné une naissance quelconque, quand il n'y a pas de décès, alors la personne est vivante jusqu'à la veille de ses 110 ans et décédée ensuite ; avec un décès, daté ou non, elle est décédée.
- [x] Étant donné un arbre inventé au hasard, quand on exporte sans les vivants, sans les données privées ou sans les deux, alors, hors cas limites ci-dessus, aucun texte caché n'est dans le fichier, aucun lien ne mène à une fiche absente et aucune personne à montrer ne manque, en GEDCOM comme en `.gramps`.

Les tests fixent la date du jour, la langue et le hasard, et n'utilisent pas le réseau.

## Hors sujet

Tout changement de ces règles. Les livres, qui contiennent tout l'arbre.

## Choix techniques

- `crates/saga-calc/tests/alive_examples_test.rs` lit les exemples ; `crates/saga-usecases/tests/export_random_test.rs` invente les arbres. `proptest` et `toml` ne servent qu'aux tests.
- Les comparaisons avec Gramps restent, comme filet de sécurité.

## Évolutions

- 2026-12-31 : première version, qui décrit l'existant.
- 2026-12-31 : avec les deux cases cochées, l'union d'une personne à la fois vivante et privée perd ses événements. Son mariage et sa date sortaient de l'arbre.
- 2027-01-01 : les exemples disent aussi la naissance et le décès estimés, avec leur raison. Aucune réponse n'a changé.
- 2027-01-01 : une lignée de plusieurs centaines de générations sans aucune date n'arrête plus le programme.
- 2027-01-02 : une date sans année ne compte plus. Elle passait pour l'an 0 : une personne née « le 12 mars », sans année, était dite décédée, même baptisée en 1990, et sortait dans un export sans les vivants.
