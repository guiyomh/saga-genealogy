# Travailler avec un assistant IA

[Guide](README.md) · [English](../en/ai-assistant.md)

Vous pouvez demander à un assistant comme Claude de chercher dans votre arbre, de lire l'image d'un acte et de préparer des corrections. Rien n'est enregistré sans votre accord.

C'est facultatif : sans cette installation, Saga n'envoie rien à un assistant.

> Depuis la version 0.2.0.

## Ce que l'assistant peut faire

- **Chercher** : les personnes, les familles, les évènements, les actes et les médias. Par exemple, les actes qui n'ont pas de numéro.
- **Lire l'image d'un acte** gardée dans votre arbre, et vous dire ce qu'il y trouve.
- **Lire votre liste [À faire](actes-et-medias.md#suivre-les-actes-à-trouver)** : les actes à trouver ou à compléter, vos tâches et le score, pour tout l'arbre, une branche, une génération ou une personne.
- **Tenir cette liste** : ajouter une tâche, la cocher **Fait**, noter où vous avez cherché un acte ou qu'il est **Introuvable**.
- **Ajouter et corriger** : des personnes, des familles, des évènements, des sources, des citations, des médias, des transcriptions et leurs traductions.
- **Ajouter une note** à une personne ou à un évènement, **et un autre nom** à une personne : un alias, un nom marital, avec l'acte où il est écrit. Il ne corrige ni les notes ni les autres noms déjà là. La note d'un évènement se lit dans la liste des évènements, pas sur la fiche de la personne. Cela arrive avec la prochaine version.
- **Dire si une source est l'acte ou n'en est qu'une mention.** Un acte de mariage donne aussi la naissance des époux : l'assistant le rattache à ces naissances sans les dire trouvées, et leurs actes restent dans **À faire**. Cela arrive avec la prochaine version.
- **Encadrer un acte** sur son image, pour montrer où il se trouve parmi les autres. Il peut aussi corriger un cadre, mais pas le retirer. Cela arrive avec la prochaine version.
- **Vérifier une personne**, c'est-à-dire comparer sa fiche aux images des actes, et **proposer le prochain acte à chercher**. Cela arrive avec la prochaine version : voir [Savoir ce qui est prouvé](#savoir-ce-qui-est-prouvé).

Il ne peut ni supprimer, ni fusionner, ni remplacer un parent, ni créer un lieu. Cela se fait dans Saga.

## Ce que vous lui montrez

Votre arbre reste sur votre ordinateur, mais **ce que l'assistant lit pour vous répondre, images comprises, est envoyé à l'entreprise qui le fait fonctionner** : Anthropic pour Claude, Google pour Antigravity, OpenAI pour Codex. Lisez leurs conditions avant de commencer. Avec LM Studio, le modèle fonctionne sur votre ordinateur, et ce qu'il lit de votre arbre n'est envoyé à aucune entreprise.

Les personnes vivantes et les fiches privées lui sont cachées. Dans la liste **À faire**, il apprend seulement combien de lignes les concernent ; le score est celui de votre écran. Attention : le nom d'une personne vivante écrit dans un texte, comme la note d'un ancêtre ou le titre d'une image, ou visible sur une image, ne l'est pas.

## Ce qu'il vous faut

Un de ces assistants, installé sur votre ordinateur :

- **Claude Code**, avec lequel cette fonction a été essayée. Suivez sa [page d'installation](https://code.claude.com/docs/en/setup) (en anglais). Il faut un compte chez Anthropic qui y donne accès : l'abonnement gratuit de Claude ne suffit pas.
- **L'application Claude** pour ordinateur.
- **Antigravity**, de Google.
- **Codex**, d'OpenAI. L'application ChatGPT pour ordinateur partage son réglage.
- **LM Studio**, qui fait fonctionner un modèle sur votre ordinateur. Il faut une machine puissante, et un petit modèle se trompe plus souvent.

Claude, ChatGPT et Gemini ne peuvent pas ouvrir un arbre posé sur votre ordinateur quand vous les utilisez sur un téléphone ou dans un navigateur.

## Relier l'assistant à votre arbre

À faire une seule fois.

1. Ouvrez votre arbre dans Saga, puis **Préférences** et **Assistant IA**.
2. Choisissez votre assistant, et ce qu'il peut faire : **Lire seulement** ou **Lire et proposer des changements**.
3. Suivez les étapes de la page. **Copier** prend le texte, où l'emplacement de Saga et celui de votre arbre sont déjà écrits.

Saga ne change rien dans les autres programmes : c'est vous qui collez le texte.

> La page **Assistant IA** arrive avec la prochaine version. Avec une version plus ancienne, suivez « À la main » ci-dessous.

Les étapes des autres assistants que Claude Code viennent de leur documentation. Nous ne les avons pas encore essayées : [dites-nous](https://github.com/guiyomh/saga-genealogy/issues) si l'une ne marche pas.

### À la main, avec Claude Code

Ouvrez Saga au moins une fois avant.

1. Ouvrez le Terminal, ou PowerShell sur Windows.
2. Copiez la ligne qui correspond à votre ordinateur, en remplaçant `chemin/de/mon arbre.saga` par l'emplacement de votre arbre. Gardez les guillemets.
3. Appuyez sur Entrée.

**Sur Mac**, avec Saga dans le dossier Applications :

```bash
claude mcp add --scope user saga -- /Applications/Saga.app/Contents/MacOS/saga mcp --write "chemin/de/mon arbre.saga"
```

**Sur Ubuntu et Debian** :

```bash
claude mcp add --scope user saga -- saga mcp --write "chemin/de/mon arbre.saga"
```

**Sur Windows** :

```powershell
claude mcp add --scope user saga '--' "$env:LOCALAPPDATA\Programs\Saga\saga.exe" mcp --write "chemin\de\mon arbre.saga"
```

Pour ne pas vous tromper d'emplacement sur Mac, tapez la ligne jusqu'à `--write` suivi d'une espace, puis glissez le fichier de l'arbre dans la fenêtre du Terminal : son chemin s'écrit tout seul, sans guillemets à ajouter.

**Pour que l'assistant lise sans rien pouvoir changer**, enlevez `--write` de la ligne, ou choisissez **Lire seulement** dans les Préférences.

Pour vérifier, tapez `claude`, puis `/mcp` : **saga** doit être dans la liste.

## Poser vos questions

Tapez `claude` dans le Terminal, puis écrivez comme à une personne :

- « Dans Saga, quels sont les actes de naissance sans numéro ? »
- « Lis l'image de l'acte de naissance de Jeanne Moreau et propose son numéro. »
- « Ajoute la profession que donne cet acte. »
- « Que reste-t-il à faire dans la branche Moreau ? »
- « Quels actes me manquent pour mes arrière-grands-parents ? »
- « Ajoute une tâche à Henri Moreau : demander son livret militaire. »
- « J'ai cherché son décès à Laon de 1900 à 1910, sans rien trouver : note-le. »
- « Encadre cet acte sur son image. »
- « Rattache cet acte de mariage à tous les évènements qu'il mentionne. »
- « Cette source n'est pas l'acte de naissance, elle la mentionne seulement : corrige-le. »
- « Cet acte l'appelle Lisette : ajoute ce nom à ses autres noms. »
- « Ajoute une note à son décès : l'acte dit qu'elle est morte à l'hospice. »
- « Ajoute à la citation du recensement de 1872 le lien de l'acte : » suivi de l'adresse de la page des archives.
- « Quels enfants de cette famille n'ont pas d'acte de baptême ? »
- « Vérifie la fiche d'Henri Moreau : qu'est-ce qui est prouvé ? »
- « Quel acte chercher ensuite pour remonter la branche Moreau ? »

L'assistant demande aussi la permission de se servir des outils de recherche et de préparation. Vous pouvez les autoriser pour de bon, sauf `save_changes`, celui qui enregistre.

Un acte à trouver ne se coche pas **Fait** : il quitte la liste quand il a sa source. Donnez à l'assistant la source que vous avez trouvée, il prépare la citation.

> La liste **À faire** arrive avec la prochaine version.

**Vérifiez ce qu'il lit.** Un assistant se trompe parfois avec assurance, surtout sur les noms, les dates et l'écriture ancienne. Comparez avec l'image avant d'accepter. Un cadre peut aussi être mal placé : regardez-le dans Saga une fois enregistré. Vous pouvez l'annuler, ou le retracer vous-même.

## Savoir ce qui est prouvé

> Cela arrive avec la prochaine version.

Quand il vérifie une personne, lit un acte ou cherche quoi faire ensuite, l'assistant suit la méthode que Saga lui donne. Il dit pour chaque fait :

- **Prouvé** : il a lu l'acte de l'évènement sur son image, ou deux sources indépendantes sont d'accord. Il s'agit bien de cette personne, et rien ne le contredit.
- **Probable** : la source est sérieuse, mais ce n'est pas l'acte. Un autre acte le mentionne, ou il n'a vu qu'une transcription ou un relevé.
- **À vérifier** : pas de source, un arbre en ligne, une lecture douteuse, un acte qui est peut-être celui de quelqu'un d'autre.
- **Contredit** : votre arbre dit autre chose que l'acte, ou deux sources ne disent pas la même chose. Il vous donne les deux.

Une copie et l'acte dont elle vient comptent pour une seule source. Ces niveaux sont dans sa réponse : ils ne sont pas écrits dans votre arbre.

Certains assistants savent aussi chercher sur Internet. Saga leur dit de vous demander avant d'envoyer à un site un nom ou une date de votre arbre.

Vous n'avez rien à installer. Dans Claude Code, à partir de sa version 2.1.331, vous pouvez aussi taper `/saga:check-person` (vérifier une personne), `/saga:read-record` (lire un acte) ou `/saga:find-next-record` (trouver le prochain acte). Il peut vous demander votre accord avant de lire la méthode. Si ces commandes n'apparaissent pas, posez simplement votre question : l'assistant a la même méthode autrement.

Cette méthode aide l'assistant, elle ne le rend pas infaillible : une mauvaise lecture peut lui faire dire « prouvé » à tort.

## Accepter un changement

1. L'assistant prépare le changement et vous dit ce qui sera différent. Votre arbre n'a pas encore bougé.
2. L'assistant demande la permission d'enregistrer. Le texte exact de chaque changement est affiché, parfois entouré de mots en anglais. Lisez-le, puis acceptez ou refusez.
3. Si l'arbre est ouvert dans Saga, le changement y apparaît aussitôt, avec un message en bas de la fenêtre. **Annuler** le défait, comme ce que vous faites vous-même. L'arbre peut aussi être fermé.

**Si vous êtes en train de modifier la même fiche dans Saga**, rien n'est enregistré : l'assistant vous demande de l'enregistrer ou de l'annuler d'abord, pour qu'aucun des deux n'efface le travail de l'autre.

**Si l'assistant dit que Saga ne répond pas**, c'est que la fenêtre ouverte est d'une version plus ancienne : quittez Saga et rouvrez-le après la mise à jour, ou fermez l'arbre le temps d'enregistrer.

Avant le premier changement de chaque séance, Saga copie votre arbre dans un fichier daté, à côté de lui ou dans le dossier de sauvegarde de vos Préférences. **Pour revenir plus loin en arrière**, par exemple après avoir fermé Saga, ouvrez cette copie dans Saga. Ces copies s'accumulent : supprimez les anciennes quand vous n'en avez plus besoin.

**Ne laissez jamais l'assistant enregistrer sans vous demander** : c'est votre accord qui protège l'arbre. Un assistant peut proposer d'autoriser un outil pour de bon. Ne le faites jamais pour celui qui enregistre, `save_changes`, et ne réglez pas l'assistant pour tout accepter.

## Changer d'arbre ou de droits, ou arrêter

L'assistant ne voit que l'arbre que vous lui avez donné, même si vous en ouvrez un autre dans Saga. Pour en choisir un autre, ou passer de **Lire et proposer des changements** à **Lire seulement**, retirez d'abord l'ancien réglage. Sans cela, coller la nouvelle ligne peut ne rien changer :

- **Claude Code** : tapez `claude mcp remove --scope user saga`.
- **Codex** : tapez `codex mcp remove saga`.
- **Application Claude, Antigravity et LM Studio** : enlevez la partie `"saga"` du fichier où vous l'aviez collée, puis quittez complètement le programme et rouvrez-le : d'ici là, il peut garder son accès.

Fermez les conversations de Claude Code et de Codex qui étaient ouvertes : d'ici là, elles peuvent garder leur accès.

Suivez ensuite de nouveau la page **Assistant IA**, avec l'arbre voulu ouvert, ou « À la main » avec une version plus ancienne de Saga. Pour arrêter, ne le reliez pas de nouveau. Votre arbre n'est pas touché.

## Montrer aussi les personnes vivantes ou privées

Dans la ligne copiée, ajoutez `--with-living` après `mcp` pour les personnes vivantes, `--with-private` pour les fiches privées. Dans le texte d'un fichier, chacun se met entre guillemets, avec sa virgule : `"mcp", "--with-living",`. Leurs informations partent alors aussi chez l'entreprise de l'assistant : demandez leur accord aux personnes concernées.

## Avec un autre assistant

Saga suit une règle commune à plusieurs assistants, le « Model Context Protocol » (MCP). D'autres que ceux de la page **Assistant IA** peuvent donc s'en servir, s'ils savent lancer un programme de votre ordinateur. Ollama seul ne suffit pas : il fait fonctionner un modèle, et un autre programme doit le relier à votre arbre.
