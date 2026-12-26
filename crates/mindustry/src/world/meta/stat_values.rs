// Source: core/src/mindustry/world/meta/StatValues.java
use super::{StatUnit, StatValue};
use crate::{
    ContentId,
    type_::{ItemStack, LiquidStack},
};

pub fn number(value: f32, unit: StatUnit) -> StatValue {
    StatValue::Number {
        value,
        unit,
        merge: false,
    }
}
pub fn squared(value: f32, unit: StatUnit) -> StatValue {
    StatValue::Squared { value, unit }
}
pub fn boolean(value: bool) -> StatValue {
    StatValue::Bool(value)
}
pub fn string(format: &str, args: &[String]) -> StatValue {
    let mut output = String::new();
    let mut args = args.iter();
    for character in format.chars() {
        if character == '@' {
            if let Some(arg) = args.next() {
                output.push_str(arg);
            } else {
                output.push('@');
            }
        } else {
            output.push(character);
        }
    }
    StatValue::Text(output)
}
pub fn multiplier_modifier(value: f32) -> StatValue {
    StatValue::MultiplierModifier {
        value,
        unit: StatUnit::MULTIPLIER,
        merge: true,
    }
}
pub fn percent_modifier(value: f32) -> StatValue {
    StatValue::PercentModifier {
        value,
        unit: StatUnit::PERCENT,
        merge: true,
    }
}
pub fn items(stacks: Vec<ItemStack>) -> StatValue {
    StatValue::Items {
        stacks,
        display_name: true,
        time_period: None,
    }
}
pub fn required_items(
    stacks: crate::world::consumers::RequirementArray<ItemStack>,
    display_name: bool,
    time_period: Option<f32>,
) -> StatValue {
    StatValue::RequiredItems {
        stacks,
        display_name,
        time_period,
    }
}
pub fn required_liquids(
    time_period: f32,
    per_second: bool,
    stacks: crate::world::consumers::RequirementArray<LiquidStack>,
) -> StatValue {
    StatValue::RequiredLiquids {
        stacks,
        time_period,
        per_second,
    }
}
pub fn liquid(liquid: ContentId, amount: f32, per_second: bool) -> StatValue {
    StatValue::Liquid {
        liquid,
        amount,
        per_second,
    }
}
pub fn liquids(time_period: f32, per_second: bool, stacks: &[LiquidStack]) -> StatValue {
    StatValue::Sequence(
        stacks
            .iter()
            .map(|s| liquid(s.liquid, s.amount * (60.0 / time_period), per_second))
            .collect(),
    )
}
