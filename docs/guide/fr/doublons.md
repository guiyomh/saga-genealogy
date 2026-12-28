# Chercher et fusionner les doublons

[Guide](README.md) · [English](../en/duplicates.md)

Les doublons arrivent surtout après un import, ou quand deux branches se rejoignent. Saga les cherche et vous les propose ; il ne fusionne rien sans votre accord.

## Les personnes en double

1. Ouvrez **Outils**, puis **Personnes en double**.
2. Gardez le seuil **Bas** pour trouver le plus de paires, puis cliquez sur **Lancer la recherche**. **Haut** ne montre que les ressemblances les plus fortes.
3. Choisissez une paire. Le panneau de droite dit pourquoi Saga la propose : ce qui est identique, et ce qui diffère.

![Les paires de personnes à examiner](../images/fr/duplicate-people.webp)

4. Cliquez sur **Comparer et fusionner…**. En haut, choisissez la **Fiche gardée**. Chaque fiche garde sa colonne ; les lignes en couleur sont celles qui diffèrent.
5. Sur chaque ligne qui a des boutons, choisissez ce que vous gardez : le nom, l'identifiant, la naissance, le décès… Pour la naissance et le décès, Saga choisit d'avance la date la plus précise. Un seul évènement reste, avec les sources, les notes et les médias des deux ; si la date ou le lieu lui manque, il le prend à l'autre. La date que vous écartez n'est pas gardée : si vous hésitez, choisissez **Garder les deux**.
6. Sous **Les autres informations**, décochez ce que vous ne voulez pas reprendre de l'autre fiche. Quand Saga écrit **doublon ?**, c'est souvent le même évènement : décochez-le pour ne pas l'avoir deux fois. Saga le décoche de lui-même quand la fiche gardée dit déjà tout.
7. Lisez **Après la fusion**, en bas, puis cliquez sur **Fusionner**.

![La comparaison de deux personnes](../images/fr/merge-people.webp)

Les parents, conjoints et enfants des deux personnes sont rattachés à celle qui reste, et le nom écarté devient un autre nom.

La fusion de deux familles se fait de la même façon : le mariage s'y choisit comme ici la naissance.

Pour fusionner deux personnes que Saga n'a pas rapprochées, ouvrez la fiche de l'une d'elles, cliquez sur **•••**, puis sur **Fusionner avec…**. C'est parfois nécessaire : « Jean-Baptiste » et « Jean Baptiste », par exemple, ne sont pas toujours rapprochés.

**Deux personnes du même nom ne sont pas toujours la même.** Autrefois, on redonnait souvent à un enfant le prénom d'un frère ou d'une sœur mort jeune. En cas de doute, ne fusionnez pas.

## Les actes en double

Un même acte peut être cité plusieurs fois : pour la naissance, pour le père, pour la mère…

1. Ouvrez **Outils**, puis **Actes en double**, et cliquez sur **Recherche**.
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

## Revenir en arrière

Une fusion est une seule modification : ⌘Z sur Mac ou Ctrl+Z sur Linux la défait, tant que l'arbre reste ouvert.
