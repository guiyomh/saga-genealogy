# Les notes et les autres noms avec l'assistant IA

État : validée le 2027-01-02

## Besoin

Un assistant relié à l'arbre (`saga mcp`) lit un acte, mais ne peut pas garder tout ce qu'il y trouve. Il n'a aucun moyen d'écrire une note sur une personne ou sur un événement, ni d'ajouter un autre nom : un alias, un nom marital, une autre façon d'écrire le nom. La personne doit les recopier elle-même dans Saga.

Il lit déjà les notes et les autres noms, mais pas le type d'un autre nom : un alias et un nom marital se ressemblent.

## Comportement attendu

Comme les autres changements, chacun est préparé, montré, puis enregistré par `save_changes` après l'accord de la personne. Les deux outils ne sont offerts qu'avec `--write`.

- **`add_note`** : une note sur une personne ou sur un événement, avec son texte. Les paragraphes sont gardés. Le même résultat que **+ Note** sur la personne, ou que la note d'un événement écrite dans Saga.
- **`add_name`** : un autre nom d'une personne, avec son prénom, son nom ou les deux, et au besoin son type, sa date et les citations où il est écrit. Sans type, c'est un alias. Le même résultat que **+ Autre nom**, avec la source en plus.
- **`get_person`** donne pour chaque autre nom son type, sa date et ses citations.
- **Le texte à accepter** contient la note entière, même longue : la personne accepte ce qu'elle lit.
- **Les instructions du serveur** disent à l'assistant d'écrire une note seulement pour ce qui n'a pas sa place ailleurs : un fait daté est un événement, le texte d'un acte est sa transcription, ce qui reste à faire est une tâche. Une note dit d'où vient ce qu'elle affirme, et un autre nom cite l'acte où il est écrit, quand il y en a un.

Maquette : sans changement d'écran. Les notes et les autres noms s'affichent là où ils s'affichent aujourd'hui.

## Cas limites

- Une note sans texte, un nom sans prénom ni nom, une date que Saga ne comprend pas : refusé, avec la raison.
- Un type de nom que ni Saga ni l'arbre ne connaît : refusé, avec les types de Saga. Ceux de l'arbre ne sont pas donnés : l'un d'eux pourrait ne servir qu'à un nom caché.
- La personne porte déjà ce nom, en titre ou parmi ses autres noms, ou la même note est déjà là : refusé. Si le nom ou la note qui existe est privé et caché à l'assistant, rien ne le lui dit, et le changement est accepté.
- Une personne, un événement ou une citation cachés à l'assistant : refusé, comme pour les autres outils.
- Une note ou un nom ajouté est public, comme ceux qu'on écrit dans Saga.
- Rien n'est modifié ni supprimé : ni une note, ni un nom qui existe déjà, ni le nom du titre.

## Critères de réussite

- [x] Étant donné une personne ou un événement, quand l'assistant ajoute une note et que la personne accepte, alors elle est la même que si elle avait été écrite dans Saga, avec ses paragraphes, et les notes d'avant restent.
- [x] Étant donné une note de plus de 300 caractères, quand elle est préparée, alors le texte à accepter la contient en entier.
- [x] Étant donné une personne, quand l'assistant ajoute un nom sans type et que la personne accepte, alors c'est un alias, et le nom du titre ne change pas.
- [x] Étant donné un type, une date et une citation, quand le nom est enregistré, alors il les a, et l'assistant les relit avec `get_person`.
- [x] Étant donné chacun des cas refusés ci-dessus, quand l'assistant prépare, alors il est refusé avec la raison, et rien n'est écrit.
- [x] Étant donné un nom ou une note privés, cachés à l'assistant, quand il prépare le même, alors la réponse ne révèle pas qu'ils existent.
- [x] Étant donné le même nom préparé deux fois, quand les deux sont enregistrés, alors la personne ne l'a qu'une fois.
- [x] Étant donné l'arbre ouvert dans Saga, quand on enregistre, alors la note ou le nom y apparaît et s'annule d'un coup.

## Hors sujet

Corriger ou supprimer une note ou un autre nom, changer lequel est le nom du titre : cela se fait dans Saga. Une note sur une famille, un lieu, une source ou un média : ce qui concerne un mariage va sur l'événement du mariage. Le surnom et le prénom usuel, qui sont des champs du nom du titre.

## Choix techniques

Deux changements de plus dans `saga_usecases::assistant`, et leurs outils dans `crates/saga-cli/src/mcp/`. Les noms passent par les règles de `edit::save_person`, comme ceux de la fiche. Le format des fichiers ne change pas. Le guide (`assistant-ia.md`, `ai-assistant.md`) et les nouveautés changent en même temps.

## Questions ouvertes

Aucune. Le 2027-01-02, l'utilisateur a choisi qu'un autre nom puisse citer son acte, et que l'assistant ajoute sans corriger.

## Évolutions

- 2027-01-02 : première version, à la demande de l'utilisateur.
