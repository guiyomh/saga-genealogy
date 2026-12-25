# Chercher et fusionner les doublons

[Guide](README.md) · [English](../en/duplicates.md)

Les doublons arrivent surtout après un import, ou quand deux branches se rejoignent. Saga les cherche et vous les propose ; il ne fusionne rien sans votre accord.

## Les personnes en double

1. Ouvrez **Outils**, puis **Recherche des doublons**.
2. Gardez le seuil **Bas** pour trouver le plus de paires, puis cliquez sur **Lancer la recherche**. **Haut** ne montre que les ressemblances les plus fortes.
3. Choisissez une paire. Le panneau de droite dit pourquoi Saga la propose : ce qui est identique, et ce qui diffère.

![Les paires de personnes à examiner](../images/fr/duplicate-people.webp)

4. Cliquez sur **Comparer et fusionner…**. En haut, choisissez la personne à garder comme base ; les lignes en couleur sont celles qui diffèrent.
5. Pour les évènements, les sources et les médias de l'autre personne, choisissez **+ Ajouter** ou **Ignorer**. Quand Saga écrit **doublon ?**, c'est souvent le même évènement, et **Ignorer** évite de l'avoir deux fois. Saga choisit **Ignorer** de lui-même quand l'évènement gardé dit déjà tout ; sinon, par exemple si l'autre a sa propre source, comparez et choisissez.
6. Cliquez sur **Fusionner**.

![La comparaison de deux personnes](../images/fr/merge-people.webp)

Les parents, conjoints et enfants des deux personnes sont rattachés à celle qui reste, et le nom écarté devient un autre nom.

Pour fusionner deux personnes que Saga n'a pas rapprochées, ouvrez la fiche de l'une d'elles, cliquez sur **•••**, puis sur **Fusionner avec…**. C'est parfois nécessaire : « Jean-Baptiste » et « Jean Baptiste », par exemple, ne sont pas toujours rapprochés.

**Deux personnes du même nom ne sont pas toujours la même.** Autrefois, on redonnait souvent à un enfant le prénom d'un frère ou d'une sœur mort jeune. En cas de doute, ne fusionnez pas.

## Les actes en double

Un même acte peut être cité plusieurs fois : pour la naissance, pour le père, pour la mère…

1. Ouvrez **Outils**, puis **Chercher les actes en double**, et cliquez sur **Recherche**.
2. Parcourez les onglets :

| Onglet | Ce qu'il montre |
|---|---|
| **Même acte** | Même source, même vue, même numéro, même année et même type d'acte |
| **Même lien** | Des citations qui mènent à la même page web |
| **Acte sur plusieurs vues** | Un acte cité vue par vue ; la citation gardée nomme toutes les vues |
| **À vérifier** | Même numéro, mais autre chose diffère ou manque |
| **Numéro manquant** | Même vue, sans numéro d'acte : une vue peut contenir plusieurs actes |

3. Cochez les citations qui désignent bien le même acte, puis cliquez sur **Fusionner**. Leurs notes, images et liens vont à la première cochée.

![Des actes en double](../images/fr/duplicate-records.webp)

Préférez cet outil à **Fusion des citations**, qui fusionne d'un coup, sans aperçu, toutes les citations de même source et de même page.

## Revenir en arrière

Une fusion est une seule modification : ⌘Z sur Mac ou Ctrl+Z sur Linux la défait, tant que l'arbre reste ouvert.
