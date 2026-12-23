# Reading the handwriting of a record

A Saga addition, at the user's request (2026-12-23): Gramps 6.0.8 has no such feature. The image of a record is read by a model that runs on the user's computer; the user corrects the text and keeps it as a transcription note. No account, no cost per page, and no image leaves the computer. An online model stays possible later, as an option.

## The model

CHURRO (`stanford-oval/churro-3B` on Hugging Face), a model of 3 billion parameters trained by Stanford on historical documents, run by llama.cpp's `llama-mtmd-cli` (build b13662 for the test). The files are a conversion by a third party, `mradermacher/churro-3B-GGUF`: `churro-3B.Q8_0.gguf` (3.3 GB) and `churro-3B.mmproj-Q8_0.gguf` (0.8 GB).

What it gave on a double page of a civil register of 1877, on a Mac M5 with 16 GB of memory; the errors are counted against a reading by Claude:

| Image | Time | Words wrong or missing |
|---|---|---|
| One record | 9 s | 15% |
| The same, told the commune, the department and the mayor's name | 11 s | 10% |
| Left page | 33 s | 7% |
| Right page | 31 s | 17%, half of it the margin, left out |
| The double page | 46 s | the left page is missing |

The errors often fall on names, dates and ages, so the text is always a draft to correct. The context helps when it is written as a register says it ("Commune de Villeneuve, département de l'Yonne, 1850"), less as a bare list.

**Its licence is not settled**: the Qwen Research License allows use "for research or evaluation purposes only" and does not say whether personal genealogy is one. Saga does not distribute the model. Before a release that offers it, ask its authors or choose a model with a free licence.

## Decisions

- **A program apart, not a library** (user's decision, 2026-12-23): Saga starts llama.cpp's compiled program for one image. The library (`llama-cpp-2`) would compile C++ with Saga and need `cmake`. The program must be supplied for each system.
- **What the tree knows of the record is given to the model, names included** (user's idea, 2026-12-23): the place, the year, the type of the record, the person and the parents, when they are known. The names correct the reading, but the model can copy one that looks like what is written, so the screen says which names were given and shows where the reading without them differs. Tried on one birth record, whose surname is misread without help:

| Given | Read |
|---|---|
| The type of the record alone | the same misreading |
| The person and the father, right | the surname right, but the next line of the margin run into the name |
| Other people altogether | not copied |
| The right surname with other given names | the surname right, the other given names not copied |
| A surname that looks like the one written | copied, and wrong |

- **Nothing is written in the tree without the user**: the text is shown beside the image, corrected, then kept.

## Steps

1. **The engine** (done): the crate `saga-transcribe` and the command `saga transcribe IMAGE --model FOLDER --context TEXT`.
2. **The model's installation**: the download in `saga-net`, written to the disk as it comes, resumed after a break, checked by its SHA-256; a panel of the Preferences with the size, the licence and a button to remove it. The engine already looks in the folder `transcribe` of Saga's data.
3. **The screen**: a button in the document view and in the citation's panel, the choice of a record on the image, the wait with a way to stop, the names given to the model and a second reading without them to compare, the correction beside the image, the transcription note. The document view shows the first note of a media object, whatever its type: it must show the one of type Transcript. It comes after the record number of a citation and the new citation panel, which are made in another piece of work: the number and the type of the record then join the context.
4. **The comparison**: 5 to 10 records of different periods, with CHURRO and a model with a free licence, to choose the one Saga offers.
