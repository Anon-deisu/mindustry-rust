// Source: core/src/mindustry/content/Items.java
use super::{ContentRegistry, DuplicateContentName};
use crate::{ContentId, arc::graphics::Color, ctype::ContentType, type_::{Item, ItemRef, ItemStore}};

// Original Items static fields, assigned to the canonical loaded objects.
static ITEM_REFERENCES: std::sync::RwLock<[Option<ItemRef>; 22]> =
    std::sync::RwLock::new([const { None }; 22]);

#[derive(Debug)]
pub struct Items {
    pub all: ItemStore,
    pub serpulo_items: Vec<ItemRef>,
    pub erekir_items: Vec<ItemRef>,
    pub erekir_only_items: Vec<ItemRef>,
}
impl Items {
    pub fn copper_reference() -> ItemRef {
        ITEM_REFERENCES.read().unwrap()[0].as_ref().unwrap().clone()
    }

    pub fn lead_reference() -> ItemRef {
        ITEM_REFERENCES.read().unwrap()[1].as_ref().unwrap().clone()
    }
    pub fn titanium_reference() -> ItemRef {
        ITEM_REFERENCES.read().unwrap()[6].as_ref().unwrap().clone()
    }
    pub fn thorium_reference() -> ItemRef {
        ITEM_REFERENCES.read().unwrap()[7].as_ref().unwrap().clone()
    }

    pub const COPPER: ContentId = 0;
    pub const LEAD: ContentId = 1;
    pub const METAGLASS: ContentId = 2;
    pub const GRAPHITE: ContentId = 3;
    pub const SAND: ContentId = 4;
    pub const COAL: ContentId = 5;
    pub const TITANIUM: ContentId = 6;
    pub const THORIUM: ContentId = 7;
    pub const SCRAP: ContentId = 8;
    pub const SILICON: ContentId = 9;
    pub const PLASTANIUM: ContentId = 10;
    pub const PHASE_FABRIC: ContentId = 11;
    pub const SURGE_ALLOY: ContentId = 12;
    pub const SPORE_POD: ContentId = 13;
    pub const BLAST_COMPOUND: ContentId = 14;
    pub const PYRATITE: ContentId = 15;
    pub const BERYLLIUM: ContentId = 16;
    pub const TUNGSTEN: ContentId = 17;
    pub const OXIDE: ContentId = 18;
    pub const CARBIDE: ContentId = 19;
    pub const FISSILE_MATTER: ContentId = 20;
    pub const DORMANT_CYST: ContentId = 21;

    pub fn load(registry: &mut ContentRegistry) -> Result<Self, DuplicateContentName> {
        let definitions: [(&str, u32); 22] = [
            ("copper", 0xd99d73ff),
            ("lead", 0x8c7fa9ff),
            ("metaglass", 0xebeef5ff),
            ("graphite", 0xb2c6d2ff),
            ("sand", 0xf7cba4ff),
            ("coal", 0x272727ff),
            ("titanium", 0x8da1e3ff),
            ("thorium", 0xf9a3c7ff),
            ("scrap", 0x777777ff),
            ("silicon", 0x53565cff),
            ("plastanium", 0xcbd97fff),
            ("phase-fabric", 0xf4ba6eff),
            ("surge-alloy", 0xf3e979ff),
            ("spore-pod", 0x7457ceff),
            ("blast-compound", 0xff795eff),
            ("pyratite", 0xffaa5fff),
            ("beryllium", 0x3a8f64ff),
            ("tungsten", 0x768a9aff),
            ("oxide", 0xe4ffd6ff),
            ("carbide", 0x89769aff),
            ("fissile-matter", 0x5e988dff),
            ("dormant-cyst", 0xdf824dff),
        ];
        let mut all = ItemStore::new();
        for (index, (name, rgba)) in definitions.into_iter().enumerate() {
            let id = registry.register(ContentType::Item, name)?;
            let reference = all.declare(Item::new(id, name, Color::rgba8888(rgba)));
            registry.bind_item(reference.clone());
            // The superclass constructor publishes the object before the initializer.
            let item = all.resolve_mut(&reference);
            match index {
                0 => {
                    item.hardness = 1;
                    item.cost = 0.5;
                    item.always_unlocked = true;
                }
                1 => {
                    item.hardness = 1;
                    item.cost = 0.7;
                }
                2 => {
                    item.cost = 1.5;
                }
                3 => {
                    item.cost = 1.0;
                }
                4 => {
                    item.low_priority = true;
                    item.buildable = false;
                    item.always_unlocked = true;
                }
                5 => {
                    item.explosiveness = 0.2;
                    item.flammability = 1.0;
                    item.hardness = 2;
                    item.buildable = false;
                }
                6 => {
                    item.hardness = 3;
                    item.cost = 1.0;
                }
                7 => {
                    item.explosiveness = 0.2;
                    item.hardness = 4;
                    item.radioactivity = 1.0;
                    item.cost = 1.1;
                    item.health_scaling = 0.2;
                }
                8 => {
                    item.cost = 0.5;
                }
                9 => {
                    item.cost = 0.8;
                }
                10 => {
                    item.flammability = 0.1;
                    item.explosiveness = 0.2;
                    item.cost = 1.3;
                    item.health_scaling = 0.1;
                }
                11 => {
                    item.cost = 1.3;
                    item.radioactivity = 0.6;
                    item.health_scaling = 0.25;
                }
                12 => {
                    item.cost = 1.2;
                    item.charge = 0.75;
                    item.health_scaling = 0.25;
                }
                13 => {
                    item.flammability = 1.15;
                    item.buildable = false;
                }
                14 => {
                    item.flammability = 0.4;
                    item.explosiveness = 1.2;
                    item.buildable = false;
                }
                15 => {
                    item.flammability = 1.4;
                    item.explosiveness = 0.4;
                    item.buildable = false;
                }
                16 => {
                    item.hardness = 3;
                    item.cost = 1.2;
                    item.health_scaling = 0.6;
                }
                17 => {
                    item.hardness = 5;
                    item.cost = 1.5;
                    item.health_scaling = 0.8;
                }
                18 => {
                    item.cost = 1.2;
                    item.health_scaling = 0.5;
                }
                19 => {
                    item.cost = 1.4;
                    item.health_scaling = 1.1;
                }
                20 => {
                    item.radioactivity = 1.5;
                    item.hidden = true;
                }
                21 => {
                    item.flammability = 0.1;
                    item.hidden = true;
                }
                _ => unreachable!(),
            }
            // Assignment to the Items static field follows this object's initializer.
            ITEM_REFERENCES.write().unwrap()[index] = Some(reference.clone());
            registry.bind_builtin_item(reference);
        }
        let serpulo_items: Vec<ItemRef> = [8, 0, 1, 3, 5, 6, 7, 9, 10, 11, 12, 13, 4, 14, 15, 2]
            .into_iter().map(|id| all.current_ref(id)).collect();
        let erekir_items: Vec<ItemRef> = [3, 7, 9, 11, 12, 4, 16, 17, 18, 19, 20, 21]
            .into_iter().map(|id| all.current_ref(id)).collect();
        let erekir_only_items = erekir_items
            .iter()
            .filter(|item| !serpulo_items.contains(item))
            .cloned()
            .collect();
        Ok(Self {
            all,
            serpulo_items,
            erekir_items,
            erekir_only_items,
        })
    }
    pub fn get(&self, id: ContentId) -> &Item {
        &self.all[id as usize]
    }
    pub fn get_mut(&mut self, id: ContentId) -> &mut Item {
        &mut self.all[id as usize]
    }
}
