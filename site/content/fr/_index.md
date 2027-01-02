---
title: Saga Genealogy, votre arbre sur votre ordinateur
description: Saga est un logiciel de généalogie gratuit pour Mac, Windows et Linux. Il construit votre arbre et garde la preuve de ce que vous trouvez, acte après acte.
accroche: L’histoire de votre famille, sur votre ordinateur.
intro: Saga est un logiciel de généalogie gratuit. Il construit votre arbre et garde la preuve de ce que vous trouvez, acte après acte.
bouton: Télécharger Saga
bouton_info: Gratuit, pour Mac, Windows et Linux. Version %s.
roue:
  titre: La roue des ancêtres de Louise Marie Moreau.
  aide: Touchez un nom pour suivre sa lignée.
  personne: "%s, %s : %s, numéro Sosa %d."
  centre: au centre de l’arbre
  liens: [[son père, sa mère], [son grand-père, sa grand-mère], [son arrière-grand-père, son arrière-grand-mère], [son arrière-arrière-grand-père, son arrière-arrière-grand-mère]]
import:
  titre: Reprenez votre arbre là où il est
  texte: |
    Exportez-le de votre site ou de votre logiciel, déposez le fichier dans Saga : un compte rendu dit ce qui est arrivé et ce qui reste à examiner. Votre fichier d’origine ne bouge pas.

    [Importer et exporter](docs/guide/fr/importer-exporter.md)
  formats:
    - [.ged, "GEDCOM, l’export de Geneanet, d’Heredis et de presque tous les logiciels"]
    - [.gramps, L’arbre complet d’un utilisateur de Gramps]
    - [.gw, Une base GeneWeb]
fiche:
  titre: Toute une vie sur une fiche
  texte: Les dates, les métiers, les parents, les unions, la carte des lieux, les photos et les actes. Une pastille dit si les actes de la personne sont réunis, et ce qu’il reste à chercher.
  image: "La fiche d’Henri Auguste Moreau dans Saga : portrait, naissance, décès, métier, parents et enfants"
a_faire:
  titre: Sachez quel acte chercher ensuite
  texte: |
    Saga compte les naissances, mariages et décès de vos ancêtres qui n’ont pas encore leur acte, génération par génération et branche par branche.

    **Chercher** propose le site des archives du département et d’autres sites. Dans 23 départements, la recherche aux archives s’ouvre déjà remplie.

    [Les actes et les médias](docs/guide/fr/actes-et-medias.md)
  image: "La liste À faire : la part des actes trouvés, puis les actes à chercher par génération"
doublons:
  titre: Une personne entrée deux fois ? Réunissez-la.
  texte: |
    Saga propose les fiches qui se ressemblent et les met côte à côte. Vous cochez ce que vous gardez, le bas de la fenêtre montre le résultat, et la fusion s’annule si vous changez d’avis.

    Les actes, les lieux et les images en double ont aussi leur outil.

    [Chercher et fusionner les doublons](docs/guide/fr/doublons.md)
  image: Deux fiches de Marie Louise Moreau comparées avant leur fusion
media:
  titre: Photos et registres, rangés par famille
  texte: Chaque image porte le nom de la personne ou de l’acte qu’elle montre. Encadrez un acte sur sa page de registre, transcrivez-le, et lisez le texte à côté de l’image.
  image: "L’écran Media : portraits et pages de registres regroupés par nom de famille"
livres:
  titre: Un livre de famille à offrir
  texte: |
    Partez d’une personne : Saga réunit son couple, ses enfants, ses ancêtres, les anniversaires et l’index dans un PDF prêt à imprimer. **Album** met les photos en avant, **Récit** se lit comme un livre, **Lignées** montre la famille en schémas.

    Il y a aussi les fiches, les listes, et les grands arbres muraux à assembler feuille par feuille.

    [Rapports, arbres et livres](docs/guide/fr/rapports-et-livres.md)
  themes: [Album, Récit, Lignées]
  couverture: Couverture du thème %s
  famille: [La famille, Moreau, Cinq générations]
ensemble:
  titre: Et si vous n’êtes pas seul à chercher
  parties:
    - titre: À plusieurs sur un arbre
      texte: |
        Chacun le modifie depuis son ordinateur, sur le réseau de la maison, et voit ce que font les autres.

        [Travailler à plusieurs](docs/guide/fr/a-plusieurs.md)
    - titre: L’arbre d’un cousin
      texte: |
        Comparez deux arbres : les personnes en commun, les différences, et ce que vous voulez reprendre.

        [Comparer deux arbres](docs/guide/fr/comparer.md)
    - titre: Un assistant IA, si vous le voulez
      texte: |
        Reliez Claude Code : il cherche dans l’arbre et prépare des corrections que vous acceptez ou refusez. Ce qu’il lit est envoyé à l’entreprise qui le fait fonctionner.

        [Travailler avec un assistant](docs/guide/fr/assistant-ia.md)
a_vous:
  titre: Votre arbre est un fichier. Il est à vous.
  parties:
    - [Chez vous, "L’arbre et ses images restent sur votre ordinateur. Ni compte, ni abonnement."]
    - [Sauvegardé, "Chaque changement est enregistré aussitôt, et une copie est faite quand vous fermez un arbre modifié."]
    - [Libre de partir, "Exportez en GEDCOM ou en XML Gramps quand vous voulez, sans les personnes vivantes si vous cochez la case."]
telechargement:
  titre: Télécharger Saga %s
  texte: Gratuit et sans inscription. Pour essayer sans rien risquer, ouvrez l’arbre de démonstration depuis l’écran d’accueil.
  bouton: Télécharger pour %s
  taille: "%s, %d Mo"
  absent: Pas encore de fichier pour cette version. Voir les versions précédentes.
  systemes:
    - cle: mac
      fichier: .dmg
      nom: Mac
      pour: macOS 11 ou plus récent, processeur Apple (M1 et suivants)
      texte: "Glissez Saga dans le dossier Applications. macOS refuse de l’ouvrir la première fois : dans **Réglages Système**, **Confidentialité et sécurité**, cliquez sur **Ouvrir quand même**."
    - cle: win
      fichier: .exe
      nom: Windows
      pour: Windows 10 ou 11, processeur Intel ou AMD
      texte: "Ouvrez le fichier. Windows vous avertit la première fois : cliquez sur **Informations complémentaires**, puis sur **Exécuter quand même**."
    - cle: linux
      fichier: .deb
      nom: Linux
      pour: Ubuntu 24.04, Debian 13 ou plus récents, processeur Intel ou AMD
      texte: "Dans le dossier du fichier, tapez `sudo apt install ./saga-genealogy_*_amd64.deb`"
  suite: "[L’installation pas à pas](docs/guide/fr/installer.md)"
savoir:
  titre: Bon à savoir
  questions:
    - [Saga est jeune, "Gardez une copie de votre arbre dans un autre format, par exemple un export `.gramps`, et copiez de temps en temps vos fichiers sur un autre disque."]
    - [Pourquoi mon ordinateur m’avertit-il à l’installation ?, "Saga n’est pas signé auprès d’Apple ni de Microsoft : c’est un service payant. L’avertissement ne vient qu’à l’installation d’une version. Prenez toujours le fichier sur cette page ou sur GitHub."]
    - [Et les Mac à processeur Intel ?, Il n’y a pas encore de version pour eux.]
    - [Saga lit-il l’écriture ancienne ?, "Un modèle facultatif, à télécharger à part, propose une première lecture que vous corrigez. Sa licence ne permet que la recherche et l’évaluation."]
    - [Saga va-t-il sur Internet ?, "Oui : pour l’image d’un acte ou une recherche que vous demandez, mais aussi pour dessiner une carte, ou pour montrer une image de votre arbre restée sur le web, dès que vous ouvrez la fiche ou **Media**. Il ne cherche ses nouvelles versions que si vous l’avez accepté. [Ce que Saga envoie sur Internet](docs/guide/fr/reglages-et-sauvegardes.md#ce-que-saga-envoie-sur-internet)"]
---
