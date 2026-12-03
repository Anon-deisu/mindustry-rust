// Source: core/src/mindustry/logic/LogicFx.java
use crate::entities::effect::{Effect, EffectSystem};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

pub type EffectEntryRef = Rc<RefCell<EffectEntry>>;
pub type LogicFxRef = Rc<RefCell<LogicFx>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectDataType {
    Block,
    /// Runtime class metadata for extensions; built-ins require only Block.
    Runtime(std::any::TypeId),
}

#[derive(Debug)]
pub struct EffectEntry {
    pub name: String,
    /// Canonical definition ID in the owning EffectSystem, never a copied Effect.
    pub effect: i32,
    pub size: bool,
    pub rotate: bool,
    pub color: bool,
    pub data: Option<EffectDataType>,
    pub bounds: f32,
}
impl EffectEntry {
    pub fn new(effect: i32) -> Self {
        Self {
            name: String::new(),
            effect,
            size: false,
            rotate: false,
            color: false,
            data: None,
            bounds: -1.0,
        }
    }
    pub fn bounds(mut self, bounds: f32) -> Self {
        self.bounds = bounds;
        self
    }
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }
    pub fn size(mut self) -> Self {
        self.size = true;
        self
    }
    pub fn rotate(mut self) -> Self {
        self.rotate = true;
        self
    }
    pub fn color(mut self) -> Self {
        self.color = true;
        self
    }
    pub fn data(mut self, data: EffectDataType) -> Self {
        self.data = Some(data);
        self
    }
    pub fn definition<'a>(&self, effects: &'a EffectSystem) -> &'a Effect {
        effects.get(self.effect).unwrap()
    }
}

/// OrderedMap semantics: replacing a name keeps its original ordered-key slot.
/// Instructions retain the actual entry allocation even if add replaces its name.
#[derive(Default, Debug)]
pub struct LogicFx {
    entries: Vec<(String, EffectEntryRef)>,
    indices: HashMap<String, usize>,
}
impl LogicFx {
    pub fn from_effects(effects: &EffectSystem) -> Self {
        let mut registry = Self::default();
        registry.add(
            "warn",
            EffectEntry::new(effects.find("unitCapKill").unwrap().id),
        );
        registry.add(
            "cross",
            EffectEntry::new(effects.find("unitEnvKill").unwrap().id),
        );
        registry.add(
            "blockFall",
            EffectEntry::new(effects.find("blockCrash").unwrap().id)
                .data(EffectDataType::Block)
                .bounds(100.0),
        );
        registry.add(
            "placeBlock",
            EffectEntry::new(effects.find("placeBlock").unwrap().id).size(),
        );
        registry.add(
            "placeBlockSpark",
            EffectEntry::new(effects.find("coreLaunchConstruct").unwrap().id).size(),
        );
        registry.add(
            "breakBlock",
            EffectEntry::new(effects.find("breakBlock").unwrap().id).size(),
        );
        registry.add("spawn", EffectEntry::new(effects.find("spawn").unwrap().id));
        registry.add(
            "trail",
            EffectEntry::new(effects.find("colorTrail").unwrap().id)
                .size()
                .color(),
        );
        registry.add(
            "breakProp",
            EffectEntry::new(effects.find("breakProp").unwrap().id)
                .size()
                .color(),
        );
        registry.add(
            "smokeCloud",
            EffectEntry::new(effects.find("missileTrailSmoke").unwrap().id).color(),
        );
        registry.add(
            "vapor",
            EffectEntry::new(effects.find("vapor").unwrap().id).color(),
        );
        registry.add(
            "hit",
            EffectEntry::new(effects.find("hitBulletColor").unwrap().id).color(),
        );
        registry.add(
            "hitSquare",
            EffectEntry::new(effects.find("hitSquaresColor").unwrap().id).color(),
        );
        registry.add(
            "shootSmall",
            EffectEntry::new(effects.find("shootSmall").unwrap().id)
                .color()
                .rotate(),
        );
        registry.add(
            "shootBig",
            EffectEntry::new(effects.find("shootTitan").unwrap().id)
                .color()
                .rotate(),
        );
        registry.add(
            "smokeSmall",
            EffectEntry::new(effects.find("shootSmallSmoke").unwrap().id).rotate(),
        );
        registry.add(
            "smokeBig",
            EffectEntry::new(effects.find("shootBigSmoke").unwrap().id).rotate(),
        );
        registry.add(
            "smokeColor",
            EffectEntry::new(effects.find("shootSmokeTitan").unwrap().id)
                .rotate()
                .color(),
        );
        registry.add(
            "smokeSquare",
            EffectEntry::new(effects.find("shootSmokeSquare").unwrap().id)
                .rotate()
                .color(),
        );
        registry.add(
            "smokeSquareBig",
            EffectEntry::new(effects.find("shootSmokeSquareBig").unwrap().id)
                .rotate()
                .color(),
        );
        registry.add(
            "spark",
            EffectEntry::new(effects.find("hitLaserBlast").unwrap().id).color(),
        );
        registry.add(
            "sparkBig",
            EffectEntry::new(effects.find("circleColorSpark").unwrap().id).color(),
        );
        registry.add(
            "sparkShoot",
            EffectEntry::new(effects.find("colorSpark").unwrap().id)
                .rotate()
                .color(),
        );
        registry.add(
            "sparkShootBig",
            EffectEntry::new(effects.find("randLifeSpark").unwrap().id)
                .rotate()
                .color(),
        );
        registry.add(
            "drill",
            EffectEntry::new(effects.find("mine").unwrap().id).color(),
        );
        registry.add(
            "drillBig",
            EffectEntry::new(effects.find("mineHuge").unwrap().id).color(),
        );
        registry.add(
            "lightBlock",
            EffectEntry::new(effects.find("lightBlock").unwrap().id)
                .size()
                .color(),
        );
        registry.add(
            "explosion",
            EffectEntry::new(effects.find("dynamicExplosion").unwrap().id).size(),
        );
        registry.add(
            "smokePuff",
            EffectEntry::new(effects.find("smokePuff").unwrap().id).color(),
        );
        registry.add(
            "sparkExplosion",
            EffectEntry::new(effects.find("titanExplosion").unwrap().id).color(),
        );
        registry.add(
            "crossExplosion",
            EffectEntry::new(effects.find("dynamicSpikes").unwrap().id)
                .size()
                .color(),
        );
        registry.add(
            "wave",
            EffectEntry::new(effects.find("dynamicWave").unwrap().id)
                .size()
                .color(),
        );
        registry.add(
            "bubble",
            EffectEntry::new(effects.find("airBubble").unwrap().id),
        );
        registry
    }
    pub fn entries(&self) -> impl Iterator<Item = &EffectEntryRef> {
        self.entries.iter().map(|(_, entry)| entry)
    }
    pub fn get(&self, name: &str) -> Option<EffectEntryRef> {
        self.indices
            .get(name)
            .map(|&index| self.entries[index].1.clone())
    }
    pub fn add(&mut self, name: impl Into<String>, entry: EffectEntry) -> EffectEntryRef {
        let entry = Rc::new(RefCell::new(entry));
        self.add_ref(name, entry.clone());
        entry
    }
    pub fn add_ref(&mut self, name: impl Into<String>, entry: EffectEntryRef) {
        let name = name.into();
        entry.borrow_mut().name = name.clone();
        if let Some(&index) = self.indices.get(&name) {
            self.entries[index].1 = entry;
        } else {
            self.indices.insert(name.clone(), self.entries.len());
            self.entries.push((name, entry));
        }
    }
    pub fn all(&self) -> Vec<String> {
        self.entries.iter().map(|(name, _)| name.clone()).collect()
    }
}
