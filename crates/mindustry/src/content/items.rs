// Source: core/src/mindustry/content/Items.java
use super::{ContentRegistry, DuplicateContentName};
use crate::{ContentId, arc::graphics::Color, ctype::ContentType, type_::Item};

#[derive(Clone, Debug)]
pub struct Items {
    pub all: Vec<Item>,
    pub serpulo_items: Vec<ContentId>,
    pub erekir_items: Vec<ContentId>,
    pub erekir_only_items: Vec<ContentId>,
}
impl Items {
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

    pub const SERPULO_ITEMS: &[ContentId] = &[
        Self::SCRAP,
        Self::COPPER,
        Self::LEAD,
        Self::GRAPHITE,
        Self::COAL,
        Self::TITANIUM,
        Self::THORIUM,
        Self::SILICON,
        Self::PLASTANIUM,
        Self::PHASE_FABRIC,
        Self::SURGE_ALLOY,
        Self::SPORE_POD,
        Self::SAND,
        Self::BLAST_COMPOUND,
        Self::PYRATITE,
        Self::METAGLASS,
    ];
    pub const EREKIR_ITEMS: &[ContentId] = &[
        Self::GRAPHITE,
        Self::THORIUM,
        Self::SILICON,
        Self::PHASE_FABRIC,
        Self::SURGE_ALLOY,
        Self::SAND,
        Self::BERYLLIUM,
        Self::TUNGSTEN,
        Self::OXIDE,
        Self::CARBIDE,
        Self::FISSILE_MATTER,
        Self::DORMANT_CYST,
    ];
    // Items.erekirItems minus Items.serpuloItems in the same insertion order.
    pub const EREKIR_ONLY_ITEMS: &[ContentId] = Self::EREKIR_ITEMS.split_at(6).1;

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
        let mut all = Vec::with_capacity(definitions.len());
        for (name, rgba) in definitions {
            let id = registry.register(ContentType::Item, name)?;
            all.push(Item::new(id, name, Color::rgba8888(rgba)));
        }
        // Explicit source-order assignments preserve every built-in item field.
        all[0].hardness = 1;
        all[0].cost = 0.5;
        all[0].always_unlocked = true;
        all[1].hardness = 1;
        all[1].cost = 0.7;
        all[2].cost = 1.5;
        all[3].cost = 1.0;
        all[4].low_priority = true;
        all[4].buildable = false;
        all[4].always_unlocked = true;
        all[5].explosiveness = 0.2;
        all[5].flammability = 1.0;
        all[5].hardness = 2;
        all[5].buildable = false;
        all[6].hardness = 3;
        all[6].cost = 1.0;
        all[7].explosiveness = 0.2;
        all[7].hardness = 4;
        all[7].radioactivity = 1.0;
        all[7].cost = 1.1;
        all[7].health_scaling = 0.2;
        all[8].cost = 0.5;
        all[9].cost = 0.8;
        all[10].flammability = 0.1;
        all[10].explosiveness = 0.2;
        all[10].cost = 1.3;
        all[10].health_scaling = 0.1;
        all[11].cost = 1.3;
        all[11].radioactivity = 0.6;
        all[11].health_scaling = 0.25;
        all[12].cost = 1.2;
        all[12].charge = 0.75;
        all[12].health_scaling = 0.25;
        all[13].flammability = 1.15;
        all[13].buildable = false;
        all[14].flammability = 0.4;
        all[14].explosiveness = 1.2;
        all[14].buildable = false;
        all[15].flammability = 1.4;
        all[15].explosiveness = 0.4;
        all[15].buildable = false;
        all[16].hardness = 3;
        all[16].cost = 1.2;
        all[16].health_scaling = 0.6;
        all[17].hardness = 5;
        all[17].cost = 1.5;
        all[17].health_scaling = 0.8;
        all[18].cost = 1.2;
        all[18].health_scaling = 0.5;
        all[19].cost = 1.4;
        all[19].health_scaling = 1.1;
        all[20].radioactivity = 1.5;
        all[20].hidden = true;
        all[21].flammability = 0.1;
        all[21].hidden = true;
        Ok(Self {
            all,
            serpulo_items: Self::SERPULO_ITEMS.to_vec(),
            erekir_items: Self::EREKIR_ITEMS.to_vec(),
            erekir_only_items: Self::EREKIR_ONLY_ITEMS.to_vec(),
        })
    }
    pub fn get(&self, id: ContentId) -> &Item {
        &self.all[id as usize]
    }
    pub fn get_mut(&mut self, id: ContentId) -> &mut Item {
        &mut self.all[id as usize]
    }
}
