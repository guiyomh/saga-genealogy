# The image of a record

A Saga addition: Gramps 6.0.8 has no such feature. A citation whose link opens a record on an archive's website (as "Normalise sources from web links" stores it, `port/plans/normalize-sources.md`) gets a button "Download the record's image" in its detail panel: the image becomes a media object of the citation, kept in the tree's media folder.

## How the image is found

- **IIIF archives** (the Aisne and the many archives on Ligeo or similar software): the link is an ARK permalink; the register's IIIF manifest is `<permalink up to ark:/NAAN/id>/manifest`. The canvas is the one the link names (the `id` parameter of Ligeo's links), else the canvas of the link's view. The image is the full image of the canvas' IIIF Image API service (`full/full/0/default.jpg`; `full/max/0/default.jpg` for version 3), else the canvas' image. Manifests of the IIIF Presentation API versions 2 and 3 are read.
- **Archives whose permalinks name the image** (the Nord): the link is `ark:/33518/<register>/<uuid>`, and the image is `/images/<uuid>.jpg` on the archive's site, one request, without cookie, referrer or session (checked on 2026-12-23). The table `DIRECT_IMAGES` of `saga_calc::tool::recordimage` has one line per such archive: the site's key and the address of its images; a site that works the same way needs no other code. A permalink of the register alone names no image, so the button is not shown. The Nord's terms of use allow downloading documents to one's own computer and forbid mass downloads, which one record per click respects; reuse other than commercial is free, with the archive and the reference code cited.
- **Archives on Arkothèque** (Loire-Atlantique): the address of the page, when its viewer is open, is `…?detail=<record>#visionneuse-manual|…/image/<images>[/<view it was opened at>]|0|<view shown, from 0>`; the image is `/_recherche-images/download/<record>/image/<images>/<view>`, which the viewer's own "Save" link gives, one request, without cookie or session (checked on 2026-12-23; the site's captcha protects its error report form, not its images, and its robots.txt does not exclude them). The list `ARKOTHEQUE` has the key of each such archive. The image is kept as `<images>_<view from 1>.jpg`. The Vendée runs the same viewer, but its firewall refuses Saga (403 "Page bloquée" for the image, "Request Rejected" for the page and the viewer's data; 2026-12-23): it is left out, and Saga does not pass itself off as a browser.
- The download links that the viewers show (`…/archive/download?file=…` at the Aisne) are not used where a check protects them: the Aisne protects them with a bot check, while the manifest and the image service are the archives' interface for programs.
- **The Oise** publishes no manifest. Its print form (`/v2/ad60/visualiseur/impression.pdf`) gave a one-page PDF holding the record's JPEG at first, but it needs the image's exact size, which the permalink page does not give, and after a few requests it answered "Erreur génération image" whatever was asked: left out until it can be done reliably. Its viewer's download is protected by a one-time token "to avoid being scraped", and is not used.
- Other sites (Geneanet, Agatha, Archinoe) are not handled: the button tells the user to save the image from the browser.

One record per click, or the records of the citations chosen ("Several records at once"); never a whole register.

## Several records at once

At the user's request (2026-12-23), the sources screen has a box to tick on each row of the hierarchy, of the sources and of the citations; a tick on a source or a repository takes the citations under it, and the box of the header takes what the filters keep. "Download the images (n)" appears when the citations ticked have n images to download. The images come one at a time, each kept by its own transaction as with the button of one record; the window stays usable. A line shows the progress and the wait, with "Stop", which keeps what is done; then the summary, with the citations that failed, a click opening each.

- **Left out**: a citation that has an image whose file is there, and a link whose archive a batch does not ask (`BATCH_SITES` of `saga_calc::tool::recordimagebatch`: the Aisne, Loire-Atlantique, the Morbihan, the Nord and the Seine-Maritime).
- **An image already on the disk** is attached to the citation without being downloaded. For an IIIF archive its name comes from the register's manifest, read once per register and per batch.
- **Pace**: the archives take turns, a register's manifest and its image being two turns, so that no archive waits for another; between two requests to one archive, a wait drawn between 1 and 5 s (the user's choice, 2026-12-23), but 5 s for the Aisne, the Morbihan and the Seine-Maritime, whose robots.txt give that `Crawl-delay` (read the same day). The batch first waited 5 s everywhere and rested 30 s every 10 images; the user had the rest taken off, and a line under the progress saying that the slowness is meant.
- **An archive that asks to slow down** (429, 503) is asked again after the time it gives (`Retry-After`), else after 30, 60 then 120 s; asked for more than 10 minutes, or a fourth time, the batch leaves it. An archive that refuses (401, 403) or fails 3 times in a row is not asked again in the batch.
- **Limit per archive and per batch**: 10 images for the Nord, whose terms forbid mass downloads without giving a number (10 is Saga's choice; the user chose to include the Nord), 50 for the others. The terms of the Aisne, the Morbihan and the Seine-Maritime could not be read by a program: their pages are behind a bot check.

Tried on 2026-12-23 with four records of an example tree: the Nord and the Aisne gave their images; Loire-Atlantique refused its first request (403), though the same record's other view had been downloaded earlier that day, and the batch asked it nothing more, as it should. Why it refused is not known, and it was not asked again.

## Where the image goes

`<media base path>/<archive's name>/<file name of the image>`, the media base path expanded as Gramps does (the user's pictures directory when it is not set). A file already there is kept. The media object is titled "<source title>, <page>", has the citation's date, and the citation refers to it; one transaction, "Add Media Object (title)". A citation that already refers to the file is left as it is.

The citation's detail panel then shows the first image among its media as a preview (a click opens the media object), and lists its media in a section "Media".

## In the citation's editor

At the user's request (2026-12-23), the editor of a citation shows the images of its record to the left of its fields, to read the number and the names while typing them. The image is fitted to its frame; the buttons, a double click, or the wheel with Cmd or Ctrl zoom, a drag or the wheel moves it, and arrows go from one image to the other when there are several. Without an image, the editor keeps its layout. In both cases it has "See at the archives" when a note of the citation has a link; "Download the record's image" is there too when the citation is in the tree, has no image, and the archive allows it.

An image kept while the citation's editor is open, or kept as a draft, is given to that editor: saving it afterwards does not take the image away, and the image alone is not a change to save or to ask about.

## Code

- `saga_calc::tool::recordimagebatch`: `Batch` (what to fetch next, and when), `Pace`, `batch_site`; tests in `crates/saga-calc/tests/recordimagebatch_test.rs`.
- `saga_app::media::image_batch`: `selection`, `ImageBatch` and its summary, `Requests`; `Workspace::download_images` (the loop), the boxes in `list_view` (`ListState::toggle_check`); tests in `crates/saga-app/tests/image_batch_test.rs`.
- `saga_calc::tool::recordimage`: `image_request` (a link's manifest and canvas, or its image's address, `DIRECT_IMAGES` and `ARKOTHEQUE`), `canvas_image` and `read_manifest` (a manifest's image); tests in `crates/saga-calc/tests/recordimage_test.rs`.
- `saga_net::recordimage`: `fetch`, `manifest` and `image` (the requests); tests in `crates/saga-net/tests/requests_test.rs`.
- `saga_usecases::record_image`: `attach` and `keep`; test in `crates/saga-usecases/tests/record_image_test.rs`.
- `saga_app::media::record_image`: `download_link`, `preview`, the error texts; the button in `list_view`'s detail panel, `ListEvent::DownloadImage`, `Workspace::download_record_image`; test in `crates/saga-app/tests/record_image_test.rs`.
- `saga_app::media::record_picture`: `RecordPicture`, the images beside the fields; `record_editor::DownloadImage`, `RecordEditor::image_kept`, `Workspace::keep_record_image` and `Workspace::refresh_citation_editors`; test `a_citation_shows_the_images_of_its_record` in `crates/saga-app/tests/editors_test.rs`.
