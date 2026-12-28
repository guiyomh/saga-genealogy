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

- **A program apart, not a library** (user's decision, 2026-12-23): Saga starts llama.cpp's compiled program for one image. The library (`llama-cpp-2`) would compile C++ with Saga and need `cmake`. The program must be supplied for each system: Saga knows llama.cpp's archives for macOS (Apple processors), Linux and Windows (Intel and ARM, on the processor alone). Only the one for macOS was tried; llama.cpp's archive for Macs with an Intel processor is missing from this build, so reading is not offered there.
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
2. **The model's installation** (done): `saga_transcribe::install` knows the files, their sizes and their sums; `saga_net::large_file` downloads them, written to the disk as they come, resumed after a break, checked by their SHA-256; the panel "Reading records" of the Preferences (`saga_app::media::reading_model`) shows the size, the licence and the room on the disk, and installs, stops, resumes and removes, in the folder `transcribe` of Saga's data.
3. **The screen** (done): "Read the handwriting" in the document view (`saga_app::media::reading`), which the citation's panel opens with its image. The user frames a record; what the tree knows fills two fields, the record and the people (`saga_usecases::transcription::known`); the reading can be stopped; a second reading without the people shows which words they changed (`saga_transcribe::compare`); the text is corrected beside the image and kept as a note of type Transcript.
4. **A record over several images** (done): "Read the handwriting" in the media editor reads every image of the record, each with its own part framed, and keeps the text of each in the note of its own media object (`port/notes.md`, "The media editor shows the document, and reads it").
5. **The comparison**: 5 to 10 records of different periods, with CHURRO and a model with a free licence, to choose the one Saga offers.
