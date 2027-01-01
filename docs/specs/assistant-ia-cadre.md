# Encadrer un acte avec l'assistant IA

État : à valider

## Besoin

Un assistant relié à l'arbre (`saga mcp --write`) lit l'image d'un acte et enregistre sa transcription, mais ne peut pas dire où l'acte se trouve sur l'image : la personne trace le cadre dans Saga. Elle veut pouvoir le demander à l'assistant : « encadre l'acte de baptême de Jeanne Moreau ».

## Comportement attendu

L'assistant a un outil de plus, `frame_record`, qui prépare le cadre d'un acte sur une image. Comme les autres, il n'enregistre rien : `save_changes` le fait, après l'accord de la personne.

- **Ce que l'assistant donne** : la citation de l'acte, l'image quand l'acte en a plusieurs, et la partie à encadrer en pourcentage de l'image (gauche, haut, droite, bas), comme pour lire une partie d'image. Un acte qui continue sur l'autre page de la même image se donne en une fois, en plusieurs parties, dans l'ordre de lecture.
- **Il vérifie avant de proposer** : la réponse lui renvoie l'image avec le cadre dessiné et un peu de ce qui l'entoure. Saga lui demande de regarder si l'acte est entier et seul dans le cadre, et de recommencer sinon.
- **Ce que la personne lit avant d'accepter** : l'acte, l'image, et la place du cadre. S'il y avait déjà un cadre, l'ancienne place et la nouvelle.
- **Le résultat** est le même que si la personne avait tracé le cadre dans Saga : il est gardé sur l'acte et sur la personne de l'acte, et se retouche ou s'annule dans Saga.
- **Ce que l'assistant lit de plus** : `get_citation` et `get_media` donnent les cadres qui existent déjà.

Maquette : sans changement d'écran.

## Cas limites

- L'acte a déjà un cadre sur cette image : l'assistant peut le corriger, jamais le retirer. Donner moins de parties que l'acte n'en a est refusé.
- D'autres actes sont sur la même image : leurs cadres ne bougent pas. Comme dans Saga, deux citations qui ont exactement le même cadre le gardent en commun, et le texte à accepter le dit.
- L'acte a plusieurs images et l'assistant ne dit pas laquelle : refusé, avec la liste.
- L'image n'est pas sur cet ordinateur, ou n'est pas lisible : refusé, car l'assistant ne peut pas vérifier.
- Le cadre fait toute l'image, ou sort de l'image : refusé.
- L'image porte une indication de rotation (photo prise au téléphone) : l'assistant la voit redressée, l'application non. Le cadre est converti dans les deux sens, pour tomber au même endroit dans Saga.
- La personne de l'acte est cachée à l'assistant (vivante ou privée) : refusé, la personne trace le cadre dans Saga.
- L'acte ne nomme personne : le cadre est gardé sur l'acte seul.
- La citation est un arbre en ligne et non un acte : refusé.
- Un cadre est gardé au pour cent près. Il est arrondi vers l'extérieur, pour ne pas couper l'écriture.

## Critères de réussite

- [ ] Étant donné un acte sans cadre, quand l'assistant prépare un cadre, alors l'arbre n'a pas changé, et la réponse contient l'image avec le cadre dessiné.
- [ ] Étant donné ce cadre accepté, quand on l'enregistre, alors la citation et la personne de l'acte ont le même cadre que s'il avait été tracé dans Saga.
- [ ] Étant donné deux actes sur une image, quand on encadre le second, alors le cadre du premier ne change pas.
- [ ] Étant donné un acte sur deux pages d'une image, quand l'assistant donne deux parties, alors les deux sont gardées, dans l'ordre, en un seul changement.
- [ ] Étant donné un acte déjà encadré, quand l'assistant le corrige, alors le texte à accepter donne l'ancienne place et la nouvelle ; avec moins de parties, c'est refusé.
- [ ] Étant donné une image à redresser, quand l'assistant encadre ce qu'il voit, alors le cadre entoure la même écriture dans l'application, et `get_media` lui rend la place qu'il a donnée.
- [ ] Étant donné chacun des cas refusés ci-dessus, quand l'assistant prépare, alors il est refusé avec la raison.
- [ ] Étant donné l'arbre ouvert dans Saga, quand on enregistre, alors le cadre y apparaît et s'annule d'un coup.

## Hors sujet

L'outil « enregistrer un acte », qui ferait tout l'acte en un accord. Retirer un cadre. Encadrer un visage sur une photo.

## Choix techniques

La règle qui dit à quelle personne va le cadre d'un acte est aujourd'hui dans l'application (`saga_app::media::document::Document::{frame_of, frame_target}`). Elle descend dans `saga-usecases`, pour que l'application et l'assistant s'en servent tous deux. Un changement `FrameRecord` s'ajoute à `saga_usecases::assistant::Change`, fait en une transaction. Le format des fichiers ne change pas.

## Questions ouvertes

1. Corriger un cadre existant : permis, avec l'ancienne place affichée (conseillé), ou réservé à Saga.
2. Montrer le cadre à la personne avant son accord : non, elle le voit dans Saga juste après et peut l'annuler (conseillé), ou donner aussi un fichier d'aperçu à ouvrir.

## Évolutions

- 2027-01-01 : première version, à la demande de l'utilisateur.
