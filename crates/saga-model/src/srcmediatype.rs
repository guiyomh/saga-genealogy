//! Port of gramps/gen/lib/srcmediatype.py

use crate::gramps_type;

gramps_type! {
    /// Gramps `SourceMediaType`: class encapsulating the media type for a source.
    pub enum SourceMediaType: "SourceMediaType" {
        Unknown = UNKNOWN = -1,
        Audio = AUDIO = 1,
        Book = BOOK = 2,
        Card = CARD = 3,
        Electronic = ELECTRONIC = 4,
        Fiche = FICHE = 5,
        Film = FILM = 6,
        Magazine = MAGAZINE = 7,
        Manuscript = MANUSCRIPT = 8,
        Map = MAP = 9,
        Newspaper = NEWSPAPER = 10,
        Photo = PHOTO = 11,
        Tombstone = TOMBSTONE = 12,
        Video = VIDEO = 13,
    }
    custom: CUSTOM = 0;
    default: BOOK;
    datamap: [
        (UNKNOWN, "Unknown", "Unknown"),
        (CUSTOM, "Custom", "Custom"),
        (AUDIO, "Audio", "Audio"),
        (BOOK, "Book", "Book"),
        (CARD, "Card", "Card"),
        (ELECTRONIC, "Electronic", "Electronic"),
        (FICHE, "Fiche", "Fiche"),
        (FILM, "Film", "Film"),
        (MAGAZINE, "Magazine", "Magazine"),
        (MANUSCRIPT, "Manuscript", "Manuscript"),
        (MAP, "Map", "Map"),
        (NEWSPAPER, "Newspaper", "Newspaper"),
        (PHOTO, "Photo", "Photo"),
        (TOMBSTONE, "Tombstone", "Tombstone"),
        (VIDEO, "Video", "Video"),
    ];
}
