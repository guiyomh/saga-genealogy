# Mettre de l'ordre après un import

[Guide](README.md) · [English](../en/tidy-after-import.md)

Un fichier GEDCOM apporte souvent des sources en désordre et des lieux écrits d'un seul tenant. Deux outils les rangent. Chacun montre un aperçu : rien n'est écrit avant que vous cliquiez sur **Appliquer**, et le tout s'annule en une fois.

## Ranger les sources

Après un import, chaque acte peut être devenu une source à part, dont le titre contient un lien vers le site des archives. L'outil en fait une bibliothèque rangée : un dépôt par service d'archives, une source par registre, une citation par acte.

1. Ouvrez **Outils**, puis **Normaliser les sources à partir des liens web**.
2. Cliquez sur **Aperçu**.
3. Décochez ce que vous voulez laisser tel quel, puis cliquez sur **Appliquer**.

![L'aperçu des sources rangées](../images/fr/normalise-sources.webp)

Saga reconnaît les liens des Archives départementales de l'Aisne, de Loire-Atlantique, du Morbihan, du Nord, de l'Oise, de la Seine-Maritime et de la Vendée, des Archives de l'État en Belgique et de Geneanet. Les autres liens sont laissés tels quels.

Faites ce rangement **avant** de [télécharger les images des actes](actes-et-medias.md) : c'est lui qui donne à chaque citation le lien de son acte.

## Ranger les lieux

« Laon, 02408, Aisne, Picardie, France » est un seul texte. L'outil en fait des lieux emboîtés (Laon, dans l'Aisne, en France), retrouve les communes sur Wikidata avec leur nom officiel et leurs coordonnées, et réunit les lieux en double.

1. Ouvrez **Outils**, puis **Normaliser les lieux**.
2. Demandez l'aperçu. Il faut Internet ; seuls les noms et les codes des lieux sont envoyés à Wikidata, jamais les personnes.
3. Vérifiez les fusions douteuses, décochées au départ, puis cliquez sur **Appliquer**.

Les lieux qui ont des coordonnées apparaissent ensuite sur une carte, dans **Lieux** et sur la fiche des personnes.

## Vérifier l'arbre

- **Vérifier les données** signale ce qui paraît impossible ou rare : une mère de 70 ans, un décès avant une naissance.
- **Rechercher une boucle dans la base de données** trouve les personnes qui seraient leur propre ancêtre.
- **Vérifier et réparer la base de données** corrige les liens cassés. Laissez cochée la sauvegarde qu'il propose de faire avant.
