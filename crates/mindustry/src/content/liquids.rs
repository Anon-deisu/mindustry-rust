// Source: core/src/mindustry/content/Liquids.java
use super::{ContentRegistry, DuplicateContentName};
use crate::{
    ContentId,
    arc::graphics::Color,
    ctype::ContentType,
    type_::{CellLiquid, Liquid},
};

#[derive(Clone, Debug)]
pub struct Liquids {
    pub all: Vec<Liquid>,
}
impl Liquids {
    pub const WATER: ContentId = 0;
    pub const SLAG: ContentId = 1;
    pub const OIL: ContentId = 2;
    pub const CRYOFLUID: ContentId = 3;
    pub const NEOPLASM: ContentId = 4;
    pub const ARKYCITE: ContentId = 5;
    pub const GALLIUM: ContentId = 6;
    pub const OZONE: ContentId = 7;
    pub const HYDROGEN: ContentId = 8;
    pub const NITROGEN: ContentId = 9;
    pub const CYANOGEN: ContentId = 10;
    pub fn load(registry: &mut ContentRegistry) -> Result<Self, DuplicateContentName> {
        let definitions: [(&str, u32); 11] = [
            ("water", 0x596ab8ff),
            ("slag", 0xffa166ff),
            ("oil", 0x313131ff),
            ("cryofluid", 0x6ecdecff),
            ("neoplasm", 0xc33e2bff),
            ("arkycite", 0x84a94bff),
            ("gallium", 0x9a9dbfff),
            ("ozone", 0xfc81ddff),
            ("hydrogen", 0x9eabf7ff),
            ("nitrogen", 0xefe3ffff),
            ("cyanogen", 0x89e8b6ff),
        ];
        let mut all = Vec::with_capacity(definitions.len());
        for (name, rgba) in definitions {
            let id = registry.register(ContentType::Liquid, name)?;
            all.push(Liquid::new(id, name, Color::rgba8888(rgba)));
        }
        all[0].heat_capacity = 0.4;
        all[0].effect = super::StatusEffects::WET;
        all[0].boil_point = 0.5;
        all[0].gas_color = Color::rgb(0.9, 0.9, 0.9);
        all[0].always_unlocked = true;
        all[1].temperature = 1.0;
        all[1].viscosity = 0.7;
        all[1].effect = super::StatusEffects::MELTING;
        all[1].light_color = Color {
            a: 0.4,
            ..Color::rgba8888(0xf0511dff)
        };
        all[2].viscosity = 0.75;
        all[2].flammability = 1.2;
        all[2].explosiveness = 1.2;
        all[2].heat_capacity = 0.7;
        all[2].bar_color = Some(Color::rgba8888(0x6b675fff));
        all[2].effect = super::StatusEffects::TARRED;
        all[2].boil_point = 0.65;
        all[2].gas_color = Color::rgb(0.4, 0.4, 0.4);
        all[2].can_stay_on.insert(Self::WATER);
        all[3].heat_capacity = 0.9;
        all[3].temperature = 0.25;
        all[3].effect = super::StatusEffects::FREEZING;
        all[3].light_color = Color {
            a: 0.2,
            ..Color::rgba8888(0x0097f5ff)
        };
        all[3].boil_point = 0.55;
        all[3].gas_color = Color::rgba8888(0xc1e8f5ff);
        // neoplasm is a CellLiquid; keep its source-order fields on ID 4.
        all[4].heat_capacity = 0.4;
        all[4].temperature = 0.54;
        all[4].viscosity = 0.85;
        all[4].flammability = 0.0;
        all[4].cap_puddles = false;
        all[4].move_through_blocks = true;
        all[4].incinerable = false;
        all[4].block_reactive = false;
        all[4]
            .can_stay_on
            .extend([Self::WATER, Self::OIL, Self::CRYOFLUID]);
        all[4].cell = Some(CellLiquid {
            spread_target: Some(Self::WATER),
            color_from: Color::rgba8888(0xe8803fff),
            color_to: Color::rgba8888(0x8c1225ff),
            ..CellLiquid::default()
        });
        // arkycite can coexist on neoplasm; this is the only field set by its
        // source initializer beyond flammability and viscosity.
        all[5].flammability = 0.4;
        all[5].viscosity = 0.7;
        all[4].can_stay_on.insert(Self::ARKYCITE);
        all[6].coolant = false;
        all[6].hidden = true;
        all[7].gas = true;
        all[7].bar_color = Some(Color::rgba8888(0xd699f0ff));
        all[7].explosiveness = 1.0;
        all[7].flammability = 1.0;
        all[8].gas = true;
        all[8].flammability = 1.0;
        all[9].gas = true;
        all[10].gas = true;
        all[10].flammability = 2.0;
        Ok(Self { all })
    }
    /// ContentLoader calls init only after every content type has been created.
    pub fn init(&mut self) {
        for liquid in &mut self.all {
            liquid.init();
        }
    }
    pub fn get(&self, id: ContentId) -> &Liquid {
        &self.all[id as usize]
    }
    pub fn get_mut(&mut self, id: ContentId) -> &mut Liquid {
        &mut self.all[id as usize]
    }
}
