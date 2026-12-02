// Source: core/src/mindustry/mod/DataPatcher.java
// Source: core/src/mindustry/world/blocks/distribution/ItemBridge.java
// Typed references to the live logistics definitions, never their Build state.
use super::{
    patch_blocks::BlockPatch,
    patch_fields::{Field, PatchObject},
};
use crate::{
    ctype::ContentType,
    world::{
        Block,
        blocks::{
            distribution::{
                BufferedItemBridge, Conveyor, DirectionBridge, DirectionLiquidBridge,
                DirectionalUnloader, Duct, DuctBridge, DuctJunction, DuctRouter, ItemBridge,
                Junction, OverflowDuct, OverflowGate, Router, Sorter, StackRouter,
                runtime::LogisticsBlock,
            },
            liquid::{Conduit, LiquidBridge, LiquidRouter},
            power::{
                Battery, ConsumeGenerator, PowerGenerator, PowerNode, SolarGenerator,
                ThermalGenerator,
            },
            storage::{CoreBlock, StorageBlock, Unloader},
        },
    },
};

macro_rules! root_fields {
    ($type:ty, $( $name:literal => $variant:ident($field:ident $(, $kind:expr)?) ),* $(,)?) => {
        impl BlockPatch for $type {
            fn block_field<'a>(&'a mut self, canonical: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
                Ok(match name {
                    $( $name => Field::$variant(&mut self.$field $(, $kind)?), )*
                    _ => return canonical.field(name),
                })
            }
        }
    };
}
macro_rules! inherited_fields {
    ($type:ty, $parent:ident, $( $name:literal => $variant:ident($field:ident $(, $kind:expr)?) ),* $(,)?) => {
        impl BlockPatch for $type {
            fn block_field<'a>(&'a mut self, canonical: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
                Ok(match name {
                    $( $name => Field::$variant(&mut self.$field $(, $kind)?), )*
                    _ => return self.$parent.block_field(canonical, name),
                })
            }
        }
    };
}

root_fields!(Conveyor,
    "speed" => F32(speed), "displayedSpeed" => F32(displayed_speed), "pushUnits" => Bool(push_units),
);
root_fields!(Router, "speed" => F32(speed));
root_fields!(Junction, "speed" => F32(speed), "displayedSpeed" => F32(displayed_speed), "capacity" => Usize(capacity));
root_fields!(OverflowGate, "speed" => F32(speed), "invert" => Bool(invert));
root_fields!(Sorter, "invert" => Bool(invert));
root_fields!(DirectionBridge, "range" => I32(range));
inherited_fields!(DuctBridge, bridge, "speed" => F32(speed));
inherited_fields!(DirectionLiquidBridge, bridge,
    "speed" => F32(speed), "liquidPadding" => F32(liquid_padding),
);
root_fields!(ItemBridge,
    "range" => I32(range),
    "transportTime" => F32(transport_time),
    "fadeIn" => Bool(fade_in),
    "moveArrows" => Bool(move_arrows),
    "pulse" => Bool(pulse),
    "linkSameType" => Bool(link_same_type),
    "arrowSpacing" => F32(arrow_spacing),
    "arrowOffset" => F32(arrow_offset),
    "arrowPeriod" => F32(arrow_period),
    "arrowTimeScl" => F32(arrow_time_scale),
    "bridgeWidth" => F32(bridge_width),
    "noAcceptDisabled" => Bool(no_accept_disabled),
);
inherited_fields!(BufferedItemBridge, bridge,
    "speed" => F32(speed), "displayedSpeed" => F32(displayed_speed),
    "bufferCapacity" => Usize(buffer_capacity),
);
inherited_fields!(LiquidBridge, bridge,);
root_fields!(Duct,
    "speed" => F32(speed),
    "armored" => Bool(armored),
    "bridgeReplacement" => OptionalContent(bridge_replacement, ContentType::Block),
    "junctionReplacement" => OptionalContent(junction_replacement, ContentType::Block),
);
root_fields!(DuctJunction, "speed" => F32(speed), "transparentColor" => Color(transparent_color));
root_fields!(DuctRouter, "speed" => F32(speed));
inherited_fields!(StackRouter, router,
    "baseEfficiency" => F32(base_efficiency),
    "glowAlpha" => F32(glow_alpha),
    "glowColor" => Color(glow_color),
);
root_fields!(OverflowDuct, "speed" => F32(speed), "invert" => Bool(invert));
root_fields!(Unloader, "speed" => F32(speed), "allowCoreUnload" => Bool(allow_core_unload));
root_fields!(DirectionalUnloader, "speed" => F32(speed), "allowCoreUnload" => Bool(allow_core_unload));
root_fields!(Conduit,
    "padCorners" => Bool(pad_corners), "leaks" => Bool(leaks), "botColor" => Color(bottom_color),
);
root_fields!(LiquidRouter, "liquidPadding" => F32(liquid_padding));
root_fields!(StorageBlock, "coreMerge" => Bool(core_merge));
root_fields!(CoreBlock,
    "isFirstTier" => Bool(is_first_tier),
    "allowSpawn" => Bool(allow_spawn),
    "unitType" => Content(unit_type, ContentType::Unit),
    "requiresCoreZone" => Bool(requires_core_zone),
    "incinerateNonBuildable" => Bool(incinerate_non_buildable),
    "thrusterLength" => F32(thruster_length),
    "thrusterOffset" => F32(thruster_offset),
    "landDuration" => F32(land_duration),
    "landZoomFrom" => F32(land_zoom_from),
    "landZoomTo" => F32(land_zoom_to),
    "captureInvicibility" => F32(capture_invincibility),
);
root_fields!(PowerNode,
    "laserRange" => F32(laser_range),
    "maxNodes" => I32(max_nodes),
    "autolink" => Bool(autolink),
    "drawRange" => Bool(draw_range),
    "sameBlockConnection" => Bool(same_block_connection),
    "laserScale" => F32(laser_scale),
    "useLod" => Bool(use_lod),
    "powerLayer" => F32(power_layer),
    "laserColor1" => Color(laser_color1),
    "laserColor2" => Color(laser_color2),
);
root_fields!(Battery,
    "emptyLightColor" => Color(empty_light_color), "fullLightColor" => Color(full_light_color),
);
root_fields!(PowerGenerator,
    "powerProduction" => F32(power_production),
    "explosionRadius" => I32(explosion_radius),
    "explosionDamage" => I32(explosion_damage),
    "explodeSound" => SoundName(explode_sound),
    "explodeEffect" => EffectName(explode_effect),
    "explosionPuddles" => I32(explosion_puddles),
    "explosionPuddleRange" => F32(explosion_puddle_range),
    "explosionPuddleAmount" => F32(explosion_puddle_amount),
    "explosionPuddleLiquid" => OptionalContent(explosion_puddle_liquid, ContentType::Liquid),
    "explosionMinWarmup" => F32(explosion_min_warmup),
    "explosionShake" => F32(explosion_shake),
    "explosionShakeDuration" => F32(explosion_shake_duration),
    "explosionBreaksProps" => Bool(explosion_breaks_props),
    "explosionScorchSize" => I32(explosion_scorch_size),
    "explosionIgnitionChance" => F32(explosion_ignition_chance),
    "explosionScaleIgnitionChance" => Bool(explosion_scale_ignition_chance),
    "explosionSpeed" => F32(explosion_speed),
    "explosionFireballs" => I32(explosion_fireballs),
);
inherited_fields!(SolarGenerator, generator,);
inherited_fields!(ThermalGenerator, generator,
    "attribute" => AttributeId(attribute),
    "outputLiquid" => OptionalLiquidStack(output_liquid),
    "generateEffect" => EffectName(generate_effect),
    "effectChance" => F32(effect_chance),
    "minEfficiency" => F32(min_efficiency),
    "displayEfficiencyScale" => F32(display_efficiency_scale),
    "displayEfficiency" => Bool(display_efficiency),
);
inherited_fields!(ConsumeGenerator, generator,
    "outputLiquid" => OptionalLiquidStack(output_liquid),
    "generateEffect" => EffectName(generate_effect),
    "consumeEffect" => EffectName(consume_effect),
    "itemDuration" => F32(item_duration),
    "warmupSpeed" => F32(warmup_speed),
    "effectChance" => F32(effect_chance),
    "generateEffectRange" => F32(generate_effect_range),
    "baseLightRadius" => F32(base_light_radius),
    "explodeOnFull" => Bool(explode_on_full),
    "itemDurationMultipliers" => ContentFloatMap(item_duration_multipliers, ContentType::Item),
);

impl BlockPatch for LogisticsBlock {
    fn block_field<'a>(
        &'a mut self,
        canonical: &'a mut Block,
        name: &str,
    ) -> Result<Field<'a>, String> {
        match self {
            Self::DuctBridge(v) => v.block_field(canonical, name),
            Self::DirectionLiquidBridge(v) => v.block_field(canonical, name),
            Self::ItemBridge(v) => v.block_field(canonical, name),
            Self::BufferedItemBridge(v) => v.block_field(canonical, name),
            Self::LiquidBridge(v) => v.block_field(canonical, name),
            Self::Conveyor(v) | Self::ArmoredConveyor(v) => v.block_field(canonical, name),
            Self::Router(v) => v.block_field(canonical, name),
            Self::Junction(v) => v.block_field(canonical, name),
            Self::OverflowGate(v) => v.block_field(canonical, name),
            Self::Sorter(v) => v.block_field(canonical, name),
            Self::Conduit(v) | Self::ArmoredConduit(v) => v.block_field(canonical, name),
            Self::LiquidRouter(v) => v.block_field(canonical, name),
            Self::LiquidJunction => canonical.field(name),
            Self::Storage(v) => v.block_field(canonical, name),
            Self::Core(v) => v.block_field(canonical, name),
            Self::PowerNode(v) => v.block_field(canonical, name),
            Self::PowerDiode(_) => canonical.field(name),
            Self::Battery(v) => v.block_field(canonical, name),
            Self::SolarGenerator(v) => v.block_field(canonical, name),
            Self::ThermalGenerator(v) => v.block_field(canonical, name),
            Self::ConsumeGenerator(v) => v.block_field(canonical, name),
            Self::Duct(v) => v.block_field(canonical, name),
            Self::DuctJunction(v) => v.block_field(canonical, name),
            Self::DuctRouter(v) => v.block_field(canonical, name),
            Self::StackRouter(v) => v.block_field(canonical, name),
            Self::OverflowDuct(v) => v.block_field(canonical, name),
            Self::Unloader(v) => v.block_field(canonical, name),
            Self::DirectionalUnloader(v) => v.block_field(canonical, name),
        }
    }
}
