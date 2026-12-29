# Travailler à plusieurs sur le même arbre

[Guide](README.md) · [English](../en/working-together.md)

Deux personnes ou plus peuvent modifier le même arbre en même temps, chacune sur son ordinateur. L'un des ordinateurs garde l'arbre et le partage. Les autres le rejoignent par le réseau de la maison.

> Depuis la version 0.2.0.

## Ce qu'il vous faut

- Des ordinateurs reliés au **même réseau** : la même box, en Wi-Fi ou par câble. Le partage ne passe pas par Internet.
- La **même version de Saga** sur chacun. Un Mac, un PC Windows et un PC Linux peuvent travailler ensemble.

## Partager votre arbre

1. Ouvrez votre arbre. En bas à gauche, sous **Collaboration**, cliquez sur **Partager**.
2. Indiquez votre nom, celui que les autres verront, puis cliquez sur **Partager**.
3. Donnez aux autres l'**adresse** et le **code** qui s'affichent. **Copier** les met ensemble dans le presse-papiers.

![L'adresse et le code à donner, et Marie qui a rejoint l'arbre](../images/fr/share-tree.webp)

Le même code sert à tout le monde, jusqu'à l'arrêt du partage. Chacun indique son propre nom en arrivant. Il y a un nouveau code à chaque partage, mais Saga reconnaît les personnes déjà venues : elles n'ont plus besoin de code.

Une personne qui rejoint l'arbre voit **tout**, y compris les personnes vivantes, les fiches privées et les images. À côté de son nom, choisissez **Peut modifier** ou **Peut consulter**. La croix lui retire son accès. Quand vous limitez ou retirez un accès, le code change : donnez le nouveau à ceux qui ne sont pas encore venus.

Le partage dure tant que l'arbre reste ouvert sur votre ordinateur. Cliquez sur **Gérer** pour revoir l'adresse et le code, ou pour **Arrêter le partage**.

## Rejoindre un arbre

1. En bas à gauche, cliquez sur **Rejoindre**. Le bouton est aussi là quand aucun arbre n'est ouvert.
2. Indiquez votre nom, l'adresse et le code, puis cliquez sur **Rejoindre**.

![Rejoindre l'arbre d'Anne](../images/fr/join-tree.webp)

Votre propre arbre se ferme, sans rien perdre. La première fois, votre ordinateur peut demander si Saga a le droit d'accéder au réseau : acceptez.

Une bande et un cadre bleus vous rappellent que vous êtes dans l'arbre de quelqu'un d'autre. **Quitter** vous ramène à l'accueil, où cet arbre reste dans la liste pour la prochaine fois.

![Marie est dans l'arbre d'Anne](../images/fr/shared-tree.webp)

## Modifier ensemble

Les changements de chacun apparaissent aussitôt chez les autres. Ils sont enregistrés sur l'ordinateur qui partage l'arbre.

Pendant que quelqu'un modifie une fiche, elle est verrouillée pour les autres : ils peuvent la lire, et un cadenas remplace le crayon. Elle se libère dès que la personne a terminé, ou après dix minutes sans rien taper.

![Marie modifie la fiche d'Henri](../images/fr/locked-person.webp)

**Édition > Annuler** ne défait que vos propres changements.

**Tous ceux qui peuvent modifier l'arbre peuvent y ajouter des images** : des photos, des scans d'actes ou des PDF, jusqu'à 100 Mo chacun. Saga les envoie à l'ordinateur qui partage, qui les range avec les autres images de l'arbre. Si l'envoi échoue, rien n'est ajouté et Saga vous dit pourquoi.

Certaines actions ne sont possibles que sur l'ordinateur qui partage : importer un fichier, télécharger d'un coup les images de plusieurs actes, reprendre des fiches d'un autre arbre, réparer l'arbre, le renommer et changer la personne souche.

## Si la connexion est coupée

La bande devient orange. Vous pouvez continuer à lire l'arbre, et Saga se reconnecte tout seul.

**Ce que vous étiez en train de taper reste à l'écran.** Enregistrez-le quand la connexion est revenue. Il en va de même si l'autre personne arrête le partage : gardez Saga ouvert, et enregistrez quand le partage reprend.

Quelqu'un a modifié la même fiche entre-temps ? Saga garde vos changements et les siens. Il ne vous interroge que si vous avez tous les deux changé la même chose.

![Choisir entre deux versions](../images/fr/two-versions.webp)

## Bon à savoir

- Les images arrivent peu à peu sur les autres ordinateurs, en commençant par celles qui sont à l'écran. Elles en sont effacées quand la personne quitte l'arbre.
- Les sauvegardes se font sur l'ordinateur qui partage l'arbre. Voir [Réglages et sauvegardes](reglages-et-sauvegardes.md).
- Ce qui passe d'un ordinateur à l'autre est chiffré.

## En cas de problème

**« L'autre ordinateur ne répond pas ».** Vérifiez que l'arbre est toujours partagé, que l'adresse est la bonne et que les deux ordinateurs sont sur le même réseau. Un réseau Wi-Fi « invité » empêche souvent les ordinateurs de se voir.

- **Sur Mac**, ouvrez **Réglages Système**, **Confidentialité et sécurité**, **Réseau local**, et vérifiez que Saga est activé, sur les deux Mac s'il y en a deux.
- **Sur Windows**, le pare-feu peut empêcher les autres ordinateurs de rejoindre un arbre partagé depuis celui-ci. Relancez l'installateur de Saga en laissant **Partage entre ordinateurs** coché, et acceptez quand Windows le demande. Sur un ordinateur géré par une entreprise, le pare-feu peut refuser quand même : partagez depuis un autre ordinateur, et rejoignez depuis celui-ci.

**« Ce code n'ouvre pas l'arbre ».** Le code change à chaque partage. Demandez celui qui s'affiche dans **Gérer** sur l'autre ordinateur, ou un autre avec **Nouveau code**.

**« L'autre ordinateur a une autre version de Saga ».** Installez la même version sur les deux.
