// Source: core/src/mindustry/game/Rules.java (collection-valued fields)
// Source: core/src/mindustry/io/JsonIO.java (Rules.copy)
//! Retained collection bodies. Cloning a handle keeps the same set or map;
//! deserializing a Rules copy creates new collection bodies.
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::{
    borrow::Borrow,
    cell::{Ref, RefCell, RefMut},
    collections::{HashMap, HashSet},
    hash::Hash,
    rc::Rc,
};

#[derive(Debug)]
pub struct RuleSet<T>(Rc<RefCell<HashSet<T>>>);

impl<T> Clone for RuleSet<T> {
    fn clone(&self) -> Self { Self(self.0.clone()) }
}
impl<T> Default for RuleSet<T> {
    fn default() -> Self { Self::new() }
}
impl<T> RuleSet<T> {
    pub fn new() -> Self { Self::from(HashSet::new()) }
    pub fn borrow(&self) -> Ref<'_, HashSet<T>> { self.0.as_ref().borrow() }
    pub fn borrow_mut(&self) -> RefMut<'_, HashSet<T>> { self.0.as_ref().borrow_mut() }
    pub fn ptr_eq(&self, other: &Self) -> bool { Rc::ptr_eq(&self.0, &other.0) }
    pub fn allocation_id(&self) -> usize { Rc::as_ptr(&self.0) as usize }
    pub fn reference_count(&self) -> usize { Rc::strong_count(&self.0) }
    pub fn len(&self) -> usize { self.borrow().len() }
    pub fn is_empty(&self) -> bool { self.borrow().is_empty() }
    pub fn clear(&self) { self.borrow_mut().clear(); }
    pub fn retain(&self, predicate: impl FnMut(&T) -> bool) {
        self.borrow_mut().retain(predicate);
    }
}
impl<T: Eq + Hash> RuleSet<T> {
    pub fn contains<Q: ?Sized + Eq + Hash>(&self, value: &Q) -> bool
    where T: Borrow<Q> {
        self.borrow().contains(value)
    }
    pub fn insert(&self, value: T) -> bool { self.borrow_mut().insert(value) }
    pub fn remove<Q: ?Sized + Eq + Hash>(&self, value: &Q) -> bool
    where T: Borrow<Q> {
        self.borrow_mut().remove(value)
    }
    pub fn extend(&self, values: impl IntoIterator<Item = T>) {
        self.borrow_mut().extend(values);
    }
}
impl<T> From<HashSet<T>> for RuleSet<T> {
    fn from(values: HashSet<T>) -> Self { Self(Rc::new(RefCell::new(values))) }
}
impl<T: Eq + Hash> FromIterator<T> for RuleSet<T> {
    fn from_iter<I: IntoIterator<Item = T>>(values: I) -> Self {
        Self::from(values.into_iter().collect::<HashSet<_>>())
    }
}
impl<T: Serialize> Serialize for RuleSet<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.borrow().serialize(serializer)
    }
}
impl<'de, T: Eq + Hash + Deserialize<'de>> Deserialize<'de> for RuleSet<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        HashSet::deserialize(deserializer).map(Self::from)
    }
}

#[derive(Debug)]
pub struct RuleMap<K, V>(Rc<RefCell<HashMap<K, V>>>);

impl<K, V> Clone for RuleMap<K, V> {
    fn clone(&self) -> Self { Self(self.0.clone()) }
}
impl<K, V> Default for RuleMap<K, V> {
    fn default() -> Self { Self::new() }
}
impl<K, V> RuleMap<K, V> {
    pub fn new() -> Self { Self::from(HashMap::new()) }
    pub fn borrow(&self) -> Ref<'_, HashMap<K, V>> { self.0.as_ref().borrow() }
    pub fn borrow_mut(&self) -> RefMut<'_, HashMap<K, V>> { self.0.as_ref().borrow_mut() }
    pub fn ptr_eq(&self, other: &Self) -> bool { Rc::ptr_eq(&self.0, &other.0) }
    pub fn allocation_id(&self) -> usize { Rc::as_ptr(&self.0) as usize }
    pub fn reference_count(&self) -> usize { Rc::strong_count(&self.0) }
    pub fn len(&self) -> usize { self.borrow().len() }
    pub fn is_empty(&self) -> bool { self.borrow().is_empty() }
    pub fn clear(&self) { self.borrow_mut().clear(); }
    pub fn retain(&self, predicate: impl FnMut(&K, &mut V) -> bool) {
        self.borrow_mut().retain(predicate);
    }
}
impl<K: Eq + Hash, V> RuleMap<K, V> {
    pub fn insert(&self, key: K, value: V) -> Option<V> {
        self.borrow_mut().insert(key, value)
    }
    pub fn contains_key<Q: ?Sized + Eq + Hash>(&self, key: &Q) -> bool
    where K: Borrow<Q> {
        self.borrow().contains_key(key)
    }
    pub fn remove<Q: ?Sized + Eq + Hash>(&self, key: &Q) -> Option<V>
    where K: Borrow<Q> {
        self.borrow_mut().remove(key)
    }
    pub fn extend(&self, values: impl IntoIterator<Item = (K, V)>) {
        self.borrow_mut().extend(values);
    }
}
impl<K, V> From<HashMap<K, V>> for RuleMap<K, V> {
    fn from(values: HashMap<K, V>) -> Self { Self(Rc::new(RefCell::new(values))) }
}
impl<K: Eq + Hash, V> FromIterator<(K, V)> for RuleMap<K, V> {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(values: I) -> Self {
        Self::from(values.into_iter().collect::<HashMap<_, _>>())
    }
}
impl<K: Serialize, V: Serialize> Serialize for RuleMap<K, V> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.borrow().serialize(serializer)
    }
}
impl<'de, K: Eq + Hash + Deserialize<'de>, V: Deserialize<'de>> Deserialize<'de> for RuleMap<K, V> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        HashMap::deserialize(deserializer).map(Self::from)
    }
}
