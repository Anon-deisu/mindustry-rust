// Source: core/src/mindustry/world/meta/StatCat.java
use std::{borrow::Cow, cmp::Ordering};
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct StatCat {
    pub id: usize,
    pub name: Cow<'static, str>,
}
impl StatCat {
    pub const GENERAL: Self = Self {
        id: 0,
        name: Cow::Borrowed("general"),
    };
    pub const POWER: Self = Self {
        id: 1,
        name: Cow::Borrowed("power"),
    };
    pub const LIQUIDS: Self = Self {
        id: 2,
        name: Cow::Borrowed("liquids"),
    };
    pub const ITEMS: Self = Self {
        id: 3,
        name: Cow::Borrowed("items"),
    };
    pub const CRAFTING: Self = Self {
        id: 4,
        name: Cow::Borrowed("crafting"),
    };
    pub const FUNCTION: Self = Self {
        id: 5,
        name: Cow::Borrowed("function"),
    };
    pub const OPTIONAL: Self = Self {
        id: 6,
        name: Cow::Borrowed("optional"),
    };
    pub fn localized(&self, lookup: impl FnOnce(&str) -> String) -> String {
        lookup(&format!("category.{}", self.name))
    }
}
impl std::fmt::Display for StatCat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.name)
    }
}
impl Ord for StatCat {
    fn cmp(&self, other: &Self) -> Ordering {
        self.id.cmp(&other.id)
    }
}
impl PartialOrd for StatCat {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
#[derive(Clone, Debug)]
pub struct StatCatRegistry {
    pub all: Vec<StatCat>,
}
impl Default for StatCatRegistry {
    fn default() -> Self {
        Self {
            all: vec![
                StatCat::GENERAL,
                StatCat::POWER,
                StatCat::LIQUIDS,
                StatCat::ITEMS,
                StatCat::CRAFTING,
                StatCat::FUNCTION,
                StatCat::OPTIONAL,
            ],
        }
    }
}
impl StatCatRegistry {
    pub fn add(&mut self, name: impl Into<String>) -> StatCat {
        let category = StatCat {
            id: self.all.len(),
            name: Cow::Owned(name.into()),
        };
        self.all.push(category.clone());
        category
    }
}
