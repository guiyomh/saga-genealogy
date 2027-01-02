# Dire qu'une source n'est pas l'acte

État : validée le 2027-01-02

## Besoin

Un acte parle souvent d'autres événements que le sien : un acte de mariage donne la naissance des époux, un acte de décès dit que le père est déjà mort. Le citer pour ces événements est utile, mais il n'en est pas l'acte, et celui-ci reste à trouver.

Saga sait déjà le dire par la case **Ce n'est pas l'acte**. Trois choses manquent :

- La marque vaut pour un type d'acte entier. Si l'acte de décès de Louise mentionne aussi le décès de Georges, la cocher pour Georges la coche pour Louise, dont l'acte redevient « à trouver ».
- Un assistant relié à l'arbre (`saga mcp`) ne peut pas la poser. Chaque mention qu'il rattache fait donc sortir un acte de la liste **À faire**.
- L'assistant ne la voit que dans la citation, pas dans la personne ni dans l'événement.

## Comportement attendu

### La marque porte sur un événement

- Sur la fiche, **Ce n'est pas l'acte** ne vaut que pour l'événement à côté duquel on coche. Les autres événements de la même citation ne changent pas.
- Dans la fenêtre de la citation, quand elle est rattachée à plusieurs événements du même type, il y a une case par événement, avec la personne et la date : « Ce n'est pas l'acte de décès de Georges Garnier (avant 1850) ». Avec un seul événement de ce type, la case et ses mots ne changent pas.
- Cela concerne la naissance, le baptême, le mariage, le décès et l'inhumation, et ce qui en tient lieu. Saga ne cherche pas d'acte pour les autres événements.
- **Les marques déjà posées restent valables** et gardent leur sens : tous les événements de ce type. Rien n'est converti à l'ouverture. Une marque posée sur un événement l'emporte sur celle de la citation, qui l'emporte sur ce que Saga suppose (un arbre en ligne n'est pas un acte).
- Une image ajoutée à un événement ne va plus sur une citation qui n'en est qu'une mention : elle va sur la première citation qui est l'acte, sinon sur l'événement.

### Poser la marque avec l'assistant

Comme les autres changements, chacun est préparé, montré, puis enregistré par `save_changes` après l'accord de la personne. Le texte à accepter dit en clair si la citation est l'acte ou une mention.

- **En rattachant**, l'assistant dit pour chaque événement si la citation en est l'acte, par `is_the_record` (oui ou non) : dans `attach`, dans chaque objet de `supports` de `add_citation`, et dans chaque citation de `add_event`, dont la liste devient `{id, is_the_record}`.
- **C'est obligatoire** pour un événement dont Saga cherche l'acte : sans réponse, la préparation est refusée, avec la raison. L'assistant ne peut donc pas l'oublier.
- **Après coup**, un nouvel outil, `mark_record`, prend une citation, un événement et `is_the_record`. Il sert aussi à revenir en arrière, et à corriger ce qui a déjà été rattaché.

### Lire la marque

- `get_person`, `get_family` et `get_event` : chaque citation d'un événement dont Saga cherche l'acte dit `is_the_record`, et l'événement dit `record` : `found` (l'acte est là), `only_mentioned` (des sources, mais pas l'acte) ou `no_source`.
- `get_citation` : chaque événement de `supports` dit `is_the_record`.
- `list_relatives` : chaque naissance et chaque décès dit aussi `record`, à côté du nombre de citations.
- `list_todo` ne change pas : un acte seulement mentionné y reste, comme aujourd'hui quand la marque est posée, avec « has another source: the record is still to be found ».

### Les instructions du serveur

Elles disent, avec `--write` : un acte n'est l'acte que de l'événement pour lequel il a été dressé ; pour tout autre événement qu'il mentionne (la naissance des époux dans un mariage, le décès d'un parent, un mariage en marge d'une naissance), rattacher la citation avec `is_the_record` à non. Dans tous les cas, elles disent qu'un événement `only_mentioned` n'a pas son acte, et de ne pas le présenter comme prouvé par lui.

Maquette : https://claude.ai/artifact/XmWqFiqnFyUrVo25L3pPX3

## Cas limites

- Un acte pour deux événements, comme un décès et une inhumation dans le même acte : il peut être l'acte des deux.
- Un événement d'un autre type (recensement, métier) : donner `is_the_record` est refusé, avec la raison.
- La citation n'est pas rattachée à l'événement : `mark_record` est refusé, et dit d'utiliser `attach`.
- La citation est déjà rattachée à l'événement, et `attach` donne une autre réponse : la marque change, et le texte à accepter le dit.
- L'assistant corrige le type d'un événement, qui devient un décès par exemple : ses citations en sont l'acte, sauf marque contraire. Le texte à accepter le dit, et `mark_record` le corrige.
- La citation est retirée de l'événement ou supprimée : sa marque part avec elle. Annuler la ramène.
- Deux citations ou deux événements fusionnés : les marques restent. Si elles se contredisent pour un même événement (l'une des deux citations était son acte, l'autre non), il revient dans **À faire**, et la personne décoche la case ; un acte n'est jamais dit trouvé à tort.
- Une source privée cachée à l'assistant : `record` n'est pas donné quand il serait faux, car Saga compte cette source et l'assistant ne la voit pas.
- Un rapport qui inclut les attributs n'imprime pas ces marques.
- Une version plus ancienne de Saga qui ouvre l'arbre, ou le partage, ne voit pas les nouvelles marques : elle compte la mention comme l'acte, sans rien perdre.

## Critères de réussite

- [x] Étant donné une citation rattachée à deux décès, quand on coche **Ce n'est pas l'acte** sur la fiche de l'un, alors l'autre garde son acte.
- [x] Étant donné un acte de mariage rattaché à deux naissances et à trois décès, quand ils sont marqués, alors il reste l'acte du mariage, et les cinq autres actes restent à trouver.
- [x] Étant donné un arbre qui a déjà des marques sur ses citations, quand on l'ouvre, alors chaque acte est trouvé ou à trouver comme avant, et rien n'est écrit.
- [x] Étant donné une ancienne marque, quand on la décoche pour un seul événement, alors les autres événements du même type ne changent pas.
- [x] Étant donné ces marques, quand l'arbre est exporté en `.gramps` puis réimporté, alors elles reviennent identiques, même dans un arbre qui a déjà des fiches.
- [x] Étant donné une citation retirée, supprimée ou fusionnée, alors les marques suivent ce que disent les cas limites, et Annuler ramène l'état d'avant.
- [x] Étant donné un événement dont la première source n'est qu'une mention, quand on lui ajoute une image, alors elle ne va pas sur cette mention.
- [x] Étant donné `attach`, `add_citation` et `add_event` sur une naissance, un mariage ou un décès, quand `is_the_record` manque, alors c'est refusé ; quand il est donné, alors le texte à accepter le dit et l'arbre le garde.
- [x] Étant donné une citation déjà rattachée, quand l'assistant utilise `mark_record`, alors la marque est posée ou retirée pour cet événement seulement.
- [x] Étant donné une mention, quand l'assistant lit la personne, la famille, l'événement, la citation ou les ancêtres, alors il la distingue de l'acte ; aucune source cachée n'est révélée.
- [x] Étant donné une mention rattachée par l'assistant, quand il demande `list_todo`, alors l'acte y est toujours.
- [x] Étant donné chacun des cas refusés ci-dessus, quand l'assistant prépare, alors il est refusé avec la raison.
- [x] Étant donné l'arbre ouvert dans Saga, quand on enregistre, alors la marque y apparaît et s'annule d'un coup.
- [x] La fenêtre de la citation est conforme à la maquette : un seul événement par type, et plusieurs (à vérifier à l'œil).

## Hors sujet

- **GEDCOM** : la marque n'y est pas écrite, comme aujourd'hui. Un arbre qui revient d'un GEDCOM la perd : une mention y redevient l'acte, et l'« Arbre de… » que la personne avait dit être l'acte redevient une mention.
- Chercher dans l'arbre les mentions déjà rattachées sans marque : Saga ne peut pas les deviner. L'assistant peut les revoir une à une, sur demande, avec `get_citation` et `mark_record`.
- Écrire une note ou ajouter un autre nom avec l'assistant : une demande à part.

## Choix techniques

La marque est un attribut de l'événement, « Pas l'acte » ou « C'est l'acte », avec l'acte pour valeur comme aujourd'hui, et qui **cite lui-même la citation concernée**. Le format Gramps prévoit qu'un attribut ait ses sources : le format `.saga` ne change pas, `.gramps` garde tout, et Gramps montre l'attribut avec sa source. Comme c'est un vrai lien, et non un numéro écrit dans un texte, il suit les fusions, les suppressions et les changements de numéros.

Le lien lui-même ne peut rien porter : dans Saga comme dans Gramps, un événement n'a qu'une liste de citations. Y ajouter un champ demanderait un nouveau format `.saga`, et un export `.gramps` le perdrait.

`saga_calc::records::is_record` prend l'événement en plus de la citation ; la fiche, les listes, les couleurs et l'assistant passent par lui. Les changements sont dans `saga_usecases::records` et `saga_usecases::assistant`, les outils dans `saga_cli::mcp`. `assistant-ia-a-faire.md`, `ne-rien-perdre.md`, le guide et les nouveautés changent en même temps.

## Questions ouvertes

Aucune. Le 2027-01-02, l'utilisateur a choisi la marque sur chaque événement ; les notes et les autres noms avec l'assistant viennent après, dans une demande à part.

## Évolutions

- 2027-01-02 : première version, à la demande de l'utilisateur. Décrit la case qui existe depuis le 2026-12-29, et la fait porter sur un événement.
