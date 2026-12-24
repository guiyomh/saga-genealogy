# Installer Saga

[Guide](README.md) · [English](../en/install.md)

> **La première version, la 0.1.0, est en préparation.** Elle paraîtra sur la [page des versions](https://github.com/guiyomh/saga-genealogy/releases). Tant que cette page est vide, il n'y a rien à télécharger ; vous pouvez seulement [construire Saga à partir de son code](../../../CONTRIBUTING.md), ce qui demande des connaissances de développement.

| Votre ordinateur | Le fichier à télécharger |
|---|---|
| Mac avec un processeur Apple (M1 ou plus récent), macOS 11 ou plus récent | `Saga-0.1.0.dmg` |
| Ubuntu 24.04 ou plus récent, Debian 13 ou plus récent, processeur Intel ou AMD | `saga-genealogy_0.1.0_amd64.deb` |
| Mac avec un processeur Intel, Windows | Pas encore de version |

Pour connaître le processeur de votre Mac : menu Pomme, puis **À propos de ce Mac**.

## Sur Mac

1. Ouvrez le fichier `.dmg` téléchargé, et glissez **Saga** dans le dossier **Applications**.
2. Ouvrez Saga. macOS refuse et affiche un avertissement : fermez-le. C'est normal, car Saga est gratuit et n'est pas signé avec un certificat payant d'Apple.
3. Ouvrez **Réglages Système**, puis **Confidentialité et sécurité**.
4. En bas de la page, à côté du message qui parle de Saga, cliquez sur **Ouvrir quand même**, puis confirmez.

Cette autorisation se donne une seule fois.

## Sur Ubuntu et Debian

Ouvrez un terminal dans le dossier du fichier téléchargé, et tapez :

```bash
sudo apt install ./saga-genealogy_0.1.0_amd64.deb
```

Saga apparaît ensuite dans le menu des applications.

## Découvrir Saga sans risque

Sur l'écran d'accueil, **Ouvrir l'arbre de démonstration** ouvre une famille fictive de 2 157 personnes. Vous pouvez tout y essayer : vos changements restent dans une copie.

## Mettre à jour et désinstaller

- **Mettre à jour** : installez la nouvelle version par-dessus l'ancienne. Vos arbres sont des fichiers à part, l'installation n'y touche pas.
- **Désinstaller** : sur Mac, mettez Saga à la corbeille ; sur Ubuntu et Debian, tapez `sudo apt remove saga-genealogy`. Vos arbres restent sur l'ordinateur.

Ensuite : [Premiers pas](premiers-pas.md).
