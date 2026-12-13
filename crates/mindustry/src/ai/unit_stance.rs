// Source: core/src/mindustry/ai/UnitStance.java
use super::{item_unit_stance::ItemUnitStance, unit_command::UnitCommand};
use crate::{
    ContentId,
    content::{ContentRegistry, DuplicateContentName},
    ctype::{ContentType, MappableContent},
    input::Binding,
    type_::Item,
    ui::{Bundle, fonts::icon_code, styles::Drawable},
};
use std::collections::HashMap;

/// Growable command/stance bits; content added by mods can exceed the initial
/// 32-bit requested capacity used by UnitStance.java.
#[derive(Clone, Debug)]
pub struct StanceBits {
    words: Vec<u64>,
}
impl Default for StanceBits {
    fn default() -> Self {
        Self { words: vec![0] }
    }
}
impl StanceBits {
    pub fn get(&self, id: ContentId) -> bool {
        let index = id as usize;
        self.words
            .get(index / 64)
            .is_some_and(|word| word & (1 << (index % 64)) != 0)
    }
    pub fn set(&mut self, id: ContentId) {
        let index = id as usize;
        let word = index / 64;
        if word >= self.words.len() {
            self.words.resize(word + 1, 0);
        }
        self.words[word] |= 1 << (index % 64);
    }
    pub fn clear(&mut self, id: ContentId) {
        let index = id as usize;
        if let Some(word) = self.words.get_mut(index / 64) {
            *word &= !(1 << (index % 64));
        }
    }
    pub fn and_not(&mut self, other: &Self) {
        for (word, other_word) in self.words.iter_mut().zip(&other.words) {
            *word &= !other_word;
        }
    }
    pub fn words(&self) -> &[u64] {
        &self.words
    }
}

#[derive(Clone, Debug)]
pub struct UnitStance {
    pub mappable: MappableContent,
    pub icon: String,
    pub keybind: Option<Binding>,
    pub incompatible_commands: Vec<ContentId>,
    pub incompatible_stances: Vec<ContentId>,
    pub toggle: bool,
    pub incompatible_stance_bits: StanceBits,
    pub incompatible_command_bits: StanceBits,
}

impl UnitStance {
    pub const STOP: ContentId = 0;
    pub const HOLD_FIRE: ContentId = 1;
    pub const PURSUE_TARGET: ContentId = 2;
    pub const PATROL: ContentId = 3;
    pub const RAM: ContentId = 4;
    pub const BOOST: ContentId = 5;
    pub const HOLD_POSITION: ContentId = 6;
    pub const MINE_AUTO: ContentId = 7;

    pub fn new(
        id: ContentId,
        name: impl Into<String>,
        icon: impl Into<String>,
        keybind: Option<Binding>,
        toggle: bool,
    ) -> Self {
        Self {
            mappable: MappableContent::new(id, ContentType::UnitStance, name),
            icon: icon.into(),
            keybind,
            incompatible_commands: Vec::new(),
            incompatible_stances: Vec::new(),
            toggle,
            incompatible_stance_bits: StanceBits::default(),
            incompatible_command_bits: StanceBits::default(),
        }
    }

    pub fn is_compatible(&self, other: Option<&UnitCommand>) -> bool {
        other.is_none_or(|command| !self.incompatible_command_bits.get(command.id()))
    }

    pub fn localized<'a>(&self, bundle: &'a Bundle) -> &'a str {
        bundle
            .get(&format!("stance.{}", self.name))
            .expect("Unit stance localization is present in the bundle")
    }

    pub fn get_icon(&self) -> Drawable {
        Drawable::Glyph(self.get_emoji())
    }

    pub fn get_emoji(&self) -> char {
        icon_code(&self.icon).unwrap_or('\u{e815}')
    }

    pub const fn get_content_type(&self) -> ContentType {
        ContentType::UnitStance
    }

    pub fn load_all(
        registry: &mut ContentRegistry,
        commands: &mut [UnitCommand],
        items: &crate::type_::ItemStore,
    ) -> Result<UnitStances, DuplicateContentName> {
        let definitions = [
            ("stop", "cancel", Some(Binding::CancelOrders), false),
            ("holdfire", "none", Some(Binding::UnitStanceHoldFire), true),
            (
                "pursuetarget",
                "right",
                Some(Binding::UnitStancePursueTarget),
                true,
            ),
            ("patrol", "refresh", Some(Binding::UnitStancePatrol), true),
            ("ram", "rightOpen", Some(Binding::UnitStanceRam), true),
            ("boost", "up", Some(Binding::UnitStanceBoost), true),
            (
                "holdposition",
                "effect",
                Some(Binding::UnitStanceHoldPosition),
                true,
            ),
            ("mineauto", "settings", None, false),
        ];
        let mut stances = UnitStances::default();
        for (name, icon, keybind, toggle) in definitions {
            let name = registry.transform_name(name);
            let id = registry.register(ContentType::UnitStance, &name)?;
            stances.all.push(UnitStanceEntry::Stance(Self::new(
                id, name, icon, keybind, toggle,
            )));
        }
        stances.all[Self::PATROL as usize].incompatible_commands = vec![
            UnitCommand::REPAIR,
            UnitCommand::ASSIST,
            UnitCommand::REBUILD,
        ];
        stances.all[Self::BOOST as usize].incompatible_commands = vec![
            UnitCommand::REBUILD,
            UnitCommand::REPAIR,
            UnitCommand::ASSIST,
            UnitCommand::ENTER_PAYLOAD,
        ];
        for item in items {
            stances.register_item(registry, item)?;
        }
        for command in [
            UnitCommand::REPAIR,
            UnitCommand::ASSIST,
            UnitCommand::REBUILD,
        ] {
            commands[command as usize]
                .extra_stances
                .push(Self::HOLD_POSITION);
        }
        Ok(stances)
    }
}

impl std::ops::Deref for UnitStance {
    type Target = MappableContent;
    fn deref(&self) -> &Self::Target {
        &self.mappable
    }
}
impl std::ops::DerefMut for UnitStance {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.mappable
    }
}
impl std::fmt::Display for UnitStance {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "UnitStance:{}", self.name)
    }
}

/// Preserves the ItemUnitStance overrides while keeping all content in its
/// source registration order and sharing one mutable stance record per ID.
#[derive(Clone, Debug)]
pub enum UnitStanceEntry {
    Stance(UnitStance),
    Item(ItemUnitStance),
}
impl UnitStanceEntry {
    pub fn localized(&self, bundle: &Bundle, items: &crate::type_::ItemStore) -> String {
        match self {
            Self::Stance(stance) => stance.localized(bundle).to_owned(),
            Self::Item(stance) => stance.localized(bundle, items),
        }
    }
    pub fn get_icon(&self, items: &crate::type_::ItemStore) -> Drawable {
        match self {
            Self::Stance(stance) => stance.get_icon(),
            Self::Item(stance) => stance.get_icon(items),
        }
    }
    pub fn as_item(&self) -> Option<&ItemUnitStance> {
        match self {
            Self::Item(stance) => Some(stance),
            Self::Stance(_) => None,
        }
    }
}
impl std::ops::Deref for UnitStanceEntry {
    type Target = UnitStance;
    fn deref(&self) -> &Self::Target {
        match self {
            Self::Stance(stance) => stance,
            Self::Item(stance) => &stance.stance,
        }
    }
}
impl std::ops::DerefMut for UnitStanceEntry {
    fn deref_mut(&mut self) -> &mut Self::Target {
        match self {
            Self::Stance(stance) => stance,
            Self::Item(stance) => &mut stance.stance,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct UnitStances {
    pub all: Vec<UnitStanceEntry>,
    item_to_stance: HashMap<crate::type_::ItemRef, ContentId>,
    item_stance_ids: Vec<ContentId>,
}
impl UnitStances {
    pub fn register_item(
        &mut self,
        registry: &mut ContentRegistry,
        item: &Item,
    ) -> Result<ContentId, DuplicateContentName> {
        let name = registry.transform_name(&format!("item-{}", item.name));
        let id = registry.register(ContentType::UnitStance, &name)?;
        let stance = ItemUnitStance::new(id, name, item, &self.all[UnitStance::MINE_AUTO as usize]);
        self.item_to_stance.insert(item.reference(), id);
        self.item_stance_ids.push(id);
        self.all.push(UnitStanceEntry::Item(stance));
        Ok(id)
    }

    pub fn get_by_item(&self, item: Option<&crate::type_::ItemRef>) -> Option<&ItemUnitStance> {
        let id = self.item_to_stance.get(item?)?;
        Some(
            self.all[*id as usize]
                .as_item()
                .expect("Item stance IDs identify item stance entries"),
        )
    }

    pub fn item_stances(&self) -> impl ExactSizeIterator<Item = &ItemUnitStance> {
        self.item_stance_ids.iter().map(|id| {
            self.all[*id as usize]
                .as_item()
                .expect("Item stance IDs identify item stance entries")
        })
    }

    /// Original UnitStance.init, applied through the owning content sequence so
    /// reciprocal bits are written to the same stance objects used elsewhere.
    pub fn init(&mut self, id: ContentId) {
        let incompatible_stances = self.all[id as usize].incompatible_stances.clone();
        for other in incompatible_stances {
            if other == id {
                continue;
            }
            self.all[id as usize].incompatible_stance_bits.set(other);
            self.all[other as usize].incompatible_stance_bits.set(id);
        }
        let incompatible_commands = self.all[id as usize].incompatible_commands.clone();
        for command in incompatible_commands {
            self.all[id as usize].incompatible_command_bits.set(command);
        }
    }

    pub fn init_all(&mut self) {
        for id in 0..self.all.len() {
            self.init(id as ContentId);
        }
    }

    pub fn load_after_mods(
        &mut self,
        registry: &mut ContentRegistry,
        items: &crate::type_::ItemStore,
    ) -> Result<(), DuplicateContentName> {
        for item in items {
            if self.get_by_item(Some(&item.reference())).is_none() {
                self.register_item(registry, item)?;
            }
        }
        Ok(())
    }
}
