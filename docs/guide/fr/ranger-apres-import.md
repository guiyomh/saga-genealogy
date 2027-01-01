# Mettre de l'ordre après un import

[Guide](README.md) · [English](../en/tidy-after-import.md)

Un fichier GEDCOM apporte souvent des noms écrits de plusieurs façons, des sources en désordre et des lieux écrits d'un seul tenant. Trois outils y mettent de l'ordre. Chacun montre un aperçu : rien n'est écrit avant que vous cliquiez sur **Appliquer**, et le tout s'annule en une fois. Trois autres outils du même groupe ont leur propre page : **Importer une trace** et **Relier le navigateur**, dans [Récupérer les personnes et les images de Geneanet](actes-et-medias.md#récupérer-les-personnes-et-les-images-de-geneanet), et **Comparer avec un autre arbre**, dans [Comparer avec un autre arbre](comparer.md).

## Corriger les noms

Un import mélange souvent « MOREAU », « Moreau » et « moreau ». L'outil les écrit tous de la même façon.

1. Ouvrez **Outils**, puis **Corriger les noms**.
2. Pour les noms, puis pour les prénoms, choisissez **Capitale + minuscules**, **MAJUSCULES**, **minuscules** ou **Ne pas changer**.
3. Cliquez sur **Aperçu**, décochez ce que vous voulez laisser tel quel, puis cliquez sur **Appliquer**.

![L'aperçu des noms corrigés](../images/fr/correct-names.webp)

Avec **Capitale + minuscules**, « DE LA TOUR » devient « de La Tour », et « McDonald » reste tel quel. Un accent absent des majuscules ne revient pas : « HELENE » devient « Helene ».

## Ranger les sources

Après un import, chaque acte peut être devenu une source à part, dont le titre contient un lien vers le site des archives. L'outil en fait une bibliothèque rangée : un dépôt par service d'archives, une source par registre, une citation par acte.

Il range aussi les sources qui n'ont que le nom d'un site pour titre, comme « archives-numerisees.loire-atlantique.fr » : chaque citation va dans la source de son registre, d'après le lien gardé dans ses notes, et garde sa page, son numéro d'acte, ses notes et ses images.

1. Ouvrez **Outils**, puis **Ranger les sources**.
2. Cliquez sur **Aperçu**.
3. Décochez ce que vous voulez laisser tel quel, puis cliquez sur **Appliquer**.

![L'aperçu des sources rangées](../images/fr/normalise-sources.webp)

Saga reconnaît les liens des Archives départementales, sauf ceux de la Corse, des Deux-Sèvres, de la Vienne, de la Charente-Maritime, du Lot-et-Garonne, de la Guyane, de La Réunion et de Mayotte, dont le site est partagé, des Archives de l'État en Belgique et de Geneanet. Les autres liens sont laissés tels quels. Quand un lien ne dit pas de quel registre vient l'acte (dans les Côtes-d'Armor, par exemple, ou pour les fiches d'actes de Belgique), l'acte va dans une source « actes sans registre » du dépôt.

L'onglet **Citations laissées à leur place** donne celles que l'outil ne déplace pas, et pourquoi.

Faites ce rangement **avant** de [télécharger les images des actes](actes-et-medias.md) : c'est lui qui donne à chaque citation le lien de son acte.

## Ranger les transcriptions

Avant, Saga gardait la transcription avec l'image. Quand une vue montre plusieurs actes, on ne savait pas duquel était le texte. L'outil le rattache à son acte. Rien ne presse : une transcription non rangée reste visible en ouvrant l'image, avec la mention « Pas encore rattachée à un acte ».

1. Ouvrez **Outils**, puis **Ranger les transcriptions**, et cliquez sur **Aperçu**. La liste s'affiche, et rien ne change encore.
2. Quand l'image n'a qu'un acte, il est déjà choisi. Quand elle en a plusieurs, choisissez celui que le texte transcrit.
3. Cliquez sur **Ranger celles choisies**.

Saga fait d'abord une copie de l'arbre, à côté de lui. Aucun texte n'en remplace un autre : si l'acte a déjà une transcription, celle de l'image vient à la suite. **Annuler** remet tout en place.

## Ranger les fichiers

Saga donne aux fichiers que vous ajoutez [un nom facile à retrouver](actes-et-medias.md#où-sont-les-images). L'outil fait de même pour ceux qui sont déjà dans l'arbre, et met les noms à jour après vos corrections.

1. Ouvrez **Outils**, puis **Ranger les fichiers**, et cliquez sur **Aperçu**. Chaque ligne montre l'emplacement actuel, puis le nouveau. Rien ne change encore.
2. Cliquez sur **Ranger les fichiers**. Saga fait d'abord une copie de l'arbre, puis copie les fichiers : il faut la place de les avoir en double un moment. **Annuler** rend aux médias leurs anciens fichiers.
3. Vérifiez vos images. Si tout va bien, cliquez sur **Les mettre de côté** : les fichiers que Saga avait lui-même créés, comme ses anciens téléchargements, vont dans le dossier **Anciens fichiers**. Supprimez ce dossier vous-même quand vous voulez.

Les fichiers que vous aviez rangés vous-même ne sont ni déplacés ni supprimés. Une fois les anciens fichiers mis de côté, **Annuler**, une copie de l'arbre faite avant ou un autre arbre qui s'en sert ne les retrouvent plus.

## Ranger les lieux

« Laon, 02408, Aisne, Picardie, France » est un seul texte. L'outil en fait des lieux emboîtés (Laon, dans l'Aisne, en France), retrouve les communes sur Wikidata avec leur nom officiel et leurs coordonnées, et réunit les lieux en double.

1. Ouvrez **Lieux**, puis cliquez sur **Ranger les lieux**, en haut de la liste. L'outil est aussi dans **Outils**.
2. Demandez l'aperçu. Il faut Internet ; seuls les noms et les codes des lieux sont envoyés à Wikidata, jamais les personnes.
3. Vérifiez les fusions douteuses, décochées au départ, puis cliquez sur **Appliquer**.

Les lieux qui ont des coordonnées apparaissent ensuite sur une carte, dans **Lieux** et sur la fiche des personnes. Sur la fiche, un lieu-dit sans coordonnées est placé à celles de sa commune, s'il est rangé dedans ; passez la souris sur la commune pour lire son nom.

### Finir à la main, depuis la liste des lieux

La colonne **Utilisé par** dit à quoi sert chaque lieu. Le filtre **À ranger** montre les lieux restés en un seul texte, et **Inutilisés** ceux que rien n'utilise. Cochez des lieux : une barre apparaît sous la liste.

- **Fusionner…** réunit les lieux cochés en un seul. Choisissez celui à garder : ce qui citait les autres le cite, et il reprend le type, le code et les coordonnées qui lui manquent. Les écritures disparues deviennent ses « autres noms », sauf si vous décochez la case. Un lieu ne se fusionne pas avec celui qui le contient.
- **Supprimer…** ne supprime que les lieux que rien n'utilise. Les autres restent, et Saga dit à quoi ils servent.
- **Placer dans…** met les lieux cochés dans un autre, pour un lieu-dit ou une ferme que Wikidata ne connaît pas.

**Annuler** remet tout en place, en une fois.

### Fusionner les lieux qui se ressemblent

Quand un même lieu semble écrit de plusieurs façons, comme « VALBRUNE (Haute-Vière) » et « Valbrune, 88, Haute-Vière, France », Saga le dit au-dessus de la liste des lieux. Cliquez sur **Les voir**.

- Saga rapproche les noms sans tenir compte des majuscules, des accents, des tirets ni de « St » pour « Saint ». Il propose aussi les noms longs qui n'ont qu'une lettre de différence, et le signale : vérifiez-les.
- Deux lieux du même nom ne sont pas proposés ensemble quand leur département, leur type ou leurs coordonnées montrent qu'ils sont différents. Un nom seul, qui pourrait être l'un ou l'autre, n'est pas proposé.
- **Fusionner…** ouvre la même fenêtre que depuis la liste. Décochez d'abord les lieux qui ne sont pas le même.
- **Lieux différents** écarte le groupe : Saga ne le propose plus. **Les proposer à nouveau**, en bas de la page, fait revenir tous les groupes écartés.

## Suivre les migrations de la famille

Une fois les lieux rangés, Saga peut montrer où vos ascendants ont vécu, année après année. Ouvrez **Lieux**, puis l'onglet **Migrations**.

- Saga part de la personne de référence de l'arbre. **Changer…** choisit quelqu'un d'autre.
- Chaque grand-parent a sa branche et sa couleur. Cliquez sur une branche pour la masquer.
- **Lecture** fait défiler les années ; vous pouvez aussi déplacer le curseur.
- **Trajets** relie les lieux de vie d'une branche, de père en père (par la mère quand le père n'est pas connu), en trait épais, puis par le parent jusqu'à la personne : c'est là que les branches se rejoignent. À partir de là, elles n'ont plus qu'un seul trait et un seul cercle, à la couleur de la branche du père. Les traits fins sont les déplacements de ses autres ascendants. Un cercle plein marque le lieu où vit la branche cette année-là, un cercle vide un lieu qu'elle a quitté.
- **Densité** montre où se concentrent les évènements de tous les ascendants.

Seuls les évènements qui ont une date et un lieu avec des coordonnées sont sur la carte. Saga indique combien n'y sont pas.

## Voir l'histoire qu'une personne a traversée

Sur la fiche d'une personne, cochez **Avec l'histoire**, à côté de **Avec sa famille** : **Sa vie** montre alors, parmi ses évènements, les guerres, les épidémies et les révolutions des pays et des régions où elle a vécu, ainsi que les pandémies, avec l'âge qu'elle avait. Sous une guerre, Saga cite les batailles qui ont eu lieu dans sa région.

1. La première fois, Saga dit quels lieux n'ont pas encore été cherchés. Cliquez sur **Chercher l'histoire de ces lieux**. Il faut Internet ; seul le code des lieux est envoyé à Wikidata, ou le nom d'un pays ou d'une région quand le lieu n'a pas de code, jamais le nom ni les dates de la personne.
2. Cliquez sur une ligne d'histoire pour voir ses dates et ce qui s'est passé près de la personne. **Lire sur Wikipédia** ouvre l'article ; **Masquer cet évènement** l'enlève de toutes les fiches.

Les réponses sont gardées sur votre ordinateur, pour tous vos arbres : un pays ou un département n'est demandé qu'une fois, quelle que soit la personne. Pour tout chercher d'un coup, ouvrez **Outils**, puis **Précharger l'histoire des lieux** : l'outil liste les pays et les régions de l'arbre, les demande un par un sans presser Wikidata, et s'arrête quand vous cliquez sur **Arrêter**. Ce qui est trouvé reste acquis.

Pendant la recherche, sur la fiche comme dans l'outil, Saga montre les lieux déjà cherchés, une barre d'avancement et le bouton **Arrêter**, qui agit à la fin du lieu en cours. Wikidata limite ce que chaque ordinateur peut demander : quand il demande de ralentir, Saga l'écrit et attend le temps indiqué. Si l'attente demandée dépasse deux minutes, la recherche s'arrête et le message donne l'heure et le jour où elle se termine. Saga ne reprend pas de lui-même : relancez la recherche après cette heure, elle continue où elle en était.

L'histoire vient de Wikidata, que chacun peut corriger : elle est plus riche pour certains pays que pour d'autres, et une guerre menée loin du pays peut manquer. Saga connaît le pays et la région d'un lieu rangé par **Ranger les lieux** ; pour un lieu resté en un seul texte, il lit le pays à la fin du texte.

## Vérifier l'arbre

Dans **Outils**, sous **Contrôler l'arbre** :

- **Chercher les incohérences** signale ce qui paraît impossible ou rare : une mère de 70 ans, un décès avant une naissance, quelqu'un qui serait son propre ancêtre. Il ne modifie rien.
- **Supprimer les éléments inutilisés** liste les évènements, sources, lieux, médias et notes que plus rien n'utilise, et supprime ceux que vous choisissez.
- **Réparer l'arbre** cherche ce qui est abîmé dans le fichier : liens cassés entre les fiches, fiches vides, identifiants en double, fichiers de médias introuvables. **Vérifier l'arbre** ne change rien : Saga vous montre chaque correction qu'il propose, et la fiche concernée. Il ne corrige qu'après votre accord, et fait d'abord une copie de l'arbre, datée, que vous pouvez ouvrir.
