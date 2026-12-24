# Records and media

[Guide](README.md) · [Français](../fr/actes-et-medias.md)

## Download the image of a record

When a citation holds the link to a record on the website of a supported archive, Saga can fetch its image and keep it in your tree.

1. Open **Sources**, and unfold the repository, then the register.
2. Choose the record. On the right, click **Download the record's image**.

![A record and its image](../images/en/record-image.webp)

**See at the archives** opens the page of the record in your browser.

| French departmental archives | Download by Saga |
|---|---|
| Aisne, Morbihan, Seine-Maritime | Yes |
| Nord | Yes, 10 images at most at a time |
| Loire-Atlantique | Yes, but the site may refuse |
| Oise, Vendée | No: save the image from your browser, then add it by hand |

If your citations have no links, start by [tidying the sources](tidy-after-import.md#tidy-the-sources).

## Download several records at once

1. In **Sources**, tick records, registers or a whole repository.
2. Click **Download the images**. The number in brackets is how many images there are to fetch.

![Several records ticked](../images/en/download-images.webp)

This is slow on purpose: Saga waits a few seconds between two requests, so as not to overload the archives' sites. You can go on working meanwhile, or stop: what is done stays done. At the end, a summary gives the records that failed.

Check each archive's conditions of reuse before you publish an image.

## Fetch the images still on the web

An imported tree may hold media that are only web addresses. In **Media**, **Download the web images** saves them on your computer, with the same pauses. The button only appears when there are images to fetch.

## Add your photographs and documents

- **To a person**: on their sheet, under **Photos and documents**, click **+ Document**.
- **To a record**: open the citation with **Edit**, then **+ Add an image**. You can add several, and choose the PDF an archive gives: Saga takes the image out of it.
- **To the tree**: in **Media**, click **+ Add files**. You attach them afterwards.

![The media of the tree](../images/en/media.webp)

The images of records linked to a person's events appear on their sheet, in the **Records** group. In **Media**, **Tag the images of records** gives them the tag "Record", to tell them from photographs.

![The records on a person's sheet](../images/en/person-records.webp)

On a group photograph, open the image and frame each person: Saga will know who is where.

## Where the images are

Saga does not copy the files you add: it remembers where they are. **If you move or rename a file, Saga no longer finds it.** In **Media**, the filter **File not found** shows those that are missing.

The simplest is to keep everything in one folder:

1. Put your photographs and documents in a folder, for example `Genealogy`.
2. In the Preferences, on the **Family Tree** page, choose it as the **Base media path**.

The images Saga downloads go to that folder too, in one subfolder per archive. Without this setting, they go to your Pictures folder.

## Read old handwriting

Saga can offer a first reading of a handwritten record, which you then correct. The reading happens on your computer: no image is sent over the Internet.

**Before the first time**, you have to download the reading model (4.2 GB): Preferences, **Reading records** page, then **Install**. This model is not made by Saga, and its licence allows research and evaluation only, with no commercial use. It has only been tried on a Mac with an Apple processor.

![Installing the reading model](../images/en/reading-model.webp)

1. Open the image of a record, then click **Read the handwriting**.
2. Frame one record only: on a double page, the model may leave a side out.
3. Fill in what you already know of the record (names, place, year): this helps the model.
4. After about half a minute, correct the text. Check the names, dates and ages above all: the model misreads them most.
5. Click **Keep the transcription**. It is saved with the image.

![The image of a record and its transcription](../images/en/media-panel.webp)
