//! Port of gramps/gen/lib/urlbase.py

use serde_json::Value;

use crate::baseobj::{BaseObject, Equivalence, FromState, StateError, read};
use crate::secondaryobj::SecondaryObject;
use crate::url::Url;

/// `UrlBase`: the web addresses of an object (a person, a repository, a place).
///
/// Gramps `serialize` and `unserialize` of the mixin are `serialize_urls` and `unserialize_urls`.
pub trait UrlBase {
    /// The `urls` attribute.
    fn urls(&self) -> &Vec<Url>;
    fn urls_mut(&mut self) -> &mut Vec<Url>;

    /// `UrlBase.serialize`.
    fn serialize_urls(&self) -> Value {
        Value::Array(self.urls().iter().map(BaseObject::serialize).collect())
    }

    /// `UrlBase.unserialize`.
    fn unserialize_urls(&mut self, data: &Value) -> Result<(), StateError> {
        let urls = read::array(data, "urls")?
            .iter()
            .map(|item| {
                let mut url = Url::new();
                url.unserialize(item)?;
                Ok(url)
            })
            .collect::<Result<Vec<_>, StateError>>()?;
        *self.urls_mut() = urls;
        Ok(())
    }

    fn get_url_list(&self) -> &Vec<Url> {
        self.urls()
    }

    fn set_url_list(&mut self, url_list: Vec<Url>) {
        *self.urls_mut() = url_list;
    }

    /// `_merge_url_list`: each url of the acquisition is merged into the first equal one of the urls this object had before, dropped if one is identical, appended otherwise.
    fn merge_url_list(&mut self, acquisition: &dyn UrlBase) {
        let original = self.urls().len();
        for addendum in acquisition.get_url_list() {
            let mut found = false;
            for i in 0..original {
                let url = &mut self.urls_mut()[i];
                match url.is_equivalent(addendum) {
                    Equivalence::Identical => {
                        found = true;
                        break;
                    }
                    Equivalence::Equal => {
                        url.merge(addendum);
                        found = true;
                        break;
                    }
                    Equivalence::Different => {}
                }
            }
            if !found {
                self.urls_mut().push(addendum.clone());
            }
        }
    }

    fn add_url(&mut self, url: Url) {
        self.urls_mut().push(url);
    }

    /// `remove_url`: whether the url was in the list. Gramps finds the url by identity (`Url` has no `__eq__`), so Saga takes its position; see `port/notes.md`, M2.
    fn remove_url(&mut self, index: usize) -> bool {
        if index < self.urls().len() {
            self.urls_mut().remove(index);
            true
        } else {
            false
        }
    }
}
