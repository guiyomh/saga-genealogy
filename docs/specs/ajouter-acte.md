# Ajouter un acte

État : décrit ce que Saga fait aujourd'hui. Aucun changement de comportement.

## Besoin

Ajouter un acte, c'est dire en une fois d'où vient une information : la source, la page, l'événement prouvé, l'image et l'endroit de la personne sur l'image.

## Comportement

- L'acte prouve un événement de la personne ou de l'une de ses unions, ou un événement nouveau que Saga crée.
- Une source de l'arbre choisie dans la liste sert de nouveau. Un titre nouveau crée une source. Avec un lien seul, le site et le registre deviennent la source, et la vue devient la page, sauf si on l'a tapée.
- Le lien est gardé dans une note de la citation.
- Une image donnée deux fois n'est ajoutée qu'une fois. Elle est rangée avec un nom clair, et le cadre est gardé sur l'acte et sur la fiche de la personne.
- Un lien qui n'en est pas un est refusé, et rien ne change.
- Tout l'acte s'annule d'un coup.

Les exemples sont dans [examples/add-record.toml](examples/add-record.toml). En changer une réponse, c'est demander un changement de comportement.

## Cas limites

- Le même acte ajouté deux fois donne deux citations identiques.
- Un registre trouvé par son lien porte dans son titre l'année du premier acte qu'on y a pris, même quand un acte d'une autre année s'y ajoute.
- Un formulaire sans source ni lien est refusé, avec le message d'un lien incorrect.

## Critères de réussite

- [x] Étant donné un arbre et des actes de `add-record.toml`, quand on les ajoute, alors l'arbre, les citations et les images sont exactement ceux attendus, et chaque annulation rend l'arbre d'avant.
- [x] Étant donné un arbre tiré au hasard, quand on ajoute un acte, alors seuls changent l'événement et la personne, et rien d'autre dans l'arbre.

## Hors sujet

Le téléchargement des images et la transcription.

## Choix techniques

`crates/saga-usecases/tests/record_examples_test.rs` lit les exemples.
