# Assistant IA (Préférences)

État : validée le 2027-01-01

## Besoin

Relier un assistant à son arbre demande aujourd'hui de lire le guide, puis de taper une ligne en y remplaçant l'emplacement de l'arbre à la main. Rien dans Saga ne dit que c'est possible. Les Préférences doivent l'expliquer pour les assistants courants.

## Comportement attendu

Les Préférences ont une page **Assistant IA**, entre **Archives départementales** et **Avancé**. Elle explique et donne le texte à copier, avec l'emplacement de Saga et celui de l'arbre ouvert déjà écrits. Elle ne modifie aucun autre programme.

- **Votre assistant** : Claude Code (choisi au départ), Application Claude, Antigravity, OpenAI (Codex) ou LM Studio.
- **Ce qu'il peut faire** : « Lire et proposer des changements » (choisi au départ, comme dans le guide) ou « Lire seulement ». Le texte à copier change avec ce choix : `--write` y est ou non.
- **Ce qui est envoyé** : à qui va ce que l'assistant lit (Anthropic, Google, OpenAI, ou personne avec LM Studio, dont le modèle fonctionne sur l'ordinateur), et ce qui reste caché.
- **À faire une fois** : les étapes numérotées. **Copier** met le texte dans le presse-papiers et devient **Copié**.
- **Ouvrir le guide** ouvre la page du guide dans la langue de Saga.

| Assistant | Ce qu'on copie | Où |
|---|---|---|
| Claude Code | `claude mcp add --scope user saga -- …` | le Terminal ; sert aussi à l'onglet Code de l'application Claude |
| Application Claude | un texte JSON | `claude_desktop_config.json`, ouvert par Settings › Developer › Edit Config, puis redémarrer Claude |
| Antigravity | le même texte JSON | `~/.gemini/config/mcp_config.json`, donné par Copy Config File Path |
| OpenAI (Codex) | `codex mcp add saga -- …` | le Terminal ; l'application ChatGPT pour ordinateur partage ce réglage |
| LM Studio | le même texte JSON | Program › Install › Edit mcp.json |

L'accord avant d'enregistrer est demandé par l'assistant. Codex le demande pour un outil annoncé comme destructeur, ce qu'est `save_changes` ; LM Studio le demande avant chaque outil. Dans les deux, la personne peut le donner une fois pour toutes : la page dit de ne jamais le laisser enregistrer sans demander, et le guide nomme `save_changes`. Antigravity demande avant chaque outil, sauf si la personne change ce réglage. Pour l'application Claude, c'est à vérifier à l'usage.

Sources, lues le 2027-01-01 : [Claude Code](https://code.claude.com/docs/en/mcp), [son application](https://code.claude.com/docs/en/desktop), [l'application Claude](https://modelcontextprotocol.io/docs/develop/connect-local-servers), [Antigravity](https://antigravity.google/docs/mcp), [Codex](https://developers.openai.com/codex/mcp) et [son code](https://github.com/openai/codex/blob/main/codex-rs/core/src/mcp_tool_call.rs), [LM Studio](https://lmstudio.ai/docs/app/mcp).

Maquette : https://claude.ai/artifact/TiCoAkbBbFZBKKnWomYVDK

## Cas limites

- Aucun arbre ouvert : la page le dit et ne montre rien à copier.
- Un emplacement avec des espaces, une apostrophe, des accents ou, sur Windows, des barres obliques inverses : le texte copié reste juste, dans le Terminal, dans PowerShell et en JSON.
- Le programme `saga` n'est pas à côté de l'application, ou macOS lance Saga depuis un dossier provisoire parce qu'il n'est pas installé : la page le dit au lieu de donner une ligne fausse.
- Un arbre qu'un autre ordinateur partage : la page dit de relier l'assistant là-bas, et ne montre rien à copier.
- Un autre arbre est ouvert ensuite : l'assistant garde l'ancien. La page suit l'arbre ouvert, même si elle était déjà affichée.
- L'assistant est déjà relié, à un autre arbre ou avec d'autres droits : Claude Code refuse d'ajouter deux fois `saga` et garde l'ancien réglage. La page donne la commande qui le retire, ou dit de remplacer la partie `"saga"` du fichier.

## Critères de réussite

- [x] Étant donné un arbre ouvert, quand on ouvre la page, alors la ligne de Claude Code contient l'emplacement de Saga et celui de l'arbre.
- [x] Étant donné « Lire seulement », quand on copie, alors le texte n'a pas `--write`, pour chaque assistant.
- [x] Étant donné un arbre nommé `L'arbre d'été.saga` dans un dossier avec une espace, quand on copie, alors le terminal et JSON relisent exactement cet emplacement.
- [x] Étant donné Application Claude, Antigravity ou LM Studio, quand on copie, alors le texte est du JSON valide dont `mcpServers.saga` lance Saga.
- [x] Étant donné aucun arbre ouvert, quand on ouvre la page, alors rien n'est à copier et la page dit d'ouvrir un arbre.
- [x] Étant donné la page en français ou en anglais, quand on clique sur **Ouvrir le guide**, alors la page du guide dans cette langue s'ouvre.
- [x] Les écrans sont conformes à la maquette : les cinq assistants, et aucun arbre ouvert (à vérifier à l'œil).

## Hors sujet

Saga n'écrit pas dans les réglages des autres programmes. Montrer les personnes vivantes ou privées reste dans le guide, avec ses précautions.

Ollama n'est pas proposé : il fait tourner un modèle, mais ne se relie pas lui-même à un arbre (décision de l'utilisateur, 2027-01-01). LM Studio prend sa place. Mistral non plus : sa documentation ne montre que des connexions par Internet.

## Choix techniques

Un panneau et une page de plus dans `crates/saga-app/src/preferences/`. Les textes à copier sont faits par des fonctions sans écran, testées à part. Aucun effet sur l'arbre ni sur les fichiers. Le guide (`assistant-ia.md`, `ai-assistant.md`) et les nouveautés changent en même temps.

## Questions ouvertes

Aucune. Saga explique seulement : un bouton qui fait le réglage à la place de la personne pourra venir ensuite.

## Évolutions

- 2027-01-01 : première version, à la demande de l'utilisateur.
