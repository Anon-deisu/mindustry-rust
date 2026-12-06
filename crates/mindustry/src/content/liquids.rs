// Source: core/src/mindustry/content/Liquids.java
use super::{ContentRegistry, DuplicateContentName};
use crate::{
    ContentId,
    arc::graphics::Color,
    ctype::ContentType,
    type_::{CellLiquid, Liquid, LiquidStore},
};

#[derive(Debug)]
pub struct Liquids {
    pub all: LiquidStore,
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
        let mut all = LiquidStore::new();
        let id = registry.register(ContentType::Liquid, "water")?;
        let reference = all.declare(Liquid::new(id, "water", Color::rgba8888(0x596ab8ff),
            registry.status_builtin_reference(super::StatusEffects::NONE)));
        registry.bind_liquid(reference.clone());
        all[0].heat_capacity = 0.4;
        all[0].effect = registry.status_builtin_reference(super::StatusEffects::WET);
        all[0].boil_point = 0.5;
        all[0].gas_color = Color::rgb(0.9, 0.9, 0.9);
        all[0].always_unlocked = true;
        registry.bind_builtin_liquid(reference);

        let id = registry.register(ContentType::Liquid, "slag")?;
        let reference = all.declare(Liquid::new(id, "slag", Color::rgba8888(0xffa166ff),
            registry.status_builtin_reference(super::StatusEffects::NONE)));
        registry.bind_liquid(reference.clone());
        all[1].temperature = 1.0;
        all[1].viscosity = 0.7;
        all[1].effect = registry.status_builtin_reference(super::StatusEffects::MELTING);
        all[1].light_color = Color {
            a: 0.4,
            ..Color::rgba8888(0xf0511dff)
        };
        registry.bind_builtin_liquid(reference);

        let id = registry.register(ContentType::Liquid, "oil")?;
        let reference = all.declare(Liquid::new(id, "oil", Color::rgba8888(0x313131ff),
            registry.status_builtin_reference(super::StatusEffects::NONE)));
        registry.bind_liquid(reference.clone());
        all[2].viscosity = 0.75;
        all[2].flammability = 1.2;
        all[2].explosiveness = 1.2;
        all[2].heat_capacity = 0.7;
        all[2].bar_color = Some(Color::rgba8888(0x6b675fff));
        all[2].effect = registry.status_builtin_reference(super::StatusEffects::TARRED);
        all[2].boil_point = 0.65;
        all[2].gas_color = Color::rgb(0.4, 0.4, 0.4);
        all[2].can_stay_on.insert(registry.liquid_builtin_reference(Self::WATER));
        registry.bind_builtin_liquid(reference);

        let id = registry.register(ContentType::Liquid, "cryofluid")?;
        let reference = all.declare(Liquid::new(id, "cryofluid", Color::rgba8888(0x6ecdecff),
            registry.status_builtin_reference(super::StatusEffects::NONE)));
        registry.bind_liquid(reference.clone());
        all[3].heat_capacity = 0.9;
        all[3].temperature = 0.25;
        all[3].effect = registry.status_builtin_reference(super::StatusEffects::FREEZING);
        all[3].light_color = Color {
            a: 0.2,
            ..Color::rgba8888(0x0097f5ff)
        };
        all[3].boil_point = 0.55;
        all[3].gas_color = Color::rgba8888(0xc1e8f5ff);
        registry.bind_builtin_liquid(reference);

        let id = registry.register(ContentType::Liquid, "neoplasm")?;
        let reference = all.declare(Liquid::new(id, "neoplasm", Color::rgba8888(0xc33e2bff),
            registry.status_builtin_reference(super::StatusEffects::NONE)));
        registry.bind_liquid(reference.clone());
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
            .extend([Self::WATER, Self::OIL, Self::CRYOFLUID].map(|id| registry.liquid_builtin_reference(id)));
        all[4].cell = Some(CellLiquid {
            spread_target: Some(registry.liquid_builtin_reference(Self::WATER)),
            color_from: Color::rgba8888(0xe8803fff),
            color_to: Color::rgba8888(0x8c1225ff),
            ..CellLiquid::default()
        });
        registry.bind_builtin_liquid(reference);

        let id = registry.register(ContentType::Liquid, "arkycite")?;
        let reference = all.declare(Liquid::new(id, "arkycite", Color::rgba8888(0x84a94bff),
            registry.status_builtin_reference(super::StatusEffects::NONE)));
        registry.bind_liquid(reference.clone());
        all[5].flammability = 0.4;
        all[5].viscosity = 0.7;
        all[4].can_stay_on.insert(reference.clone());
        registry.bind_builtin_liquid(reference);

        let id = registry.register(ContentType::Liquid, "gallium")?;
        let reference = all.declare(Liquid::new(id, "gallium", Color::rgba8888(0x9a9dbfff),
            registry.status_builtin_reference(super::StatusEffects::NONE)));
        registry.bind_liquid(reference.clone());
        all[6].coolant = false;
        all[6].hidden = true;
        registry.bind_builtin_liquid(reference);

        let id = registry.register(ContentType::Liquid, "ozone")?;
        let reference = all.declare(Liquid::new(id, "ozone", Color::rgba8888(0xfc81ddff),
            registry.status_builtin_reference(super::StatusEffects::NONE)));
        registry.bind_liquid(reference.clone());
        all[7].gas = true;
        all[7].bar_color = Some(Color::rgba8888(0xd699f0ff));
        all[7].explosiveness = 1.0;
        all[7].flammability = 1.0;
        registry.bind_builtin_liquid(reference);

        let id = registry.register(ContentType::Liquid, "hydrogen")?;
        let reference = all.declare(Liquid::new(id, "hydrogen", Color::rgba8888(0x9eabf7ff),
            registry.status_builtin_reference(super::StatusEffects::NONE)));
        registry.bind_liquid(reference.clone());
        all[8].gas = true;
        all[8].flammability = 1.0;
        registry.bind_builtin_liquid(reference);

        let id = registry.register(ContentType::Liquid, "nitrogen")?;
        let reference = all.declare(Liquid::new(id, "nitrogen", Color::rgba8888(0xefe3ffff),
            registry.status_builtin_reference(super::StatusEffects::NONE)));
        registry.bind_liquid(reference.clone());
        all[9].gas = true;
        registry.bind_builtin_liquid(reference);

        let id = registry.register(ContentType::Liquid, "cyanogen")?;
        let reference = all.declare(Liquid::new(id, "cyanogen", Color::rgba8888(0x89e8b6ff),
            registry.status_builtin_reference(super::StatusEffects::NONE)));
        registry.bind_liquid(reference.clone());
        all[10].gas = true;
        all[10].flammability = 2.0;
        registry.bind_builtin_liquid(reference);

        Ok(Self { all })
    }
    /// ContentLoader calls init only after every content type has been created.
    pub fn init(&mut self) {
        self.all.for_each_active_mut(Liquid::init);
    }
    pub fn get(&self, id: ContentId) -> &Liquid {
        &self.all[id as usize]
    }
    pub fn get_mut(&mut self, id: ContentId) -> &mut Liquid {
        &mut self.all[id as usize]
    }
}
