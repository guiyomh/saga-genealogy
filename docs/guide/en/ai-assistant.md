# Work with an AI assistant

[Guide](README.md) · [Français](../fr/assistant-ia.md)

You can ask an assistant such as Claude to search your tree, read the image of a record and prepare corrections. Nothing is saved without your agreement.

This is optional: unless you set it up, Saga sends nothing to an assistant.

> Since version 0.2.0.

## What the assistant can do

- **Search**: people, families, events, records and media. For example, the records that have no number.
- **Read the image of a record** kept in your tree, and tell you what it finds there.
- **Read your [To do](records-and-media.md#keep-track-of-the-records-to-find) list**: the records to find or to finish, your tasks and the score, for the whole tree, a branch, a generation or a person.
- **Keep that list**: add a task, tick it **Done**, note where you looked for a record or that it is **Not found**.
- **Add and correct**: people, families, events, sources, citations, media, transcriptions and their translations.
- **Add a note** to a person or an event, **and another name** to a person: an alias, a married name, with the record that gives it. It does not correct the notes and other names already there. The note of an event is read in the list of events, not on the person's sheet. This comes with the next version.
- **Say whether a source is the record or only mentions it.** A marriage record also tells the birth of the spouses: the assistant attaches it to these births without calling them found, and their records stay in **To do**. This comes with the next version.
- **Frame a record** on its image, to show where it is among the others. It can also correct a frame, but not take it away. This comes with the next version.
- **Check a person**, which means comparing their sheet with the images of the records, and **propose the next record to look for**. This comes with the next version: see [Know what is proven](#know-what-is-proven).

It cannot delete, merge, replace a parent or create a place. You do that in Saga.

## What you show it

Your tree stays on your computer, but **what the assistant reads to answer you, images included, is sent to the company that runs it**: Anthropic for Claude, Google for Antigravity, OpenAI for Codex. Read their terms before you start. With LM Studio, the model works on your computer, and what it reads of your tree is sent to no company.

Living people and private records are hidden from it. In the **To do** list, it only learns how many lines are about them; the score is the one on your screen. Take care: the name of a living person written in a text, such as an ancestor's note or the title of an image, or visible in an image, is not.

## What you need

One of these assistants, installed on your computer:

- **Claude Code**, with which this was tried. Follow its [installation page](https://code.claude.com/docs/en/setup). You need an Anthropic account that gives access to it: Claude's free plan is not enough.
- **The Claude app** for computers.
- **Antigravity**, from Google.
- **Codex**, from OpenAI. The ChatGPT app for computers shares its setting.
- **LM Studio**, which runs a model on your computer. It takes a powerful machine, and a small model is wrong more often.

Claude, ChatGPT and Gemini cannot open a tree that sits on your computer when you use them on a phone or in a browser.

## Connect the assistant to your tree

You do this only once.

1. Open your tree in Saga, then **Preferences** and **AI assistant**.
2. Choose your assistant, and what it may do: **Read only** or **Read and propose changes**.
3. Follow the steps of the page. **Copy** takes the text, in which the location of Saga and that of your tree are already written.

Saga changes nothing in the other programs: you paste the text yourself.

> The page **AI assistant** comes with the next version. With an older one, follow "By hand" below.

The steps of the assistants other than Claude Code come from their documentation. We have not tried them yet: [tell us](https://github.com/guiyomh/saga-genealogy/issues) if one does not work.

### By hand, with Claude Code

Open Saga at least once before.

1. Open the Terminal, or PowerShell on Windows.
2. Copy the line for your computer, replacing `path/to/my tree.saga` with the location of your tree. Keep the quotation marks.
3. Press Enter.

**On a Mac**, with Saga in the Applications folder:

```bash
claude mcp add --scope user saga -- /Applications/Saga.app/Contents/MacOS/saga mcp --write "path/to/my tree.saga"
```

**On Ubuntu and Debian**:

```bash
claude mcp add --scope user saga -- saga mcp --write "path/to/my tree.saga"
```

**On Windows**:

```powershell
claude mcp add --scope user saga '--' "$env:LOCALAPPDATA\Programs\Saga\saga.exe" mcp --write "path\to\my tree.saga"
```

To get the location right on a Mac, type the line up to `--write` and a space, then drag the file of the tree into the Terminal window: its path writes itself, with no quotation marks to add.

**To let the assistant read without being able to change anything**, leave `--write` out of the line, or choose **Read only** in the Preferences.

To check, type `claude`, then `/mcp`: **saga** must be in the list.

## Ask your questions

Type `claude` in the Terminal, then write as you would to a person:

- "In Saga, which birth records have no number?"
- "Read the image of Jeanne Moreau's birth record and propose its number."
- "Add the occupation this record gives."
- "What is left to do in the Moreau branch?"
- "Which records do I still need for my great-grandparents?"
- "Add a task to Henri Moreau: ask for his military record."
- "I looked for his death in Laon from 1900 to 1910 and found nothing: note it."
- "Frame this record on its image."
- "Attach this marriage record to every event it mentions."
- "This source is not the birth record, it only mentions it: correct that."
- "This record calls her Lisette: add it to her other names."
- "Add a note to her death: the record says that she died in the almshouse."
- "Add the link of the record to the citation of the 1872 census:" followed by the address of the archive's page.
- "Which children of this family have no baptism record?"
- "Check the sheet of Henri Moreau: what is proven?"
- "Which record should I look for next to go further back in the Moreau branch?"

The assistant also asks for permission to use the tools that search and prepare. You can allow them once and for all, except `save_changes`, the one that saves.

A record to find is not ticked **Done**: it leaves the list once it has its source. Give the assistant the source you found, and it prepares the citation.

> The **To do** list comes with the next version.

**Check what it reads.** An assistant is sometimes wrong with confidence, above all about names, dates and old handwriting. Compare with the image before you accept. A frame can be misplaced too: look at it in Saga once it is saved. You can undo it, or draw it again yourself.

## Know what is proven

> This comes with the next version.

When it checks a person, reads a record or looks for what to do next, the assistant follows the method Saga gives it. For each fact it says:

- **Proven**: it read the record of the event on its image, or two independent sources agree. It is about this very person, and nothing contradicts it.
- **Probable**: the source is a good one, but not the record. Another record mentions it, or it has only seen a transcription or an index.
- **To verify**: no source, an online tree, a doubtful reading, a record that may be someone else's.
- **Contradicted**: your tree says something else than the record, or two sources disagree. It gives you both.

A copy and the record it comes from count as one source. These grades are in its answer: they are not written in your tree.

Some assistants can also search the web. Saga tells them to ask you before they send a name or a date of your tree to a site.

There is nothing to install. In Claude Code, from its version 2.1.331, you can also type `/saga:check-person`, `/saga:read-record` or `/saga:find-next-record`. It may ask for your permission before it reads the method. If these commands do not appear, just ask your question: the assistant has the same method another way.

This method helps the assistant, it does not make it infallible: a wrong reading can make it say "proven" when it is not.

## Accept a change

1. The assistant prepares the change and tells you what will be different. Your tree has not changed yet.
2. The assistant asks for permission to save. The exact text of each change is shown. Read it, then accept or refuse.
3. If the tree is open in Saga, the change appears there at once, with a message at the bottom of the window. **Undo** takes it back, as it does what you do yourself. The tree may also be closed.

**If you are editing the same record in Saga**, nothing is saved: the assistant asks you to save or cancel it first, so that neither of you erases the work of the other.

**If the assistant says that Saga does not answer**, the open window is of an older version: quit Saga and open it again after the update, or close the tree while you save.

Before the first change of each session, Saga copies your tree to a dated file, next to it or in the backup folder of your Preferences. **To go further back**, after you have closed Saga for example, open that copy in Saga. These copies add up: delete the old ones when you no longer need them.

**Never let the assistant save without asking you**: your agreement is what protects the tree. An assistant may offer to allow a tool for good. Never do it for the one that saves, `save_changes`, nor set the assistant to accept everything.

## Change trees or what it may do, or stop

The assistant sees only the tree you gave it, even if you open another one in Saga. To choose another, or to go from **Read and propose changes** to **Read only**, first disconnect it. Without this, pasting the new line may change nothing:

- **Claude Code**: type `claude mcp remove --scope user saga`.
- **Codex**: type `codex mcp remove saga`.
- **Claude app, Antigravity and LM Studio**: take the part `"saga"` out of the file where you pasted it, then quit the program completely and open it again: until then, it may keep its access.

Close the conversations of Claude Code and Codex that were open: they may keep their access until then.

Then follow the page **AI assistant** again, with the tree you want open, or "By hand" with an older version of Saga. To stop, do not connect it again. Your tree is not touched.

## Show living or private people too

In the line you copied, add `--with-living` after `mcp` for living people, `--with-private` for private records. In the text of a file, each goes between quotation marks, with its comma: `"mcp", "--with-living",`. Their information then goes to the assistant's company too: ask the people concerned for their agreement.

## With another assistant

Saga follows a rule shared by several assistants, the "Model Context Protocol" (MCP). Others than those of the page **AI assistant** can therefore use it, if they can start a program of your computer. Ollama alone is not enough: it runs a model, and another program must connect it to your tree.
