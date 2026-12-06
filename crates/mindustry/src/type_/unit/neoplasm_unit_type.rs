// Source: core/src/mindustry/type/unit/NeoplasmUnitType.java
use crate::{
    ContentId,
    content::{Liquids, StatusEffects},
    entities::abilities::{Ability, LiquidExplodeAbility, LiquidRegenAbility, RegenAbility},
    graphics::pal::Pal,
    type_::UnitType,
    world::meta::env,
};
pub struct NeoplasmUnitType;
impl NeoplasmUnitType {
    pub fn new(id: ContentId, name: impl Into<String>, registry: &crate::content::ContentRegistry) -> UnitType {
        let mut unit = UnitType::new(id, name);
        unit.type_class = crate::type_::UnitTypeClass::Neoplasm;
        unit.outline_color = Pal::NEOPLASM_OUTLINE;
        unit.immunities.extend(
            [StatusEffects::BURNING, StatusEffects::MELTING]
                .map(|status| registry.status_builtin_reference(status)),
        );
        unit.env_disabled = env::NONE;
        unit.draw_cell = false;
        unit.abilities.push(Ability::Regen(RegenAbility {
            percent_amount: 1.0 / (70.0 * 60.0) * 100.0,
            ..RegenAbility::default()
        }));
        unit.abilities
            .push(Ability::LiquidExplode(LiquidExplodeAbility {
                liquid: Some(registry.liquid_builtin_reference(Liquids::NEOPLASM)),
                ..LiquidExplodeAbility::new(registry.liquid_builtin_reference(Liquids::WATER))
            }));
        unit.abilities
            .push(Ability::LiquidRegen(LiquidRegenAbility {
                liquid: Some(registry.liquid_builtin_reference(Liquids::NEOPLASM)),
                slurp_effect: "neoplasmHeal".into(),
                ..LiquidRegenAbility::default()
            }));
        unit.heal_flash = true;
        unit.heal_color = Pal::NEOPLASM1;
        unit
    }
}
