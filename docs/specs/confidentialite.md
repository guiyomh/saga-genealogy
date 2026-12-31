# Personnes vivantes et données privées

État : à valider

## Besoin

Quand on demande d'exclure les personnes vivantes ou les données privées, rien d'elles ne doit sortir de l'arbre, et les ancêtres décédés doivent tous y rester. Une erreur ici ne se voit pas : le fichier est déjà envoyé. Le comportement doit donc être écrit en exemples lisibles, « telle donnée en entrée, tel résultat en sortie », que les tests exécutent.

Aujourd'hui, l'exclusion des données privées est bien vérifiée. Le jugement « vivante ou décédée », lui, n'est vérifié que par comparaison avec Gramps. Il montre des personnes vivantes dans de rares cas, et cache des ancêtres décédés dans des cas courants.

## Comportement attendu

### Qui est présumé vivant

Une seule règle sert partout où Saga pose la question pour aujourd'hui : l'export, l'assistant IA, les rapports, l'écran Arbre et la recherche sur les sites.

1. **Un décès enregistré suffit.** Avec ou sans date, même imprécise, la personne est décédée. Une inhumation, une crémation, une cause de décès ou une succession comptent comme un décès.
2. **Sans décès, une naissance connue décide.** La personne est présumée vivante jusqu'à ses 110 ans. Une date imprécise compte à sa date la plus tardive : « vers » et « estimée » ajoutent 10 ans, « après » ajoute 50 ans, « entre » prend la seconde date, et une année seule va jusqu'au 31 décembre. Un baptême remplace une naissance absente.
3. **Sans naissance, Saga cherche la naissance la plus tardive possible.** Chaque indice donne une limite, la plus ancienne est retenue, et la personne est présumée vivante jusqu'à 110 ans après elle :

   | Indice | Née au plus tard |
   |---|---|
   | Un événement daté de la personne | à cette date |
   | Son mariage, ou la naissance ou le décès de son enfant | 13 ans avant |
   | La naissance ou le décès d'un petit-enfant, et ainsi de suite | 13 ans de plus par génération |
   | La naissance d'un frère, d'une sœur ou du conjoint | 20 ans après |
   | Le décès de sa mère, de son père | la même année, l'année suivante |
   | La naissance de son père ou de sa mère | 60 ans après |
   | La naissance d'un grand-parent, d'un arrière-grand-parent | 100 ans, 140 ans après (40 ans de plus par génération) |

4. **Une supposition ne contredit pas un fait.** Un indice de la famille est ignoré s'il fait mourir la personne avant un de ses propres événements.
5. **Dans le doute, la personne est présumée vivante.**

Les exemples sont dans [exemples/personne-vivante.toml](exemples/personne-vivante.toml).

### Ce qui sort d'un export

- **« Ne pas inclure les individus vivants »** retire la personne, les liens vers elle et ce qui ne menait qu'à elle. D'un couple dont un membre est vivant, il ne reste que les liens avec les personnes montrées : ni événement, ni note, ni image, ni attribut, ni source.
- **« Ne pas inclure les données privées »** retire chaque fiche privée, chaque partie privée d'une fiche publique et les liens vers elles.
- Le reste de l'arbre sort entier.

Maquette : sans changement d'écran.

## Cas limites

- Le nom d'une personne vivante écrit dans la note d'un ancêtre, ou visible sur une image, n'est pas reconnu. Le guide le dit déjà.
- L'âge de 110 ans reste celui de la préférence existante (`behavior.max-age-prob-alive`).
- Le filtre « probablement en vie » à une autre date qu'aujourd'hui garde son calcul actuel.

## Critères de réussite

- [ ] Étant donné une personne de `personne-vivante.toml`, quand Saga la juge à la date du fichier, alors la réponse est celle attendue.
- [ ] Étant donné un arbre inventé au hasard, quand on exporte sans les vivants ou sans les données privées, alors aucun texte caché n'est dans le fichier, aucun lien ne mène à une fiche absente et aucune fiche publique ne manque, en GEDCOM comme en `.gramps`.
- [ ] Étant donné une personne quelconque, quand on lui ajoute un décès, alors elle est décédée ; quand le temps passe, alors une personne décédée ne redevient jamais vivante.
- [ ] Étant donné un couple dont un membre est vivant, quand on exporte sans les vivants, alors la note, l'image, l'attribut et la source de leur union ne sont pas dans le fichier.
- [ ] Étant donné chacune des règles ci-dessus, quand on la casse exprès dans le code, alors un test échoue.

Les tests fixent la date du jour, la langue et le hasard, et n'utilisent pas le réseau. Un cas trouvé au hasard devient un exemple permanent.

## Hors sujet

Les autres sujets du chantier (enregistrer et rouvrir, annuler et rétablir, fusions, fichiers abîmés), qui suivront si cet essai convient. Les cases de l'export, qui restent décochées au départ. Les livres, qui contiennent tout l'arbre.

## Choix techniques

- `saga_calc::alive` : la réponse pour aujourd'hui suit la règle ci-dessus ; `saga_calc::proxy::living` vide l'union d'un couple dont un membre est vivant. Rien ne change dans les données de l'arbre ni dans les formats de fichier.
- Un test de `saga-calc` lit `docs/specs/exemples/personne-vivante.toml`. Les arbres au hasard passent par `proptest`. `proptest` et `toml` ne servent qu'aux tests.
- Les comparaisons avec Gramps qui portent sur ces réponses changent de résultat attendu, ou cèdent la place aux exemples.

## Questions ouvertes

1. « Vers 1880 » : à combien d'années près ? Aujourd'hui 50. Recommandé : 10.
2. Sans autre date que celle d'un ancêtre, combien d'années par génération ? Aujourd'hui 20 à partir du grand-parent. Recommandé : 60 pour un parent, puis 40 de plus par génération, pour ne pas montrer une personne vivante.
3. L'union d'un couple dont un membre est vivant : ne garder que les liens ? Aujourd'hui la note et les images restent. Recommandé : oui.

## Évolutions

- 2026-12-31 : première version. La règle vient désormais de Saga et de ses exemples, plus de Gramps.
