# Importer et exporter

[Guide](README.md) · [English](../en/import-export.md)

![L'écran Import et export](../images/fr/import-export.webp)

## Reprendre un arbre existant

Demandez d'abord à votre logiciel ou à votre site actuel d'exporter votre arbre dans l'un de ces formats :

| Fichier | D'où il vient | À savoir |
|---|---|---|
| `.gramps` | Gramps | Le plus complet : tout l'arbre passe dans Saga |
| `.ged` (GEDCOM) | Geneanet, Heredis et presque tous les logiciels | Le format d'échange courant, lu en version 5.5.1 et 7.0 ; chaque logiciel y met plus ou moins de détails |
| `.gw` | GeneWeb | |

Les paquets `.gpkg` de Gramps ne sont pas encore lus : dans Gramps, exportez plutôt en Gramps XML.

Puis, dans Saga :

1. Sur l'écran d'accueil, cliquez sur **Importer…**, ou déposez le fichier dans le cadre en pointillé.
2. Choisissez où enregistrer le nouvel arbre.
3. Lisez le compte rendu : ce que le fichier a apporté, puis les points à examiner.
4. Cliquez sur **Ouvrir l'arbre importé**.

**Importez toujours dans un nouvel arbre pour commencer.** Dans **Import et export**, c'est le choix proposé : **Dans un nouvel arbre**. Le choix **Dans cet arbre** ajoute le fichier à l'arbre ouvert : c'est utile pour y joindre une branche, mais un tel import ne s'annule pas. Saga vous demande donc de confirmer, puis fait d'abord une copie de l'arbre tel qu'il est ; le compte rendu de l'import dit où elle se trouve. Pour revenir en arrière, ouvrez cette copie.

Un fichier d'arbre contient l'adresse des photos, pas les photos. Copiez aussi leur dossier sur l'ordinateur, puis indiquez-le à Saga : voir [Où sont les images](actes-et-medias.md#où-sont-les-images).

Après un import, deux pages vous aideront : [Mettre de l'ordre après un import](ranger-apres-import.md) et [Chercher et fusionner les doublons](doublons.md).

## Exporter votre arbre

1. Ouvrez **Import et export**. L'export est à droite.
2. Choisissez le format : **Gramps** pour une copie complète ou pour aller vers Gramps, **GEDCOM** pour un site ou un autre logiciel.
3. Avec GEDCOM, choisissez la **Version de GEDCOM**. La **5.5.1** est lue par presque tous les logiciels et les sites. La **7.0** est plus complète, mais encore peu lue : vérifiez que l'autre logiciel l'accepte.
4. Choisissez le contenu : tout l'arbre, ou seulement les ascendants de la personne affichée.
5. Cliquez sur **Exporter…**.

Un fichier GEDCOM suit la norme de sa version, et les transcriptions de vos actes y sont écrites comme textes de leurs sources. Ce que la norme ne prévoit pas (les autres attributs, le type d'union, le cadre d'un acte sur une image) y est aussi, dans des rubriques que Saga relit ; un autre logiciel peut les ignorer. Il n'y a pas les étiquettes, ni les autres noms et le type d'un lieu : pour une copie qui garde tout, choisissez **Gramps**.

**Avant de publier ou d'envoyer un arbre**, cochez **Ne pas inclure les individus vivants** et **Ne pas inclure les données privées**. Ces cases ne sont pas cochées au départ : sans elles, le fichier contient tout le monde, vivants compris. Ce qui est privé y est alors marqué comme tel, mais tout logiciel qui ouvre le fichier peut le lire.

La version 7.0 a une place pour davantage de choses : les témoins, l'heure d'un évènement, les attributs d'une famille, le cadre d'un acte sur une image. Un autre logiciel qui lit la 7.0 les comprend donc aussi. Aucune des deux versions n'a de mot pour dire qu'un texte est une transcription : seul Saga le reconnaît comme tel.

Pour Geneanet, choisissez GEDCOM 5.5.1, gardez les témoins en associations et excluez les personnes vivantes.
