# Find and merge duplicates

[Guide](README.md) · [Français](../fr/doublons.md)

Duplicates mostly come from an import, or appear when two branches meet. Saga looks for them and proposes them; it merges nothing without your agreement.

## Duplicate people

1. Open **Tools**, then **Duplicate people**.
2. Keep the **Low** threshold to find the most pairs, then click **Run the search**. **High** shows only the strongest matches.
3. Choose a pair. The panel on the right says why Saga proposes it: what is the same, and what differs.

![The pairs of people to examine](../images/en/duplicate-people.webp)

4. Click **Compare and merge…**. At the top, choose the **Record kept**. Each record keeps its column; the coloured lines are those that differ.
5. On each line that has buttons, choose what you keep: the name, the ID, the birth, the death… For the birth and the death, Saga chooses the most precise date beforehand. One event stays, with the sources, notes and media of both; if its date or its place is missing, it takes that of the other. The date you set aside is not kept: when in doubt, choose **Keep both**.
6. Under **The other information**, untick what you do not want to take from the other record. When Saga writes **duplicate?**, it is often the same event: untick it to avoid having it twice. Saga unticks it by itself when the record kept already says everything.
7. Read **After the merge**, at the bottom, then click **Merge**.

![Two people compared](../images/en/merge-people.webp)

The parents, spouses and children of both people are attached to the one that stays, and the name not kept becomes an alternate name.

Two families are merged in the same way: the marriage is chosen there as the birth is here.

To merge two people Saga did not pair, open the sheet of one of them, click **•••**, then **Merge with…**. This is sometimes needed: "Jean-Baptiste" and "Jean Baptiste", for example, are not always paired.

**Two people of the same name are not always the same person.** In the past, a child was often given the name of a brother or sister who died young. When in doubt, do not merge.

## Duplicate records

One record can be cited several times: for the birth, for the father, for the mother…

1. Open **Tools**, then **Duplicate records**, and click **Search**.
2. Go through the tabs:

| Tab | What it shows |
|---|---|
| **Same record** | The same source, view, number, year and kind of record |
| **Same link** | Citations that lead to the same web page |
| **Record over several views** | A record cited view by view; the citation kept names all the views |
| **To check** | The same number, but something else differs or is missing |
| **Number missing** | The same view, without a record number: a view can hold several records |

3. Tick the citations that really are the same record, then click **Merge**. Their notes, images and links go to the first one ticked.

![Duplicate records](../images/en/duplicate-records.webp)

## Duplicate media

The same image can be several times in the tree: once for the birth, once more for the marriage it mentions… This tool keeps one of them, linked to all that the others showed.

**It puts the images together, never the records.** Two records on one view stay two records, each with its page, its number, its frame and its transcription.

1. Open **Tools**, then **Duplicate media**, and click **Search**.
2. The tab **Same image** shows the identical files, even under different names. Click the image that stays; untick a group to leave it as it is.
3. The tab **To check** shows the images that look alike, such as one view in two sizes. None is ticked there. Click **Compare large**, then **It is the same image** or **Different images**: in the latter case, Saga does not propose them again.
4. Read **Afterwards**, then click **Put together**.

![Duplicate media](../images/en/duplicate-media.webp)

A dated copy of the tree is made first. A frame drawn on several of these images is kept once; two different frames are both kept. The image that stays keeps its title.

No file is deleted from your disk. [Tidy the files](tidy-after-import.md) can put aside those Saga had made and the tree no longer uses.

## Go back

A merge is a single change: ⌘Z on a Mac or Ctrl+Z on Linux undoes it, as long as the tree stays open.
