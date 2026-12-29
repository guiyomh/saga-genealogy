# Installer Saga

[Guide](README.md) · [English](../en/install.md)

Prenez la dernière version sur la [page des versions](https://github.com/guiyomh/saga-genealogy/releases). Les points de suspension, dans les noms ci-dessous, remplacent son numéro.

| Votre ordinateur | Le fichier à télécharger |
|---|---|
| Mac avec un processeur Apple (M1 ou plus récent), macOS 11 ou plus récent | `Saga-….dmg` |
| Ubuntu 24.04 ou plus récent, Debian 13 ou plus récent, processeur Intel ou AMD | `saga-genealogy_…_amd64.deb` |
| Windows 10 ou 11, processeur Intel ou AMD | `Saga-…-setup.exe` |
| Mac avec un processeur Intel | Pas encore de version |

Pour connaître le processeur de votre Mac : menu Pomme, puis **À propos de ce Mac**.

## Sur Mac

1. Ouvrez le fichier `.dmg` téléchargé, et glissez **Saga** dans le dossier **Applications**.
2. Ouvrez Saga. macOS refuse et affiche un avertissement : fermez-le. C'est normal, car Saga est gratuit et n'est pas signé avec un certificat payant d'Apple.
3. Ouvrez **Réglages Système**, puis **Confidentialité et sécurité**.
4. En bas de la page, à côté du message qui parle de Saga, cliquez sur **Ouvrir quand même**, puis confirmez.

Cette autorisation se donne une fois pour chaque version.

## Sur Windows

1. Ouvrez le fichier `Saga-…-setup.exe` téléchargé.
2. Windows affiche une fenêtre bleue, « Windows a protégé votre ordinateur ». C'est normal, car Saga est gratuit et n'est pas signé avec un certificat payant. Cliquez sur **Informations complémentaires**, puis sur **Exécuter quand même**.
3. Suivez l'installateur. **Partage entre ordinateurs** permet aux autres ordinateurs de votre réseau de rejoindre un arbre que vous partagez depuis celui-ci ([Travailler à plusieurs](a-plusieurs.md)) : Windows demande alors l'accord d'un administrateur. Si vous n'en avez pas besoin, décochez-le, et aucun accord n'est demandé.

Saga apparaît ensuite dans le menu Démarrer, et un double-clic sur un fichier `.saga` l'ouvre.

## Sur Ubuntu et Debian

Ouvrez un terminal dans le dossier du fichier téléchargé, et tapez :

```bash
sudo apt install ./saga-genealogy_*_amd64.deb
```

Saga apparaît ensuite dans le menu des applications.

## Mettre à jour Saga

Saga peut vous prévenir d'une nouvelle version. Au premier démarrage, il vous demande en bas de la colonne de gauche s'il peut vérifier à chaque démarrage, puis une fois par jour tant qu'il reste ouvert : tant que vous n'avez pas répondu **Oui**, il ne demande rien à personne. Il lit seulement la liste de ses versions sur GitHub ; rien de votre arbre n'est envoyé. Vous changez d'avis dans les Préférences, page **Général**.

Pour vérifier vous-même, choisissez **Rechercher les mises à jour…**, dans le menu Saga sur Mac ou dans le menu **•••** au pied de la colonne de gauche :

1. Saga montre ce que la nouvelle version change. Cliquez sur **Télécharger pour Mac**, **Télécharger pour Windows** ou **Télécharger pour Linux** : le fichier arrive dans votre navigateur.
2. Suivez les étapes affichées. Saga n'installe rien lui-même.

La recherche existe à partir de la version 0.3.0. Avec une version plus ancienne, ou si vous préférez faire sans : les [Nouveautés](../../../CHANGELOG.fr.md) disent ce que chaque version change ; fermez Saga, téléchargez la nouvelle version et installez-la comme la première fois, par-dessus l'ancienne : sur Mac, choisissez **Remplacer**. Vos arbres et vos réglages sont gardés.

Si vous [travaillez à plusieurs](a-plusieurs.md) sur un arbre, mettez à jour tous les ordinateurs : il leur faut la même version.

## Découvrir Saga sans risque

Sur l'écran d'accueil, **Ouvrir l'arbre de démonstration** ouvre une famille fictive de 2 157 personnes. Vous pouvez tout y essayer : vos changements restent dans une copie.

## Mettre à jour et désinstaller

- **Mettre à jour** : installez la nouvelle version par-dessus l'ancienne. Vos arbres sont des fichiers à part, l'installation n'y touche pas.
- **Désinstaller** : sur Mac, mettez Saga à la corbeille ; sur Windows, ouvrez **Paramètres**, **Applications**, puis désinstallez Saga ; sur Ubuntu et Debian, tapez `sudo apt remove saga-genealogy`. Vos arbres restent sur l'ordinateur.

Ensuite : [Premiers pas](premiers-pas.md).
