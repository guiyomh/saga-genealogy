<p align="center">
  <img src="crates/saga-app/assets/icons/saga-logo.svg" alt="" width="112">
</p>

<h1 align="center">Saga Genealogy</h1>

<p align="center">Your family's history, on your own computer.</p>

<p align="center"><b>English</b> · <a href="README.fr.md">Français</a></p>

![A person's sheet in Saga](docs/guide/images/en/person.webp)

Saga is a free program for Mac, Windows and Linux to build your family tree and keep the proof of what you find.

- **Your tree is yours.** It is a file on your computer: no account, no subscription.
- **Bring what you already have** from Geneanet, Gramps or another genealogy program, and leave just as easily.
- **Tidy up**: find people and records entered twice, and put sources and places in order.
- **Keep the records**: fetch their images from several French departmental archives, and read old handwriting with a little help.
- **Share it**: wall charts, sheets and complete family books, ready to print.

## Download and install

Take the latest version on the [releases page](https://github.com/guiyomh/saga-genealogy/releases). What changes from one to the next is in [What is new](CHANGELOG.md).

| Your computer | The file to choose |
|---|---|
| Mac with an Apple processor (M1 or later) | `Saga-….dmg` |
| Windows 10 or 11 | `Saga-…-setup.exe` |
| Ubuntu 24.04 or later, Debian 13 or later | `saga-genealogy_…_amd64.deb` |

**On a Mac**, drag Saga to the Applications folder. The first time, macOS refuses to open it: go to **System Settings**, **Privacy & Security**, then click **Open Anyway**.

**On Windows**, open the file. The first time, Windows warns you: click **More info**, then **Run anyway**.

**On Ubuntu and Debian**, run `sudo apt install ./saga-genealogy_*_amd64.deb` in the folder of the file.

[Installation step by step](docs/guide/en/install.md)

## First steps

![Saga's welcome screen](docs/guide/images/en/welcome.webp)

**You are starting from scratch.** Click **New Family Tree…**, choose where to save the file, then **+ Add the first person**. From their sheet, **Add…** gives them parents, a spouse, children and events.

**You already have a tree.** Export it from your program or website as GEDCOM (`.ged`) or Gramps XML (`.gramps`), then click **Import…** in Saga.

**You just want to look.** Click **Open the demonstration tree**: a fictional family of 2,157 people, for you to try anything on.

[First steps in detail](docs/guide/en/first-steps.md) · [Import and export](docs/guide/en/import-export.md)

## The essentials

### Remove duplicates

In **Tools**, **Duplicate people** proposes pairs that look alike. You compare them side by side, choose what to keep, and merge. A mistake? Undo it. **Duplicate records** does the same for records.

![Two people compared before a merge](docs/guide/images/en/merge-people.webp)

[Find and merge duplicates](docs/guide/en/duplicates.md) · [Tidy up after an import](docs/guide/en/tidy-after-import.md)

### Download records and media

In **Sources**, choose a record and click **Download the record's image**, or tick several to fetch them together. This works with the archives of the Aisne, the Morbihan, the Nord and the Seine-Maritime; the site of Loire-Atlantique may refuse. You can add images from anywhere else by hand.

![A record and its image](docs/guide/images/en/record-image.webp)

[Records and media](docs/guide/en/records-and-media.md)

### Print a chart or a book

In **Reports**, choose a chart, a sheet or a list, and export it as PDF. **+ New book** puts together a family book, with its cover and table of contents.

![A fan chart](docs/guide/images/en/fan-chart.webp)

[Reports, charts and books](docs/guide/en/reports-and-books.md)

### Ask an AI assistant

Connect Claude Code to your tree: it searches for what you ask, reads the image of a record and prepares corrections, which you accept or refuse. It is optional, and what it reads is sent to the company that runs it.

[Work with an AI assistant](docs/guide/en/ai-assistant.md)

### Work together

Share your tree with the other computers at home: each person edits it from their own, and sees at once what the others do.

[Work together on one tree](docs/guide/en/working-together.md)

### Protect your work

Saga saves each change at once, and makes a backup when you close a tree that has changed. Still, copy your tree and your images to another disk from time to time.

[Settings and backups](docs/guide/en/settings-and-backups.md)

**[Read the whole guide](docs/guide/en/README.md)**

## Good to know

- Saga is young: keep a copy of your tree in another format, for example a `.gramps` export.
- There is no version yet for Macs with an Intel processor.
- An exported tree holds living people too, unless you tick the box that leaves them out. Think of it before you publish or send it.
- The model that reads old handwriting is a separate download, whose licence allows research and evaluation only.

A problem, an idea? Write on the [issues page](https://github.com/guiyomh/saga-genealogy/issues), without attaching your tree: that page is public.

## Contribute

Saga is written in Rust, and its core comes from [Gramps](https://gramps-project.org). To build it from its source code or take part, read [CONTRIBUTING.md](CONTRIBUTING.md).

## Support Saga

Saga is free and stays free: no paid version, no feature held back. If it helps you, you can support the time spent on it with a one-time or monthly donation on [GitHub Sponsors](https://github.com/sponsors/guiyomh).

You can also help without paying: talk about Saga to other genealogists, or tell us what gets in your way on the [issues page](https://github.com/guiyomh/saga-genealogy/issues).

## License

Saga is free software, under the GNU Affero General Public License, version 3 ([LICENSE](LICENSE)). It derives from Gramps, which is licensed under the GNU General Public License, version 2 or later; see [NOTICE](NOTICE).
