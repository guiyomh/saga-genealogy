# La liste « À faire » avec l'assistant IA

État : à valider

## Besoin

Un assistant relié à l'arbre (`saga mcp`) ne voit pas l'écran **À faire**. Il peut lire les notes d'une personne à la fois, sans savoir si une tâche est faite, et il ne connaît ni les branches ni les règles qui disent qu'un acte est trouvé. La personne veut lui demander « que reste-t-il à faire dans la branche Moreau ? » ou « chez mes arrière-grands-parents ? », ajouter des tâches et cocher celles qui sont faites.

## Comportement attendu

### Lire : `list_todo`

Offert aussi en lecture seule. Il donne les listes de l'écran, avec les mêmes règles et dans le même ordre : le niveau choisi pour qu'un acte soit complet, « Ce n'est pas l'acte », « Introuvable » en dernier, un mariage une seule fois.

- **La liste voulue** : actes et tâches (sans précision), à compléter, notes, ou lignées qui s'arrêtent.
- **Une partie de l'arbre**, au choix ou ensemble : une branche (le grand-parent, par son numéro Sosa de 4 à 7), une génération (2 pour les parents, 3 pour les grands-parents…), les autres personnes, ou une seule personne.
- **La réponse** donne d'abord le score de l'arbre et celui de chaque branche, avec le nom et le numéro de la branche : l'assistant y retrouve « la branche Moreau ». Elle dit combien de lignes il y a par branche et par génération. Puis viennent les lignes, par pages de 50, 200 au plus.
- **Chaque ligne** donne la personne, son numéro Sosa, sa génération et sa branche, l'acte ou la tâche, ce qui manque, l'évènement ou la citation concernés, et ce qui a déjà été noté. Une tâche a un identifiant, qui sert à la modifier.

### Changer : avec `--write`

Comme les autres changements, chacun est préparé, montré, puis enregistré par `save_changes` après l'accord de la personne. Plusieurs peuvent être acceptés en une fois.

- **`add_task`** : une tâche sur une personne, avec un texte et, au besoin, un de ses évènements. Le même résultat que **+ Tâche**.
- **`edit_task`** : cocher ou décocher **Fait**, changer le texte ou l'évènement, ajouter ce qui a été fait, avec le jour.
- **`note_search`** : pour un acte à trouver, noter où l'on a cherché et ce que cela a donné, avec le jour ; cocher ou décocher **Introuvable**. Le même résultat que **Noter**.

Un acte à trouver ne se coche pas « Fait » : il quitte la liste quand il a sa source. L'assistant l'ajoute avec `add_citation`, comme aujourd'hui.

Maquette : sans changement d'écran.

## Cas limites

- La personne de départ est le plus souvent vivante, donc cachée à l'assistant. Les numéros, les branches et le score sont calculés sur tout l'arbre, pour être ceux de l'écran ; aucun nom caché n'est donné.
- Une ligne qui concerne une personne, un conjoint, un évènement ou une note cachés n'est pas donnée. La réponse dit combien de lignes sont cachées. La branche d'un grand-parent caché garde son numéro, sans son nom.
- Un acte dont la source est privée est trouvé, comme à l'écran : il n'est pas annoncé comme manquant.
- Il n'y a pas de personne de départ : la réponse le dit, et donne les tâches de toutes les personnes.
- La branche ou la génération n'existe pas dans l'arbre : refusé, avec celles qui existent.
- Une tâche sans texte, un évènement qui n'est pas celui de la personne ou de son couple, un acte qui n'est pas attendu de cette personne : refusé, avec la raison.
- L'acte a déjà sa source : `note_search` est refusé, avec la citation.
- Deux mariages et l'assistant ne dit pas lequel : refusé, avec la liste.
- Rien n'est supprimé : ni une tâche, ni une recherche déjà notée.

## Critères de réussite

- [ ] Étant donné un arbre, quand l'assistant demande chaque liste, alors il reçoit les mêmes lignes que l'écran **À faire**, dans le même ordre, et le même score.
- [ ] Étant donné une branche, une génération, ou les deux, quand il les demande, alors il ne reçoit que leurs lignes, et les totaux par branche et par génération sont ceux de l'écran.
- [ ] Étant donné une longue liste, quand il lit les pages l'une après l'autre, alors chaque ligne vient une seule fois.
- [ ] Étant donné une personne de départ vivante, quand il demande la liste, alors les numéros Sosa et le score sont ceux de l'écran, et aucun nom, date, lieu ou texte caché n'est dans la réponse.
- [ ] Étant donné un acte dont la source est privée, quand il demande les actes à trouver, alors cet acte n'y est pas.
- [ ] Étant donné une tâche ajoutée et acceptée, quand on ouvre **À faire**, alors elle y est comme si elle avait été écrite dans Saga.
- [ ] Étant donné une tâche, quand l'assistant la coche et que la personne accepte, alors elle quitte la liste et reste dans les notes ; décochée, elle revient.
- [ ] Étant donné un acte à trouver, quand l'assistant note une recherche ou **Introuvable**, alors les recherches déjà notées restent et l'écran montre le changement.
- [ ] Étant donné chacun des cas refusés ci-dessus, quand l'assistant prépare, alors il est refusé avec la raison.
- [ ] Étant donné l'arbre ouvert dans Saga, quand on enregistre, alors la tâche y apparaît et s'annule d'un coup.

## Hors sujet

Supprimer une tâche. Cocher « Ce n'est pas l'acte » ou « Pas nécessaire », dire que les personnes d'un acte sont identifiées, choisir quand un acte est complet : cela se fait dans Saga. La liste à partir d'une autre personne que celle de départ.

## Choix techniques

L'ordre et le contenu des listes sont aujourd'hui dans `crates/saga-app/src/todo/model.rs` : ils descendent dans `saga_calc::records`, pour que l'écran et l'assistant suivent la même règle ; l'écran garde ses textes. Les changements passent par `saga_usecases::records::save_search`, comme ceux de l'écran. Le format des fichiers ne change pas. Le guide (`assistant-ia.md`, `ai-assistant.md`) et les nouveautés changent en même temps.

## Questions ouvertes

- L'assistant peut-il aussi noter les recherches et « Introuvable » (`note_search`), ou seulement les tâches ? Recommandé : oui, car c'est ce qui évite de chercher deux fois au même endroit, et rien ne s'enregistre sans accord.

## Évolutions

- 2027-01-01 : première version, à la demande de l'utilisateur.
