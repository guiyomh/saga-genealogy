//! Port of gramps/gen/lib/urltype.py

use crate::gramps_type;

gramps_type! {
    /// Gramps `UrlType`: class encapsulating the type of a url.
    pub enum UrlType: "UrlType" {
        Unknown = UNKNOWN = -1,
        Email = EMAIL = 1,
        WebHome = WEB_HOME = 2,
        WebSearch = WEB_SEARCH = 3,
        WebFtp = WEB_FTP = 4,
    }
    custom: CUSTOM = 0;
    default: UNKNOWN;
    datamap: [
        (UNKNOWN, "Unknown", "Unknown"),
        (CUSTOM, "Custom", "Custom"),
        (EMAIL, "E-mail", "E-mail"),
        (WEB_HOME, "Web Home", "Web Home"),
        (WEB_SEARCH, "Web Search", "Web Search"),
        (WEB_FTP, "FTP", "FTP"),
    ];
}
