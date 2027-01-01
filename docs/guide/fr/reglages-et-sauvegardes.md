# Réglages et sauvegardes

[Guide](README.md) · [English](../en/settings-and-backups.md)

Les Préférences s'ouvrent avec ⌘, sur Mac et Ctrl+, sur Linux.

Elles tiennent en neuf pages : **Général** (langue, mises à jour, sauvegardes), **Affichage** (écriture des noms, des dates et des lieux, symboles, couleurs), **Saisie** (ce que Saga propose pour une nouvelle date, un enfant, une union), **Cet arbre** (souche, dossier des images, suivi des actes, chercheur, format des identifiants), **Lecture des actes**, **Sites de recherche**, **Archives départementales**, **Assistant IA** (relier [un assistant](assistant-ia.md) à votre arbre) et **Avancé** (limites de calcul, textes de remplacement, avertissements, import). Chaque changement est enregistré tout de suite.

## Sauvegarder votre arbre

Saga enregistre chaque changement tout de suite : il n'y a pas de bouton « Enregistrer » pour l'arbre.

Il fait aussi des sauvegardes. Par défaut, quand vous fermez un arbre qui a changé, une copie datée est écrite à côté de lui. Dans les Préférences, page **Général**, vous pouvez en demander plus souvent, ou les mettre dans un autre dossier.

![Les réglages des sauvegardes](../images/fr/backups.webp)

Une sauvegarde sur le même disque ne protège pas d'une panne. De temps en temps, copiez sur un disque externe :

- le fichier de l'arbre (`.saga`), une fois l'arbre fermé ;
- ou une sauvegarde, qui est elle aussi un fichier `.saga`, avec la date dans son nom ;
- le dossier de vos photos et de vos actes : les sauvegardes ne contiennent pas les images.

**Pour reprendre une sauvegarde**, ouvrez-la comme n'importe quel arbre. Saga garde les dix dernières sauvegardes automatiques d'un arbre et supprime les plus anciennes. Il ne supprime ni une sauvegarde que vous avez rouverte, ni celles de **Réparer l'arbre**. Pour un fichier que Gramps sait lire, [exportez l'arbre](importer-exporter.md).

## Changer la langue

Dans les Préférences, page **Général**, décochez **Suivre la langue du système** et choisissez une langue : faites défiler la liste, ou tapez les premières lettres de son nom. Une coche marque la langue choisie. Le changement s'applique au prochain lancement. Les textes propres à Saga n'existent pour l'instant qu'en français et en anglais ; ceux qui viennent de Gramps sont traduits dans plus de trente langues.

## Choisir l'écriture des noms et des dates

Dans les Préférences, page **Affichage**, choisissez comment s'affichent les noms et les dates. Tant que vous ne choisissez rien, Saga écrit les dates avec le mois en lettres, `9 juin 1893`, dans les listes comme sur les fiches ; vous pouvez préférer `1893-06-09` ou `09/06/1893`.

## Choisir les sites de recherche

Dans les Préférences, page **Sites de recherche**, cochez les sites que propose [**Chercher sur d'autres sites…**](actes-et-medias.md#chercher-un-acte-sur-dautres-sites).

Pour ajouter le vôtre, celui d'un cercle généalogique par exemple :

1. Cherchez quelqu'un sur ce site, puis copiez l'adresse de la page des résultats.
2. Dans Saga, cliquez sur **Ajouter un site**, donnez-lui un nom et collez l'adresse.
3. Dans l'adresse, sélectionnez le nom que vous aviez cherché, puis cliquez sur **Nom** : `%(surname)s` prend sa place. Faites de même pour les prénoms et les années.
4. Vérifiez l'exemple, puis cliquez sur **Enregistrer**.

**Importer une liste…** reprend un fichier CSV de WebSearch, une extension de Gramps. Saga n'en garde que les recherches de personnes et de lieux.

## Corriger l'adresse d'archives départementales

Le site d'un service d'archives change parfois d'adresse. Dans les Préférences, page **Archives départementales** :

1. Tapez le nom ou le numéro du département, puis cliquez sur **Modifier** sur sa ligne.
2. Collez l'adresse de la page de ses registres.
3. Si le site écrit votre recherche dans son adresse, sélectionnez-y la commune, puis cliquez sur **Commune**. Faites de même pour les années et le type d'acte.
4. Cliquez sur **Enregistrer**.

Une mise à jour de Saga ne touche jamais à vos adresses. Pour reprendre celle de Saga, cliquez sur **Modifier**, puis sur **Revenir à l'adresse de Saga**. Décochez **Proposer les archives du lieu** si vous ne voulez pas de ces lignes dans la recherche.

## « Retirer le verrou ? »

Saga verrouille un arbre pendant qu'il est ouvert, avec un petit fichier `.sagalock` posé à côté. Si l'ordinateur s'est arrêté brusquement, le verrou reste, et Saga vous interroge à l'ouverture suivante.

- Si l'arbre n'est ouvert nulle part ailleurs, choisissez **Retirer le verrou**.
- S'il est ouvert dans une autre fenêtre ou sur un autre ordinateur, choisissez **Annuler** : l'ouvrir deux fois peut l'abîmer.

## Ce que Saga envoie sur Internet

Votre arbre reste sur votre ordinateur. Saga ne va sur Internet que pour :

- télécharger les images des actes, quand vous le demandez ;
- afficher les médias dont l'adresse est sur le web, dès que vous ouvrez **Media** ou une fiche (sauf ceux des sites d'archives et de Geneanet, qui attendent que vous cliquiez sur **Télécharger les images web** ou **Télécharger cette image**) ;
- afficher les cartes, qui viennent d'OpenStreetMap ;
- chercher des lieux sur Wikidata, avec leur nom et leur code seulement ;
- chercher l'histoire des lieux sur Wikidata, avec leur code, ou le nom du pays ou de la région quand ils n'en ont pas, quand vous le demandez ;
- télécharger le modèle de lecture, si vous le demandez.

**Chercher sur d'autres sites…** ouvre votre navigateur : le site choisi reçoit alors le nom, le lieu et les années affichés dans la fenêtre, et rien avant que vous cliquiez sur **Ouvrir**.

Si vous reliez vous-même un [assistant IA](assistant-ia.md) à votre arbre, ce qu'il lit, images comprises, est envoyé à l'entreprise qui le fait fonctionner, sauf avec un modèle installé sur votre ordinateur.

## Un problème, une idée ?

Écrivez-nous sur la [page des tickets](https://github.com/guiyomh/saga-genealogy/issues). Ne joignez pas votre arbre : cette page est publique.
