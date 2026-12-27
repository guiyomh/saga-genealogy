//! What the interface tells the user when something did not work.
//!
//! A Saga addition, not a port. The crates below return typed errors; the screens only show them. [`Failure`] is the sentence shown: the errors of the crates below become one with `?`, and a screen that has its own words for a case gives them as they are.

/// The sentence shown to the user in place of a result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure(pub String);

impl Failure {
    /// A failure in the screen's own words.
    pub fn new(text: impl Into<String>) -> Self {
        Failure(text.into())
    }
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<String> for Failure {
    fn from(text: String) -> Self {
        Failure(text)
    }
}

impl From<&str> for Failure {
    fn from(text: &str) -> Self {
        Failure(text.to_owned())
    }
}

/// An error of the crates below is shown by its text.
macro_rules! shown_by_its_text {
    ($($error:ty),* $(,)?) => {
        $(impl From<$error> for Failure {
            fn from(error: $error) -> Self {
                Failure(error.to_string())
            }
        })*
    };
}

shown_by_its_text!(
    std::io::Error,
    saga_db::DbError,
    saga_calc::pyconv::PyException,
    saga_net::HttpError,
    image::ImageError,
    saga_calc::history::store::StoreError,
);

#[cfg(test)]
mod tests {
    use super::*;

    fn read() -> Result<(), Failure> {
        std::fs::read("/no/such/folder/of/saga")?;
        Ok(())
    }

    #[test]
    fn an_error_is_shown_by_its_text() {
        let Err(Failure(text)) = read() else {
            panic!("the file is not there");
        };
        assert!(!text.is_empty());
        assert_eq!(Failure::new("No such tree.").to_string(), "No such tree.");
    }
}
