# Nouveautés de Saga

[English](CHANGELOG.md) · **Français**

Ce qui change pour vous d'une version à l'autre, la plus récente en premier. Les fichiers à télécharger sont sur la [page des versions](https://github.com/guiyomh/saga-genealogy/releases).

## 0.5.0 (janvier 2027)

- **Saga écrit et lit GEDCOM 7.0.** Dans **Import et export**, choisissez **GEDCOM**, puis la version : la 5.5.1, que presque tous les logiciels lisent, ou la 7.0, plus complète mais encore peu lue. En ligne de commande, `saga export` a l'option `--gedcom-version`. À l'import, Saga reconnaît la version tout seul : d'un fichier 7.0, il perdait les notes partagées et disait « version non prise en charge ». Ce qu'il ne sait pas ranger est gardé dans une note, et le compte rendu le dit.
- **Un fichier GEDCOM en dit plus, et suit la norme de plus près.** Les transcriptions de vos actes y sont écrites comme textes de leurs sources. Les attributs des évènements, des sources et des images, le type d'union et les cadres sur les images, qui se perdaient, y sont aussi, et Saga les relit : une transcription revient comme telle, et non en simple note. La case **Ce n'est pas l'acte** revient aussi. Un autre logiciel peut ignorer ce que la norme ne prévoit pas.
- **La recherche aux archives de la Seine-Maritime s'ouvre déjà remplie**, avec la commune, le type de registre, le type d'acte et les années. Saga choisit entre registre paroissial et état civil d'après l'année de l'événement.
- **Un évènement dans un lieu-dit sans coordonnées est sur la carte de la fiche**, à l'emplacement de la commune qui contient le lieu-dit. Passez la souris sur la commune pour voir quels lieux-dits elle représente. Un lieu dont on ne connaît que le département reste hors de la carte.
- **L'assistant IA connaît votre liste À faire.** Demandez-lui ce qu'il reste à trouver dans une branche, une génération ou pour une personne. Il peut aussi ajouter une tâche, la cocher **Fait** et noter où vous avez cherché un acte, toujours avec votre accord.
- **L'assistant IA distingue l'acte d'une simple mention.** Quand il rattache un acte de mariage à la naissance des époux ou au décès d'un parent, il dit que ce n'est pas leur acte, et ceux-ci restent dans **À faire**. Il peut aussi le corriger après coup, toujours avec votre accord.
- **L'assistant IA travaille comme un généalogiste.** Demandez-lui de vérifier une personne, de lire un acte ou de dire quoi chercher ensuite : il compare l'arbre aux images des actes, commence par ce qui se contredit, et dit pour chaque fait s'il est prouvé, probable, à vérifier ou contredit, et pourquoi. Une copie et son original comptent pour une seule source, et un même nom ne suffit jamais à rattacher deux personnes. Rien à installer : la méthode est dans Saga, et Claude Code la propose aussi comme skills.
- **L'assistant IA peut écrire une note et ajouter un autre nom.** Demandez-lui d'ajouter une note à une personne ou à un évènement, ou un alias ou un nom marital trouvé dans un acte, qui reste cité à côté du nom. Il ajoute sans corriger ce que vous avez écrit, toujours avec votre accord.
- **Ce n'est pas l'acte ne vaut plus que pour un évènement.** La case valait pour tous les décès d'une citation : un acte de décès qui mentionne un autre décès était faux pour l'un ou pour l'autre. La fenêtre de la citation a maintenant une case par personne quand il y en a plusieurs. Ce que vous aviez coché reste. Une image ajoutée à un évènement ne va plus non plus sur une source qui n'en est qu'une mention.
- **Ce qui est privé le reste dans un fichier GEDCOM.** Un export indique maintenant ce que vous avez marqué privé, et un import lit cette marque, même écrite par un autre logiciel : une personne confidentielle arrivait publique. Ce que Saga n'a pas compris d'un évènement privé va dans une note privée. Pour ne pas mettre du tout les fiches privées dans le fichier, cochez toujours **Ne pas inclure les données privées**.
- **Un import ne perd plus personne quand un fichier donne deux fois le même numéro.** De deux personnes au même numéro, Saga ne gardait que la dernière. Il garde les deux, et le compte rendu dit laquelle a reçu un nouveau numéro.
- **Une personne dont la naissance a un jour mais pas d'année n'est plus prise pour décédée.** Saga lisait « 12 mars » sans année comme l'an 0 : cette personne, peut-être vivante, restait dans un export sans les vivants. Saga regarde maintenant le baptême, puis la famille. Si vous avez partagé un tel export, cherchez-y les personnes dont la date de naissance n'a pas d'année.
- **Enregistrer la fiche d'une famille, ou fusionner deux familles ou deux personnes, ne change plus les parents principaux d'un enfant.** Pour un enfant qui a plusieurs familles de parents, adoptifs par exemple, la famille que vous veniez de modifier passait à la fin de la liste, et l'arbre et les numéros Sosa suivaient l'autre. Saga ne peut pas retrouver les enfants déjà changés ainsi : si une branche vous paraît fausse, vérifiez les parents sur la fiche de l'enfant.
- **« 1er mars 1850 », « le 12 mars 1850 », « 12 janv. 1850 » et « 12 aout 1850 » sont compris comme des dates.** Ils restaient du texte, sans année. Les dates déjà dans votre arbre ne changent pas : tapez-les de nouveau pour qu'elles soient comprises.
- **Chercher les incohérences signale un décès avant la naissance quand seules les années sont connues**, par exemple né en 1850 et mort en 1840. De même pour un baptême et une inhumation. Deux dates de la même année ne sont pas signalées.
- **Supprimer une citation ou une famille ne laisse plus de lien cassé.** Une citation restait à l'adresse d'un dépôt ou à l'image d'une source.
- **Supprimer une personne ne retire plus la mère d'une famille qui n'est pas la sienne.** Cela pouvait arriver après un import, quand la fiche de la personne citait cette famille par erreur.
- **Les rapports « Décompte par génération » et « Relations » se terminent quand une personne est, par erreur, son propre ancêtre.** Ils ne finissaient jamais. « Décompte par génération » nomme maintenant les personnes concernées, pour que vous corrigiez leurs parents.
- **Le graphique « Sablier » montre les conjoints des descendants**, à côté de chacun. Ils manquaient : on voyait les enfants sans leur autre parent.
- **Les graphiques « Relations » et « Lignées » disent quand une année n'est pas sûre**, comme le reste de Saga : « ~ 1850 » pour vers 1850, « > 1911 » pour après 1911. Seule l'année restait. « Relations » montre aussi une date écrite en toutes lettres, comme « au printemps », quand vous demandez les dates entières.
- **Un âge compté avec une date « estimée entre 1968 et 1978 » va d'une année à l'autre.** Les rapports ajoutaient 50 ans de chaque côté.
- **Une date de huit chiffres, comme « 03121850 », est comprise** à l'import d'un fichier GEDCOM : le 3 décembre 1850. Elle devenait l'an 3121850, sans avertissement. Les arbres déjà importés ne changent pas.
- **Un export ne montre plus le mariage d'une personne vivante et privée.** Avec les deux cases cochées, le mariage et sa date pouvaient rester dans le fichier.
- **Comparer avec un autre arbre** garde privé ce que l'autre personne a marqué privé. Une date privée qui complète un de vos événements rend cet événement privé ; vous pouvez le rendre public ensuite.
- **Rétablir n'efface plus ce que vous avez fait depuis.** Si vous modifiez une personne après une annulation, Saga ne propose plus de rétablir ce qui écrirait par-dessus.
- **Une date comme « 12/03/1850 » est lue le jour d'abord** à l'import d'un fichier GEDCOM : le 12 mars, et non le 3 décembre. Les arbres déjà importés ne changent pas.
- **Une date du calendrier islamique ou persan** revient telle quelle d'un fichier GEDCOM, au lieu de devenir une date de notre calendrier, à des siècles de là.
- **La recherche des doublons montre toutes les paires qui se ressemblent assez**, la plus ressemblante en premier. Elle ne gardait pour chacun qu'une seule autre personne, la moins ressemblante, et de vrais doublons pouvaient manquer. La liste peut être plus longue qu'avant.
- **« Utérin » et « consanguin » ne sont plus inversés** : un demi-frère est consanguin par le père, utérin par la mère.
- **Réparer l'arbre s'annule**, comme le reste. Saga proposait de l'annuler, et rien ne changeait.
- **Réparer l'arbre retire d'un coup tous les liens vers des parents introuvables.** Quand la fiche d'une personne citait plusieurs familles de parents absentes de l'arbre, il en restait, et il fallait réparer une seconde fois.
- **Réparer l'arbre prend soin de vos fichiers de médias.** Un fichier introuvable perdait l'empreinte qui permet de le reconnaître : il la garde. Un fichier modifié depuis son ajout est maintenant annoncé une fois la réparation faite. Et corriger le type d'une naissance ou d'un décès n'ajoute plus une note inutile.
- **En ligne de commande, la réparation compte aussi les liens retirés vers des parents introuvables.** Elle pouvait répondre qu'il n'y avait pas d'erreur alors qu'elle en avait corrigé.
- **Une lignée très longue sans aucune date n'arrête plus Saga**, même sur plusieurs centaines de générations.
- **En néerlandais, les cousins de générations différentes ont leur pluriel**, au lieu d'une erreur.
- **À plusieurs sur un arbre, votre fiche s'enregistre** même si quelqu'un vient d'y supprimer une profession ou un autre évènement. Un message d'erreur refusait tout ce que vous aviez tapé.
- **Chercher les incohérences signale trop d'enfants**, selon les deux limites de l'outil, qui n'avaient aucun effet.
- **Un fichier GeneWeb arrive entier.** L'import perdait ou lisait mal une partie du fichier : les décès sans date, si bien qu'un mort pouvait passer pour vivant, les séparations, les fiançailles, le second parent adoptif, la marraine, les images, le lieu de naissance d'un enfant né ailleurs, et les évènements des versions récentes, avec leurs témoins. Un fichier ancien avec des accents était refusé. Le compte rendu dit maintenant ce qui n'a pas été compris, et un fichier vide ou d'une autre sorte est refusé. Les arbres déjà importés ne changent pas : importez de nouveau le fichier dans un nouvel arbre pour en profiter.
- **La recherche trouve un surnom, un prénom usuel et toutes les particules.** Il fallait passer par la règle **Nom contient**. La liste des personnes trouve aussi « de la tour », et plus seulement « tour ».
- **Se prononce comme compare chaque mot d'un nom.** « jan » trouve maintenant aussi Jean Paul et Marie-Jeanne, et « oevrard » trouve Œuvrard.
- **Les Préférences expliquent comment relier un assistant IA à votre arbre.** Une nouvelle page, **Assistant IA**, donne les étapes pour Claude, Antigravity, OpenAI (Codex) et LM Studio, qui fait fonctionner le modèle sur votre ordinateur. Le texte à copier contient déjà l'emplacement de votre arbre, et vous choisissez si l'assistant lit seulement ou propose aussi des changements.
- **Les alias se voient en haut de la fiche.** Les autres noms d'une personne (alias, nom marital…) sont maintenant sous ses étiquettes, avec leur date et leur source, et non plus dans un panneau **Noms** en bas de page. **+ Autre nom** en ajoute un, le crayon le modifie. La date et le type du nom principal se changent avec **Modifier**.
- **Le nom reste visible sur une fiche.** Quand vous descendez dans la fiche d'une personne, une barre garde en haut son nom, son numéro Sosa, sa génération, l'état de ses actes, son sexe, son identifiant et ses étiquettes.
- **Un seul clic suffit après un lien.** Sur la fiche que vous modifiez, quand vous veniez de saisir un lien dans le champ **Source** d'un évènement, le clic sur **+ Image**, **Coller un lien** ou **+ Témoin** gardait le lien mais ne faisait rien d'autre : il fallait cliquer une seconde fois.
- **L'assistant IA peut encadrer un acte sur son image.** Demandez-lui par exemple « encadre cet acte » : il regarde l'image, vérifie son cadre, puis vous le propose. Un acte sur deux pages d'une même image a ses deux cadres en une fois, et un cadre mal placé peut être corrigé. Rien n'est enregistré sans votre accord.
- **Le cadre d'un acte qui ne nomme personne** se refait et se retire depuis l'image, comme les autres.

## 0.4.0 (décembre 2026)

- **Vous notez des tâches à faire sur une personne.** Sur sa fiche, dans le panneau **À faire**, **+ Tâche** remplace **+ Note de recherche** : écrivez ce qui est à faire, choisissez l'événement concerné si vous le voulez, et cochez **Fait** quand c'est fini. Une tâche faite est rangée, pas supprimée. Les notes que vous y aviez écrites deviennent des tâches.
- **Les tâches sont dans la liste principale de À faire**, à la génération de la personne, sous **Actes et tâches** (l'ancien **À chercher**). Celles de quelqu'un qui n'est pas un ancêtre y sont aussi, sous **Autres personnes**. **Mes recherches** s'appelle maintenant **Mes notes**.
- **Une source n'est pas toujours l'acte.** À côté de chaque source d'une naissance, d'un mariage ou d'un décès, la case **Ce n'est pas l'acte** garde la source et remet l'acte parmi ceux à chercher, avec la mention « source trouvée, acte à chercher ». La fenêtre de la citation a la même case.
- L'arbre en ligne de quelqu'un d'autre (« Arbre de… ») ne compte plus comme un acte : votre score peut baisser, et les actes concernés reviennent dans **À faire**. Décochez **Ce n'est pas l'acte** si c'en est un quand même.
- **Vous donnez son lien à un acte déjà enregistré.** La fenêtre d'une citation a une case **Lien de l'acte** : collez-y l'adresse de la page des archives, et **Ouvrir l'acte ↗** apparaît sur la fiche de la personne. Si l'adresse était déjà écrite dans une note de la citation, elle devient ce lien, sans être recopiée.
- **Vous ouvrez un acte depuis son image.** À droite de l'image, chaque acte a sa carte, avec la personne, l'évènement et la citation, tous cliquables. **Ouvrir l'acte** ouvre la page des archives dans votre navigateur ; si l'acte n'a pas encore de lien, **Ajouter le lien** vous le fait coller sur place. **Refaire le cadre**, **Lire l'écriture** et **Retirer l'image** sont à côté, en icônes. **Modifier le média** montre les mêmes cartes, et sa partie **Citations** s'appelle maintenant **Source de l'image**.
- **Un acte à cheval sur deux pages a deux cadres.** **Prolonger le cadre sur une autre page** vous laisse tracer la suite, sur la même image ou sur une autre. **Lire l'écriture** lit les cadres dans l'ordre.
- **Ajouter un acte montre la même carte qu'à côté d'une image**, avec la personne, l'évènement, la source et les images. Un acte sur plusieurs images garde un cadre sur chacune, et la carte dit lesquelles restent à encadrer. **Ajouter une image**, **Retirer l'image**, **Ajouter le lien** et **Prolonger le cadre sur une autre page** y sont aussi, sans attendre que l'acte soit enregistré.
- **L'assistant IA enregistre aussi le lien d'un acte**, quand il ajoute une citation ou en corrige une. L'adresse est écrite dans le texte que vous acceptez, et s'ajoute aux liens déjà présents.
- **Vos fichiers ont un nom facile à retrouver.** Saga copie chaque image ou document que vous ajoutez dans le dossier des médias de l'arbre, un dossier par nom de famille, sous un nom comme « MOREAU Louis (I0123) - 1765 baptême - O0456.jpg ». Les images téléchargées suivent le même rangement. Votre fichier d'origine ne bouge pas.
- **Les images sont à côté de votre arbre**, dans un dossier « Saga Media », et non plus dans votre dossier Images. Les Préférences montrent où elles sont et ouvrent le dossier. Quand vous en choisissez un autre, Saga vous propose d'y déplacer les fichiers. Il le propose aussi à l'ouverture d'un arbre dont les images sont encore dans le dossier Images.
- **Ranger les fichiers**, un nouvel outil, fait de même pour les fichiers déjà dans l'arbre, après vous avoir montré la liste. Rien n'est supprimé : les anciens fichiers créés par Saga peuvent être mis de côté dans un dossier, que vous supprimez vous-même.
- **Les liens vers les archives départementales sont remis à jour.** Celui de l'Oise menait à une page introuvable ; il ouvre de nouveau les registres. Vingt et un autres départements dont le site a changé ont aussi leur nouvelle adresse, dont l'Ariège, la Loire, le Lot-et-Garonne, la Moselle, le Bas-Rhin et le Tarn-et-Garonne.
- **Médias en double**, un nouvel outil, trouve les images présentes plusieurs fois dans l'arbre et n'en garde qu'une. Les actes, eux, restent distincts, même sur une seule vue : chacun garde sa page, son numéro, son cadre et sa transcription. Saga vous montre les images côte à côte, fait une copie de l'arbre avant, et ne supprime aucun fichier.
- **La roue se lit mieux.** Un prénom très long ne rend plus minuscule le texte de toute sa génération : les longs noms passent sur plusieurs lignes, et seuls ceux qui manquent encore de place sont écrits plus petit. Le rapport **Roue des ancêtres** en profite aussi.
- **Les images restées sur le web s'affichent de nouveau.** Avec Saga en français, certaines images d'un arbre importé, connues seulement par une adresse web, restaient vides dans **Media**, et **Télécharger les images web** ne les proposait pas. C'est corrigé.
- **Vous retrouvez vos images dans Media.** Chacune porte le nom de la personne, de l'acte ou du lieu qu'elle montre, au lieu d'un nom de fichier ou d'une adresse web. Vous gardez celles d'une étiquette, et les regroupez par nom de famille, par année ou par date d'ajout. Le panneau de droite montre l'image, ses étiquettes et ce qu'elle illustre ; il affiche le fichier dans le Finder ou l'Explorateur, et ouvre la page web d'où elle vient. Cochez-en plusieurs pour les étiqueter ou les supprimer ensemble, et dans la visionneuse les flèches passent d'une image à l'autre. Une image refusée par un site le dit.
- **Une longue transcription se lit à côté de son image.** La carte de l'acte n'en montre que les premières lignes ; **Ouvrir le texte** l'affiche en entier, à la largeur et à la taille que vous voulez. Vous y cherchez un nom, copiez le texte, passez d'un mot incertain au suivant et corrigez sur place, l'image placée sur le cadre de l'acte.
- **La traduction d'un acte est à part.** Vous lisez le texte d'origine, la traduction, ou les deux côte à côte. Les textes qui contiennent déjà leur traduction s'affichent ainsi sans que rien ne change dans votre arbre. L'assistant IA l'enregistre à part lui aussi, et relire l'écriture ne l'efface plus.
- **Vous choisissez le portrait d'une personne.** Dans **Modifier**, un carré à droite de l'état civil prend une photo d'un clic ou par glisser-déposer, ou une photo déjà dans l'arbre. **Recadrer** cadre le visage sans modifier la photo ; **Retirer** laisse la personne sans portrait et garde la photo dans **Photos et actes**. Sur la fiche, le carré **Photo** ajoute aussi une photo, ou ouvre le portrait en grand. L'image d'un acte ne sert plus de portrait dans les graphiques et les livres.
- **Vous zoomez dans l'arbre avec deux doigts.** Sur le pavé tactile, écartez-les pour agrandir, rapprochez-les pour réduire, dans l'arbre comme dans la roue. L'endroit sous le pointeur reste en place, aussi avec ⌘ ou Ctrl et la molette de la souris.
- **Importer une trace** remplace l'outil des images de l'arbre en ligne, et crée maintenant les personnes que vous n'avez pas, avec leurs dates, leurs lieux et leurs liens de famille. Pour chaque personne que Saga ne reconnaît pas, il propose celles de votre arbre qui lui ressemblent, même sous un autre nom, comme une épouse. Vous pouvez aussi chercher quelqu'un d'autre, créer sa fiche ou ne rien ajouter. Tout s'ajoute, et s'annule, en une fois.
- **Saga ne demande plus de lui-même une image à certains sites.** Les images restées sur un site d'archives ou sur un site d'arbres en ligne ne sont plus demandées quand vous ouvrez **Media** ou une fiche : elles attendent que vous cliquiez sur **Télécharger les images web** ou **Télécharger cette image**.

## 0.3.3 (décembre 2026)

- **L'année dit ce qu'on ne sait pas de la date.** Un décès « après 1921 » s'écrit **> 1921** dans la frise d'une personne, et non plus « 1921 » ; « avant » donne **< 1921**, « vers » **~ 1921**, « entre 1918 et 1921 » **1918 / 1921**. L'âge suit la même règle (« > 46 ans »), et la date en toutes lettres est écrite après le nom d'un proche. Les mêmes signes servent sur les fiches, dans l'arbre, la recherche, **À faire** et les livres.
- **Un évènement peut concerner plusieurs personnes.** Dans la fenêtre d'un évènement, **+ Personne concernée** le met aussi sur la fiche de quelqu'un d'autre, avec sa source et ses images. Il reste unique : ce que vous modifiez depuis une fiche change sur l'autre. **Supprimer…** nomme les fiches où il se trouve, et propose de le retirer de celle-ci seulement.
- Une date du calendrier républicain donne maintenant l'année du nôtre partout où Saga écrit l'année seule : 1803 pour le 3 nivôse an 12, et non plus « 12 ».
- **Vous copiez ce que Saga affiche.** Sur la fiche d'une personne et dans le panneau de droite des listes, sélectionnez un nom, une date, un lieu ou une note avec la souris, puis faites ⌘C (Ctrl+C sous Windows et Linux). Un double clic prend un mot. Le nom d'un proche se sélectionne aussi, et s'ouvre toujours d'un clic.
- Dans **Relier le navigateur**, le bouton **Copier** met le code dans le presse-papiers : il n'y a plus qu'à le coller dans l'extension.
- **Vos modifications ne se perdent plus en silence.** Quand vous quittez la page d'une personne ou d'une famille par **‹ Retour** ou la touche Échap sans avoir enregistré, Saga vous demande s'il faut enregistrer. Si vous passez à une autre fiche ou à une autre rubrique, il vous dit que vos modifications ne sont pas enregistrées, et les garde pour votre retour.
- **Vous savez de qui il s'agit avant d'enrichir une fiche.** Quand votre navigateur envoie une personne, Saga écrit l'identifiant, le numéro Sosa, les années et les parents de la fiche qu'il propose. En laissant le pointeur dessus, vous voyez ses dates et lieux, son métier, ses conjoints et ses enfants. **Choisir une autre fiche…** donne les mêmes détails, pour distinguer deux personnes du même nom.
- Dans la même fenêtre, **Sa famille** suit l'ordre du tableau du dessus : **Chez vous**, puis **Dans l'arbre en ligne**. Vous voyez quelle personne de votre arbre correspond à chaque parent, conjoint ou enfant ; ce que Saga fera est écrit dessous.
- **Vous dites qui est chaque proche.** Quand Saga hésite, vous répondez sur la ligne même : **C'est la même personne**, **Créer sa fiche** ou **Choisir dans votre arbre…**, sans avoir à envoyer sa page.
- Saga reconnaît un proche dont le nom est écrit un peu autrement : « Rose Marie Lamber » et « Rose-Marie Lambert », mariées à la même personne et nées la même année, ne font plus deux fiches. Sans années pour en être sûr, il vous pose la question.
- **Un acte s'ajoute en un seul écran.** **+ Acte**, sur la fiche d'une personne, demande l'image (un fichier, l'adresse de l'acte aux archives ou une image de l'arbre), son cadre, la source, la page et le numéro, et enregistre le tout en une fois. **Autre acte sur cette vue** garde l'image, la source et la page pour la personne suivante.
- **La même image n'est plus ajoutée deux fois.** Saga la reconnaît à son contenu, même sous un autre nom ou dans un autre dossier, la réutilise et vous le dit.
- **Une image montre les actes qu'elle contient.** En l'ouvrant, vous voyez chaque acte avec sa personne, et vous corrigez sa page, son numéro et son cadre sans passer par la citation.
- **Un acte ne fait plus apparaître les homonymes.** Quand vous aviez pris dans un arbre en ligne deux personnes du même nom, elles partageaient une même citation « Arbre de… » : une image rangée là montrait les évènements des deux. Chacune a maintenant la sienne, avec ses années. L'arbre de quelqu'un n'est plus présenté comme un acte, et ne reçoit plus les images d'un évènement.
- **Retirer cette image**, sous chaque acte et chaque source d'une image, la retire de l'endroit où elle a été mise par erreur. L'image et la source restent dans l'arbre.
- **Chaque acte a sa propre transcription**, même quand une vue en montre plusieurs. Celles déjà faites restent visibles sur leur image ; le nouvel outil **Ranger les transcriptions** les rattache à leurs actes, après vous avoir montré la liste et fait une copie de l'arbre.
- **La recherche aux archives départementales s'ouvre déjà remplie dans 23 départements**, au lieu de la seule Loire-Atlantique : la commune, le type d'acte et les années y sont, écrits comme chaque site les attend. Les adresses périmées du Doubs, du Jura, de la Marne, de la Mayenne, de la Meuse et des Hauts-de-Seine sont corrigées. Les adresses que vous avez changées dans les Préférences restent les vôtres.
- **Saga cherche ses nouvelles versions à chaque démarrage**, dès son ouverture, puis une fois par jour tant qu'il reste ouvert. Jusqu'ici, il vérifiait au plus une fois par jour, et pouvait taire une version qui venait de sortir. Si vous aviez refusé, rien ne change : Saga ne demande rien à personne.
- **L'écran de démarrage se ferme dès que Saga est prêt**, au lieu de rester trois secondes dans tous les cas. Il cherche d'abord une nouvelle version, si vous l'avez accepté, dit ce qu'il a trouvé, puis ouvre votre arbre. Sans connexion, Saga s'ouvre quand même.
- Les espaces tapés par erreur avant ou après un prénom, un nom, une particule, un surnom, un titre ou un suffixe ne sont plus enregistrés. Les noms déjà dans l'arbre ne changent pas tant que vous n'enregistrez pas de nouveau leur personne.
- **Ranger les sources** range aussi les actes réunis sous le seul nom d'un site d'archives : chaque citation va dans la source de son registre, d'après le lien de ses notes. Un onglet donne les citations laissées à leur place, et pourquoi.
- Saga reconnaît les liens du site actuel des Archives de Loire-Atlantique, ceux de presque toutes les Archives départementales et de Paris, les fiches d'actes des Archives de l'État en Belgique, et les adresses où « https:// » est écrit deux fois. Un lien de Loire-Atlantique que vous collez va directement dans la source de son registre.
- **Chercher sur d'autres sites…** interroge mieux l'un des sites d'arbres en ligne : avec le premier prénom, le département et les années autour de l'événement, au lieu de tous les prénoms et de la commune sans année. Hors de France métropolitaine, la commune est toujours envoyée.
- **Envoyer à nouveau**, dans l'extension du navigateur, envoie la personne à Saga dès le premier clic, même quand votre arbre dit déjà tout. Jusqu'ici, le bouton revenait à l'écran précédent sans rien envoyer. Si l'envoi n'aboutit pas, l'extension le dit. Il faut la version 0.3.1 de l'extension ; Saga lui-même n'a pas à changer.
- **Le titre d'une source se lit de nouveau dans la fenêtre d'un évènement.** Un titre un peu long s'y affichait sur une lettre par ligne ; les boutons **Ouvrir l'acte**, **Modifier** et **Retirer** passent maintenant sous le titre quand la place manque.

## 0.3.2 (décembre 2026)

- **La fiche d'une personne montre ses demi-frères et demi-sœurs.** Sous les parents, **Autre union du père** ou **Autre union de la mère** liste les enfants que ce parent a eus avec quelqu'un d'autre, et nomme leur autre parent quand il est connu.
- **Vous pouvez retirer une image d'un événement.** Dans un événement, chaque image déjà enregistrée a sa ligne sous **Source**, avec **Retirer** : la source et l'image restent dans l'arbre, et les autres événements qui la montrent ne changent pas.
- **Supprimer…** est aussi dans la fenêtre d'un média, et plus seulement dans la liste **Media**. Saga dit d'abord ce qui l'utilise, et **Annuler** le fait revenir.
- **L'assistant IA enregistre pendant que votre arbre est ouvert dans Saga.** Vous n'avez plus à le fermer : dès que vous avez accepté, le changement apparaît dans Saga, et **Annuler** le défait. Si vous êtes en train de modifier la même fiche, l'assistant vous demande d'abord d'enregistrer ou d'annuler. Saga et la commande de l'assistant doivent être tous deux de cette version.
- **Chercher sur d'autres sites…** rappelle ce que l'arbre sait de l'acte : la date exacte et le lieu, les parents, le conjoint d'un mariage. Ce rappel sert à reconnaître le bon acte, et n'est pas envoyé aux sites.
- Dans la même fenêtre, une date comme « après 1920 » n'affiche plus une mauvaise année de naissance ou de décès à côté du nom.
- **Chercher sur d'autres sites…** propose une source de plus à interroger par nom, pour une naissance, un mariage ou un décès. Elle reçoit le premier prénom, le département et les années autour de l'événement, qui trouvent mieux que tous les prénoms et la commune. Quand la page d'une personne sur un arbre en ligne ne peut pas s'ouvrir, faute d'identifiant, une ligne le dit.
- Sur la fiche d'une personne, le bouton **+ Recherche** du panneau **À faire** s'appelle maintenant **+ Note de recherche** : il écrit une note, et ne lance aucune recherche.
- **En fusionnant deux personnes, vous choisissez la naissance et le décès sur leur ligne**, comme le nom ; et le mariage, en fusionnant deux familles. Saga choisit d'avance la date la plus précise, réunit les sources, les notes et les médias des deux évènements, et prend à l'autre le lieu qui manque. **Garder les deux** reste possible. Chaque fiche garde sa colonne, des cases à cocher remplacent **+ Ajouter** et **Ignorer**, et le bas de la fenêtre montre toujours ce que donnera la fusion.
- **Les personnes avec qui vous partagez votre arbre peuvent y ajouter des images**, si vous les laissez le modifier : des photos, des scans d'actes et des PDF, jusqu'à 100 Mo chacun. Les fichiers vont sur l'ordinateur qui partage, avec les autres images de l'arbre. Les deux ordinateurs doivent avoir cette version de Saga.

## 0.3.1 (décembre 2026)

- **Chercher sur d'autres sites…** ouvre les registres des archives de la Loire-Atlantique à leur nouvelle adresse, avec la commune, le type d'acte et les années déjà remplis. L'ancienne adresse menait à une page qui n'existe plus.
- Les registres de 23 autres départements, outre-mer compris, ont eux aussi une nouvelle adresse : l'ancienne ne s'ouvrait plus. Pour la Corse, la Savoie et la Vendée, c'est la page d'accueil des archives.
- **Vous pouvez corriger l'adresse d'archives départementales.** La nouvelle page **Archives départementales** des Préférences les liste toutes : **Modifier** met votre adresse à la place de celle de Saga, et une mise à jour n'y touche jamais.
- **Le PDF d'un service d'archives donne son image partout où vous l'ajoutez à un acte.** **+ Image**, dans la fenêtre d'un événement, gardait le PDF tel quel, sans aperçu : Saga en extrait maintenant l'image, comme depuis la citation. Les PDF des archives de la Vendée, dont l'image n'était pas trouvée, sont lus eux aussi. Un PDF déjà ajouté reste tel quel : ajoutez-le de nouveau pour avoir son image.

## 0.3.0 (décembre 2026)

Vos arbres, vos réglages et vos filtres de la version 0.2.0 sont repris tels quels. Si plusieurs ordinateurs se partagent un arbre, mettez-les tous à jour : il leur faut la même version de Saga.

- **Saga vous prévient quand une nouvelle version est sortie.** **Rechercher les mises à jour…**, dans le menu Saga sur Mac et partout dans le menu ••• au pied de la colonne de gauche, dit ce que la nouvelle version change, télécharge le bon fichier dans votre navigateur et montre les étapes pour l'installer.
- Saga peut aussi vérifier tout seul, une fois par jour, au démarrage : il vous le demande une fois, et ne fait rien avant votre oui. Un encart dans la colonne de gauche annonce alors la nouvelle version ; sa croix le masque jusqu'à la suivante. Le choix se fait dans les Préférences, page **Général**. Rien de votre arbre n'est envoyé.
- L'extension de navigateur parle maintenant **directement à Saga**. Sur la page d'une personne, dans un arbre en ligne, elle vous dit si cette personne est déjà dans votre arbre et ce que cette source en dit de plus. Un clic l'envoie à Saga, qui vous propose d'enrichir sa fiche ou de la créer, avec ses parents, conjoints, enfants, photos et actes ; rien n'est écrit sans votre accord. Pour commencer, ouvrez **Outils**, puis **Relier le navigateur**. L'enregistrement de plusieurs personnes dans un fichier existe toujours, sous le nom de « trace ».
- Elle accepte **tout arbre que vous pouvez consulter** sur un site pris en charge, et plus seulement le vôtre. Elle garde aussi ce que la page dit des personnes : dates, lieux, métier, parents, conjoints et enfants. **Comparer avec un autre arbre** lit aussi son fichier et vous laisse choisir ce que vous reprenez. Mettez l'extension à jour (0.3.0).
- Elle lit les personnes de **plusieurs sites d'arbres en ligne** : le guide en donne la liste.
- Elle existe aussi pour **Chrome**, et a changé de nom. Si un site refuse une image, elle s'en souvient après un redémarrage et attend que vous cliquiez sur **Réessayer**.
- **Chercher sur d'autres sites…**, dans le menu ••• d'une personne, ouvre dans votre navigateur une recherche déjà remplie sur Filae, Geneanet et Retronews, l'accueil de Gallica avec le nom à coller, et la page des registres du département. À côté d'un événement sans source, **Chercher cet acte** fait de même pour cet acte. Vous voyez ce qui est envoyé avant que rien ne parte, et vous choisissez ou ajoutez des sites dans les Préférences.
- **L'acte d'un mariage, d'un PACS ou de toute autre union vaut pour les deux conjoints.** Le cadre que vous tracez pour l'un sert à l'autre : l'image porte les deux noms, et chaque fiche montre l'acte recadré. Les cadres déjà tracés comptent aussi.
- Ce qui est attaché à l'union elle-même, comme une photo du couple, apparaît sur la fiche des deux conjoints, et non plus seulement sur la page de la famille.
- **À faire**, dans le menu de gauche, dit quelle part de votre arbre est prouvée : un score pour vos ancêtres directs et pour chaque branche, les actes de naissance, de mariage et de décès qu'il reste à trouver, les générations les plus proches d'abord, et les lignées qui s'arrêtent. **Chercher ›** ouvre la recherche de cet acte sur d'autres sites, déjà remplie.
- **Noter** garde où vous avez cherché et ce que cela a donné, avec le jour. Un acte marqué **Introuvable** passe en bas de la liste. Sur la fiche d'une personne, le panneau **À faire** montre les mêmes actes, et **+ Recherche** ajoute toute autre chose que vous cherchez sur elle. Ces notes sont des notes « À faire » de l'arbre : Gramps les lit après un export.
- **Vous choisissez quand un acte est complet** : sourcé, avec son image téléchargée, transcrit, ou avec ses personnes identifiées. Le choix se fait dans les Préférences, page **Cet arbre**, et il est gardé avec l'arbre.
- Les pastilles de la liste des personnes, et celles des arbres imprimés, suivent ce choix. Elles comptent maintenant aussi les actes de naissance, de mariage et de décès absents de l'arbre, un baptême ou une inhumation valant pour l'acte de naissance ou de décès : certaines pastilles peuvent changer de couleur. Sur la fiche, une étiquette à côté du numéro Sosa remplace l'encart « État civil ».

### Corrections

- Le bouton **Modifier** de la fiche d'une personne n'est plus écrit en anglais.
- **Comparer avec un autre arbre** ne coche plus d'office une image pour un acte qui a déjà la sienne dans votre arbre : à vous de choisir.
- Dans la visionneuse, le lien qui encadre une personne au nom long ne sort plus du panneau.
- **L'histoire des lieux** est demandée au nouveau service de recherche de Wikidata : l'ancien, qui ferme en juin 2027, refusait presque toutes les demandes de Saga. Si Wikidata demande un jour d'attendre, le message donne l'heure et le jour où relancer la recherche, au lieu d'un délai sans date.
- Une source ou une citation dont l'enregistrement a été refusé, puis refait, n'a plus sa note en double.
- Un arbre qu'un import n'a pas pu lire reste ouvert tel qu'il était, là où il pouvait se retrouver vide et verrouillé.
- **Vérifier et réparer** qui s'arrête sur une erreur ne change rien ; auparavant, la moitié de ses corrections pouvait être écrite par le changement suivant.
- **Annuler** qui échoue laisse le changement à annuler, et le dit.
- Un arbre fermé par une erreur ne reste plus verrouillé.
- Une fiche illisible est signalée comme une erreur du fichier, et non comme une fiche absente.
- Si Saga n'arrive pas à lire une partie de l'arbre ouvert, un bandeau rouge le dit tout de suite en haut de la fenêtre, avec l'erreur. Auparavant la liste était seulement plus courte, et l'erreur n'apparaissait qu'à la fermeture.
- Une personne retirée d'un arbre partagé l'apprend en enregistrant, au lieu de « la connexion est perdue ».
- Les réglages du partage (`sharing.json`) devenus illisibles sont mis de côté au lieu d'être remplacés par des réglages vides.
- En ligne de commande, un rapport demandé avec 0 génération est fait avec une seule ; un export, un rapport ou un outil qui échoue termine la commande avec le code 1, pour qu'un script le sache.

### Sécurité

- Les images confiées à la lecture des écritures sont copiées dans un fichier que vous seul pouvez lire.
- Les bibliothèques dont Saga se sert pour chiffrer un arbre partagé et lire les fichiers XML sont mises à jour pour les failles qui leur sont connues.
- Saga ne demande que des adresses web (`http`, `https`), et borne ce qu'il accepte d'un autre ordinateur, d'un assistant et de la lecture des écritures.

## 0.2.0 (décembre 2026)

Vos arbres, vos réglages et vos filtres de la version 0.1.0 sont repris tels quels.

### Travailler avec d'autres

- **Travailler à plusieurs sur le même arbre.** Un ordinateur partage son arbre, les autres de la maison le rejoignent avec une adresse et un code. Chacun voit aussitôt les changements des autres, et une fiche en cours de modification est verrouillée pour eux. Il faut la même version de Saga sur tous les ordinateurs.
- **Comparer avec un autre arbre.** Saga lit l'arbre d'un cousin, montre ce qu'il a de plus que le vôtre et n'ajoute que ce que vous cochez.
- **Demander à un assistant IA.** Claude Code peut chercher dans votre arbre, lire l'image d'un acte et préparer des corrections, que vous acceptez ou refusez. C'est facultatif, et ce qu'il lit est envoyé à l'entreprise qui le fait fonctionner.

### Fiches des personnes et des unions

- La fiche d'une personne tient sur une seule page : famille, vie, lieux, photos et actes, et lien avec la souche.
- Une personne se modifie sur une seule page, une union aussi. Pour citer un acte, il suffit de coller son adresse web.
- **Avec l'histoire** montre les guerres, les épidémies et les révolutions que la personne a traversées, d'après Wikidata.
- Les étiquettes s'ajoutent depuis la fiche. Le titre, le surnom, les attributs et la marque « privée » y sont maintenant visibles.

### Arbre et carte

- L'arbre se présente aussi à la verticale, ou en **Roue** des ascendants, et **Chercher une personne…** y retrouve quelqu'un.
- Dans **Lieux**, l'onglet **Migrations** montre année après année où vos ascendants ont vécu.

### Ranger et contrôler

- La liste des outils est plus courte et classée selon ce que vous voulez faire.
- **Corriger les noms** écrit tous les noms de la même façon, par exemple « MOREAU » et « moreau » en « Moreau ».
- Les lieux se fusionnent, se suppriment et se déplacent à plusieurs à la fois, et Saga propose ceux qui se ressemblent.
- **Réparer l'arbre** montre chaque correction avant de la faire, et copie d'abord l'arbre.
- **Ajouter les images de Geneanet** range dans votre arbre les photos et les actes gardés par l'extension Firefox de Saga. L'extension s'installe à part, voir le guide.

### Images, rapports et réglages

- Toutes les images s'ouvrent dans la même visionneuse, qui peut aussi les faire pivoter.
- Les rapports sont classés par sujet : une personne, ses ancêtres, ses descendants, une famille, tout l'arbre.
- Les Préférences tiennent en six pages.
- Les dates s'écrivent avec le mois en lettres, « 9 juin 1893 », tant que vous n'avez pas choisi un autre format.
- Annuler, Rétablir et un menu sont au pied de la colonne de gauche, ce qui manquait surtout sur Windows et Linux.

### Plus sûr

- Une sauvegarde est maintenant un arbre `.saga` que vous ouvrez directement. Saga garde les dix dernières sauvegardes automatiques de chaque arbre et supprime les plus anciennes.
- Un import va dans un nouvel arbre, sauf si vous choisissez l'arbre ouvert ; Saga en fait alors d'abord une copie.
- Avant une suppression, Saga pose une seule question, qui nomme ce que vous supprimez et ce qui l'utilise.

### Corrigé

- Fermer la fenêtre avec son bouton laissait l'arbre verrouillé et ne faisait pas la sauvegarde.
- Le format de date choisi dans les Préférences était oublié au lancement suivant.
- L'âge au décès était arrondi à l'année supérieure : une personne morte à 73 ans et 7 mois avait « 74 ans ».
- La liste des langues n'en montrait que huit, sans le français. Elles y sont toutes, et celle que vous avez choisie est cochée.
- Les filtres des listes ne trouvaient pas un nom écrit sans ses accents ou dans un autre ordre.

## 0.1.0 (24 décembre 2026)

La première version, pour Mac, Windows et Linux : construire un arbre ou l'importer, retrouver les doublons, garder les actes et leurs images, imprimer des arbres, des fiches et des livres de famille.
