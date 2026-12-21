//! Port of gramps/gen/utils/lru.py: a cache of limited length that forgets its least recently set entry.
//!
//! Gramps keeps the entries in a linked list; Saga keeps them in a map ordered by the time they were set, which gives the same order. Gramps' `keys`, `values`, `items` and `itervalues` call `items` itself and never return (`RecursionError`), and its `__iter__` and `iteritems` end with `RuntimeError`: Saga returns what their documentation says; see `port/notes.md`, M6.

use std::collections::{BTreeMap, HashMap};
use std::hash::Hash;

/// `LRU`.
#[derive(Debug, Clone)]
pub struct Lru<K, V> {
    count: usize,
    next_seq: u64,
    data: HashMap<K, (u64, V)>,
    order: BTreeMap<u64, K>,
}

impl<K: Eq + Hash + Clone, V> Lru<K, V> {
    /// `LRU(count)`: a count of 0 or 1 disables the cache.
    pub fn new(count: usize) -> Self {
        Self {
            count,
            next_seq: 0,
            data: HashMap::new(),
            order: BTreeMap::new(),
        }
    }

    /// `__contains__`.
    pub fn contains(&self, obj: &K) -> bool {
        self.data.contains_key(obj)
    }

    /// `__getitem__`.
    pub fn get(&self, obj: &K) -> Option<&V> {
        self.data.get(obj).map(|(_, v)| v)
    }

    /// `__setitem__`: set the entry last, and forget the first one when the cache is over its count.
    pub fn set(&mut self, obj: K, val: V) {
        if self.count <= 1 {
            return;
        }
        if self.data.contains_key(&obj) {
            self.remove(&obj);
        }
        let seq = self.next_seq;
        self.next_seq += 1;
        self.order.insert(seq, obj.clone());
        self.data.insert(obj, (seq, val));
        if self.data.len() > self.count {
            if let Some((_, first)) = self.order.pop_first() {
                self.data.remove(&first);
            }
        }
    }

    /// `__delitem__`; `None` where Gramps raises `KeyError`.
    pub fn remove(&mut self, obj: &K) -> Option<V> {
        let (seq, val) = self.data.remove(obj)?;
        self.order.remove(&seq);
        Some(val)
    }

    /// `__len__` of `data`.
    pub fn len(&self) -> usize {
        self.data.len()
    }

    /// Whether the cache is empty.
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// `iteritems`: the entries, first set first.
    pub fn iteritems(&self) -> impl Iterator<Item = (&K, &V)> {
        self.order.values().map(|k| (k, &self.data[k].1))
    }

    /// `__iter__`: the values, first set first.
    pub fn iter(&self) -> impl Iterator<Item = &V> {
        self.iteritems().map(|(_, v)| v)
    }

    /// `keys`.
    pub fn keys(&self) -> Vec<&K> {
        self.iteritems().map(|(k, _)| k).collect()
    }

    /// `values`.
    pub fn values(&self) -> Vec<&V> {
        self.iter().collect()
    }

    /// `items`.
    pub fn items(&self) -> Vec<(&K, &V)> {
        self.iteritems().collect()
    }

    /// `clear`.
    pub fn clear(&mut self) {
        self.data.clear();
        self.order.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forgets_the_first_set() {
        let mut lru = Lru::new(3);
        for (k, v) in [(1, "a"), (2, "b"), (3, "c")] {
            lru.set(k, v);
        }
        lru.set(1, "A");
        lru.set(4, "d");
        assert!(!lru.contains(&2));
        assert_eq!(lru.items(), vec![(&3, &"c"), (&1, &"A"), (&4, &"d")]);
        assert_eq!(lru.remove(&3), Some("c"));
        assert_eq!(lru.values(), vec![&"A", &"d"]);
        lru.clear();
        assert!(lru.is_empty());
    }

    #[test]
    fn count_of_one_disables() {
        let mut lru = Lru::new(1);
        lru.set("k", 1);
        assert!(!lru.contains(&"k"));
    }
}
