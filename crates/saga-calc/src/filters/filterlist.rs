//! Port of gramps/gen/filters/_filterlist.py: the custom filters of a `custom_filters.xml` file, by namespace.
//!
//! Gramps adds the filters that plugins register as `Filters` data to `get_filters`; no plugin of Gramps 6.0.8 registers any, and Saga has none. Gramps prints the messages of a file it cannot read or parse; Saga keeps them in [`FilterList::messages`]. See `port/notes.md`, M6.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use crate::filters::Error;
use crate::filters::filterparser::FilterParser;
use crate::filters::genericfilter::GenericFilter;
use crate::grampslocale::gramps_locale;

/// The dictionary of `get_filters_dict`: the filters of a namespace by name, the last of a name winning, in the order they were added.
#[derive(Debug, Default)]
pub struct FiltersDict {
    items: Vec<(String, Arc<GenericFilter>)>,
}

impl FiltersDict {
    /// `name in filters`.
    pub fn contains(&self, name: &str) -> bool {
        self.items.iter().any(|(n, _)| n == name)
    }

    /// `filters[name]`, `None` for a name that is not there.
    pub fn get(&self, name: &str) -> Option<Arc<GenericFilter>> {
        self.items
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, f)| f.clone())
    }

    /// `filters[name] = filter`.
    pub fn insert(&mut self, name: &str, filter: Arc<GenericFilter>) {
        match self.items.iter_mut().find(|(n, _)| n == name) {
            Some(item) => item.1 = filter,
            None => self.items.push((name.to_owned(), filter)),
        }
    }

    /// `filters.keys()`.
    pub fn keys(&self) -> Vec<String> {
        self.items.iter().map(|(n, _)| n.clone()).collect()
    }

    /// `len(filters)`.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Whether there is no filter.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// `FilterList`.
#[derive(Debug)]
pub struct FilterList {
    /// `file`, with `~` expanded.
    pub file: String,
    /// `filter_namespaces`, in the order the namespaces were added.
    filter_namespaces: Mutex<Vec<(String, Vec<Arc<GenericFilter>>)>>,
    /// `_cached`: the dictionaries of `get_filters_dict`, built once per namespace.
    cached: Mutex<HashMap<String, Arc<Mutex<FiltersDict>>>>,
    /// What Gramps prints while it reads a file.
    messages: Mutex<Vec<String>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// `os.path.expanduser`.
fn expanduser(path: &str) -> String {
    match path.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => match std::env::var("HOME") {
            Ok(home) => format!("{}{rest}", home.trim_end_matches('/')),
            Err(_) => path.to_owned(),
        },
        _ => path.to_owned(),
    }
}

impl FilterList {
    /// `FilterList(file)`.
    pub fn new(file: &str) -> Self {
        FilterList {
            file: expanduser(file),
            filter_namespaces: Mutex::new(Vec::new()),
            cached: Mutex::new(HashMap::new()),
            messages: Mutex::new(Vec::new()),
        }
    }

    /// `get_filters_dict`: the filters of the namespace by name. The dictionary is built at the first call and kept: filters added afterwards are not in it, and changes made to it stay.
    pub fn get_filters_dict(&self, namespace: &str) -> Arc<Mutex<FiltersDict>> {
        let mut cached = lock(&self.cached);
        if let Some(dict) = cached.get(namespace) {
            return dict.clone();
        }
        let mut dict = FiltersDict::default();
        for filt in self.get_filters(namespace) {
            let name = filt.name.clone();
            dict.insert(&name, filt);
        }
        let dict = Arc::new(Mutex::new(dict));
        cached.insert(namespace.to_owned(), dict.clone());
        dict
    }

    /// `filters[name]` of `get_filters_dict(namespace)`.
    pub fn find(&self, namespace: &str, name: &str) -> Option<Arc<GenericFilter>> {
        lock(&self.get_filters_dict(namespace)).get(name)
    }

    /// `get_filters`: the filters of the namespace, in the order they were added.
    pub fn get_filters(&self, namespace: &str) -> Vec<Arc<GenericFilter>> {
        lock(&self.filter_namespaces)
            .iter()
            .find(|(ns, _)| ns == namespace)
            .map(|(_, filters)| filters.clone())
            .unwrap_or_default()
    }

    /// The namespaces, in the order they were added.
    pub fn namespaces(&self) -> Vec<String> {
        lock(&self.filter_namespaces)
            .iter()
            .map(|(ns, _)| ns.clone())
            .collect()
    }

    /// `add`.
    pub fn add(&self, namespace: &str, filt: Arc<GenericFilter>) {
        let mut namespaces = lock(&self.filter_namespaces);
        match namespaces.iter_mut().find(|(ns, _)| ns == namespace) {
            Some((_, filters)) => filters.push(filt),
            None => namespaces.push((namespace.to_owned(), vec![filt])),
        }
    }

    /// What Gramps prints while it reads a file, in order.
    pub fn messages(&self) -> Vec<String> {
        lock(&self.messages).clone()
    }

    pub(crate) fn message(&self, text: String) {
        lock(&self.messages).push(text);
    }

    /// `load`: read the file, if there is one. A file that cannot be read or parsed is a message; the filters read before a parse error stay.
    pub fn load(&self) -> Result<(), Error> {
        let path = std::path::Path::new(&self.file);
        if !path.is_file() {
            return Ok(());
        }
        match std::fs::read_to_string(path) {
            Ok(text) => self.parse(&text),
            Err(_) => {
                self.message("IO/OSError in _filterlist.py".to_owned());
                Ok(())
            }
        }
    }

    /// `loadString`.
    pub fn load_string(&self, string: &str) -> Result<(), Error> {
        self.parse(string)
    }

    fn parse(&self, text: &str) -> Result<(), Error> {
        let (events, error) = crate::minixml::events(text);
        let mut parser = FilterParser::new(self);
        for event in events {
            let result = match event {
                crate::minixml::Event::Start(tag, attrs) => parser.start_element(&tag, &attrs),
                crate::minixml::Event::End(tag) => parser.end_element(&tag),
            };
            if result.is_err() {
                parser.finish();
                return result;
            }
        }
        parser.finish();
        if error.is_some() {
            self.message("Parser error".to_owned());
        }
        Ok(())
    }

    /// `fix`: the text stripped and escaped for an attribute value.
    pub fn fix(line: &str) -> String {
        line.trim()
            .replace('&', "&amp;")
            .replace('>', "&gt;")
            .replace('<', "&lt;")
            .replace('"', "&quot;")
    }

    /// The text `save` writes.
    pub fn to_xml(&self) -> String {
        let mut out = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<filters>\n");
        let locale = gramps_locale();
        for (namespace, filter_list) in lock(&self.filter_namespaces).iter() {
            out.push_str(&format!("  <object type=\"{namespace}\">\n"));
            let mut sorted: Vec<(String, String, &Arc<GenericFilter>)> = filter_list
                .iter()
                .map(|f| {
                    let name = f.get_name();
                    (locale.sort_key(&name), name, f)
                })
                .collect();
            sorted.sort_by(|a, b| a.0.cmp(&b.0));
            for (_, name, the_filter) in sorted {
                out.push_str(&format!("    <filter name=\"{}\"", Self::fix(&name)));
                out.push_str(&format!(" function=\"{}\"", the_filter.get_logical_op()));
                if the_filter.invert {
                    out.push_str(" invert=\"1\"");
                }
                let comment = the_filter.get_comment();
                if !comment.is_empty() {
                    out.push_str(&format!(" comment=\"{}\"", Self::fix(comment)));
                }
                out.push_str(">\n");
                for rule in the_filter.get_rules() {
                    out.push_str(&format!(
                        "      <rule class=\"{}\" use_regex=\"{}\" use_case=\"{}\">\n",
                        rule.class().class_name,
                        py_bool(rule.use_regex()),
                        py_bool(rule.use_case())
                    ));
                    for value in rule.values() {
                        out.push_str(&format!("        <arg value=\"{}\"/>\n", Self::fix(&value)));
                    }
                    out.push_str("      </rule>\n");
                }
                out.push_str("    </filter>\n");
            }
            out.push_str("  </object>\n");
        }
        out.push_str("</filters>\n");
        out
    }

    /// `save`.
    pub fn save(&self) -> std::io::Result<()> {
        std::fs::write(&self.file, self.to_xml())
    }
}

/// `str(bool)`.
fn py_bool(value: bool) -> &'static str {
    if value { "True" } else { "False" }
}
