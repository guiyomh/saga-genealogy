# Tidy up after an import

[Guide](README.md) · [Français](../fr/ranger-apres-import.md)

A GEDCOM file often brings names written in several ways, untidy sources, and places written as one piece of text. Three tools put them in order. Each shows a preview: nothing is written before you click **Apply**, and everything is undone in one go. Three other tools of the same group have a page of their own: **Import a trace** and **Link the browser**, in [Take people and images from Geneanet](records-and-media.md#take-people-and-images-from-geneanet), and **Compare with another tree**, in [Compare with another tree](compare.md).

## Correct the names

An import often mixes "MOREAU", "Moreau" and "moreau". The tool writes them all in one way.

1. Open **Tools**, then **Correct the names**.
2. For the surnames, then for the given names, choose **Capital + lowercase**, **UPPERCASE**, **lowercase** or **Do not change**.
3. Click **Preview**, untick what you want to leave as it is, then click **Apply**.

![The preview of the corrected names](../images/en/correct-names.webp)

With **Capital + lowercase**, "DE LA TOUR" becomes "de La Tour", and "McDonald" stays as it is. An accent missing in capitals does not come back: "HELENE" becomes "Helene".

## Tidy the sources

After an import, each record may have become a source of its own, whose title holds a link to the archive's website. The tool turns them into an orderly library: one repository per archive, one source per register, one citation per record.

It also tidies the sources that have only the name of a website for a title, such as "archives-numerisees.loire-atlantique.fr": each citation goes to the source of its register, from the link kept in its notes, and keeps its page, its record number, its notes and its images.

1. Open **Tools**, then **Tidy the sources**.
2. Click **Preview**.
3. Untick what you want to leave as it is, then click **Apply**.

![The preview of the tidied sources](../images/en/normalise-sources.webp)

Saga recognises the links of the French departmental archives, except those of Corsica, the Deux-Sèvres, the Vienne, the Charente-Maritime, the Lot-et-Garonne, French Guiana, Réunion and Mayotte, whose website is shared, of the State Archives of Belgium and of Geneanet. Other links are left as they are. When a link does not say which register the record comes from (in the Côtes-d'Armor, for example, or for the record pages of Belgium), the record goes to a source "records without a register" of the repository.

The **Citations left where they are** tab lists those the tool does not move, and why.

Do this **before** you [download the images of records](records-and-media.md): it is what gives each citation the link to its record.

## Tidy the transcriptions

Saga used to keep the transcription with the image. When a view shows several records, nothing said which one the text was of. The tool puts it with its record. There is no hurry: a transcription not tidied still shows when you open the image, with the words "Not yet with a record".

1. Open **Tools**, then **Tidy the transcriptions**, and click **Preview**. The list appears, and nothing changes yet.
2. When the image has one record only, it is chosen already. When it has several, choose the one the text is of.
3. Click **Tidy those chosen**.

Saga first makes a copy of the tree, beside it. No text takes the place of another: if the record has a transcription already, that of the image comes after it. **Undo** puts everything back.

## Tidy the files

Saga gives the files you add [a name that is easy to find](records-and-media.md#where-the-images-are). The tool does the same for those already in the tree, and brings the names up to date after your corrections.

1. Open **Tools**, then **Tidy the files**, and click **Preview**. Each line shows where the file is, then where it goes. Nothing changes yet.
2. Click **Tidy the files**. Saga first makes a copy of the tree, then copies the files: you need room to have them twice for a while. **Undo** gives the media their former files back.
3. Check your images. If all is well, click **Put them aside**: the files Saga had made itself, such as its former downloads, go to the folder **Former files**. Delete that folder yourself when you like.

The files you had put somewhere yourself are neither moved nor deleted. Once the former files are put aside, **Undo**, a copy of the tree made before or another tree that uses them does not find them any more.

## Tidy the places

"Laon, 02408, Aisne, Picardie, France" is one piece of text. The tool turns it into nested places (Laon, in the Aisne, in France), finds the communes on Wikidata with their official name and coordinates, and joins duplicate places.

1. Open **Places**, then click **Tidy the places**, above the list. The tool is also in **Tools**.
2. Ask for the preview. This needs the Internet; only the names and codes of the places are sent to Wikidata, never the people.
3. Check the doubtful merges, which start unticked, then click **Apply**.

Places with coordinates then appear on a map, in **Places** and on people's sheets. On a sheet, a hamlet without coordinates is shown at those of its commune, if it is placed in it; move the mouse over the commune to read its name.

### Finish by hand, from the list of places

The **Used by** column says what each place is used for. The **To tidy** filter shows the places still in one piece of text, and **Unused** those that nothing uses. Tick some places: a bar appears under the list.

- **Merge…** joins the places ticked into one. Choose the one to keep: what used the others uses it, and it takes the type, the code and the coordinates it lacks. The names that go become its "other names", unless you untick the box. A place is not merged with one that contains it.
- **Delete…** only deletes the places that nothing uses. The others stay, and Saga says what uses them.
- **Put in…** puts the places ticked in another one, for a hamlet or a farm that Wikidata does not know.

**Undo** takes it all back at once.

### Merge the places that look alike

When the same place seems to be written in several ways, such as "VALBRUNE (Haute-Vière)" and "Valbrune, 88, Haute-Vière, France", Saga says so above the list of places. Click **See them**.

- Saga compares the names whatever the capitals, the accents and the dashes, and reads "St" as "Saint". It also proposes long names with a single letter of difference, and says so: check them.
- Two places of the same name are not proposed together when their department, their type or their coordinates show that they are different. A name alone that could be either of them is not proposed.
- **Merge…** opens the same window as from the list. First untick the places that are not the same one.
- **Different places** sets the group aside: Saga does not propose it any more. **Propose them again**, at the foot of the page, brings back all the groups set aside.

## Follow the family's migrations

Once the places are tidy, Saga can show where your ancestors lived, year after year. Open **Places**, then the **Migrations** tab.

- Saga starts from the home person of the tree. **Change…** chooses someone else.
- Each grandparent has a branch and a colour. Click a branch to hide it.
- **Play** runs through the years; you can also move the slider.
- **Journeys** links the homes of a branch, from father to father (through the mother when the father is not known), with a thick line, then through the parent down to the person: that is where the branches meet. From there on, they share one line and one circle, in the colour of the father's branch. The thin lines are the moves of its other ancestors. A full circle marks where the branch lives that year, an empty circle a place it has left.
- **Density** shows where the events of all the ancestors are concentrated.

Only the events with a date and a place with coordinates are on the map. Saga says how many are not.

## See the history a person lived through

On a person's sheet, tick **With history**, beside **With their family**: **Their life** then shows, among their events, the wars, epidemics and revolutions of the countries and regions where they lived, and the pandemics, with the age they had. Under a war, Saga names the battles that took place in their region.

1. The first time, Saga says which places have not been searched yet. Click **Search the history of these places**. This needs the Internet; only the code of the places is sent to Wikidata, or the name of a country or a region when the place has no code, never the name nor the dates of the person.
2. Click a line of history to see its dates and what took place near the person. **Read on Wikipedia** opens the article; **Hide this event** takes it off every sheet.

The answers are kept on your computer, for all your trees: a country or a region is asked only once, whoever the person is. To search everything at once, open **Tools**, then **Preload the history of the places**: the tool lists the countries and regions of the tree, asks for them one by one without rushing Wikidata, and stops when you click **Stop**. What is found is kept.

While it searches, on the sheet as in the tool, Saga shows the places already searched, a progress bar and the **Stop** button, which acts at the end of the place it is at. Wikidata limits what each computer may ask: when it asks to slow down, Saga says so and waits the time asked. If the wait asked is longer than two minutes, the search stops and the message gives the hour and the day it ends. Saga does not start again by itself: run the search again after that hour, it goes on from where it was.

The history comes from Wikidata, which anyone can correct: it is richer for some countries than for others, and a war fought far from the country may be missing. Saga knows the country and the region of a place tidied by **Tidy the places**; for a place left as one piece of text, it reads the country at the end of the text.

## Check the tree

In **Tools**, under **Check the tree**:

- **Find inconsistencies** reports what seems impossible or rare: a mother aged 70, a death before a birth, someone who would be their own ancestor. It changes nothing.
- **Remove unused items** lists the events, sources, places, media and notes that nothing uses any more, and removes those you choose.
- **Repair the tree** looks for what is damaged in the file: broken links between records, empty records, IDs used twice, media files not found. **Verify the tree** changes nothing: Saga shows you each correction it proposes, and the record it is about. It corrects only once you agree, and first makes a dated copy of the tree, which you can open.
