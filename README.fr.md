<p align="center">
  <img src="crates/saga-app/assets/icons/saga-logo.svg" alt="" width="112">
</p>

<h1 align="center">Saga Genealogy</h1>

<p align="center">L'histoire de votre famille, sur votre ordinateur.</p>

<p align="center"><a href="README.md">English</a> · <b>Français</b></p>

![La fiche d'une personne dans Saga](docs/guide/images/fr/person.webp)

Saga est un logiciel gratuit, pour Mac, Windows et Linux, qui sert à construire votre arbre généalogique et à garder la preuve de ce que vous trouvez.

- **Votre arbre est à vous.** C'est un fichier sur votre ordinateur : ni compte, ni abonnement.
- **Reprenez ce que vous avez déjà** dans Geneanet, Gramps ou un autre logiciel, et repartez aussi facilement.
- **Mettez de l'ordre** : retrouvez les personnes et les actes entrés deux fois, rangez les sources et les lieux.
- **Gardez les actes** : récupérez leurs images auprès de plusieurs archives départementales, et lisez l'écriture ancienne avec un peu d'aide.
- **Partagez** : de grands arbres, des fiches et des livres de famille complets, prêts à imprimer.

## Télécharger et installer

Prenez la dernière version sur la [page des versions](https://github.com/guiyomh/saga-genealogy/releases). Ce qui change de l'une à l'autre est dans les [Nouveautés](CHANGELOG.fr.md).

| Votre ordinateur | Le fichier à choisir |
|---|---|
| Mac à processeur Apple (M1 ou plus récent) | `Saga-….dmg` |
| Windows 10 ou 11 | `Saga-…-setup.exe` |
| Ubuntu 24.04 ou plus récent, Debian 13 ou plus récent | `saga-genealogy_…_amd64.deb` |

**Sur Mac**, glissez Saga dans le dossier Applications. La première fois, macOS refuse de l'ouvrir : allez dans **Réglages Système**, **Confidentialité et sécurité**, puis cliquez sur **Ouvrir quand même**.

**Sur Windows**, ouvrez le fichier. La première fois, Windows vous avertit : cliquez sur **Informations complémentaires**, puis sur **Exécuter quand même**.

**Sur Ubuntu et Debian**, tapez `sudo apt install ./saga-genealogy_*_amd64.deb` dans le dossier du fichier.

[L'installation pas à pas](docs/guide/fr/installer.md)

## Premiers pas

![L'écran d'accueil de Saga](docs/guide/images/fr/welcome.webp)

**Vous partez de zéro.** Cliquez sur **Nouvel arbre familial…**, choisissez où enregistrer le fichier, puis **+ Ajouter la première personne**. Sur sa fiche, **Ajouter…** lui donne des parents, un conjoint, des enfants et des évènements.

**Vous avez déjà un arbre.** Exportez-le de votre logiciel ou de votre site en GEDCOM (`.ged`) ou en XML Gramps (`.gramps`), puis cliquez sur **Importer…** dans Saga.

**Vous voulez seulement regarder.** Cliquez sur **Ouvrir l'arbre de démonstration** : une famille fictive de 2 157 personnes, où vous pouvez tout essayer.

[Les premiers pas en détail](docs/guide/fr/premiers-pas.md) · [Importer et exporter](docs/guide/fr/importer-exporter.md)

## L'essentiel

### Supprimer les doublons

Dans **Outils**, **Personnes en double** propose les paires de personnes qui se ressemblent. Vous les comparez côte à côte, choisissez ce que vous gardez, et fusionnez. Une erreur ? Annulez. **Actes en double** fait de même pour les actes.

![Deux personnes comparées avant une fusion](docs/guide/images/fr/merge-people.webp)

[Chercher et fusionner les doublons](docs/guide/fr/doublons.md) · [Mettre de l'ordre après un import](docs/guide/fr/ranger-apres-import.md)

### Télécharger les actes et les médias

Dans **Sources**, choisissez un acte et cliquez sur **Télécharger l'image de l'acte**, ou cochez-en plusieurs pour les récupérer ensemble. Cela marche avec les archives de l'Aisne, du Morbihan, du Nord et de la Seine-Maritime ; le site de la Loire-Atlantique peut refuser. Les images venues d'ailleurs s'ajoutent à la main.

![Un acte et son image](docs/guide/images/fr/record-image.webp)

[Les actes et les médias](docs/guide/fr/actes-et-medias.md)

### Imprimer un arbre ou un livre

Dans **Rapports**, choisissez un arbre, une fiche ou une liste, et exportez-le en PDF. **+ Nouveau livre** compose un livre de famille, avec sa couverture et sa table des matières.

![Un arbre en éventail](docs/guide/images/fr/fan-chart.webp)

[Rapports, arbres et livres](docs/guide/fr/rapports-et-livres.md)

### Demander à un assistant IA

Reliez Claude Code à votre arbre : il y cherche ce que vous demandez, lit l'image d'un acte et prépare des corrections, que vous acceptez ou refusez. C'est facultatif, et ce qu'il lit est envoyé à l'entreprise qui le fait fonctionner.

[Travailler avec un assistant IA](docs/guide/fr/assistant-ia.md)

### Travailler à plusieurs

Partagez votre arbre avec les autres ordinateurs de la maison : chacun le modifie depuis le sien, et voit aussitôt ce que font les autres.

[Travailler à plusieurs sur le même arbre](docs/guide/fr/a-plusieurs.md)

### Protéger votre travail

Saga enregistre chaque changement aussitôt, et fait une sauvegarde quand vous fermez un arbre modifié. Copiez tout de même de temps en temps votre arbre et vos images sur un autre disque.

[Réglages et sauvegardes](docs/guide/fr/reglages-et-sauvegardes.md)

**[Lire tout le guide](docs/guide/fr/README.md)**

## Bon à savoir

- Saga est jeune : gardez une copie de votre arbre dans un autre format, par exemple un export `.gramps`.
- Il n'y a pas encore de version pour les Mac à processeur Intel.
- Un arbre exporté contient aussi les personnes vivantes, sauf si vous cochez la case qui les écarte. Pensez-y avant de le publier ou de l'envoyer.
- Le modèle qui lit l'écriture ancienne se télécharge à part ; sa licence ne permet que la recherche et l'évaluation.

Un problème, une idée ? Écrivez sur la [page des tickets](https://github.com/guiyomh/saga-genealogy/issues), sans y joindre votre arbre : cette page est publique.

## Contribuer

Saga est écrit en Rust, et son cœur vient de [Gramps](https://gramps-project.org). Pour le construire depuis son code source ou y participer, lisez [CONTRIBUTING.md](CONTRIBUTING.md) (en anglais).

## Soutenir Saga

Saga est gratuit et le reste : ni version payante, ni fonction réservée. S'il vous est utile, vous pouvez soutenir le temps qui y est consacré par un don, ponctuel ou mensuel, sur [GitHub Sponsors](https://github.com/sponsors/guiyomh) (en anglais).

Vous pouvez aussi aider sans payer : parlez de Saga à d'autres généalogistes, ou dites ce qui vous gêne sur la [page des tickets](https://github.com/guiyomh/saga-genealogy/issues).

## Licence

Saga est un logiciel libre, sous licence GNU Affero General Public License, version 3 ([LICENSE](LICENSE)). Il dérive de Gramps, publié sous licence GNU General Public License, version 2 ou suivante ; voir [NOTICE](NOTICE).
