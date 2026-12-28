//! What the user chose about the sites, and what they opened, kept on the computer beside the trees, in the directory `web-search` of Saga's data: a tree's own file holds none of it.
//!
//! `sites.csv` has the sites the user added, in the format of WebSearch; an update of Saga never writes it, only the user's changes do. `state.json` has the names of Saga's sites the user does not want, whether they want the registers of the archives, the addresses of registers they replaced, by the code of the department, and the day each site was last opened for each person, by the handle of the person: no name is written there.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use super::registers::Registers;
use super::{Site, SiteList, add, read_sites, saga_sites, write_sites};

/// The sites and the state, read from a directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Store {
    dir: PathBuf,
    /// Saga's sites, then the user's.
    pub sites: Vec<Site>,
    /// Whether the registers of the archives of the place are proposed.
    pub registers: bool,
    /// The addresses of the user, by the code of the department.
    addresses: BTreeMap<String, String>,
    /// The day each site was opened, "2026-12-27", by person then by site.
    opened: BTreeMap<String, BTreeMap<String, String>>,
}

fn read(path: &Path) -> io::Result<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// Write a file whole or not at all.
fn write(path: &Path, text: &str) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let new = path.with_extension("new");
    std::fs::write(&new, text)?;
    std::fs::rename(&new, path)
}

impl Store {
    /// The directory of the process.
    pub fn default_dir() -> PathBuf {
        PathBuf::from(&crate::config::user_dirs().user_data).join("web-search")
    }

    /// Read `dir`; a missing file is an empty one, a file that cannot be read is an error, so that nothing is written over it.
    pub fn open(dir: &Path) -> io::Result<Store> {
        let state: Value = match read(&dir.join("state.json"))? {
            Some(text) => serde_json::from_str(&text)?,
            None => Value::Null,
        };
        let off: Vec<&str> = state["off"]
            .as_array()
            .map(|names| names.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let mut sites = saga_sites();
        for site in &mut sites {
            site.enabled = !off.contains(&site.name.as_str());
        }
        let mine = read(&dir.join("sites.csv"))?.unwrap_or_default();
        for mut site in read_sites(&mine, true).sites {
            // The user's site stays, even when Saga now has one of the same address.
            site.name = super::free_name(&sites, &site.name);
            sites.push(site);
        }
        let texts = |value: &Value| -> BTreeMap<String, String> {
            value
                .as_object()
                .into_iter()
                .flatten()
                .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned())))
                .collect()
        };
        let opened = state["opened"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(person, sites)| (person.clone(), texts(sites)))
            .collect();
        Ok(Store {
            dir: dir.to_owned(),
            sites,
            registers: state["registers"].as_bool().unwrap_or(true),
            addresses: texts(&state["addresses"]),
            opened,
        })
    }

    /// Read the directory again, for what another part of the window wrote there.
    pub fn reload(&mut self) -> io::Result<()> {
        *self = Store::open(&self.dir)?;
        Ok(())
    }

    fn save_state(&self) -> io::Result<()> {
        let off: Vec<&str> = self
            .sites
            .iter()
            .filter(|site| !site.mine && !site.enabled)
            .map(|site| site.name.as_str())
            .collect();
        let opened: Map<String, Value> = self
            .opened
            .iter()
            .map(|(person, sites)| (person.clone(), json!(sites)))
            .collect();
        let state = json!({
            "off": off,
            "registers": self.registers,
            "addresses": self.addresses,
            "opened": opened,
        });
        write(
            &self.dir.join("state.json"),
            &serde_json::to_string_pretty(&state)?,
        )
    }

    fn save_sites(&self) -> io::Result<()> {
        let mine: Vec<Site> = self.sites.iter().filter(|s| s.mine).cloned().collect();
        write(&self.dir.join("sites.csv"), &write_sites(&mine))
    }

    /// Propose a site, or not.
    pub fn set_enabled(&mut self, name: &str, enabled: bool) -> io::Result<()> {
        let Some(site) = self.sites.iter_mut().find(|site| site.name == name) else {
            return Ok(());
        };
        site.enabled = enabled;
        if site.mine {
            self.save_sites()
        } else {
            self.save_state()
        }
    }

    /// Propose the registers of the archives, or not.
    pub fn set_registers(&mut self, on: bool) -> io::Result<()> {
        self.registers = on;
        self.save_state()
    }

    /// The registers with the address of the user, when they gave one.
    pub fn registers_of(&self, registers: &Registers) -> Registers {
        let mut registers = registers.clone();
        if let Some(url) = self.addresses.get(&registers.code) {
            registers.url.clone_from(url);
        }
        registers
    }

    /// Keep an address of the user for the registers of `code`, or go back to Saga's. Saga's own address is not kept: its updates must still correct it.
    pub fn set_address(&mut self, code: &str, url: Option<&str>) -> io::Result<()> {
        let saga = super::registers::all().find(|registers| registers.code == code);
        match url.map(str::trim) {
            Some(url) if saga.is_none_or(|saga| saga.url != url) => {
                self.addresses.insert(code.to_owned(), url.to_owned());
            }
            _ => {
                self.addresses.remove(code);
            }
        }
        self.save_state()
    }

    /// Keep a site of the user: a new one, or, when `old` names one of theirs, that one changed. The name it was kept under is returned.
    pub fn save_site(&mut self, old: Option<&str>, name: &str, url: &str) -> io::Result<String> {
        let at = self
            .sites
            .iter()
            .position(|site| site.mine && Some(site.name.as_str()) == old);
        let mut site = match at {
            Some(at) => self.sites.remove(at),
            None => Site {
                name: String::new(),
                url: String::new(),
                enabled: true,
                mine: true,
                comment: String::new(),
            },
        };
        site.name = super::free_name(&self.sites, name.trim());
        site.url = url.trim().to_owned();
        let kept = site.name.clone();
        self.sites.insert(at.unwrap_or(self.sites.len()), site);
        self.save_sites()?;
        Ok(kept)
    }

    /// Take a site of the user off the list.
    pub fn remove(&mut self, name: &str) -> io::Result<()> {
        self.sites.retain(|site| !(site.mine && site.name == name));
        self.save_sites()
    }

    /// Add the sites of a list to the user's: the number added, and the number of lines left out (of no use to Saga, or already there).
    pub fn import(&mut self, text: &str) -> io::Result<(usize, usize)> {
        let SiteList {
            sites,
            mut left_out,
        } = read_sites(text, true);
        let mut added = 0;
        for site in sites {
            if add(&mut self.sites, site) {
                added += 1;
            } else {
                left_out += 1;
            }
        }
        if added > 0 {
            self.save_sites()?;
        }
        Ok((added, left_out))
    }

    /// The day `site` was last opened for `person`, "2026-12-27".
    pub fn opened(&self, person: &str, site: &str) -> Option<&str> {
        Some(self.opened.get(person)?.get(site)?.as_str())
    }

    /// Remember that `site` was opened for `person` on `day`.
    pub fn set_opened(&mut self, person: &str, site: &str, day: &str) -> io::Result<()> {
        self.opened
            .entry(person.to_owned())
            .or_default()
            .insert(site.to_owned(), day.to_owned());
        self.save_state()
    }
}
