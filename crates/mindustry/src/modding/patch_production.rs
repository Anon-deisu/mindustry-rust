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
        if matches!(
            (&*self, name),
            (Self::Drill(_) | Self::BurstDrill(_), "rimRegion" | "rotatorRegion" | "topRegion" | "itemRegion")
                | (Self::BurstDrill(_), "topInvertRegion" | "glowRegion" | "arrowRegion" | "arrowBlurRegion")
                | (Self::BeamDrill(_), "laser" | "laserEnd" | "laserCenter" | "laserBoost"
                    | "laserEndBoost" | "laserCenterBoost" | "topRegion" | "glowRegion")
                | (Self::WallCrafter(_), "topRegion" | "rotatorBottomRegion" | "rotatorRegion")
                | (Self::ItemIncinerator(_), "liquidRegion" | "topRegion")
                | (Self::SolidPump(_) | Self::Fracker(_), "rotatorRegion")
        ) {
            return Err(format!("Unmapped production texture field '{name}'"));
        }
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
            "drawer" => Field::Draw(super::patch_draw::DrawField::Drawer(
                &mut self.drawer,
                base,
                crate::world::draw::DrawerOwner::GenericCrafter,
            )),
            "outputItem" | "outputItems" => {
                let single = Field::OptionalItemStack(&mut self.output_item);
                let array = Field::OptionalItemStacks(&mut self.output_items);
                let slots = if name == "outputItem" {
                    (single, array)
                } else {
                    (array, single)
                };
                Field::OutputSlot(&mut self.item_output_linked, Box::new(slots))
            }
            "outputLiquid" | "outputLiquids" => {
                let single = Field::OptionalLiquidStack(&mut self.output_liquid);
                let array = Field::OptionalLiquidStacks(&mut self.output_liquids);
                let slots = if name == "outputLiquid" {
                    (single, array)
                } else {
                    (array, single)
                };
                Field::OutputSlot(&mut self.liquid_output_linked, Box::new(slots))
            }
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
            "drawer" => Field::drawer(&mut self.drawer, base),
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
            "blockedItem" => Field::OptionalContent(&mut self.blocked_item, ContentType::Item),
            "blockedItems" => Field::OptionalContentVec(&mut self.blocked_items, ContentType::Item),
            "drillMultipliers" => {
                Field::ContentFloatMap(&mut self.drill_multipliers, ContentType::Item)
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
                Field::ContentFloatMap(&mut self.drill_multipliers, ContentType::Item)
            }
            "blockedItem" => Field::OptionalContent(&mut self.blocked_item, ContentType::Item),
            "blockedItems" => Field::OptionalContentVec(&mut self.blocked_items, ContentType::Item),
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
            "timerUse" => Field::Usize(&mut self.timer_use),
            "drillTime" => Field::F32(&mut self.drill_time),
            "liquidBoostIntensity" => Field::F32(&mut self.liquid_boost_intensity),
            "updateEffectChance" => Field::F32(&mut self.update_effect_chance),
            "updateEffect" => Field::EffectName(&mut self.update_effect),
            "rotateSpeed" => Field::F32(&mut self.rotate_speed),
            "attribute" => Field::AttributeId(&mut self.attribute),
            "output" => Field::Content(&mut self.output, ContentType::Item),
            "boostItemUseTime" => Field::F32(&mut self.boost_item_use_time),
            "itemBoostIntensity" => Field::F32(&mut self.item_boost_intensity),
            "itemConsumer" => Field::Consumer(&mut self.item_consumer, "Consume"),
            "hasLiquidBooster" => Field::Bool(&mut self.has_liquid_booster),
            _ => return base.field(name),
        })
    }
}

impl BlockPatch for Pump {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        Ok(match name {
            "drawer" => Field::drawer(&mut self.drawer, base),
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
            "result" => Field::Content(&mut self.result, ContentType::Liquid),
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
            "drawer" => Field::drawer(&mut self.drawer, base),
            "results" => Field::OptionalItemStacks(&mut self.results),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        content::{Items, Liquids, SectorPresets},
        core::ContentLoader,
        modding::{
            data::PatchAsset,
            data_patcher::{DataPatcher, PatchContext},
        },
        type_::{ItemStack, LiquidStack},
    };
    use std::{cell::Cell, rc::Rc};

    #[test]
    fn production_patch_restores_shared_outputs_and_nullable_blocked_items() {
        let mut loader = ContentLoader::new();
        let mut base = loader.create_base_content().unwrap();
        crate::modding::Mods::new(Default::default(), Default::default())
            .initialize_content(&mut base.world, None, &mut loader.registry, None)
            .unwrap();
        let definition = |name| {
            let id = loader.registry.id(ContentType::Block, name).unwrap();
            base.world.production.blocks[&base.world.block_ref(id).object_id()].clone()
        };
        let press = definition("graphite-press");
        let mixer = definition("cryofluid-mixer");
        let impact = definition("impact-drill");
        let blocked = || {
            let config = impact.borrow();
            let ProductionBlock::BurstDrill(impact) = &*config else {
                unreachable!()
            };
            (
                impact.drill.blocked_item,
                impact.drill.blocked_items.clone(),
            )
        };
        let items = || {
            let config = press.borrow();
            let crafter = config.crafter().unwrap();
            (
                crafter.output_item.unwrap(),
                crafter.output_items.as_ref().unwrap()[0],
            )
        };
        let liquids = || {
            let config = mixer.borrow();
            let crafter = config.crafter().unwrap();
            (
                crafter.output_liquid.unwrap(),
                crafter.output_liquids.as_ref().unwrap()[0],
            )
        };
        let mut presets = SectorPresets {
            all: vec![],
            submissions: Default::default(),
        };
        let mut context = PatchContext {
            world: &mut base.world,
            units: None,
            combat: None,
            effects: None,
            weather: None,
            registry: &mut loader.registry,
            planets: &mut base.planets,
            sector_presets: &mut presets,
            headless: true,
            editor: false,
            planet: None,
            world_lifecycle: None,
            content_array_fix: Rc::new(Cell::new(false)),
        };
        let mut patcher = DataPatcher::default();
        let graphite = ItemStack::new(Items::GRAPHITE, 1);
        let cryofluid = LiquidStack::new(Liquids::CRYOFLUID, 12.0 / 60.0);
        let mut replacement = vec![PatchAsset::new(
            "block.graphite-press.outputItems.0: copper/3\n\
             block.graphite-press.outputItem.amount: 9\n\
             block.impact-drill.blockedItems: null"
                .into(),
            || "replace-output".into(),
        )];
        let report = patcher
            .apply(&mut replacement, &mut [], &mut context)
            .unwrap();
        assert!(report.warnings.is_empty(), "{report:?}");
        assert_eq!(report.assignments, 3);
        assert_eq!(blocked(), (Some(Items::THORIUM), None));
        assert_eq!(
            items(),
            (
                ItemStack::new(Items::GRAPHITE, 9),
                ItemStack::new(Items::COPPER, 3)
            )
        );
        patcher.unapply(&mut context).unwrap();
        assert_eq!(items(), (graphite, graphite));
        assert_eq!(
            blocked(),
            (Some(Items::THORIUM), Some(vec![Items::THORIUM]))
        );

        let mut edits = vec![PatchAsset::new(
            "block.graphite-press.outputItem.amount: 7\n\
             block.cryofluid-mixer.outputLiquids.0.amount: 0.5"
                .into(),
            || "edit-output".into(),
        )];
        let report = patcher.apply(&mut edits, &mut [], &mut context).unwrap();
        assert!(report.warnings.is_empty(), "{report:?}");
        assert_eq!(report.assignments, 2);
        let changed_item = ItemStack::new(Items::GRAPHITE, 7);
        let changed_liquid = LiquidStack::new(Liquids::CRYOFLUID, 0.5);
        assert_eq!(items(), (changed_item, changed_item));
        assert_eq!(liquids(), (changed_liquid, changed_liquid));
        patcher.unapply(&mut context).unwrap();
        assert_eq!(items(), (graphite, graphite));
        assert_eq!(liquids(), (cryofluid, cryofluid));
    }
}
