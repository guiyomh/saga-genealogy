# Settings and backups

[Guide](README.md) · [Français](../fr/reglages-et-sauvegardes.md)

The Preferences open with ⌘, on a Mac and Ctrl+, on Linux.

They hold nine pages: **General** (language, updates, backups), **Display** (how names, dates and places are written, symbols, colours), **Entry** (what Saga proposes for a new date, a child, a union), **This tree** (home person, folder of the images, records to find, researcher, ID formats), **Reading records**, **Search sites**, **Departmental archives**, **AI assistant** (connect [an assistant](ai-assistant.md) to your tree) and **Advanced** (calculation limits, replacement texts, warnings, import). Every change is saved at once.

## Back up your tree

Saga saves every change at once: there is no "Save" button for the tree.

It also makes backups. By default, when you close a tree that has changed, a dated copy is written next to it. In the Preferences, on the **General** page, you can ask for more frequent ones, or put them in another folder.

![The backup settings](../images/en/backups.webp)

A backup on the same disk does not protect you from a failure. From time to time, copy to an external disk:

- the file of the tree (`.saga`), once the tree is closed;
- or a backup, which is a `.saga` file too, with the date in its name;
- the folder of your photographs and records: the backups do not hold the images.

**To go back to a backup**, open it like any tree. Saga keeps the last ten automatic backups of a tree and removes the older ones. It removes neither a backup that you opened again, nor those of **Repair the tree**. For a file that Gramps can read, [export the tree](import-export.md).

## Change the language

In the Preferences, on the **General** page, untick **Follow the system's language** and choose a language: scroll the list, or type the first letters of its name. A tick marks the language chosen. The change applies the next time Saga starts. For now, Saga's own texts exist in French and English only; those that come from Gramps are translated into more than thirty languages.

## Choose how names and dates are written

In the Preferences, on the **Display** page, choose how names and dates are shown. Until you choose, Saga writes dates with the month in letters, `9 June 1893`, in the lists as on the sheets; you may prefer `1893-06-09`.

## Choose the search sites

In the Preferences, page **Search sites**, tick the sites that [**Search on other sites…**](records-and-media.md#search-for-a-record-on-other-sites) proposes.

To add your own, the site of a genealogy society for instance:

1. Search for someone on that site, then copy the address of the page of results.
2. In Saga, click **Add a site**, give it a name and paste the address.
3. In the address, select the name you had searched for, then click **Surname**: `%(surname)s` takes its place. Do the same for the given names and the years.
4. Check the example, then click **Save**.

**Import a list…** takes a CSV file of WebSearch, an addon of Gramps. Saga keeps only its searches for people and places.

## Correct the address of departmental archives

The website of an archive sometimes changes its address. In the Preferences, page **Departmental archives**:

1. Type the name or the number of the department, then click **Edit** on its line.
2. Paste the address of the page of its registers.
3. If the site writes your search in its address, select the commune in it, then click **Commune**. Do the same for the years and the kind of record.
4. Click **Save**.

An update of Saga never touches your addresses. To take Saga's again, click **Edit**, then **Go back to Saga's address**. Untick **Propose the archives of the place** if you do not want these lines in the search.

## "Break lock?"

Saga locks a tree while it is open, with a small `.sagalock` file beside it. If the computer stopped suddenly, the lock stays, and Saga asks you about it the next time.

- If the tree is not open anywhere else, choose **Break lock**.
- If it is open in another window or on another computer, choose **Cancel**: opening it twice can damage it.

## What Saga sends over the Internet

Your tree stays on your computer. Saga goes to the Internet only to:

- download the images of records, when you ask for them;
- show the media whose address is on the web, as soon as you open **Media** or a sheet (except those of the archives' sites and of Geneanet, which wait until you click **Download the web images** or **Download this image**);
- show the maps, which come from OpenStreetMap;
- look places up on Wikidata, with their name and code only;
- look up the history of places on Wikidata, with their code, or the name of the country or region when they have none, when you ask for it;
- download the reading model, if you ask for it.

**Search on other sites…** opens your browser: the site you choose then receives the name, the place and the years shown in the window, and nothing before you click **Open**.

If you connect an [AI assistant](ai-assistant.md) to your tree yourself, what it reads, images included, is sent to the company that runs it, except with a model installed on your computer.

## A problem, an idea?

Write to us on the [issues page](https://github.com/guiyomh/saga-genealogy/issues). Do not attach your tree: that page is public.
