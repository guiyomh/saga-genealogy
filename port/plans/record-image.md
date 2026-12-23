# The image of a record

A Saga addition: Gramps 6.0.8 has no such feature. A citation whose link opens a record on an archive's website (as "Normalise sources from web links" stores it, `port/plans/normalize-sources.md`) gets a button "Download the record's image" in its detail panel: the image becomes a media object of the citation, kept in the tree's media folder.

## How the image is found

- **IIIF archives** (the Aisne and the many archives on Ligeo or similar software): the link is an ARK permalink; the register's IIIF manifest is `<permalink up to ark:/NAAN/id>/manifest`. The canvas is the one the link names (the `id` parameter of Ligeo's links), else the canvas of the link's view. The image is the full image of the canvas' IIIF Image API service (`full/full/0/default.jpg`; `full/max/0/default.jpg` for version 3), else the canvas' image. Manifests of the IIIF Presentation API versions 2 and 3 are read.
- The download links that the viewers show (`…/archive/download?file=…` at the Aisne) are not used: the Aisne protects them with a bot check, while the manifest and the image service are the archives' interface for programs.
- **The Oise** publishes no manifest. Its print form (`/v2/ad60/visualiseur/impression.pdf`) gave a one-page PDF holding the record's JPEG at first, but it needs the image's exact size, which the permalink page does not give, and after a few requests it answered "Erreur génération image" whatever was asked: left out until it can be done reliably. Its viewer's download is protected by a one-time token "to avoid being scraped", and is not used.
- Other sites (Geneanet, Agatha, Archinoe) are not handled: the button tells the user to save the image from the browser.

One record per click; never a whole register.

## Where the image goes

`<media base path>/<archive's name>/<file name of the image>`, the media base path expanded as Gramps does (the tree's folder when it is not set). A file already there is kept. The media object is titled "<source title>, <page>", has the citation's date, and the citation refers to it; one transaction, "Add Media Object (title)". A citation that already refers to the file is left as it is.

The citation's detail panel then shows the first image among its media as a preview (a click opens the media object), and lists its media in a section "Media".

## Code

- `saga_calc::tool::recordimage`: `image_request` (a link's manifest and canvas), `canvas_image` and `read_manifest` (a manifest's image); tests in `crates/saga-calc/tests/recordimage_test.rs`.
- `saga_net::recordimage`: `fetch` (the two requests); tests in `crates/saga-net/tests/requests_test.rs`.
- `saga_usecases::record_image`: `attach`; test in `crates/saga-usecases/tests/record_image_test.rs`.
- `saga_app::record_image`: `download_link`, `preview`, the error texts; the button in `list_view`'s detail panel, `ListEvent::DownloadImage`, `Workspace::download_record_image`; test in `crates/saga-app/tests/record_image_test.rs`.
