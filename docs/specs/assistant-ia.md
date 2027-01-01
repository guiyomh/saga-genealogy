# Assistant IA (Préférences)

État : à valider

## Besoin

Relier un assistant à son arbre demande aujourd'hui de lire le guide, puis de taper une ligne en y remplaçant l'emplacement de l'arbre à la main. Rien dans Saga ne dit que c'est possible. Les Préférences doivent l'expliquer pour Claude, Antigravity et Ollama.

## Comportement attendu

Les Préférences ont une page **Assistant IA**, entre **Archives départementales** et **Avancé**. Elle explique et donne le texte à copier, avec l'emplacement de Saga et celui de l'arbre ouvert déjà écrits. Elle ne modifie aucun autre programme.

- **Votre assistant** : Claude Code (choisi au départ), Application Claude, Antigravity ou Ollama.
- **Ce qu'il peut faire** : « Lire et proposer des changements » (choisi au départ, comme dans le guide) ou « Lire seulement ». Le texte à copier change avec ce choix : `--write` y est ou non.
- **Ce qui est envoyé** : à qui va ce que l'assistant lit (Anthropic, Google, personne avec un modèle d'Ollama installé sur l'ordinateur, Ollama avec un modèle « cloud »), et ce qui reste caché.
- **À faire une fois** : les étapes numérotées. **Copier** met le texte dans le presse-papiers et devient **Copié**.
- **Ouvrir le guide** ouvre la page du guide dans la langue de Saga.

| Assistant | Ce qu'on copie | Où |
|---|---|---|
| Claude Code | `claude mcp add --scope user saga -- …` | le Terminal ; sert aussi à l'onglet Code de l'application Claude |
| Application Claude | un texte JSON | `claude_desktop_config.json`, ouvert par Settings › Developer › Edit Config, puis redémarrer Claude |
| Antigravity | le même texte JSON | `~/.gemini/config/mcp_config.json`, donné par Copy Config File Path |
| Ollama | la ligne de Claude Code, puis `ollama launch claude` | le Terminal |

La documentation d'Ollama ne mentionne pas MCP : il fait tourner un modèle, et un autre programme se relie à l'arbre. Saga propose Claude Code, qu'Ollama sait lancer avec un de ses modèles.

Sources, lues le 2027-01-01 : [Claude Code](https://code.claude.com/docs/en/mcp), [son application](https://code.claude.com/docs/en/desktop), [l'application Claude](https://modelcontextprotocol.io/docs/develop/connect-local-servers), [Antigravity](https://antigravity.google/docs/mcp), [Ollama](https://docs.ollama.com/integrations/claude-code).

Maquette : https://claude.ai/artifact/TiCoAkbBbFZBKKnWomYVDK

## Cas limites

- Aucun arbre ouvert : la page le dit et ne montre rien à copier.
- Un emplacement avec des espaces, une apostrophe, des accents ou, sur Windows, des barres obliques inverses : le texte copié reste juste, dans le Terminal, dans PowerShell et en JSON.
- Le programme `saga` n'est pas à côté de l'application : la page le dit au lieu de donner une ligne fausse.
- Un arbre qu'un autre ordinateur partage : comme sans arbre, puisque le fichier est ailleurs.
- Un autre arbre est ouvert ensuite : l'assistant garde l'ancien. La page donne l'arbre ouvert ; le guide dit comment remplacer le premier.

## Critères de réussite

- [ ] Étant donné un arbre ouvert, quand on ouvre la page, alors la ligne de Claude Code contient l'emplacement de Saga et celui de l'arbre.
- [ ] Étant donné « Lire seulement », quand on copie, alors le texte n'a pas `--write`, pour chaque assistant.
- [ ] Étant donné un arbre nommé `L'arbre d'été.saga` dans un dossier avec une espace, quand on copie, alors le terminal et JSON relisent exactement cet emplacement.
- [ ] Étant donné Application Claude ou Antigravity, quand on copie, alors le texte est du JSON valide dont `mcpServers.saga` lance Saga.
- [ ] Étant donné aucun arbre ouvert, quand on ouvre la page, alors rien n'est à copier et la page dit d'ouvrir un arbre.
- [ ] Étant donné la page en français ou en anglais, quand on clique sur **Ouvrir le guide**, alors la page du guide dans cette langue s'ouvre.
- [ ] Les écrans sont conformes à la maquette : les quatre assistants, et aucun arbre ouvert (à vérifier à l'œil).

## Hors sujet

Saga n'écrit pas dans les réglages des autres programmes. Montrer les personnes vivantes ou privées reste dans le guide, avec ses précautions.

## Choix techniques

Un panneau et une page de plus dans `crates/saga-app/src/preferences/`. Les textes à copier sont faits par des fonctions sans écran, testées à part. Aucun effet sur l'arbre ni sur les fichiers. Le guide (`assistant-ia.md`, `ai-assistant.md`) et les nouveautés changent en même temps.

## Questions ouvertes

- Saga explique-t-il seulement, ou ajoute-t-il un bouton qui fait le réglage à la place de la personne ? Recommandation : expliquer d'abord, comme demandé.

## Évolutions

- 2027-01-01 : première version, à la demande de l'utilisateur.
