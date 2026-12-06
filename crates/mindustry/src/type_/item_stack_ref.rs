// Source: core/src/mindustry/type/ItemStack.java
//! Object-bearing ItemStack API. ItemStack remains the explicit value/wire projection.
use crate::{content::ContentRegistry, ctype::ContentRef, type_::ItemStack};
use std::{cell::{Ref, RefCell, RefMut}, cmp::Ordering, rc::Rc};

#[derive(Debug)]
pub struct ItemStackBody {
    /// A real Item reference. Public field assignment and set may store null.
    pub item: Option<ContentRef>,
    pub amount: i32,
}
#[derive(Clone, Debug)]
pub struct ItemStackRef(Rc<RefCell<ItemStackBody>>);
impl ItemStackRef {
    pub fn new(item: Option<ContentRef>, amount: i32, copper: &ContentRef) -> Self {
        Self::from_item(item.unwrap_or_else(|| copper.clone()), amount)
    }
    pub fn from_item(item: ContentRef, amount: i32) -> Self {
        Self(Rc::new(RefCell::new(ItemStackBody { item: Some(item), amount })))
    }
    pub fn serialization_default(copper: &ContentRef) -> Self { Self::from_item(copper.clone(), 0) }
    pub fn borrow(&self) -> Ref<'_, ItemStackBody> { self.0.borrow() }
    pub fn borrow_mut(&self) -> RefMut<'_, ItemStackBody> { self.0.borrow_mut() }
    pub fn ptr_eq(&self, other: &Self) -> bool { Rc::ptr_eq(&self.0, &other.0) }
    pub fn allocation_id(&self) -> usize { Rc::as_ptr(&self.0) as usize }
    pub fn reference_count(&self) -> usize { Rc::strong_count(&self.0) }
    /// ItemStack overrides equals, but inherits Object.hashCode.
    pub fn identity_hash(&self) -> i32 { self.allocation_id() as i32 }
    pub fn set(&self, item: Option<ContentRef>, amount: i32) -> Self {
        *self.borrow_mut() = ItemStackBody { item, amount };
        self.clone()
    }
    pub fn copy(&self, copper: &ContentRef) -> Self {
        let stack = self.borrow();
        Self::new(stack.item.clone(), stack.amount, copper)
    }
    pub fn equals(&self, other: Option<&Self>) -> bool {
        other.is_some_and(|other| {
            let left = self.borrow(); let right = other.borrow();
            left.item == right.item && left.amount == right.amount
        })
    }
    pub fn compare_to(&self, other: &Self) -> Ordering {
        self.borrow().item.as_ref().unwrap().id().cmp(&other.borrow().item.as_ref().unwrap().id())
    }
    /// Calls Item.compareTo on the original live bodies, including a script-written Content.id.
    pub fn compare_to_with(&self, other: &Self, compare_items: impl FnOnce(&ContentRef, &ContentRef) -> Ordering) -> Ordering {
        compare_items(self.borrow().item.as_ref().unwrap(), other.borrow().item.as_ref().unwrap())
    }
    pub fn to_java_string(&self, item_to_string: impl FnOnce(&ContentRef) -> String) -> String {
        let stack = self.borrow();
        let item = stack.item.as_ref().map(item_to_string).unwrap_or_else(|| "null".into());
        format!("{item}: {}", stack.amount)
    }
    pub fn mult(stacks: &ItemStackArrayRef, amount: f32, copper: &ContentRef) -> ItemStackArrayRef {
        ItemStackArrayRef::from_stacks(stacks.iter().map(|reference| {
            let stack = reference.borrow();
            Self::new(stack.item.clone(), crate::arc::math::Mathf::round(stack.amount as f32 * amount), copper)
        }).collect())
    }
    pub fn with(items: &[(Option<ContentRef>, i32)], copper: &ContentRef) -> ItemStackArrayRef {
        ItemStackArrayRef::from_stacks(Self::list(items, copper))
    }
    pub fn list(items: &[(Option<ContentRef>, i32)], copper: &ContentRef) -> Vec<Self> {
        items.iter().map(|(item, amount)| Self::new(item.clone(), *amount, copper)).collect()
    }
    pub fn copy_all(stacks: &ItemStackArrayRef, copper: &ContentRef) -> ItemStackArrayRef {
        ItemStackArrayRef::from_stacks(stacks.iter().map(|stack| stack.copy(copper)).collect())
    }
    /// A source allocation boundary, never a conversion of an existing object wrapper.
    pub fn from_value(value: ItemStack, item: ContentRef) -> Self { Self::from_item(item, value.amount) }
    pub fn to_json(&self) -> serde_json::Value {
        let stack = self.borrow();
        serde_json::json!({"item": stack.item.as_ref().map(ContentRef::declared_name), "amount": stack.amount})
    }
    pub fn from_json(value: &serde_json::Value, registry: &ContentRegistry) -> Result<Self, String> {
        let projected = ItemStack::from_json(value, registry)?;
        let raw_item = &value["item"];
        let name = match raw_item {
            serde_json::Value::Null => None,
            serde_json::Value::String(name) => Some(name.clone()),
            serde_json::Value::Bool(value) => Some(value.to_string()),
            serde_json::Value::Number(value) => Some(value.to_string()),
            _ => unreachable!(), // The typed JsonIO parser above rejects containers.
        };
        let item = match name.as_deref().and_then(|name| registry.id(crate::ctype::ContentType::Item, name)) {
            Some(id) => registry.item_reference(id),
            None => registry.item_builtin_reference(crate::content::Items::COPPER),
        };
        Ok(Self::from_item(item, projected.amount))
    }
    pub fn item_id(&self) -> crate::ContentId { self.borrow().item.as_ref().unwrap().id() }
    pub fn item_name(&self) -> String { self.borrow().item.as_ref().unwrap().declared_name().to_owned() }
    pub fn amount(&self) -> i32 { self.borrow().amount }
}
impl PartialEq for ItemStackRef {
    fn eq(&self, other: &Self) -> bool { self.equals(Some(other)) }
}
impl Eq for ItemStackRef {}
impl crate::arc::structs::object_set::JavaHash for ItemStackRef {
    fn java_hash_code(&self) -> i32 { self.identity_hash() }
}

/// A Java ItemStack[] reference, including null. Length is immutable; elements are replaceable.
/// Cloning retains this array, while shallow_copy creates a new array of the same object references.
#[derive(Clone, Debug, Default)]
pub struct ItemStackArrayRef(Option<Rc<RefCell<Box<[Option<ItemStackRef>]>>>>);
impl ItemStackArrayRef {
    pub fn null() -> Self { Self(None) }
    pub fn is_null(&self) -> bool { self.0.is_none() }
    pub fn new(stacks: Vec<Option<ItemStackRef>>) -> Self {
        Self(Some(Rc::new(RefCell::new(stacks.into_boxed_slice()))))
    }
    pub fn from_stacks(stacks: Vec<ItemStackRef>) -> Self { Self::new(stacks.into_iter().map(Some).collect()) }
    pub fn from_values(stacks: Vec<ItemStack>, mut bind_item: impl FnMut(crate::ContentId) -> ContentRef) -> Self {
        Self::from_stacks(stacks.into_iter().map(|value| ItemStackRef::from_value(value, bind_item(value.item))).collect())
    }
    /// The sole static ItemStack.empty allocation. It has no outgoing object edges.
    pub fn empty() -> Self { EMPTY.with(Clone::clone) }
    pub fn borrow(&self) -> Ref<'_, [Option<ItemStackRef>]> {
        Ref::map(self.0.as_ref().unwrap().borrow(), |entries| &**entries)
    }
    pub fn borrow_mut(&self) -> RefMut<'_, [Option<ItemStackRef>]> {
        RefMut::map(self.0.as_ref().unwrap().borrow_mut(), |entries| &mut **entries)
    }
    pub fn get(&self, index: usize) -> Option<ItemStackRef> { self.borrow()[index].clone() }
    pub fn set(&self, index: usize, stack: Option<ItemStackRef>) { self.borrow_mut()[index] = stack; }
    pub fn len(&self) -> usize { self.borrow().len() }
    pub fn is_empty(&self) -> bool { self.len() == 0 }
    pub fn allocation_id(&self) -> usize { self.0.as_ref().map_or(0, |array| Rc::as_ptr(array) as usize) }
    pub fn reference_count(&self) -> usize { self.0.as_ref().map_or(0, Rc::strong_count) }
    pub fn ptr_eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) { (Some(a),Some(b)) => Rc::ptr_eq(a,b), (None,None) => true, _ => false }
    }
    pub fn shallow_copy(&self) -> Self { Self::new(self.borrow().to_vec()) }
    /// Enhanced-for retains the original array but reads each element when visited.
    pub fn iter(&self) -> ItemStackArrayIter { ItemStackArrayIter { array: self.clone(), index: 0 } }
}
pub struct ItemStackArrayIter { array: ItemStackArrayRef, index: usize }
impl Iterator for ItemStackArrayIter {
    type Item = ItemStackRef;
    fn next(&mut self) -> Option<Self::Item> {
        if self.index == self.array.len() { return None; }
        let stack = self.array.get(self.index).unwrap(); self.index += 1; Some(stack)
    }
    fn size_hint(&self) -> (usize, Option<usize>) { let len = self.array.len() - self.index; (len,Some(len)) }
}
impl ExactSizeIterator for ItemStackArrayIter {}
impl IntoIterator for &ItemStackArrayRef {
    type Item = ItemStackRef;
    type IntoIter = ItemStackArrayIter;
    fn into_iter(self) -> Self::IntoIter { self.iter() }
}
thread_local! { static EMPTY: ItemStackArrayRef = ItemStackArrayRef::new(Vec::new()); }
