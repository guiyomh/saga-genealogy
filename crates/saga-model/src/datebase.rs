//! Port of gramps/gen/lib/datebase.py

use serde_json::Value;

use saga_date::Date;

/// `DateBase`: an object with a date.
///
/// Gramps lets `date` be `None` after `set_date_object(None)`; Saga always has a date, which may be empty.
pub trait DateBase {
    /// The `date` attribute.
    fn date(&self) -> &Date;
    fn date_mut(&mut self) -> &mut Date;

    /// `DateBase.serialize`: `None` for an empty date without text, otherwise the date's tuple.
    fn serialize_date(&self, no_text_date: bool) -> Value {
        let date = self.date();
        if date.is_empty() && date.text.is_empty() {
            Value::Null
        } else {
            date.serialize(no_text_date)
        }
    }

    /// `DateBase.unserialize`.
    fn unserialize_date(&mut self, data: &Value) -> Result<(), saga_date::DateError> {
        let mut date = Date::new();
        if !data.is_null() {
            date.unserialize(data)?;
        }
        *self.date_mut() = date;
        Ok(())
    }

    fn get_date_object(&self) -> &Date {
        self.date()
    }

    fn set_date_object(&mut self, date: Date) {
        *self.date_mut() = date;
    }
}

/// `_dateutils.set_date` of gramps/gen/datehandler: parse the text into the date of the object, with the process-wide parser. It lives here because `saga-date` does not know `DateBase`.
pub fn set_date(date_base: &mut dyn DateBase, text: &str) {
    saga_date::datehandler::set_date(date_base.date_mut(), text);
}

/// `_dateutils.get_date`: the date of the object as text, with the process-wide displayer.
pub fn get_date(date_base: &dyn DateBase) -> String {
    saga_date::datehandler::display(date_base.date())
}

/// `_dateutils.get_date_valid`.
pub fn get_date_valid(date_base: &dyn DateBase) -> bool {
    date_base.date().get_valid()
}
