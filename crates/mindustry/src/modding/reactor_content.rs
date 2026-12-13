// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/world/blocks/power/{VariableReactor,ImpactReactor}.java
use super::patch_fields::{Field, string};
use crate::{
    content::ContentRegistry,
    core::World,
    ctype::ContentRef,
    io::json_reader::Jval,
    world::{
        Block, BlockClass,
        blocks::{distribution::runtime::LogisticsBlock, power::{ImpactReactor, VariableReactor}},
    },
};

pub(super) fn construct(
    class: BlockClass,
    base: &mut Block,
    registry: &ContentRegistry,
) -> (&'static str, LogisticsBlock) {
    match class {
        BlockClass::VariableReactor => (
            "VariableReactor", LogisticsBlock::VariableReactor(VariableReactor::new(registry)),
        ),
        BlockClass::ImpactReactor => {
            let mut config = ImpactReactor::default();
            // Java allocates timerUse = timers++ before deferred field assignment.
            config.init(base);
            ("ImpactReactor", LogisticsBlock::ImpactReactor(config))
        }
        _ => unreachable!(),
    }
}

// BlockPatch handles the scalar and asset fields. The inherited drawer is
// read by energy_content with the other PowerGenerator declarations.
pub(super) fn read_field(
    world: &World,
    reference: &ContentRef,
    name: &str,
    value: &Jval,
    registry: &ContentRegistry,
    headless: bool,
) -> Result<bool, String> {
    let Some(handle) = world.logistics.definitions.get(&reference.object_id()) else {
        return Ok(false);
    };
    match (&mut *handle.borrow_mut(), name) {
        (LogisticsBlock::VariableReactor(config), "lightsRegion") => {
            // ContentParser reads the sprite before @Load replaces it.
            if !headless {
                let sprite = string(value)?;
                if sprite.strip_prefix("icon-").and_then(crate::ui::fonts::icon_code).is_none() {
                    config.declared_lights_regions.push(sprite);
                }
            }
        }
        (LogisticsBlock::ImpactReactor(config), "timerUse") => {
            Field::Usize(&mut config.timer_use).assign(value, registry)?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}
