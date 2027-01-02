# What is new in Saga

**English** · [Français](CHANGELOG.fr.md)

What changes for you from one version to the next, the latest first. The files to download are on the [releases page](https://github.com/guiyomh/saga-genealogy/releases).

## 0.5.0 (January 2027)

- **Saga writes and reads GEDCOM 7.0.** In **Import and export**, choose **GEDCOM**, then the version: 5.5.1, which almost every program reads, or 7.0, more complete but not much read yet. On the command line, `saga export` has the option `--gedcom-version`. On import, Saga recognises the version by itself: it used to lose the shared notes of a 7.0 file and say "GEDCOM version not supported". What it has no place for is kept in a note, and the report says so.
- **A GEDCOM file says more, and follows the standard more closely.** The transcriptions of your records are written in it as texts of their sources. The attributes of events, sources and images, the type of a union and the frames on images, which were lost, are there too, and Saga reads them back: a transcription comes back as one, no longer as a plain note. So does the box **This is not the record**. Another program may ignore what the standard has no place for.
- **The search of the archives of the Seine-Maritime opens already filled in**, with the commune, the kind of register, the kind of record and the years. Saga chooses between parish and civil registers from the year of the event.
- **An event in a hamlet without coordinates is on the map of the sheet**, at the commune that contains the hamlet. Move the mouse over the commune to see which hamlets it stands for. A place known only by its department stays off the map.
- **The AI assistant knows your To do list.** Ask it what is left to find in a branch, a generation or for a person. It can also add a task, tick it **Done** and note where you looked for a record, always with your agreement.
- **The AI assistant tells the record from a mere mention.** When it attaches a marriage record to the birth of the spouses or the death of a parent, it says that this is not their record, and theirs stay in **To do**. It can also correct it afterwards, always with your agreement.
- **The AI assistant works as a genealogist does.** Ask it to check a person, to read a record or to say what to look for next: it compares the tree with the images of the records, starts with what disagrees, and says for each fact whether it is proven, probable, to verify or contradicted, and why. A copy and its original count as one source, and the same name is never enough to link two people. Nothing to install: the method is in Saga, and Claude Code also has it as skills.
- **The AI assistant can write a note and add another name.** Ask it to add a note to a person or an event, or an alias or a married name found in a record, which stays cited beside the name. It adds without correcting what you wrote, always with your agreement.
- **This is not the record is now about one event only.** The box was about all the deaths of a citation: a death record that mentions another death was wrong for one or for the other. The window of the citation now has one box per person when there are several. What you had ticked stays. An image added to an event no longer goes to a source that only mentions it either.
- **What is private stays private in a GEDCOM file.** An export now marks what you have as private, and an import reads that mark, also when another program wrote it: a confidential person used to come in as public. What Saga did not understand of a private event goes to a private note. To leave private records out of the file altogether, still tick **Do not include records marked private**.
- **An import loses nobody any more when a file gives one number twice.** Of two people with the same number, Saga kept only the last. It keeps both, and the report names the one that got a new number.
- **Someone whose birth has a day but no year is no longer taken for dead.** Saga read "12 March" without a year as the year 0, so that person, perhaps living, stayed in an export without living people. Saga now looks at the baptism, then at the family. If you have shared such an export, look in it for people whose date of birth has no year.
- **Saving the page of a family, or merging two families or two people, no longer changes the main parents of a child.** For a child with several families of parents, adoptive ones for example, the family you had just changed went to the end of the list, and the tree and the Sosa numbers followed the other one. Saga cannot find the children already changed this way: if a branch looks wrong, check the parents on the page of the child.
- **"1er mars 1850", "le 12 mars 1850", "12 janv. 1850" and "12 aout 1850" are read as dates** when Saga is in French. They stayed a text, without a year. The dates already in your tree do not change: type them again to have them read.
- **Find inconsistencies reports a death before a birth when only the years are known**, such as born in 1850 and died in 1840. The same goes for a baptism and a burial. Two dates of the same year are not reported.
- **Deleting a citation or a family leaves no broken link.** A citation stayed on the address of a repository or on the image of a source.
- **Deleting a person no longer removes the mother of a family that is not theirs.** It could happen after an import, when the record of the person named that family by mistake.
- **The reports "Count by generation" and "Relationships" end when someone is, by mistake, their own ancestor.** They never finished. "Count by generation" now names the people concerned, so that you can correct their parents.
- **The "Hourglass" chart shows the spouses of the descendants**, beside each of them. They were missing: you saw the children without their other parent.
- **The "Relationships" and "Family lines" charts say when a year is not sure**, as the rest of Saga does: "~ 1850" for about 1850, "> 1911" for after 1911. Only the year was left. "Relationships" also shows a date written in words, such as "in the spring", when you ask for whole dates.
- **An age counted with a date "estimated between 1968 and 1978" goes from one year to the other.** The reports added 50 years on each side.
- **A date of eight figures, such as "03121850", is read** when you import a GEDCOM file: 3 December 1850. It became the year 3121850, without a warning. The trees already imported do not change.
- **An export no longer shows the wedding of someone living and private.** With both boxes ticked, the wedding and its date could still be in the file.
- **Compare with another tree** keeps private what the other person marked as private. A private date that completes one of your events makes that event private; you can make it public again.
- **Redo no longer erases what you did since.** If you change a person after an undo, Saga no longer offers to redo what would write over that change.
- **A date such as "12/03/1850" is read with the day first** when a GEDCOM file is imported: 12 March, no longer 3 December. The trees already imported do not change.
- **A date of the Islamic or Persian calendar** comes back as it was from a GEDCOM file, instead of becoming a date of our calendar, centuries away.
- **The search for duplicates shows every pair that is alike enough**, the most alike first. It kept only one other person for each, the least alike, and real duplicates could be missing. The list may be longer than before.
- **In French, "utérin" and "consanguin" are no longer swapped**: a half brother is "consanguin" through the father, "utérin" through the mother.
- **Repairing the tree can be undone**, like everything else. Saga offered to undo it, and nothing changed.
- **Repair the tree removes all the links to missing parents at once.** When the record of a person named several families of parents that are not in the tree, some were left, and the tree had to be repaired a second time.
- **Repair the tree takes care of your media files.** A file that was not found lost the fingerprint that tells it from another: it keeps it. A file changed since it was added is now announced once the repair is done. And correcting the type of a birth or a death no longer adds a useless note.
- **On the command line, the repair also counts the links to missing parents that it removed.** It could answer that there was no error when it had corrected some.
- **A very long line without any date no longer stops Saga**, even over several hundred generations.
- **In Dutch, cousins of different generations have their plural**, instead of an error.
- **When several people edit a tree, your sheet is saved** even if someone has just deleted an occupation or another event from it. An error message refused all you had typed.
- **Find inconsistencies reports too many children**, by the two limits of the tool, which had no effect.
- **A GeneWeb file comes in whole.** The import lost or misread part of the file: deaths without a date, so that someone dead could pass for living, separations, engagements, the second adoptive parent, the godmother, images, the birthplace of a child born elsewhere, and the events of the recent versions, with their witnesses. An older file with accents was refused. The report now says what was not understood, and a file that is empty or of another kind is refused. Trees already imported do not change: import the file again into a new tree to benefit from it.
- **The search finds a nickname, the first name used and every particle.** They had to be looked for with the rule **Name contains**. The list of the people finds "de la tour" too, no longer only "tour".
- **Sounds like compares each word of a name.** "jan" now also finds Jean Paul and Marie-Jeanne, and "oevrard" finds Œuvrard.
- **The Preferences explain how to connect an AI assistant to your tree.** A new page, **AI assistant**, gives the steps for Claude, Antigravity, OpenAI (Codex) and LM Studio, which runs the model on your computer. The text to copy already holds the location of your tree, and you choose whether the assistant only reads or also proposes changes.
- **Other names show at the top of the sheet.** The other names of a person (alias, married name…) are now under their tags, with their date and their source, no longer in a part **Names** at the bottom of the page. **+ Other name** adds one, the pencil changes it. The date and the type of the main name are changed with **Edit**.
- **The name stays in sight on a sheet.** When you scroll down the sheet of a person, a bar at the top keeps their name, their Sosa number, their generation, the state of their records, their sex, their ID and their tags.
- **One click is enough after a link.** On the sheet you edit, with a link just typed in the **Source** field of an event, the click on **+ Image**, **Paste a link** or **+ Witness** kept the link but did nothing else: you had to click again.
- **The AI assistant can frame a record on its image.** Ask it for example to "frame this record": it looks at the image, checks its frame, then proposes it to you. A record over two pages of one image gets both frames at once, and a misplaced frame can be corrected. Nothing is saved without your agreement.
- **The frame of a record that names nobody** can be drawn again and taken away from the image, like the others.

## 0.4.0 (December 2026)

- **You give yourself tasks about a person.** On their sheet, in the panel **To do**, **+ Task** replaces **+ Research note**: write what is to be done, choose the event concerned if you like, and tick **Done** when it is over. A task that is done is put away, not deleted. The notes you had written there become tasks.
- **The tasks are in the main list of To do**, at the generation of their person, under **Records and tasks** (formerly **To find**). Those about someone who is not an ancestor are there too, under **Other people**. **My searches** is now **My notes**.
- **A source is not always the record.** Beside each source of a birth, a marriage or a death, the box **This is not the record** keeps the source and puts the record back among those to be found, with the words "source found, record to be found". The window of the citation has the same box.
- Someone else's online tree ("Family tree of…") no longer counts as a record: your score may go down, and the records concerned come back in **To do**. Untick **This is not the record** if it is one all the same.
- **You give its link to a record already saved.** The window of a citation has a field **Link of the record**: paste the address of the archive's page there, and **Open the record ↗** appears on the person's sheet. If the address was already written in a note of the citation, it becomes that link, without being copied.
- **You open a record from its image.** At the right of the image, each record has its card, with the person, the event and the citation, all of which you can click. **Open record** opens the archive's page in your browser; if the record has no link yet, **Add the link** lets you paste it there. **Redraw the frame**, **Read the writing** and **Take off the image** are beside it, as icons. **Edit the media** shows the same cards, and its section **Citations** is now named **Source of the image**.
- **A record over two pages has two frames.** **Extend the frame to another page** lets you draw the rest, on the same image or on another one. **Read the writing** reads the frames in order.
- **Add a record shows the same card as beside an image**, with the person, the event, the source and the images. A record over several images keeps a frame on each, and the card says which are still to be framed. **Add an image**, **Take off the image**, **Add the link** and **Extend the frame to another page** are there too, before the record is saved.
- **The AI assistant saves the link of a record too**, when it adds a citation or corrects one. The address is written in the text you accept, and is added to the links already there.
- **Your files have a name that is easy to find.** Saga copies each image or document you add into the media folder of the tree, one folder for each surname, under a name such as "MOREAU Louis (I0123) - 1765 baptism - O0456.jpg". The images it downloads go the same way. Your own file does not move.
- **The images are beside your tree**, in a folder named “Saga Media”, and no longer in your Pictures folder. The Preferences show where they are and open the folder. When you choose another one, Saga offers to move the files there. It also offers it when a tree opens whose images are still in the Pictures folder.
- **Tidy the files**, a new tool, does the same for the files already in the tree, once it has shown you the list. Nothing is deleted: the former files Saga had made can be put aside in a folder, which you delete yourself.
- **The links to the departmental archives are up to date again.** That of the Oise led to a page that no longer exists; it opens the registers again. Twenty-one other departments whose site has changed have their new address too, among them the Ariège, the Loire, the Lot-et-Garonne, the Moselle, the Bas-Rhin and the Tarn-et-Garonne.
- **Duplicate media**, a new tool, finds the images that are several times in the tree and keeps one of each. The records stay apart, even on one view: each keeps its page, its number, its frame and its transcription. Saga shows you the images side by side, makes a copy of the tree first, and deletes no file.
- **The wheel is easier to read.** One very long given name no longer makes the text of its whole generation tiny: long names go over several lines, and only the few that still lack room are written smaller. The **Fan of ancestors** report gains from it too.
- **The images left on the web show again.** With Saga in another language than English, some images of an imported tree, known only by a web address, stayed empty in **Media**, and **Download the web images** did not offer them. It does now.
- **You find your images again in Media.** Each one has the name of the person, the record or the place it shows, instead of a file name or a web address. You keep those of a tag, and group them by family name, by year or by date added. The panel on the right shows the image, its tags and what it illustrates; it shows the file in the Finder or the Explorer, and opens the web page it comes from. Tick several to tag or delete them together, and in the viewer the arrows go from one image to the next. An image that a site refuses says so.
- **A long transcription is read beside its image.** The card of the record shows its first lines only; **Open the text** shows the whole of it, as wide and as large as you like. There you look for a name, copy the text, go from one uncertain word to the next and correct in place, with the image on the frame of the record.
- **The translation of a record is kept apart.** You read the original text, the translation, or both side by side. The texts that already hold their translation show this way with nothing changed in your tree. The AI assistant saves it apart too, and reading the handwriting again no longer erases it.
- **You choose the portrait of a person.** In **Edit**, a square at the right of the civil status takes a photo by a click or a drop, or one the tree already has. **Crop** frames the face without changing the photo; **Take off** leaves the person without a portrait and keeps the photo in **Photos and records**. On the sheet, the square **Photo** adds a photo too, or opens the portrait large. The image of a record is no longer used as a portrait in the charts and the books.
- **You zoom in the tree with two fingers.** On the trackpad, spread them to zoom in, bring them together to zoom out, in the tree and in the wheel. The place under the pointer stays where it is, also with ⌘ or Ctrl and the mouse's wheel.
- **Import a trace** replaces the tool for the images of an online tree, and now creates the people you do not have, with their dates, their places and their family links. For each person Saga does not recognise, it offers those of your tree who look like them, even under another name, as a wife may be. You can also look for someone else, create their record or add nothing. All of it is added, and undone, at once.
- **Saga no longer asks some sites for an image by itself.** The images still on the site of an archive or on a third-party family tree site are not fetched when you open **Media** or a sheet: they wait until you click **Download the web images** or **Download this image**.

## 0.3.3 (December 2026)

- **The year says what is not known of the date.** A death "after 1921" is written **> 1921** on a person's timeline, and no longer "1921"; "before" gives **< 1921**, "about" **~ 1921**, "between 1918 and 1921" **1918 / 1921**. The age follows the same rule ("> 46 years"), and the date in words is written after the name of a relative. The same signs are used on the sheets, in the tree, the search, **To do** and the books.
- **An event can concern several people.** In the window of an event, **+ Person concerned** puts it on someone else's sheet too, with its source and its images. It stays one event: what you change from one sheet changes on the other. **Delete…** names the sheets it is on, and offers to take it off this one only.
- A date of the French Republican calendar now gives the year of ours wherever Saga writes the year alone: 1803 for 3 nivôse an 12, and no longer "12".
- **You copy what Saga shows.** On a person's sheet and in the panel at the right of the lists, select a name, a date, a place or a note with the mouse, then press ⌘C (Ctrl+C on Windows and Linux). A double click takes a word. The name of a relative can be selected too, and still opens with a click.
- In **Link the browser**, the button **Copy** puts the code in the clipboard: all that is left is to paste it in the extension.
- **Your changes no longer go missing in silence.** When you leave the page of a person or a family with **‹ Back** or the Escape key without saving, Saga asks whether to save. If you go to another sheet or another section, it tells you that your changes are not saved, and keeps them for when you come back.
- **You know who is meant before you enrich a record.** When your browser sends a person, Saga writes the ID, the Sosa number, the years and the parents of the record it proposes. Leave the pointer on it to see the dates and places, the occupation, the spouses and the children. **Choose another record…** gives the same details, to tell apart two people of the same name.
- In the same window, **Their family** follows the order of the table above: **In your tree**, then **In the online tree**. You see which person of your tree matches each parent, spouse or child; what Saga will do is written underneath.
- **You say who each relative is.** When Saga hesitates, you answer on the line itself: **They are the same person**, **Create their record** or **Choose in your tree…**, without having to send their page.
- Saga recognises a relative whose name is written a little differently: "Rose Marie Lamber" and "Rose-Marie Lambert", married to the same person and born the same year, no longer make two records. Without years to be sure, it asks you.
- **A record is added on one screen.** **+ Record**, on a person's sheet, asks for the image (a file, the address of the record at the archives or an image of the tree), its frame, the source, the page and the number, and saves it all at once. **Another record on this view** keeps the image, the source and the page for the next person.
- **The same image is no longer added twice.** Saga recognises it by what it holds, even under another name or in another folder, uses it again and tells you.
- **An image shows the records it holds.** When you open it, you see each record with its person, and you correct its page, its number and its frame without going through the citation.
- **A record no longer brings up people of the same name.** When you had taken two people of one name from an online tree, they shared one citation "Family tree of…": an image put there showed the events of both. Each now has their own, with their years. Someone's tree is no longer shown as a record, and no longer receives the images of an event.
- **Take off this image**, under each record and each source of an image, takes it off the place where it was put by mistake. The image and the source stay in the tree.
- **Each record has its own transcription**, even when a view shows several. Those made already still show on their image; the new tool **Tidy the transcriptions** puts them with their records, once it has shown you the list and made a copy of the tree.
- **The search of the departmental archives opens already filled in for 23 departments**, in place of the Loire-Atlantique alone: the commune, the kind of record and the years are there, written as each site expects them. The outdated addresses of the Doubs, the Jura, the Marne, the Mayenne, the Meuse and the Hauts-de-Seine are corrected. The addresses you changed in the Preferences stay yours.
- **Saga looks for its new versions at each start**, as soon as it opens, then once a day while it stays open. Until now it asked once a day at most, and could stay silent about a version just out. If you had refused, nothing changes: Saga asks nothing of anyone.
- **The window of the start closes as soon as Saga is ready**, in place of staying three seconds in every case. It looks for a new version first, if you agreed to it, says what it found, then opens your tree. Without a connection, Saga opens all the same.
- The spaces typed by mistake before or after a given name, a surname, a prefix, a nickname, a title or a suffix are no longer saved. The names already in the tree do not change until you save their person again.
- **Tidy the sources** also tidies the records gathered under the mere name of an archive's website: each citation goes to the source of its register, from the link in its notes. A tab lists the citations left where they are, and why.
- Saga recognises the links of the present website of the Loire-Atlantique archives, those of nearly all the departmental archives and of Paris, the record pages of the State Archives of Belgium, and the addresses where "https://" is written twice. A Loire-Atlantique link you paste goes straight to the source of its register.
- **Search on other sites…** asks one of the sites of online trees a better question: the first given name, the department and the years around the event, in place of every given name and the commune without a year. Outside mainland France, the commune is still sent.
- **Send again**, in the browser extension, sends the person to Saga at the first click, even when your tree says it all already. Until now, the button went back to the screen before and sent nothing. When the person cannot be sent, the extension says so. This needs version 0.3.1 of the extension; Saga itself does not have to change.
- **The title of a source can be read again in the window of an event.** A title of some length was shown one letter per line; the buttons **Open the record**, **Edit** and **Take off** now go under the title when there is not enough room.

## 0.3.2 (December 2026)

- **A person's sheet shows their half-brothers and half-sisters.** Under the parents, **Other union of the father** or **Other union of the mother** lists the children that parent had with someone else, and names their other parent when known.
- **You can take an image off an event.** In an event, each image already saved has its line under **Source**, with **Take off**: the source and the image stay in the tree, and the other events that show it do not change.
- **Delete…** is in the window of a media too, no longer in the **Media** list only. Saga first says what uses it, and **Undo** brings it back.
- **The AI assistant saves while your tree is open in Saga.** You no longer have to close it: once you have accepted, the change appears at once in Saga, and **Undo** takes it back. If you are editing the same record, the assistant asks you to save or cancel first. Saga and the assistant's command must both be of this version.
- **Search on other sites…** recalls what the tree knows of the record: the exact date and the place, the parents, the spouse of a marriage. It is there to recognise the right record, and is not sent to the sites.
- In the same window, a date such as "after 1920" no longer shows a wrong year of birth or death beside the name.
- **Search on other sites…** proposes one more source to search by name, for a birth, a marriage or a death. It receives the first given name, the department and the years around the event, which find more than every given name and the commune. When the page of a person in an online tree cannot be opened, for want of an identifier, a line says so.
- On a person's sheet, the button **+ Search** of the panel **To do** is now **+ Research note**: it writes a note, and searches nothing by itself.
- **When you merge two people, you choose the birth and the death on their line**, as you do the name; and the marriage, when you merge two families. Saga chooses the most precise date beforehand, combines the sources, notes and media of the two events, and takes from the other the place that is missing. **Keep both** remains possible. Each record keeps its column, boxes to tick replace **+ Add** and **Ignore**, and the foot of the window always shows what the merge will give.
- **The people you share your tree with can add images to it**, when you let them change it: photographs, scans of records and PDF files, up to 100 MB each. The files go to the computer that shares, with the other images of the tree. Both computers must have this version of Saga.

## 0.3.1 (December 2026)

- **Search on other sites…** opens the registers of the Loire-Atlantique archives at their new address, with the commune, the kind of record and the years already filled in. The former address led to a page that no longer exists.
- The registers of 23 other departments, overseas ones included, have new addresses too: the former ones no longer opened. For Corsica, Savoie and the Vendée, it is the front page of the archives.
- **You can correct the address of departmental archives.** The new page **Departmental archives** of the Preferences lists them all: **Edit** puts your address in place of Saga's, and an update never touches it.
- **The PDF of an archive gives its image wherever you add it to a record.** **+ Image**, in the window of an event, kept the PDF as it was, without a preview: Saga now takes the image out of it, as it does from the citation. The PDFs of the archives of the Vendée, whose image was not found, are read too. A PDF already added stays as it is: add it again to have its image.

## 0.3.0 (December 2026)

Your trees, settings and filters of version 0.2.0 are kept as they are. If several computers share a tree, update them all: they need the same version of Saga.

- **Saga tells you when a new version is out.** **Check for Updates…**, in the Saga menu on a Mac and in the menu ••• at the foot of the left column everywhere, says what the new version changes, downloads the right file in your browser and shows the steps to install it.
- Saga can also check by itself, once a day, at the start: it asks you once, and does nothing before you say yes. A notice in the left column then announces the new version; its cross hides it until the next one. The choice is in the Preferences, on the **General** page. Nothing of your tree is sent.
- The browser extension now talks **directly to Saga**. On the page of a person, in an online tree, it tells you whether they are already in your tree and what that source says more. One click sends them to Saga, which offers to enrich their record or to create it, with their parents, spouses, children, photographs and records; nothing is written before you agree. To begin, open **Tools**, then **Link the browser**. Recording several people into a file is still there, under the name of "trace".
- It takes **any tree you can read** on a supported site, no longer yours alone. It also keeps what the page says of the people: dates, places, occupation, parents, spouses and children. **Compare with another tree** reads its file too and lets you choose what you take. Update the extension (0.3.0).
- It reads people from **several sites of online trees**: the guide lists them.
- It also exists for **Chrome**, and has a new name. If a site refuses an image, it remembers it after a restart and waits for you to click **Try again**.
- **Search on other sites…**, in the menu ••• of a person, opens in your browser a search already filled in on Filae, Geneanet and Retronews, the front page of Gallica with the name to paste, and the page of the registers of the department. Beside an event without a source, **Search for this record** does the same for that record. You see what is sent before anything leaves, and you choose or add sites in the Preferences.
- **The record of a marriage, a civil union or any other union is about both spouses.** The frame you draw for one stands for the other: the image names both, and each sheet shows the record cropped to the frame. Frames already drawn count too.
- What is attached to a union itself, such as a photograph of the couple, appears on the sheet of both spouses, and no longer on the family's page only.
- **To do**, in the menu on the left, tells how much of your tree is proven: a score for your direct ancestors and for each branch, the birth, marriage and death records still to be found, the nearest generations first, and the lines that stop. **Search for it ›** opens the search for that record on other sites, already filled in.
- **Write a note** keeps where you have looked and what it gave, with the day. A record marked **Not found** goes to the bottom of the list. On a person's sheet, the panel **To do** shows the same records, and **+ Search** adds anything else you look for about them. These notes are "To Do" notes of the tree: Gramps reads them after an export.
- **You choose when a record is complete**: sourced, with its image downloaded, transcribed, or with its people identified. The choice is in the Preferences, on the **This tree** page, and is kept with the tree.
- The dots of the list of people, and those of the printed charts, follow this choice. They now count the birth, marriage and death records that are missing from the tree too, a baptism or a burial standing for the record of a birth or a death: some dots may change colour. On the sheet, a tag beside the Sosa number replaces the box "Civil status".

### Corrections

- The **Edit** button of a person's page is translated.
- **Compare with another tree** no longer ticks an image for a record that already has one in your tree: you choose.
- In the image viewer, the link that frames a person with a long name no longer runs out of the panel.
- **The history of places** is asked of Wikidata's new search service: the old one, which closes in June 2027, refused nearly everything Saga asked. If Wikidata one day asks to wait, the message gives the hour and the day to run the search again, instead of a wait without a date.
- A source or citation whose save was refused, then saved again, no longer has its note twice.
- A tree that an import could not read stays open as it was, where it could be left empty and locked.
- **Check and Repair** that stops on an error changes nothing; before, half of its corrections could be written by the next change.
- **Undo** that fails leaves the change to undo, and says so.
- A tree closed by an error is no longer left locked.
- A record that cannot be read is reported as an error of the file, not as a missing record.
- If Saga cannot read a part of the open tree, a red band says so at once at the top of the window, with the error. Before, the list was only shorter, and the error came out when the tree was closed.
- Someone taken out of a shared tree is told so when they save, instead of "the connection is lost".
- The settings of sharing (`sharing.json`) that cannot be read are kept aside instead of being replaced by empty ones.
- On the command line, a report asked with 0 generations is made with one; an export, a report or a tool that fails ends the command with code 1, so that a script can tell.

### Safety

- The images handed to the handwriting reader are copied in a file that only you can read.
- The libraries Saga uses to encrypt a shared tree and to read XML files are updated for the flaws known in them.
- Saga only asks for web addresses (`http`, `https`), and bounds what it accepts from another computer, from an assistant and from the handwriting reader.

## 0.2.0 (December 2026)

Your trees, settings and filters of version 0.1.0 are kept as they are.

### Working with others

- **Work together on one tree.** One computer shares its tree, and the others at home join it with an address and a code. Everyone sees at once what the others change, and a record being edited is locked for them. All the computers need the same version of Saga.
- **Compare with another tree.** Saga reads a cousin's tree, shows what it has that yours does not, and adds only what you tick.
- **Ask an AI assistant.** Claude Code can search your tree, read the image of a record and prepare corrections, which you accept or refuse. It is optional, and what it reads is sent to the company that runs it.

### People and unions

- The sheet of a person is a single page: family, life, places, photos and records, and link with the home person.
- A person is edited on a single page, and so is a union. To cite a record, paste its web address.
- **With history** shows the wars, epidemics and revolutions the person lived through, from Wikidata.
- Tags are added from the sheet. The title, the nickname, the attributes and the private mark now show there.

### Tree and map

- The tree can also stand upright, or become a **Wheel** of ancestors, and **Search for a person…** finds someone in it.
- In **Places**, the **Migrations** tab shows where your ancestors lived, year after year.

### Tidying and checking

- The list of tools is shorter, and sorted by what you want to do.
- **Correct the names** writes all the names the same way, such as "MOREAU" and "moreau" as "Moreau".
- Several places can be merged, deleted or moved at once, and Saga proposes those that look alike.
- **Repair the tree** shows each correction before making it, and copies the tree first.
- **Add the images from Geneanet** puts in your tree the photos and records kept by Saga's Firefox extension. The extension is installed apart, see the guide.

### Images, reports and settings

- Every image opens in the same viewer, which can also turn it.
- The reports are sorted by subject: one person, their ancestors, their descendants, one family, the whole tree.
- The Preferences are in six pages.
- Dates are written with the month in letters, "9 June 1893", until you choose another format.
- Undo, Redo and a menu are at the foot of the left column, which was missed most on Windows and Linux.

### Safer

- A backup is now a `.saga` tree that you open directly. Saga keeps the last ten automatic backups of each tree and deletes the older ones.
- An import goes into a new tree, unless you choose the open one; Saga then makes a copy of it first.
- Before a deletion, Saga asks a single question, which names what you delete and what uses it.

### Fixed

- Closing the window with its button left the tree locked and made no backup.
- The date format chosen in the Preferences was forgotten at the next start.
- The age at death was rounded up: someone who died at 73 years and 7 months was "74 years" old.
- The list of languages showed only eight of them. They are all there, and the one you chose is ticked.
- The filters of the lists did not find a name written without its accents or in another order.

## 0.1.0 (24 December 2026)

The first version, for Mac, Windows and Linux: build a tree or import one, find the duplicates, keep the records and their images, print trees, sheets and family books.
