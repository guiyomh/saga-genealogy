# Import and export

[Guide](README.md) · [Français](../fr/importer-exporter.md)

![The Import and export screen](../images/en/import-export.webp)

## Bring an existing tree

First ask your current program or website to export your tree in one of these formats:

| File | Where it comes from | Good to know |
|---|---|---|
| `.gramps` | Gramps | The most complete: the whole tree goes into Saga |
| `.ged` (GEDCOM) | Geneanet, Heredis and almost every program | The common exchange format, read in versions 5.5.1 and 7.0; each program puts more or less detail in it |
| `.gw` | GeneWeb | |

Gramps' `.gpkg` packages are not read yet: in Gramps, export as Gramps XML instead.

Then, in Saga:

1. On the welcome screen, click **Import…**, or drop the file in the dashed frame.
2. Choose where to save the new tree.
3. Read the report: what the file brought, then the points to examine.
4. Click **Open the imported tree**.

**Always start by importing into a new tree.** In **Import and export**, this is the choice offered: **Into a new tree**. The choice **Into this tree** adds the file to the open tree: this is useful to join a branch, but such an import cannot be undone. So Saga asks you to confirm, then first makes a copy of the tree as it is; the report of the import says where it is. To go back, open that copy.

A tree file holds the location of the photographs, not the photographs. Copy their folder to the computer too, then tell Saga where it is: see [Where the images are](records-and-media.md#where-the-images-are).

After an import, two pages will help: [Tidy up after an import](tidy-after-import.md) and [Find and merge duplicates](duplicates.md).

## Export your tree

1. Open **Import and export**. The export is on the right.
2. Choose the format: **Gramps** for a complete copy or to go to Gramps, **GEDCOM** for a website or another program.
3. With GEDCOM, choose the **Version of GEDCOM**. Almost every program and site reads **5.5.1**. **7.0** is more complete, but few programs read it yet: check that the other one accepts it.
4. Choose the content: the whole tree, or only the ancestors of the person shown.
5. Click **Export…**.

A GEDCOM file follows the standard of its version, and the transcriptions of your records are written in it as texts of their sources. What the standard has no place for (the other attributes, the type of a union, the frame of a record on an image) is there too, in entries that Saga reads back; another program may ignore them. It has neither the tags nor the other names and the type of a place: for a copy that keeps everything, choose **Gramps**.

**Before you publish or send a tree**, tick **Do not include living people** and **Do not include records marked private**. These boxes are not ticked at first: without them, the file holds everyone, the living included. What is private is then marked as such, but any program that opens the file can read it.

Version 7.0 has a place for more: the witnesses, the time of an event, the attributes of a family, the frame of a record on an image. Another program that reads 7.0 understands them too. Neither version has a word to say that a text is a transcription: only Saga knows it as one.

For Geneanet, choose GEDCOM 5.5.1, keep the witnesses as associations and leave out living people.
