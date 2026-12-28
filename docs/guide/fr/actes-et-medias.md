# Les actes et les médias

[Guide](README.md) · [English](../en/records-and-media.md)

## Chercher un acte sur d'autres sites

Saga ouvre pour vous, dans votre navigateur, une recherche déjà remplie sur Filae, Geneanet ou Retronews, et la page des registres du département.

1. Sur la fiche d'une personne, ouvrez le menu **•••**, puis **Chercher sur d'autres sites…**. Ou bien, à côté de « Aucune source : à rechercher », cliquez sur **Chercher cet acte ›**.
2. Choisissez ce que vous cherchez : toute sa vie, ou l'acte d'un événement.
3. Vérifiez **Ce que les sites recevront**. Corrigez un champ, ou videz-le pour ne pas l'envoyer : un nom seul trouve parfois plus qu'un nom complet.
4. Cliquez sur **Ouvrir ↗** à côté d'un site.

![La recherche d'un acte de décès](../images/fr/web-search.webp)

La première ligne est celle des archives du lieu, quand Saga reconnaît le département, ou celle des Archives de l'État pour un lieu de Belgique. Ces sites ne cherchent pas par nom : **Copier la commune** vous évite de la retaper sur place.

Gallica refuse les recherches préparées ailleurs. Cliquez sur **Copier le nom**, puis sur **Ouvrir ↗**, et collez le nom dans le champ de recherche de Gallica.

Saga ne lit pas les réponses des sites. Quand vous avez trouvé l'acte, copiez son adresse et collez-la dans l'événement. Saga se souvient du jour où vous avez ouvert un site pour quelqu'un, sur cet ordinateur seulement.

Si la personne a un identifiant FamilySearch dans votre arbre (l'attribut `_FSFTID`), sa page sur FamilySearch est proposée aussi.

La recherche n'est pas proposée pour une personne peut-être encore en vie. Pour choisir les sites ou en ajouter, voyez les [réglages](reglages-et-sauvegardes.md#choisir-les-sites-de-recherche).

## Télécharger l'image d'un acte

Quand une citation contient le lien d'un acte sur le site d'un service d'archives pris en charge, Saga peut en récupérer l'image et la garder dans votre arbre.

1. Ouvrez **Sources**, et dépliez le dépôt puis le registre.
2. Choisissez l'acte. À droite, cliquez sur **Télécharger l'image de l'acte**.

![Un acte et son image](../images/fr/record-image.webp)

**Voir aux archives** ouvre la page de l'acte dans votre navigateur.

| Archives départementales | Téléchargement par Saga |
|---|---|
| Aisne, Morbihan, Seine-Maritime | Oui |
| Nord | Oui, 10 images au plus à la fois |
| Loire-Atlantique | Oui, mais le site peut refuser |
| Oise, Vendée | Non : enregistrez l'image depuis votre navigateur, puis ajoutez-la à la main |

Si vous n'avez pas de liens dans vos citations, commencez par [ranger les sources](ranger-apres-import.md#ranger-les-sources).

## Télécharger plusieurs actes à la fois

1. Dans **Sources**, cochez des actes, des registres ou un dépôt entier.
2. Cliquez sur **Télécharger les images**. Le nombre entre parenthèses est celui des images à récupérer.

![Plusieurs actes cochés](../images/fr/download-images.webp)

C'est lent exprès : Saga attend quelques secondes entre deux demandes pour ne pas surcharger les sites des archives. Vous pouvez continuer à travailler pendant ce temps, ou arrêter : ce qui est fait reste fait. À la fin, un résumé donne les actes qui ont échoué.

Vérifiez les conditions de réutilisation de chaque service d'archives avant de publier une image.

## Récupérer les images restées sur le web

Un arbre importé peut contenir des médias qui ne sont que des adresses web. Dans **Media**, **Télécharger les images web** les enregistre sur votre ordinateur, avec les mêmes pauses. Ce bouton n'apparaît que s'il y a des images à récupérer.

## Récupérer vos images de Geneanet

L'export GEDCOM de Geneanet ne donne qu'une petite image par personne, et aucun acte. L'extension de Saga pour Firefox et Chrome garde les photos et les actes des personnes que vous regardez dans **votre** arbre Geneanet, puis Saga les range au bon endroit.

**Dans Firefox ou Chrome**

1. Installez l'extension.
   - Firefox : téléchargez le code de Saga, ouvrez `about:debugging#/runtime/this-firefox`, cliquez sur **Charger un module complémentaire temporaire** et choisissez `extension/geneanet/manifest.json`. Firefox l'oublie quand il se ferme.
   - Chrome, version 148 ou plus : l'extension n'est pas encore distribuée, il faut [la fabriquer](../../../CONTRIBUTING.md#the-geneanet-extension). Ouvrez `chrome://extensions`, activez **Mode développeur**, cliquez sur **Charger l'extension non empaquetée** et choisissez son dossier. Gardez ce dossier : Chrome s'en sert à chaque démarrage.
2. Connectez-vous à Geneanet et ouvrez votre arbre.
3. Cliquez sur l'icône de Saga, puis sur **Démarrer**, et cliquez sur les personnes voulues.
4. Cliquez sur **Terminer et enregistrer le fichier**.

L'extension ne garde rien des arbres des autres. Elle attend de 1 à 5 secondes entre deux images et s'arrête au premier refus. Les conditions de Geneanet interdisent les outils automatiques et le téléchargement en masse : votre compte pourrait être fermé. Prenez peu de personnes à la fois. L'image d'un acte peut n'en montrer que la première page : vérifiez les actes qui en ont plusieurs.

**Dans Saga**

1. Ouvrez **Outils**, puis **Ajouter les images de Geneanet**, et cliquez sur **Choisir le fichier…**.
2. Vérifiez les personnes trouvées. Quand plusieurs portent le même nom, dites de qui il s'agit.
3. Décochez ce que vous ne voulez pas, puis cliquez sur **Ajouter**.

Un acte va à la source de sa naissance, de son mariage ou de son décès, une photo à la personne. Une image déjà dans l'arbre n'est pas ajoutée deux fois. Saga laisse décoché ce qui est à vérifier : un acte qui a déjà une autre image, ou dont l'année n'est pas celle de votre arbre. **Annuler** défait tout l'ajout.

## Ajouter vos photos et documents

- **À une personne** : sur sa fiche, sous **Photos et actes**, cliquez sur **+ Document**.
- **À un acte** : ouvrez la citation avec **Édition**, puis **+ Ajouter une image**. Vous pouvez en mettre plusieurs, et choisir le PDF fourni par un service d'archives : Saga en extrait l'image.
- **À un mariage ou à une autre union** : sur la fiche de l'un des conjoints, sur la ligne de l'union, cliquez sur **+ Acte**, ou sur le crayon si elle a déjà une source, puis sur **+ Image**. L'image apparaît sur les deux fiches.
- **À l'arbre** : dans **Media**, cliquez sur **+ Ajouter des fichiers**. Vous les rattacherez ensuite.

![Les médias de l'arbre](../images/fr/media.webp)

Les images d'actes liées aux évènements d'une personne apparaissent sur sa fiche, dans le groupe **Actes**. Dans **Media**, **Étiqueter les images d'actes** leur donne l'étiquette « Acte », pour les distinguer des photos.

Une image s'ouvre partout dans la même visionneuse : depuis une fiche, une citation ou, par un double clic, depuis **Media**. En haut, **−** et **+** changent le zoom, la double flèche montre l'image entière, la flèche ronde la fait pivoter d'un quart de tour (pour un acte numérisé couché ; le fichier n'est pas modifié) et **N/B** la passe en noir et blanc. À droite : la source, les personnes encadrées, la transcription avec **Lire l'écriture**, et tout ce qui utilise l'image. **Modifier le média** ouvre ses champs (titre, date, étiquettes).

![Les actes sur la fiche d'une personne](../images/fr/person-records.webp)

Sur une photo de groupe, ouvrez l'image et encadrez chaque personne : Saga saura qui est où.

L'acte d'une union concerne deux personnes : encadrez-le une seule fois, pour l'un ou l'autre des conjoints, et le cadre vaut pour les deux. L'image porte les deux noms, et chaque fiche montre l'acte recadré. Saga reconnaît un acte à sa source ou, sans source, à son étiquette « Acte » ; sur une photo de mariage, chacun garde son propre cadre.

## Où sont les images

Saga ne copie pas les fichiers que vous ajoutez : il retient leur emplacement. **Si vous déplacez ou renommez un fichier, Saga ne le trouve plus.** Dans **Media**, le filtre **Fichier introuvable** montre ceux qui manquent.

Le plus simple est de tout garder dans un seul dossier :

1. Rangez vos photos et documents dans un dossier, par exemple `Généalogie`.
2. Dans les Préférences, page **Cet arbre**, choisissez-le comme **Chemin relatif vers les médias**.

Les images que Saga télécharge vont aussi dans ce dossier, dans un sous-dossier par service d'archives. Sans ce réglage, elles vont dans votre dossier Images.

## Lire l'écriture ancienne

Saga peut proposer une première lecture d'un acte manuscrit, que vous corrigez ensuite. La lecture se fait sur votre ordinateur : aucune image n'est envoyée sur Internet.

**Avant la première fois**, il faut télécharger le modèle de lecture (4,2 Go) : Préférences, page **Lecture des actes**, puis **Installer**. Ce modèle n'est pas fait par Saga, et sa licence n'autorise que la recherche et l'évaluation, sans usage commercial. Il n'a été essayé que sur un Mac avec un processeur Apple.

![L'installation du modèle de lecture](../images/fr/reading-model.webp)

1. Ouvrez l'image d'un acte, puis cliquez sur **Lire l'écriture**.
2. Encadrez un seul acte : sur une double page, le modèle peut oublier un côté.
3. Complétez ce que vous savez déjà de l'acte (noms, lieu, année) : cela aide le modèle.
4. Après environ une demi-minute, corrigez le texte. Vérifiez surtout les noms, les dates et les âges : c'est là que le modèle se trompe le plus.
5. Cliquez sur **Garder la transcription**. Elle est enregistrée avec l'image.

![L'image d'un acte et sa transcription](../images/fr/media-panel.webp)
