// Source: core/src/mindustry/content/StatusEffects.java
use super::{ContentRegistry, DuplicateContentName};
use crate::{
    ContentId,
    arc::graphics::Color,
    ctype::ContentType,
    graphics::pal::Pal,
    type_::{StatusDamage, StatusEffect, StatusEffectRef, StatusEffectStore, StatusTransition},
};

#[derive(Debug)]
pub struct StatusEffects {
    pub all: StatusEffectStore,
}
impl StatusEffects {
    pub const NONE: ContentId = 0;
    pub const BURNING: ContentId = 1;
    pub const FREEZING: ContentId = 2;
    pub const UNMOVING: ContentId = 3;
    pub const SLOW: ContentId = 4;
    pub const FAST: ContentId = 5;
    pub const WET: ContentId = 6;
    pub const MUDDY: ContentId = 7;
    pub const MELTING: ContentId = 8;
    pub const SAPPED: ContentId = 9;
    pub const ELECTRIFIED: ContentId = 10;
    pub const SPORE_SLOWED: ContentId = 11;
    pub const TARRED: ContentId = 12;
    pub const OVERDRIVE: ContentId = 13;
    pub const OVERCLOCK: ContentId = 14;
    pub const SHIELDED: ContentId = 15;
    pub const BOSS: ContentId = 16;
    pub const SHOCKED: ContentId = 17;
    pub const BLASTED: ContentId = 18;
    pub const CORRODED: ContentId = 19;
    pub const DISARMED: ContentId = 20;
    pub const INVINCIBLE: ContentId = 21;
    pub const DYNAMIC: ContentId = 22;
    pub fn load(registry: &mut ContentRegistry) -> Result<Self, DuplicateContentName> {
        let mut all = StatusEffectStore::new();
        {
            let id = registry.register(ContentType::Status, "none")?;
            let reference = all.declare(StatusEffect::new(id, "none"));
            registry.bind_status(reference.clone());
            registry.bind_builtin_status(reference);
        }
        {
            let id = registry.register(ContentType::Status, "burning")?;
            let reference = all.declare(StatusEffect::new(id, "burning"));
            registry.bind_status(reference.clone());
            all[1].color = Color::rgba8888(0xffc455ff);
            all[1].damage = 0.167;
            all[1].effect = "burning".into();
            all[1].transition_damage = 8.0;
            registry.bind_builtin_status(reference);
        }
        {
            let id = registry.register(ContentType::Status, "freezing")?;
            let reference = all.declare(StatusEffect::new(id, "freezing"));
            registry.bind_status(reference.clone());
            all[2].color = Color::rgba8888(0x6ecdecff);
            all[2].speed_multiplier = 0.6;
            all[2].health_multiplier = 0.8;
            all[2].effect = "freezing".into();
            all[2].transition_damage = 18.0;
            registry.bind_builtin_status(reference);
        }
        {
            let id = registry.register(ContentType::Status, "unmoving")?;
            let reference = all.declare(StatusEffect::new(id, "unmoving"));
            registry.bind_status(reference.clone());
            all[3].color = Pal::GRAY;
            all[3].speed_multiplier = 0.0;
            registry.bind_builtin_status(reference);
        }
        {
            let id = registry.register(ContentType::Status, "slow")?;
            let reference = all.declare(StatusEffect::new(id, "slow"));
            registry.bind_status(reference.clone());
            all[4].color = Pal::LIGHTISH_GRAY;
            all[4].speed_multiplier = 0.4;
            all[4].show = false;
            registry.bind_builtin_status(reference);
        }
        {
            let id = registry.register(ContentType::Status, "fast")?;
            let reference = all.declare(StatusEffect::new(id, "fast"));
            registry.bind_status(reference.clone());
            all[5].color = Pal::BOOST_TO;
            all[5].speed_multiplier = 1.6;
            registry.bind_builtin_status(reference);
        }
        {
            let id = registry.register(ContentType::Status, "wet")?;
            let reference = all.declare(StatusEffect::new(id, "wet"));
            registry.bind_status(reference.clone());
            all[6].color = Color::ROYAL;
            all[6].speed_multiplier = 0.94;
            all[6].effect = "wet".into();
            all[6].effect_chance = 0.09;
            all[6].transition_damage = 14.0;
            registry.bind_builtin_status(reference);
        }
        {
            let id = registry.register(ContentType::Status, "muddy")?;
            let reference = all.declare(StatusEffect::new(id, "muddy"));
            registry.bind_status(reference.clone());
            all[7].color = Color::rgba8888(0x46382aff);
            all[7].speed_multiplier = 0.94;
            all[7].effect = "muddy".into();
            all[7].effect_chance = 0.09;
            all[7].show = false;
            registry.bind_builtin_status(reference);
        }
        {
            let id = registry.register(ContentType::Status, "melting")?;
            let reference = all.declare(StatusEffect::new(id, "melting"));
            registry.bind_status(reference.clone());
            all[8].color = Color::rgba8888(0xffa166ff);
            all[8].speed_multiplier = 0.8;
            all[8].health_multiplier = 0.8;
            all[8].damage = 0.3;
            all[8].effect = "melting".into();
            registry.bind_builtin_status(reference);
        }
        {
            let id = registry.register(ContentType::Status, "sapped")?;
            let reference = all.declare(StatusEffect::new(id, "sapped"));
            registry.bind_status(reference.clone());
            all[9].color = Pal::SAP;
            all[9].speed_multiplier = 0.7;
            all[9].health_multiplier = 0.8;
            all[9].effect = "sapped".into();
            all[9].effect_chance = 0.1;
            registry.bind_builtin_status(reference);
        }
        {
            let id = registry.register(ContentType::Status, "electrified")?;
            let reference = all.declare(StatusEffect::new(id, "electrified"));
            registry.bind_status(reference.clone());
            all[10].color = Pal::HEAL;
            all[10].speed_multiplier = 0.7;
            all[10].reload_multiplier = 0.6;
            all[10].effect = "electrified".into();
            all[10].effect_chance = 0.1;
            registry.bind_builtin_status(reference);
        }
        {
            let id = registry.register(ContentType::Status, "spore-slowed")?;
            let reference = all.declare(StatusEffect::new(id, "spore-slowed"));
            registry.bind_status(reference.clone());
            all[11].color = Pal::SPORE;
            all[11].speed_multiplier = 0.8;
            all[11].effect = "sapped".into();
            all[11].effect_chance = 0.04;
            registry.bind_builtin_status(reference);
        }
        {
            let id = registry.register(ContentType::Status, "tarred")?;
            let reference = all.declare(StatusEffect::new(id, "tarred"));
            registry.bind_status(reference.clone());
            all[12].color = Color::rgba8888(0x313131ff);
            all[12].speed_multiplier = 0.6;
            all[12].effect = "oily".into();
            registry.bind_builtin_status(reference);
        }
        {
            let id = registry.register(ContentType::Status, "overdrive")?;
            let reference = all.declare(StatusEffect::new(id, "overdrive"));
            registry.bind_status(reference.clone());
            all[13].color = Pal::ACCENT;
            all[13].health_multiplier = 0.95;
            all[13].speed_multiplier = 1.15;
            all[13].damage_multiplier = 1.4;
            all[13].damage = -0.01;
            all[13].effect = "overdriven".into();
            all[13].permanent = true;
            registry.bind_builtin_status(reference);
        }
        {
            let id = registry.register(ContentType::Status, "overclock")?;
            let reference = all.declare(StatusEffect::new(id, "overclock"));
            registry.bind_status(reference.clone());
            all[14].color = Pal::ACCENT;
            all[14].speed_multiplier = 1.15;
            all[14].damage_multiplier = 1.15;
            all[14].reload_multiplier = 1.25;
            all[14].effect_chance = 0.07;
            all[14].effect = "overclocked".into();
            registry.bind_builtin_status(reference);
        }
        {
            let id = registry.register(ContentType::Status, "shielded")?;
            let reference = all.declare(StatusEffect::new(id, "shielded"));
            registry.bind_status(reference.clone());
            all[15].color = Pal::ACCENT;
            all[15].health_multiplier = 3.0;
            all[15].show = false;
            registry.bind_builtin_status(reference);
        }
        {
            let id = registry.register(ContentType::Status, "boss")?;
            let reference = all.declare(StatusEffect::new(id, "boss"));
            registry.bind_status(reference.clone());
            all[16].color = crate::game::Team::get(2).color;
            all[16].permanent = true;
            all[16].damage_multiplier = 1.3;
            all[16].health_multiplier = 1.5;
            registry.bind_builtin_status(reference);
        }
        {
            let id = registry.register(ContentType::Status, "shocked")?;
            let reference = all.declare(StatusEffect::new(id, "shocked"));
            registry.bind_status(reference.clone());
            all[17].color = Pal::LANCER_LASER;
            all[17].reactive = true;
            registry.bind_builtin_status(reference);
        }
        {
            let id = registry.register(ContentType::Status, "blasted")?;
            let reference = all.declare(StatusEffect::new(id, "blasted"));
            registry.bind_status(reference.clone());
            all[18].color = Color::rgba8888(0xff795eff);
            all[18].reactive = true;
            registry.bind_builtin_status(reference);
        }
        {
            let id = registry.register(ContentType::Status, "corroded")?;
            let reference = all.declare(StatusEffect::new(id, "corroded"));
            registry.bind_status(reference.clone());
            all[19].color = Color::rgba8888(0xe4ffd6ff);
            all[19].interval_damage = 20.0;
            all[19].interval_damage_time = 15.0;
            all[19].effect_chance = 0.1;
            all[19].effect = "corrosionVapor".into();
            registry.bind_builtin_status(reference);
        }
        {
            let id = registry.register(ContentType::Status, "disarmed")?;
            let reference = all.declare(StatusEffect::new(id, "disarmed"));
            registry.bind_status(reference.clone());
            all[20].color = Color::rgba8888(0xe9ead3ff);
            all[20].disarm = true;
            all[20].show = false;
            registry.bind_builtin_status(reference);
        }
        {
            let id = registry.register(ContentType::Status, "invincible")?;
            let reference = all.declare(StatusEffect::new(id, "invincible"));
            registry.bind_status(reference.clone());
            all[21].health_multiplier = f32::INFINITY;
            all[21].show = false;
            registry.bind_builtin_status(reference);
        }
        {
            let id = registry.register(ContentType::Status, "dynamic")?;
            let reference = all.declare(StatusEffect::new(id, "dynamic"));
            registry.bind_status(reference.clone());
            all[22].show = false;
            all[22].dynamic = true;
            all[22].permanent = true;
            registry.bind_builtin_status(reference);
        }
        Ok(Self { all })
    }
    /// Deferred source init blocks; call after the complete status list exists.
    pub fn init(&mut self) {
        self.opposite(self.all.current_ref(Self::BURNING), self.all.current_ref(Self::WET));
        self.opposite(self.all.current_ref(Self::BURNING), self.all.current_ref(Self::FREEZING));
        self.affinity(
            self.all.current_ref(Self::BURNING),
            self.all.current_ref(Self::TARRED),
            StatusTransition::Burning {
                amount: StatusDamage::Transition,
                duration_cap: 300.0,
            },
        );
        self.opposite(self.all.current_ref(Self::FREEZING), self.all.current_ref(Self::MELTING));
        self.opposite(self.all.current_ref(Self::FREEZING), self.all.current_ref(Self::BURNING));
        self.affinity(
            self.all.current_ref(Self::FREEZING),
            self.all.current_ref(Self::BLASTED),
            StatusTransition::Damage {
                amount: StatusDamage::Transition,
                piercing: true,
                wave_trigger: Some("blastFreeze"),
            },
        );
        self.opposite(self.all.current_ref(Self::SLOW), self.all.current_ref(Self::FAST));
        self.opposite(self.all.current_ref(Self::FAST), self.all.current_ref(Self::SLOW));
        self.affinity(
            self.all.current_ref(Self::WET),
            self.all.current_ref(Self::SHOCKED),
            StatusTransition::Damage {
                amount: StatusDamage::Transition,
                piercing: false,
                wave_trigger: Some("shock"),
            },
        );
        self.opposite(self.all.current_ref(Self::WET), self.all.current_ref(Self::BURNING));
        self.opposite(self.all.current_ref(Self::WET), self.all.current_ref(Self::MELTING));
        self.opposite(self.all.current_ref(Self::MELTING), self.all.current_ref(Self::WET));
        self.opposite(self.all.current_ref(Self::MELTING), self.all.current_ref(Self::FREEZING));
        self.affinity(
            self.all.current_ref(Self::MELTING),
            self.all.current_ref(Self::TARRED),
            StatusTransition::Burning {
                amount: StatusDamage::Fixed(8.0),
                duration_cap: 200.0,
            },
        );
        self.affinity(self.all.current_ref(Self::TARRED), self.all.current_ref(Self::MELTING), StatusTransition::ChangeExtend);
        self.affinity(self.all.current_ref(Self::TARRED), self.all.current_ref(Self::BURNING), StatusTransition::ChangeExtend);
    }
    pub fn opposite(&mut self, first: StatusEffectRef, second: StatusEffectRef) {
        self.all.resolve_mut(&first).opposites.insert(second.clone());
        self.all.resolve_mut(&second).opposites.insert(first.clone());
        self.all.resolve_mut(&first).trans(second.clone(), StatusTransition::Opposite);
        self.all.resolve_mut(&second).trans(first, StatusTransition::Opposite);
    }
    pub fn affinity(&mut self, from: StatusEffectRef, to: StatusEffectRef, handler: StatusTransition) {
        self.all.resolve_mut(&from).affinities.insert(to.clone());
        self.all.resolve_mut(&to).affinities.insert(from.clone());
        self.all.resolve_mut(&from).trans(to, handler);
    }
    pub fn get(&self, id: ContentId) -> &StatusEffect {
        &self.all[id as usize]
    }
    pub fn get_mut(&mut self, id: ContentId) -> &mut StatusEffect {
        &mut self.all[id as usize]
    }
}
