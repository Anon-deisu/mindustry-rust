// Source: core/src/mindustry/type/ItemSeq.java
//! ItemSeq receivers retain one native sequence; constructors and copy allocate.
use super::{
    console_host::{CanonicalRuntime, HostObject, error, number, object},
    script_host::{HostError, HostValue},
};
use crate::{ctype::{ContentRef, ContentValue}, type_::{ItemSeq, ItemStackRef}};
use std::{cell::{Ref, RefCell, RefMut}, rc::Rc};

#[derive(Clone, Debug)]
pub struct SharedItemSeq(Rc<RefCell<ItemSeq>>);

impl SharedItemSeq {
    pub(super) fn new(sequence: ItemSeq) -> Self {
        Self(Rc::new(RefCell::new(sequence)))
    }

    pub(super) fn borrow(&self) -> Ref<'_, ItemSeq> { self.0.borrow() }
    pub(super) fn borrow_mut(&self) -> RefMut<'_, ItemSeq> { self.0.borrow_mut() }
    pub(super) fn allocation_id(&self) -> usize { Rc::as_ptr(&self.0) as usize }
    pub(super) fn ptr_eq(&self, other: &Self) -> bool { Rc::ptr_eq(&self.0, &other.0) }
    pub(super) fn identity_key(&self) -> String { format!("itemseq:{}", self.allocation_id()) }
    pub(super) fn class_name(&self) -> &'static str { "mindustry.type.ItemSeq" }
    pub(super) fn fields(&self) -> &'static [&'static str] { &["total"] }
    pub(super) fn methods(&self) -> &'static [&'static str] {
        &[
            "checkNegative", "copy", "clear", "toSeq", "toArray", "min", "has", "get",
            "set", "add", "remove", "iterator", "write", "read", "equals", "hashCode", "toString",
            "__slotCount", "__slotItem", "__slotAmount",
        ]
    }

    pub(super) fn get(&self, name: &str) -> Result<HostValue, HostError> {
        match name {
            "total" => Ok(HostValue::Number(self.borrow().total as f64)),
            _ => Err(error(format!("ItemSeq has no field '{name}'"))),
        }
    }

    pub(super) fn set(&self, name: &str, value: HostValue) -> Result<(), HostError> {
        match name {
            "total" => self.borrow_mut().total = number(&value)? as i32,
            _ => return Err(error(format!("ItemSeq has no field '{name}'"))),
        }
        Ok(())
    }

    pub(super) fn to_java_string(&self, runtime: &CanonicalRuntime<'_>) -> Result<String, HostError> {
        let json = self.borrow().to_json(&runtime.logic.world.items);
        crate::io::json_io::print(&json.to_string()).map_err(error)
    }

    pub(super) fn read_json_value(
        &self,
        runtime: &CanonicalRuntime<'_>,
        data: &super::console_json_value::SharedJsonValue,
    ) -> Result<(), HostError> {
        self.borrow_mut().read_values(&runtime.logic.world.items, |name| data.get_int(name, 0))
    }

    pub(super) fn call(
        &self,
        runtime: &mut CanonicalRuntime<'_>,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        let items = &runtime.logic.world.items;
        Ok(match (name, args) {
            ("__slotCount", []) => HostValue::Number(self.borrow().slot_count() as f64),
            ("__slotItem", [index]) => object(HostObject::Content(ContentValue::Item(
                items.current_ref(number(index)? as crate::ContentId),
            ))),
            ("__slotAmount", [index]) => {
                HostValue::Number(self.borrow().get(number(index)? as crate::ContentId) as f64)
            }
            ("checkNegative", []) => {
                self.borrow_mut().check_negative();
                HostValue::Undefined
            }
            ("copy", []) => object(HostObject::ItemSeq(Self::new(self.borrow().copy()))),
            ("clear", []) => {
                self.borrow_mut().clear();
                HostValue::Undefined
            }
            ("iterator", []) => {
                let sequence = self.borrow().to_seq(|id| items.current_ref(id));
                object(HostObject::ItemSeqIterator(
                    super::console_item_seq_iterator::ItemSeqIterator::new(sequence),
                ))
            }
            ("write", [HostValue::Object(HostObject::Json(json))]) => {
                json.write_item_seq(runtime, self)?;
                HostValue::Undefined
            }
            ("read", [HostValue::Object(HostObject::Json(_)) | HostValue::Null,
                HostValue::Object(HostObject::JsonValue(data))]) => {
                self.read_json_value(runtime, data)?;
                HostValue::Undefined
            }
            ("toSeq", []) => {
                let sequence = self.borrow().to_seq(|id| items.current_ref(id));
                // toSeq creates new stack bodies. This host Seq retains those bodies.
                let entries = sequence.borrow().to_vec();
                object(HostObject::ItemStackList(Rc::new(RefCell::new(entries))))
            }
            ("toArray", []) => object(HostObject::ItemStackArray(
                self.borrow().to_array(|id| items.current_ref(id)),
            )),
            ("min", [amount]) => {
                self.borrow_mut().min(number(amount)? as i32, items);
                HostValue::Undefined
            }
            ("has", [HostValue::Object(HostObject::ItemSeq(other))]) => {
                HostValue::Bool(self.borrow().has_seq(&other.borrow()))
            }
            ("has", [item]) => {
                let item = item_reference(item)?;
                HostValue::Bool(self.borrow().has(items.resolve(&item).id()))
            }
            ("has", [item, amount]) => {
                let item = item_reference(item)?;
                HostValue::Bool(self.borrow().has_amount(
                    items.resolve(&item).id(), number(amount)? as i32,
                ))
            }
            ("get", [item]) => {
                let item = item_reference(item)?;
                HostValue::Number(self.borrow().get(items.resolve(&item).id()) as f64)
            }
            ("set", [item, amount]) => {
                let item = item_reference(item)?;
                self.borrow_mut().set(items.resolve(&item).id(), number(amount)? as i32);
                HostValue::Undefined
            }
            ("add", [HostValue::Object(HostObject::ItemSeq(other))]) => {
                if self.ptr_eq(other) {
                    // Java each reads the receiver's current slot on every iteration.
                    self.borrow_mut().add_self(items);
                } else {
                    self.borrow_mut().add_seq(&other.borrow(), items);
                }
                HostValue::Undefined
            }
            ("add", [HostValue::Object(HostObject::Items(module))]) => {
                self.borrow_mut().add_module(module, items);
                HostValue::Undefined
            }
            ("add", [HostValue::Object(HostObject::ItemStackArray(stacks))]) => {
                if stacks.is_null() { return Err(error("NullPointerException: ItemStack[]")); }
                for index in 0..stacks.len() {
                    let stack = stacks.get(index).ok_or_else(|| error("NullPointerException: ItemStack"))?;
                    check_stack_item(&stack)?;
                    self.borrow_mut().add_stack(&stack, |item| items.resolve(item).id());
                }
                HostValue::Undefined
            }
            ("add", [HostValue::Object(HostObject::ItemStack(stack))]) => {
                check_stack_item(stack)?;
                self.borrow_mut().add_stack(stack, |item| items.resolve(item).id());
                HostValue::Undefined
            }
            ("add", [item]) => {
                let item = item_reference(item)?;
                self.borrow_mut().add_one(items.resolve(&item).id());
                HostValue::Undefined
            }
            ("add", [item, amount]) => {
                let item = item_reference(item)?;
                self.borrow_mut().add(items.resolve(&item).id(), number(amount)? as i32);
                HostValue::Undefined
            }
            ("remove", [HostValue::Object(HostObject::ItemStack(stack))]) => {
                check_stack_item(stack)?;
                self.borrow_mut().remove_stack(stack, |item| items.resolve(item).id());
                HostValue::Undefined
            }
            ("remove", [item]) => {
                let item = item_reference(item)?;
                self.borrow_mut().remove_one(items.resolve(&item).id());
                HostValue::Undefined
            }
            ("remove", [item, amount]) => {
                let item = item_reference(item)?;
                self.borrow_mut().remove(items.resolve(&item).id(), number(amount)? as i32);
                HostValue::Undefined
            }
            ("equals", [other]) => HostValue::Bool(matches!(
                other, HostValue::Object(HostObject::ItemSeq(other)) if self.ptr_eq(other)
            )),
            ("hashCode", []) => HostValue::Number(self.allocation_id() as i32 as f64),
            ("toString", []) => HostValue::String(self.to_java_string(runtime)?),
            _ => return Err(error(format!("No ItemSeq.{name} overload for {} arguments", args.len()))),
        })
    }
}

pub(super) fn static_fields() -> &'static [&'static str] { &[] }
pub(super) fn static_methods() -> &'static [&'static str] { &["<init>"] }

pub(super) fn class_call(
    runtime: &mut CanonicalRuntime<'_>,
    name: &str,
    args: &[HostValue],
) -> Result<HostValue, HostError> {
    let items = &runtime.logic.world.items;
    let sequence = match (name, args) {
        ("<init>", []) => ItemSeq::new(items.len()),
        ("<init>", [HostValue::Object(HostObject::ItemStackList(stacks))]) => {
            let mut sequence = ItemSeq::new(items.len());
            for stack in stacks.borrow().iter() {
                let stack = stack.as_ref().ok_or_else(|| error("NullPointerException: ItemStack"))?;
                check_stack_item(stack)?;
                sequence.add_stack(stack, |item| items.resolve(item).id());
            }
            sequence
        }
        _ => return Err(error(format!("No ItemSeq constructor overload for {} arguments", args.len()))),
    };
    Ok(object(HostObject::ItemSeq(SharedItemSeq::new(sequence))))
}

fn item_reference(value: &HostValue) -> Result<ContentRef, HostError> {
    match value {
        HostValue::Object(HostObject::Content(ContentValue::Item(item))) => Ok(item.clone()),
        _ => Err(error("Expected Item")),
    }
}

fn check_stack_item(stack: &ItemStackRef) -> Result<(), HostError> {
    if stack.borrow().item.is_none() {
        return Err(error("NullPointerException: Item"));
    }
    Ok(())
}
