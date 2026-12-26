# Mettre de l'ordre après un import

[Guide](README.md) · [English](../en/tidy-after-import.md)

Un fichier GEDCOM apporte souvent des noms écrits de plusieurs façons, des sources en désordre et des lieux écrits d'un seul tenant. Trois outils y mettent de l'ordre. Chacun montre un aperçu : rien n'est écrit avant que vous cliquiez sur **Appliquer**, et le tout s'annule en une fois. Deux autres outils du même groupe ont leur propre page : **Ajouter les images de Geneanet**, dans [Récupérer vos images de Geneanet](actes-et-medias.md#récupérer-vos-images-de-geneanet), et **Comparer avec un autre arbre**, dans [Comparer avec un autre arbre](comparer.md).

## Corriger les noms

Un import mélange souvent « MOREAU », « Moreau » et « moreau ». L'outil les écrit tous de la même façon.

1. Ouvrez **Outils**, puis **Corriger les noms**.
2. Pour les noms, puis pour les prénoms, choisissez **Capitale + minuscules**, **MAJUSCULES**, **minuscules** ou **Ne pas changer**.
3. Cliquez sur **Aperçu**, décochez ce que vous voulez laisser tel quel, puis cliquez sur **Appliquer**.

![L'aperçu des noms corrigés](../images/fr/correct-names.webp)

Avec **Capitale + minuscules**, « DE LA TOUR » devient « de La Tour », et « McDonald » reste tel quel. Un accent absent des majuscules ne revient pas : « HELENE » devient « Helene ».

## Ranger les sources

Après un import, chaque acte peut être devenu une source à part, dont le titre contient un lien vers le site des archives. L'outil en fait une bibliothèque rangée : un dépôt par service d'archives, une source par registre, une citation par acte.

1. Ouvrez **Outils**, puis **Ranger les sources**.
2. Cliquez sur **Aperçu**.
3. Décochez ce que vous voulez laisser tel quel, puis cliquez sur **Appliquer**.

![L'aperçu des sources rangées](../images/fr/normalise-sources.webp)

Saga reconnaît les liens des Archives départementales de l'Aisne, de Loire-Atlantique, du Morbihan, du Nord, de l'Oise, de la Seine-Maritime et de la Vendée, des Archives de l'État en Belgique et de Geneanet. Les autres liens sont laissés tels quels.

Faites ce rangement **avant** de [télécharger les images des actes](actes-et-medias.md) : c'est lui qui donne à chaque citation le lien de son acte.

## Ranger les lieux

« Laon, 02408, Aisne, Picardie, France » est un seul texte. L'outil en fait des lieux emboîtés (Laon, dans l'Aisne, en France), retrouve les communes sur Wikidata avec leur nom officiel et leurs coordonnées, et réunit les lieux en double.

1. Ouvrez **Outils**, puis **Ranger les lieux**.
2. Demandez l'aperçu. Il faut Internet ; seuls les noms et les codes des lieux sont envoyés à Wikidata, jamais les personnes.
3. Vérifiez les fusions douteuses, décochées au départ, puis cliquez sur **Appliquer**.

Les lieux qui ont des coordonnées apparaissent ensuite sur une carte, dans **Lieux** et sur la fiche des personnes.

## Suivre les migrations de la famille

Une fois les lieux rangés, Saga peut montrer où vos ascendants ont vécu, année après année. Ouvrez **Lieux**, puis l'onglet **Migrations**.

- Saga part de la personne de référence de l'arbre. **Changer…** choisit quelqu'un d'autre.
- Chaque grand-parent a sa branche et sa couleur. Cliquez sur une branche pour la masquer.
- **Lecture** fait défiler les années ; vous pouvez aussi déplacer le curseur.
- **Trajets** relie les lieux de vie d'une branche, de père en père (par la mère quand le père n'est pas connu), en trait épais, puis par le parent jusqu'à la personne : c'est là que les branches se rejoignent. À partir de là, elles n'ont plus qu'un seul trait et un seul cercle, à la couleur de la branche du père. Les traits fins sont les déplacements de ses autres ascendants. Un cercle plein marque le lieu où vit la branche cette année-là, un cercle vide un lieu qu'elle a quitté.
- **Densité** montre où se concentrent les évènements de tous les ascendants.

Seuls les évènements qui ont une date et un lieu avec des coordonnées sont sur la carte. Saga indique combien n'y sont pas.

## Vérifier l'arbre

Dans **Outils**, sous **Contrôler l'arbre** :

- **Chercher les incohérences** signale ce qui paraît impossible ou rare : une mère de 70 ans, un décès avant une naissance, quelqu'un qui serait son propre ancêtre. Il ne modifie rien.
- **Supprimer les éléments inutilisés** liste les évènements, sources, lieux, médias et notes que plus rien n'utilise, et supprime ceux que vous choisissez.
- **Réparer l'arbre** cherche ce qui est abîmé dans le fichier : liens cassés entre les fiches, fiches vides, identifiants en double, fichiers de médias introuvables. **Vérifier l'arbre** ne change rien : Saga vous montre chaque correction qu'il propose, et la fiche concernée. Il ne corrige qu'après votre accord, et fait d'abord une copie de l'arbre, datée, que vous pouvez ouvrir.
