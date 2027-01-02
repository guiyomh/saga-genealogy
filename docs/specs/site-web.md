# Site web de Saga

État : à valider

## Besoin

Présenter Saga à des généalogistes qui ne connaissent pas GitHub, et leur faire télécharger le bon fichier. Aujourd'hui, ils arrivent sur le README, puis sur la page des versions, au milieu du code. Le site est statique, construit avec Hugo à partir de Markdown, et hébergé gratuitement par GitHub Pages.

## Comportement attendu

- **Accueil** : la promesse, le bouton de téléchargement du système du visiteur, et la roue des ancêtres de la famille inventée du guide, dont on suit une lignée en touchant un nom. Puis l'import, la fiche, **À faire**, les doublons, **Media**, les livres, le travail à plusieurs, la propriété des données, les trois téléchargements et « Bon à savoir ».
- **Guide** : les pages de `docs/guide/`, reprises telles quelles, avec un sommaire à gauche.
- **Nouveautés** : `CHANGELOG.fr.md` et `CHANGELOG.md`.
- Le tout en français et en anglais ; le lien en haut à droite passe d'une langue à l'autre sur la même page.
- Le site décrit la dernière version publiée, jamais ce qui est seulement dans `main`.
- Aucun cookie, aucune mesure d'audience, aucune police ni image demandée à un autre site.

Maquette : <https://claude.ai/artifact/GHDU4rwjG9k6UiBsAQ6XvD>

## Cas limites

- Téléphone, ou système inconnu : le bouton mène à la partie « Télécharger », sans choisir à la place du visiteur.
- Mac à processeur Intel : le navigateur ne le distingue pas ; la carte Mac dit quel processeur il faut.
- Sans JavaScript : tout se lit, la roue est fixe et les trois téléchargements sont là.
- Animations réduites dans le système : la roue ne s'ouvre pas en mouvement.
- Modèle de lecture de l'écriture ancienne : présenté comme facultatif, avec la limite de sa licence, et jamais mis en avant.

## Critères de réussite

- [ ] Étant donné le dépôt, quand Hugo construit le site, alors aucun lien interne ni aucune image ne manque, dans les deux langues.
- [ ] Étant donné une version publiée, quand le site est construit, alors le numéro et les liens de téléchargement sont ceux de cette version.
- [ ] Étant donné le site construit, alors aucune page ne charge de script, de police ou d'image d'un autre site.
- [ ] Les pages sont conformes à la maquette, à vérifier à l'œil : accueil sur ordinateur et sur téléphone, une page du guide, les nouveautés.

## Hors sujet

Nom de domaine, don, blog, statistiques de visite.

## Choix techniques

- Hugo, dans `site/`, avec des modèles propres à Saga et sans thème extérieur. Le guide n'est pas copié : Hugo lit `docs/guide/`, et une règle de rendu transforme les liens vers les fichiers `.md` en liens du site.
- Une tâche GitHub Actions construit et publie, à la publication d'une version ou à la main. Le guide et les nouveautés viennent de l'étiquette de la dernière version, la présentation vient de `main`.
- Les captures de l'accueil sont refaites avec la dernière version publiée et la famille inventée.
- Aucun effet sur les arbres ni sur l'application.

## Questions ouvertes

- Adresse : `guiyomh.github.io/saga-genealogy`, recommandée pour commencer ; un nom de domaine peut s'ajouter plus tard.
- Mise en ligne : activer Pages dans les réglages du dépôt, une fois la demande de fusion acceptée.

## Évolutions

- 2027-01-02 : première version.
