# Nouveautés de Saga

[English](CHANGELOG.md) · **Français**

Ce qui change pour vous d'une version à l'autre, la plus récente en premier. Les fichiers à télécharger sont sur la [page des versions](https://github.com/guiyomh/saga-genealogy/releases).

## Prochaine version

- **Chercher sur d'autres sites…**, dans le menu ••• d'une personne, ouvre dans votre navigateur une recherche déjà remplie sur Filae, Geneanet, FamilySearch, FranceArchives et d'autres, et la page des registres du département. À côté d'un événement sans source, **Chercher cet acte** fait de même pour cet acte. Vous voyez ce qui est envoyé avant que rien ne parte, et vous choisissez ou ajoutez des sites dans les Préférences.
- L'extension qui reprend vos photos et vos actes de Geneanet existe aussi pour **Chrome**. Elle s'appelle maintenant « Saga : mes images Geneanet (non officiel) ». Si Geneanet refuse une image, elle s'en souvient après un redémarrage et attend que vous cliquiez sur **Réessayer**.

## 0.2.0 (décembre 2026)

Vos arbres, vos réglages et vos filtres de la version 0.1.0 sont repris tels quels.

### Travailler avec d'autres

- **Travailler à plusieurs sur le même arbre.** Un ordinateur partage son arbre, les autres de la maison le rejoignent avec une adresse et un code. Chacun voit aussitôt les changements des autres, et une fiche en cours de modification est verrouillée pour eux. Il faut la même version de Saga sur tous les ordinateurs.
- **Comparer avec un autre arbre.** Saga lit l'arbre d'un cousin, montre ce qu'il a de plus que le vôtre et n'ajoute que ce que vous cochez.
- **Demander à un assistant IA.** Claude Code peut chercher dans votre arbre, lire l'image d'un acte et préparer des corrections, que vous acceptez ou refusez. C'est facultatif, et ce qu'il lit est envoyé à l'entreprise qui le fait fonctionner.

### Fiches des personnes et des unions

- La fiche d'une personne tient sur une seule page : famille, vie, lieux, photos et actes, et lien avec la souche.
- Une personne se modifie sur une seule page, une union aussi. Pour citer un acte, il suffit de coller son adresse web.
- **Avec l'histoire** montre les guerres, les épidémies et les révolutions que la personne a traversées, d'après Wikidata.
- Les étiquettes s'ajoutent depuis la fiche. Le titre, le surnom, les attributs et la marque « privée » y sont maintenant visibles.

### Arbre et carte

- L'arbre se présente aussi à la verticale, ou en **Roue** des ascendants, et **Chercher une personne…** y retrouve quelqu'un.
- Dans **Lieux**, l'onglet **Migrations** montre année après année où vos ascendants ont vécu.

### Ranger et contrôler

- La liste des outils est plus courte et classée selon ce que vous voulez faire.
- **Corriger les noms** écrit tous les noms de la même façon, par exemple « MOREAU » et « moreau » en « Moreau ».
- Les lieux se fusionnent, se suppriment et se déplacent à plusieurs à la fois, et Saga propose ceux qui se ressemblent.
- **Réparer l'arbre** montre chaque correction avant de la faire, et copie d'abord l'arbre.
- **Ajouter les images de Geneanet** range dans votre arbre les photos et les actes gardés par l'extension Firefox de Saga. L'extension s'installe à part, voir le guide.

### Images, rapports et réglages

- Toutes les images s'ouvrent dans la même visionneuse, qui peut aussi les faire pivoter.
- Les rapports sont classés par sujet : une personne, ses ancêtres, ses descendants, une famille, tout l'arbre.
- Les Préférences tiennent en six pages.
- Les dates s'écrivent avec le mois en lettres, « 9 juin 1893 », tant que vous n'avez pas choisi un autre format.
- Annuler, Rétablir et un menu sont au pied de la colonne de gauche, ce qui manquait surtout sur Windows et Linux.

### Plus sûr

- Une sauvegarde est maintenant un arbre `.saga` que vous ouvrez directement. Saga garde les dix dernières sauvegardes automatiques de chaque arbre et supprime les plus anciennes.
- Un import va dans un nouvel arbre, sauf si vous choisissez l'arbre ouvert ; Saga en fait alors d'abord une copie.
- Avant une suppression, Saga pose une seule question, qui nomme ce que vous supprimez et ce qui l'utilise.

### Corrigé

- Fermer la fenêtre avec son bouton laissait l'arbre verrouillé et ne faisait pas la sauvegarde.
- Le format de date choisi dans les Préférences était oublié au lancement suivant.
- L'âge au décès était arrondi à l'année supérieure : une personne morte à 73 ans et 7 mois avait « 74 ans ».
- La liste des langues n'en montrait que huit, sans le français. Elles y sont toutes, et celle que vous avez choisie est cochée.
- Les filtres des listes ne trouvaient pas un nom écrit sans ses accents ou dans un autre ordre.

## 0.1.0 (24 décembre 2026)

La première version, pour Mac, Windows et Linux : construire un arbre ou l'importer, retrouver les doublons, garder les actes et leurs images, imprimer des arbres, des fiches et des livres de famille.
