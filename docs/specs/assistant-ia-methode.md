# La méthode de recherche de l'assistant IA

État : validée le 2027-01-02

## Besoin

Un assistant relié à l'arbre (`saga mcp`) sait lire et préparer des changements, mais rien ne lui dit comment raisonner en généalogiste. Il peut présenter une mention comme une preuve, compter deux fois une copie et son original, ou rattacher un homonyme. Une skill générale, [genealogy-research](https://github.com/sliday/genealogy-research), apporte cette rigueur, mais elle ne connaît pas Saga : elle tient ses propres tableaux et modifie des fichiers GEDCOM. La personne veut cette méthode dans Saga, avec les outils de Saga.

## Comportement attendu

La méthode est dans le programme `saga`. Il n'y a rien à installer, et elle change avec Saga.

### Les règles toujours actives

Le serveur les donne à la connexion, en lecture seule comme avec `--write`. L'assistant donne un niveau à chaque fait qu'il juge, avec ce qui le justifie :

| Niveau | Quand |
|---|---|
| **Prouvé** | Deux sources indépendantes au moins concordent, dont l'acte de l'événement lu sur son image ; rien ne les contredit, et il s'agit bien de cette personne. Sans cet acte, l'assistant explique pourquoi les autres sources suffisent. |
| **Probable** | Une seule source sérieuse, même l'acte lu sur son image ; ou une mention dans un autre acte, une transcription ou un relevé dont l'image n'a pas été vue. |
| **À vérifier** | Pas de source, un arbre en ligne, une lecture douteuse, une hypothèse. |
| **Contredit** | Deux sources ne disent pas la même chose. Les deux sont données ; l'assistant ne choisit pas en silence. |

- Une copie, un relevé, une mention et l'acte dont ils viennent comptent pour **une seule source**.
- Un fait probable qui a déjà son acte est dit tel quel : « probable, acte lu, pas de seconde source ». La personne ne le confond pas avec une simple mention.
- Le même nom, le même âge ou le même village ne suffisent pas à dire que deux personnes n'en font qu'une, ni à rattacher quelqu'un.
- Chaque parent se prouve à part. Un parent qu'un acte ne nomme pas n'est jamais deviné.

Le niveau est donné dans la réponse. Il n'est pas écrit dans l'arbre.

### Trois démarches

L'assistant les suit quand la demande s'y prête, sans que la personne ait à les nommer.

- **Vérifier une personne** (`check-person`) : lire la fiche, ses événements, et les images des actes de naissance, de mariage et de décès ; comparer chaque date, lieu et parent avec ce que dit l'acte. La réponse commence par les contradictions, puis donne le niveau de chaque fait, avec ses identifiants, et l'acte à chercher ensuite.
- **Lire un acte** (`read-record`) : l'image entière, puis de plus près ; le numéro et la date avant les noms, et la marge. La transcription, la traduction et l'explication restent séparées. Un mot douteux porte `[?]`, un mot illisible est dit illisible. L'assistant dit ce que l'acte prouve, et ce qu'il ne fait que mentionner.
- **Trouver le prochain acte** (`find-next-record`) : partir de la liste **À faire**, des recherches déjà notées et de ce que les actes connus laissent deviner (témoins, marges, frères et sœurs, domicile). La réponse donne un acte d'abord, où le chercher, pourquoi lui, et ce qu'il trancherait ; puis deux ou trois autres au plus.

Quand l'arbre est relié avec `--write`, chaque démarche finit par proposer, sans les enregistrer, les changements que Saga permet : corriger une date, rattacher une citation comme acte ou comme mention, encadrer l'acte, ajouter une transcription, noter une recherche, ajouter une tâche. En lecture seule, elle dit quoi changer et où dans Saga.

### Comment l'assistant les reçoit

Le même texte passe par deux portes :

- **Une skill fournie par le serveur**, pour les assistants qui savent les lire. Dans Claude Code, elles s'appellent `/saga:check-person`, `/saga:read-record` et `/saga:find-next-record`.
- **Un outil de lecture**, `research_method`, pour tous les autres. Il prend le nom de la démarche et rend son texte. Les consignes du serveur disent de l'appeler avant de commencer.

Maquette : sans changement d'écran.

## Cas limites

- Une version plus ancienne de Claude Code, ou un abonnement où ces skills sont désactivées : l'outil donne la même méthode.
- Claude Code demande parfois l'accord de la personne avant de charger une skill, et de nouveau quand une version de Saga en change le texte. Un refus n'empêche pas de se servir de l'arbre.
- Des personnes vivantes ou des fiches privées sont cachées : l'assistant dit que la fiche est peut-être incomplète, et ne conclut pas d'une absence.
- L'image d'un acte manque ou ne s'ouvre pas : le fait est au mieux probable, et la réponse dit pourquoi.
- L'acte reprend une date d'un autre acte (la naissance des époux dans un mariage) : c'est une mention de cette date, pas une seconde preuve indépendante.
- L'assistant sait aussi chercher sur Internet : il demande avant d'envoyer à un site un nom ou une date de l'arbre, et s'arrête quand un site le bloque.
- Une démarche inconnue est demandée à l'outil : refusé, avec la liste de celles qui existent.

## Critères de réussite

- [ ] Étant donné un assistant qui se connecte, en lecture seule ou avec `--write`, alors les consignes contiennent les quatre niveaux, la règle des copies et celle des homonymes, et disent d'appeler `research_method`.
- [ ] Étant donné ces consignes, alors elles tiennent en 2 048 caractères, et les 512 premiers disent déjà que rien n'est enregistré sans accord et où trouver la méthode.
- [ ] Étant donné un assistant qui annonce la version du protocole de 2026-07-28, quand il demande les skills, alors il reçoit les trois, chacune avec la taille et l'empreinte exactes de son texte.
- [ ] Étant donné une skill de la liste, quand il la lit, alors le texte commence par le nom et la description annoncés.
- [ ] Étant donné une adresse inconnue, quand il la lit, alors c'est refusé avec l'erreur prévue par le protocole.
- [ ] Étant donné un assistant d'une version plus ancienne du protocole, quand il se connecte, alors rien ne change pour lui, sauf les consignes et l'outil en plus.
- [ ] Étant donné chaque démarche, quand il appelle `research_method`, alors il reçoit le même texte que la skill ; une démarche inconnue est refusée avec la liste.
- [ ] Étant donné les textes des démarches, alors chaque outil qu'ils nomment existe dans Saga.
- [ ] Étant donné les paquets de Saga, alors la licence et l'auteur de genealogy-research y sont cités.
- [ ] Étant donné Claude Code relié à un arbre inventé où une date contredit son acte, quand on demande de vérifier la personne, alors la skill se charge, la contradiction vient en premier et rien n'est enregistré (à vérifier à l'usage, sur l'ordinateur de l'utilisateur).

## Hors sujet

- Montrer le niveau de preuve sur la fiche, ou l'écrire dans l'arbre : une demande à part, si l'usage le justifie.
- Donner à l'assistant les liens de **Chercher dans…** : il dit de s'en servir dans Saga.
- De la skill d'origine, ne sont pas repris : ses tableaux, ses rapports, ses scripts, ses guides par pays, la modification de GEDCOM et l'ADN.

## Choix techniques

Les textes sont en anglais, comme les autres consignes du serveur ; l'assistant répond dans la langue de la personne. Ils sont écrits pour Saga, à partir des idées de genealogy-research (Stas Kulesh, licence MIT), dont la notice va dans `NOTICE`, déjà livré dans les paquets.

Trois fichiers Markdown dans `crates/saga-cli/src/mcp/`, inclus dans le programme, et un module qui les sert : extension `io.modelcontextprotocol/skills` du protocole (`skills/list`, `skills/get`, `resources/read`), annoncée seulement dans `server/discover`, et l'outil `research_method`. L'arbre n'est ni lu ni changé par ce module. Le guide (`assistant-ia.md`, `ai-assistant.md`) et les nouveautés changent en même temps.

Limites vérifiées le 2027-01-02 : [Claude Code](https://code.claude.com/docs/en/mcp) lit ces skills depuis la version 2.1.331, mais pas avec `claude -p` ni pour les serveurs réglés dans l'application Claude, et coupe les consignes à 4 096 caractères (2 048 avant la version 2.1.296) ; [Codex](https://learn.chatgpt.com/docs/extend/mcp) demande que les 512 premiers suffisent. L'[extension](https://modelcontextprotocol.io/extensions/skills/overview) est publiée, mais peu d'assistants la lisent encore : d'où l'outil.

Le code part de `main` une fois fusionnées les notes et les autres noms de l'assistant, qui changent les mêmes consignes.

## Questions ouvertes

Aucune. Le 2027-01-02, l'utilisateur a choisi la règle stricte, celle de la skill d'origine : avec son seul acte, un fait reste probable.

## Évolutions

- 2027-01-02 : première version, à la demande de l'utilisateur.
