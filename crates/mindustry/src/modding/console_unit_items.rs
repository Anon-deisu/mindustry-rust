// Source: core/src/mindustry/entities/comp/ItemsComp.java
//! Console operations use the unit's retained ItemStack allocation.
use super::{
    console_host::{CanonicalRuntime, HostObject, error, missing, nullable, number},
    script_host::{HostError, HostValue},
};
use crate::{arc::math::Mathf, ctype::{ContentRef, ContentValue}, entities::UnitRef};

pub(super) const UNIT_ITEM_METHODS: &[&str] = &[
    "item", "itemCapacity", "clearItem", "hasItem", "acceptsItem", "addItem", "maxAccepted",
];

fn arity(args: &[HostValue], expected: usize) -> Result<(), HostError> {
    if args.len() == expected {
        Ok(())
    } else {
        Err(error(format!("Method expects {expected} arguments, got {}", args.len())))
    }
}

fn item_argument(value: &HostValue) -> Result<Option<ContentRef>, HostError> {
    match value {
        HostValue::Null => Ok(None),
        HostValue::Object(HostObject::Content(ContentValue::Item(item))) => Ok(Some(item.clone())),
        _ => Err(error("Expected Item or null")),
    }
}

impl CanonicalRuntime<'_> {
    pub(super) fn unit_items_call(
        &mut self,
        reference: &UnitRef,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        match name {
            "item" => {
                arity(args, 0)?;
                let item = self.logic.unit(reference).stack.borrow().item.clone();
                Ok(nullable(item, |item| HostObject::Content(ContentValue::Item(item))))
            }
            "itemCapacity" => {
                arity(args, 0)?;
                let unit = self.logic.unit(reference);
                Ok(HostValue::Number(self.logic.units.resolve_unit_type(unit.type_ref()).item_capacity as f64))
            }
            "clearItem" => {
                arity(args, 0)?;
                self.logic.unit_mut(reference).clear_item();
                Ok(HostValue::Undefined)
            }
            "hasItem" => {
                arity(args, 0)?;
                Ok(HostValue::Bool(self.logic.unit(reference).has_item()))
            }
            "acceptsItem" | "maxAccepted" => {
                arity(args, 1)?;
                let item = item_argument(&args[0])?;
                let unit = self.logic.unit(reference);
                let capacity = self.logic.units.resolve_unit_type(unit.type_ref()).item_capacity;
                let stack = unit.stack.borrow();
                if name == "acceptsItem" {
                    Ok(HostValue::Bool(stack.amount <= 0
                        || stack.item == item && stack.amount.wrapping_add(1) <= capacity))
                } else {
                    Ok(HostValue::Number(if stack.item != item && stack.amount > 0 {
                        0
                    } else {
                        capacity.wrapping_sub(stack.amount)
                    } as f64))
                }
            }
            "addItem" => {
                let amount = match args.len() {
                    1 => 1,
                    2 => number(&args[1])? as i32,
                    _ => return Err(error("addItem expects Item or Item, amount")),
                };
                let item = item_argument(&args[0])?;
                let unit = self.logic.unit(reference);
                let capacity = self.logic.units.resolve_unit_type(unit.type_ref()).item_capacity;
                // The Java argument can be null. Retain that value in the actual
                // stack rather than substituting a content entry or cloning it.
                let mut stack = unit.stack.borrow_mut();
                stack.amount = if stack.item == item {
                    stack.amount.wrapping_add(amount)
                } else {
                    amount
                };
                stack.item = item;
                stack.amount = Mathf::clamp_int(stack.amount, 0, capacity);
                Ok(HostValue::Undefined)
            }
            _ => Err(missing(&HostObject::Unit(reference.clone()), name)),
        }
    }
}
