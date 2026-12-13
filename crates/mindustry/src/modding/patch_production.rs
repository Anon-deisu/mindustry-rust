// Source: core/src/mindustry/world/blocks/production/*.java
// Source: core/src/mindustry/world/blocks/heat/*.java
use super::{
    patch_blocks::BlockPatch,
    patch_fields::{Field, PatchObject},
};
use crate::{
    ctype::ContentType,
    world::{
        Block,
        blocks::{
            heat::{HeatConductor, HeatProducer},
            production::{
                AttributeCrafter, BeamDrill, BurstDrill, Drill, Fracker, GenericCrafter,
                HeatCrafter, Incinerator, ItemIncinerator, Pump, Separator, SolidPump, WallCrafter,
                runtime::ProductionBlock,
            },
        },
    },
};

impl BlockPatch for ProductionBlock {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        match self {
            Self::Crafter(value) => value.block_field(base, name),
            Self::Drill(value) => value.block_field(base, name),
            Self::Pump(value) => value.block_field(base, name),
            Self::Separator(value) => value.block_field(base, name),
            Self::AttributeCrafter(value) => value.block_field(base, name),
            Self::HeatCrafter(value) => value.block_field(base, name),
            Self::HeatProducer(value) => value.block_field(base, name),
            Self::HeatConductor(value) => value.block_field(base, name),
            Self::SolidPump(value) => value.block_field(base, name),
            Self::Fracker(value) => value.block_field(base, name),
            Self::Incinerator(value) => value.block_field(base, name),
            Self::ItemIncinerator(value) => value.block_field(base, name),
            Self::BeamDrill(value) => value.block_field(base, name),
            Self::BurstDrill(value) => value.block_field(base, name),
            Self::WallCrafter(value) => value.block_field(base, name),
        }
    }
}

impl BlockPatch for GenericCrafter {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        Ok(match name {
            "outputItem" => Field::ItemStackObject(&mut self.output_item),
            "outputItems" => Field::ItemStackArray(&mut self.output_items),
            "outputLiquids" => Field::OptionalLiquidStacks(&mut self.output_liquids),
            "liquidOutputDirections" => Field::I32Vec(&mut self.liquid_output_directions),
            "dumpExtraLiquid" => Field::Bool(&mut self.dump_extra_liquid),
            "ignoreLiquidFullness" => Field::Bool(&mut self.ignore_liquid_fullness),
            "craftTime" => Field::F32(&mut self.craft_time),
            "craftEffect" => Field::EffectName(&mut self.craft_effect),
            "updateEffect" => Field::EffectName(&mut self.update_effect),
            "updateEffectChance" => Field::F32(&mut self.update_effect_chance),
            "updateEffectSpread" => Field::F32(&mut self.update_effect_spread),
            "warmupSpeed" => Field::F32(&mut self.warmup_speed),
            "legacyReadWarmup" => {
                return Err("Cannot patch @NoPatch field: legacyReadWarmup".into());
            }
            _ => return base.field(name),
        })
    }
}

impl BlockPatch for AttributeCrafter {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        Ok(match name {
            "attribute" => Field::AttributeId(&mut self.attribute),
            "baseEfficiency" => Field::F32(&mut self.base_efficiency),
            "maxBoost" => Field::F32(&mut self.max_boost),
            "minEfficiency" => Field::F32(&mut self.min_efficiency),
            "displayEfficiency" => Field::Bool(&mut self.display_efficiency),
            "displayScaledOutput" => Field::Bool(&mut self.display_scaled_output),
            "scaleLiquidConsumption" => Field::Bool(&mut self.scale_liquid_consumption),
            "outputScale" => Field::F32(&mut self.output_scale),
            "boostScale" => Field::F32(&mut self.boost_scale),
            _ => return self.crafter.block_field(base, name),
        })
    }
}

impl BlockPatch for HeatCrafter {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        Ok(match name {
            "heatRequirement" => Field::F32(&mut self.heat_requirement),
            "overheatScale" => Field::F32(&mut self.overheat_scale),
            "maxEfficiency" => Field::F32(&mut self.max_efficiency),
            _ => return self.crafter.block_field(base, name),
        })
    }
}

impl BlockPatch for HeatProducer {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        Ok(match name {
            "heatOutput" => Field::F32(&mut self.heat_output),
            "warmupRate" => Field::F32(&mut self.warmup_rate),
            _ => return self.crafter.block_field(base, name),
        })
    }
}

impl BlockPatch for HeatConductor {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        Ok(match name {
            "visualMaxHeat" => Field::F32(&mut self.visual_max_heat),
            "splitHeat" => Field::Bool(&mut self.split_heat),
            _ => return base.field(name),
        })
    }
}

impl BlockPatch for Drill {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        Ok(match name {
            "hardnessDrillMultiplier" => Field::F32(&mut self.hardness_drill_multiplier),
            "tier" => Field::I32(&mut self.tier),
            "drillTime" => Field::F32(&mut self.drill_time),
            "liquidBoostIntensity" => Field::F32(&mut self.liquid_boost_intensity),
            "warmupSpeed" => Field::F32(&mut self.warmup_speed),
            "blockedItem" => Field::OptionalContentRef(&mut self.blocked_item, ContentType::Item),
            "blockedItems" => Field::ContentRefVec(&mut self.blocked_items, ContentType::Item),
            "drillMultipliers" => {
                Field::ItemMultiplierMap(&mut self.drill_multipliers)
            }
            "drillEffectRnd" => Field::F32(&mut self.drill_effect_rnd),
            "drillEffect" => Field::EffectName(&mut self.drill_effect),
            "updateEffect" => Field::EffectName(&mut self.update_effect),
            "drillEffectChance" => Field::F32(&mut self.drill_effect_chance),
            "updateEffectChance" => Field::F32(&mut self.update_effect_chance),
            "rotateSpeed" => Field::F32(&mut self.rotate_speed),
            "drawMineItem" => Field::Bool(&mut self.draw_mine_item),
            "drawRim" => Field::Bool(&mut self.draw_rim),
            "drawSpinSprite" => Field::Bool(&mut self.draw_spin_sprite),
            "heatColor" => Field::Color(&mut self.heat_color),
            _ => return base.field(name),
        })
    }
}

impl BlockPatch for BurstDrill {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        Ok(match name {
            "shake" => Field::F32(&mut self.shake),
            "speedCurve" => Field::Interp(&mut self.speed_curve),
            "invertedTime" => Field::F32(&mut self.inverted_time),
            "arrowSpacing" => Field::F32(&mut self.arrow_spacing),
            "arrowOffset" => Field::F32(&mut self.arrow_offset),
            "arrows" => Field::I32(&mut self.arrows),
            "drillSoundVolume" => Field::F32(&mut self.drill_sound_volume),
            "drillSound" => Field::SoundName(&mut self.drill_sound),
            "drillSoundPitchRand" => Field::F32(&mut self.drill_sound_pitch_rand),
            "arrowColor" => Field::Color(&mut self.arrow_color),
            "baseArrowColor" => Field::Color(&mut self.base_arrow_color),
            "glowColor" => Field::Color(&mut self.glow_color),
            _ => return self.drill.block_field(base, name),
        })
    }
}

impl BlockPatch for BeamDrill {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        Ok(match name {
            "drillTime" => Field::F32(&mut self.drill_time),
            "range" => Field::I32(&mut self.range),
            "tier" => Field::I32(&mut self.tier),
            "laserWidth" => Field::F32(&mut self.laser_width),
            "optionalBoostIntensity" => Field::F32(&mut self.optional_boost_intensity),
            "drillMultipliers" => {
                Field::ItemMultiplierMap(&mut self.drill_multipliers)
            }
            "blockedItem" => Field::OptionalContentRef(&mut self.blocked_item, ContentType::Item),
            "blockedItems" => Field::ContentRefVec(&mut self.blocked_items, ContentType::Item),
            "glowIntensity" => Field::F32(&mut self.glow_intensity),
            "pulseIntensity" => Field::F32(&mut self.pulse_intensity),
            "glowScl" => Field::F32(&mut self.glow_scl),
            "sparks" => Field::I32(&mut self.sparks),
            "sparkRange" => Field::F32(&mut self.spark_range),
            "sparkLife" => Field::F32(&mut self.spark_life),
            "sparkRecurrence" => Field::F32(&mut self.spark_recurrence),
            "sparkSpread" => Field::F32(&mut self.spark_spread),
            "sparkSize" => Field::F32(&mut self.spark_size),
            "heatPulse" => Field::F32(&mut self.heat_pulse),
            "heatPulseScl" => Field::F32(&mut self.heat_pulse_scl),
            "sparkColor" => Field::Color(&mut self.spark_color),
            "glowColor" => Field::Color(&mut self.glow_color),
            "boostHeatColor" => Field::Color(&mut self.boost_heat_color),
            "heatColor" => Field::Color(&mut self.heat_color),
            _ => return base.field(name),
        })
    }
}

impl BlockPatch for WallCrafter {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        Ok(match name {
            "drillTime" => Field::F32(&mut self.drill_time),
            "liquidBoostIntensity" => Field::F32(&mut self.liquid_boost_intensity),
            "updateEffectChance" => Field::F32(&mut self.update_effect_chance),
            "updateEffect" => Field::EffectName(&mut self.update_effect),
            "rotateSpeed" => Field::F32(&mut self.rotate_speed),
            "attribute" => Field::AttributeId(&mut self.attribute),
            "output" => Field::RequiredContentRef(&mut self.output, ContentType::Item),
            "boostItemUseTime" => Field::F32(&mut self.boost_item_use_time),
            "itemBoostIntensity" => Field::F32(&mut self.item_boost_intensity),
            "hasLiquidBooster" => Field::Bool(&mut self.has_liquid_booster),
            _ => return base.field(name),
        })
    }
}

impl BlockPatch for Pump {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        Ok(match name {
            "pumpAmount" => Field::F32(&mut self.pump_amount),
            "consumeTime" => Field::F32(&mut self.consume_time),
            "warmupSpeed" => Field::F32(&mut self.warmup_speed),
            _ => return base.field(name),
        })
    }
}

impl BlockPatch for SolidPump {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        Ok(match name {
            "result" => Field::RequiredContentRef(&mut self.result, ContentType::Liquid),
            "updateEffectChance" => Field::F32(&mut self.update_effect_chance),
            "updateEffect" => Field::EffectName(&mut self.update_effect),
            "rotateSpeed" => Field::F32(&mut self.rotate_speed),
            "baseEfficiency" => Field::F32(&mut self.base_efficiency),
            "attribute" => Field::OptionalAttributeId(&mut self.attribute),
            _ => return self.pump.block_field(base, name),
        })
    }
}

impl BlockPatch for Fracker {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        Ok(match name {
            "itemUseTime" => Field::F32(&mut self.item_use_time),
            _ => return self.pump.block_field(base, name),
        })
    }
}

impl BlockPatch for Separator {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        Ok(match name {
            "results" => Field::ItemStackArray(&mut self.results),
            "craftTime" => Field::F32(&mut self.craft_time),
            _ => return base.field(name),
        })
    }
}

impl BlockPatch for Incinerator {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        Ok(match name {
            "effect" => Field::EffectName(&mut self.effect),
            "flameColor" => Field::Color(&mut self.flame_color),
            _ => return base.field(name),
        })
    }
}

impl BlockPatch for ItemIncinerator {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        Ok(match name {
            "effect" => Field::EffectName(&mut self.effect),
            "effectChance" => Field::F32(&mut self.effect_chance),
            _ => return base.field(name),
        })
    }
}
