//! The image of a record (`saga_calc::tool::recordimage`, a Saga addition): the manifest and canvas of a link, and the image of a canvas in synthetic IIIF manifests of versions 2 and 3. No request is made.

use saga_calc::tool::recordimage::{
    ImageAddress, ImageRequest, ManifestRequest, canvas_image, image_request, is_image,
};
use serde_json::json;

/// A Ligeo viewer link names its canvas in its `id` parameter; the manifest is the ARK's.
#[test]
fn image_request_of_an_ark_link() {
    let url = "https://archives.aisne.fr/ark:/63271/vtsynthetic01/daogrp/0/12?id=https%3A%2F%2Farchives.aisne.fr%2Fark%3A%2F63271%2Fvtsynthetic01%2Fcanvas%2F0%2F12";
    assert_eq!(
        image_request(url),
        Some(ImageRequest::Manifest(ManifestRequest {
            manifest: "https://archives.aisne.fr/ark:/63271/vtsynthetic01/manifest".into(),
            canvas: Some("https://archives.aisne.fr/ark:/63271/vtsynthetic01/canvas/0/12".into()),
            view: Some(12),
        }))
    );
    let bare = "https://archives.aisne.fr/ark:/63271/vtsynthetic01/daogrp/0/7";
    let Some(ImageRequest::Manifest(request)) = image_request(bare) else {
        panic!("a manifest");
    };
    assert_eq!((request.canvas, request.view), (None, Some(7)));
}

/// The Nord publishes no manifest: its permalinks name the image, whose address they give, whatever follows the identifier. A permalink of the register alone, or whose last part is not an image's identifier, has no image to fetch.
#[test]
fn image_request_of_a_link_that_names_its_image() {
    let ark = "https://archivesdepartementales.lenord.fr/ark:/33518/zsynthetic01";
    let image = "01234567-89ab-4cde-8f01-23456789abcd";
    let direct = Some(ImageRequest::Direct(ImageAddress {
        url: format!("https://archivesdepartementales.lenord.fr/images/{image}.jpg"),
        file_name: format!("{image}.jpg"),
    }));
    for end in ["", "/", "?x=1", "#zoom"] {
        assert_eq!(image_request(&format!("{ark}/{image}{end}")), direct);
    }
    for link in [
        ark.to_owned(),
        format!("{ark}/"),
        format!("{ark}/12"),
        format!("{ark}/{image}0"),
        format!("{ark}/0123456789ab-4cde-8f01-23456789abcd-"),
        format!("{ark}/..%2F4567-89ab-4cde-8f01-23456789abcd"),
    ] {
        assert_eq!(image_request(&link), None, "{link}");
    }
}

/// Loire-Atlantique's viewer (Arkothèque) writes the view it shows at the end of the link, counted from 0; the view it was opened at, in the path, may be another.
#[test]
fn image_request_of_an_arkotheque_viewer_link() {
    let page = "https://archives-numerisees.loire-atlantique.fr/chercher/etat-civil";
    let path =
        "/_recherche-api/visionneuse-infos/arko_default_1/arko_fiche_2/arko_default_3/image/456";
    let direct = |n: u32, name: &str| {
        Some(ImageRequest::Direct(ImageAddress {
            url: format!(
                "https://archives-numerisees.loire-atlantique.fr/_recherche-images/download/123/image/456/{n}"
            ),
            file_name: name.into(),
        }))
    };
    let link = |fragment: &str| image_request(&format!("{page}?detail=123&x--y=z#{fragment}"));
    assert_eq!(
        link(&format!("visionneuse-manual|{path}/1|0|1")),
        direct(1, "456_0002.jpg")
    );
    assert_eq!(
        link(&format!("visionneuse-manual|{path}/1|0|11")),
        direct(11, "456_0012.jpg")
    );
    assert_eq!(
        link(&format!("visionneuse-manual%7C{path}%7C0%7C0")),
        direct(0, "456_0001.jpg")
    );
    for fragment in [
        "",
        "visionneuse-manual",
        &format!("visionneuse-manual|{path}/1"),
        &format!("visionneuse-manual|{path}/1|1|0"),
        &format!("visionneuse-manual|{path}/1|0|x"),
        &format!("visionneuse-manual|{path}x|0|1"),
        "visionneuse-manual|/elsewhere/image/456|0|1",
    ] {
        assert_eq!(link(fragment), None, "{fragment}");
    }
    let fragment = format!("visionneuse-manual|{path}/1|0|1");
    assert_eq!(image_request(&format!("{page}?x=1#{fragment}")), None);
    assert_eq!(
        image_request(&format!("https://example.org/a?detail=123#{fragment}")),
        None
    );
}

/// A link that is not an ARK permalink of a known archive has no manifest.
#[test]
fn image_request_of_other_links() {
    assert_eq!(
        image_request("https://www.geneanet.org/registres/view/12345/6"),
        None
    );
    assert_eq!(image_request("https://example.org/ark:/99999/x/1"), None);
    assert_eq!(image_request("not a link"), None);
}

fn manifest_v2() -> serde_json::Value {
    let canvas = |n: u32, name: &str| {
        json!({
            "@id": format!("https://archives.example/ark:/1/r/canvas/0/{n}"),
            "@type": "sc:Canvas",
            "images": [{
                "@type": "oa:Annotation",
                "resource": {
                    "@id": format!("https://archives.example/download?file={name}"),
                    "@type": "dctypes:Image",
                    "service": {
                        "@context": "http://iiif.io/api/image/2/context.json",
                        "@id": format!("https://archives.example/iiif/R/{name}"),
                        "profile": "https://iiif.io/api/image/2/level1.json"
                    }
                }
            }]
        })
    };
    json!({
        "@type": "sc:Manifest",
        "sequences": [{"canvases": [canvas(1, "R_0001.jpg"), canvas(2, "R_0002.jpg"), canvas(3, "R_0003.jpg")]}]
    })
}

/// Version 2: the canvas named, else the canvas of the view; the full image of its image service, named after it.
#[test]
fn canvas_image_of_a_v2_manifest() {
    let manifest = manifest_v2();
    let second = ImageAddress {
        url: "https://archives.example/iiif/R/R_0002.jpg/full/full/0/default.jpg".into(),
        file_name: "R_0002.jpg".into(),
    };
    assert_eq!(
        canvas_image(
            &manifest,
            Some("https://archives.example/ark:/1/r/canvas/0/2"),
            Some(3)
        ),
        Some(second.clone())
    );
    assert_eq!(canvas_image(&manifest, None, Some(2)), Some(second));
    assert_eq!(canvas_image(&manifest, None, Some(9)), None);
    assert_eq!(canvas_image(&manifest, None, None), None);
}

/// Version 3: canvases in `items`, the image in the annotation's `body`, `full/max` for an `ImageService3`; without a service, the image itself.
#[test]
fn canvas_image_of_a_v3_manifest() {
    let manifest = json!({
        "type": "Manifest",
        "items": [
            {"id": "https://museum.example/c/a", "type": "Canvas", "items": [{"type": "AnnotationPage", "items": [{
                "type": "Annotation",
                "body": {"id": "https://museum.example/img/a.jpg", "type": "Image",
                         "service": [{"id": "https://museum.example/iiif/a", "type": "ImageService3"}]}
            }]}]},
            {"id": "https://museum.example/c/b", "type": "Canvas", "items": [{"type": "AnnotationPage", "items": [{
                "type": "Annotation",
                "body": {"id": "https://museum.example/img/b.png?size=full", "type": "Image"}
            }]}]}
        ]
    });
    assert_eq!(
        canvas_image(&manifest, None, Some(1)),
        Some(ImageAddress {
            url: "https://museum.example/iiif/a/full/max/0/default.jpg".into(),
            file_name: "a.jpg".into(),
        })
    );
    assert_eq!(
        canvas_image(&manifest, Some("https://museum.example/c/b"), None),
        Some(ImageAddress {
            url: "https://museum.example/img/b.png?size=full".into(),
            file_name: "b.png".into(),
        })
    );
}

/// An answer is kept only when it is an image: an HTML page (a bot check, an error) is not.
#[test]
fn is_image_by_its_bytes() {
    assert!(is_image(&[0xFF, 0xD8, 0xFF, 0xE0, 0, 0x10]));
    assert!(is_image(b"\x89PNG\r\n\x1a\n"));
    assert!(!is_image(
        b"<!doctype html><title>Making sure you're not a bot!"
    ));
}
