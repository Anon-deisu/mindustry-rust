// Source: Arc/arc-core/src/arc/Events.java
// Source: Arc/arc-core/src/arc/struct/Seq.java
//! Synchronous class events and enum triggers. The caller owns the canonical bus
//! and supplies the currently borrowed application context to each fire.

use std::{
    any::{Any, TypeId},
    cell::RefCell,
    collections::{HashMap, hash_map::DefaultHasher},
    hash::{Hash, Hasher},
    marker::PhantomData,
    rc::{Rc, Weak},
};

/// A lifetime family keeps listeners stored independently of the canonical state
/// borrowed for one dispatch. Errors leave fire immediately, like a thrown listener exception.
pub trait EventContext: 'static {
    type Context<'a>;
    type Error;
}

type Callback<C> = dyn for<'a> Fn(
    &Events<C>,
    &mut <C as EventContext>::Context<'a>,
    &mut dyn Any,
) -> Result<(), <C as EventContext>::Error>;

/// The listener object itself, retained by callers that later call remove.
/// Cloning this handle retains the same Cons identity, not a second listener.
pub struct EventListener<C: EventContext, E: 'static> {
    callback: Rc<Callback<C>>,
    event: PhantomData<fn() -> E>,
}

impl<C: EventContext, E: 'static> Clone for EventListener<C, E> {
    fn clone(&self) -> Self {
        Self { callback: self.callback.clone(), event: PhantomData }
    }
}

/// A removal handle is weak: only the registered bus and an in-flight backing
/// array keep a native listener alive. Native Events.clear releases JS roots.
pub struct WeakEventListener<C: EventContext, E: 'static> {
    callback: Weak<Callback<C>>,
    event: PhantomData<fn() -> E>,
}
impl<C: EventContext, E: 'static> Clone for WeakEventListener<C, E> {
    fn clone(&self) -> Self { Self { callback: self.callback.clone(), event: PhantomData } }
}
impl<C: EventContext, E: 'static> WeakEventListener<C, E> {
    pub fn upgrade(&self) -> Option<EventListener<C, E>> {
        self.callback.upgrade().map(|callback| EventListener { callback, event: PhantomData })
    }
}
impl<C: EventContext, E: 'static> EventListener<C, E> {
    pub fn downgrade(&self) -> WeakEventListener<C, E> {
        WeakEventListener { callback: Rc::downgrade(&self.callback), event: PhantomData }
    }
    pub fn new(
        listener: impl for<'a> Fn(&Events<C>, &mut C::Context<'a>, &mut E) -> Result<(), C::Error> + 'static,
    ) -> Self {
        let callback: Rc<Callback<C>> = Rc::new(move |events, context, event| {
            listener(events, context, event.downcast_mut::<E>().unwrap())
        });
        Self { callback, event: PhantomData }
    }
}

struct TriggerKey {
    type_id: TypeId,
    value: Box<dyn Any>,
    value_hash: u64,
    equals: fn(&dyn Any, &dyn Any) -> bool,
}

impl TriggerKey {
    fn new<T: Eq + Hash + 'static>(value: T) -> Self {
        let mut hasher = DefaultHasher::new();
        value.hash(&mut hasher);
        Self {
            type_id: TypeId::of::<T>(),
            value: Box::new(value),
            value_hash: hasher.finish(),
            equals: |left, right| left.downcast_ref::<T>().unwrap() == right.downcast_ref::<T>().unwrap(),
        }
    }
}

enum EventKey {
    Class(TypeId),
    Trigger(TriggerKey),
}

impl PartialEq for EventKey {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Class(left), Self::Class(right)) => left == right,
            (Self::Trigger(left), Self::Trigger(right)) => {
                left.type_id == right.type_id && (left.equals)(&*left.value, &*right.value)
            }
            _ => false,
        }
    }
}
impl Eq for EventKey {}
impl Hash for EventKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        match self {
            Self::Class(type_id) => {
                0u8.hash(state);
                type_id.hash(state);
            }
            Self::Trigger(trigger) => {
                1u8.hash(state);
                trigger.type_id.hash(state);
                trigger.value_hash.hash(state);
            }
        }
    }
}

type ListenerArray<C> = Rc<RefCell<Vec<Option<Rc<Callback<C>>>>>>;

/// Seq(Cons.class): ordered, initially 16 slots. A fire retains this backing
/// array, so subsequent Seq.resize changes the sequence but not that fire's array.
struct ListenerSeq<C: EventContext> {
    items: ListenerArray<C>,
    size: usize,
}

impl<C: EventContext> ListenerSeq<C> {
    fn new() -> Self {
        Self { items: Rc::new(RefCell::new(vec![None; 16])), size: 0 }
    }

    fn add(&mut self, callback: Rc<Callback<C>>) {
        if self.size == self.items.borrow().len() {
            let capacity = ((self.size as f32 * 1.75) as usize).max(8);
            let mut items = vec![None; capacity];
            items[..self.size].clone_from_slice(&self.items.borrow()[..self.size]);
            self.items = Rc::new(RefCell::new(items));
        }
        self.items.borrow_mut()[self.size] = Some(callback);
        self.size += 1;
    }

    fn remove(&mut self, callback: &Rc<Callback<C>>) -> bool {
        let mut items = self.items.borrow_mut();
        for index in 0..self.size {
            if Rc::ptr_eq(items[index].as_ref().unwrap(), callback) {
                self.size -= 1;
                for target in index..self.size {
                    items[target] = items[target + 1].clone();
                }
                items[self.size] = None;
                return true;
            }
        }
        false
    }
}

/// Cloned bus handles share the same registry. Listener calls happen outside all
/// registry/array borrows, allowing synchronous nested fire, on, remove and clear.
pub struct Events<C: EventContext> {
    listeners: Rc<RefCell<HashMap<EventKey, ListenerSeq<C>>>>,
}

impl<C: EventContext> Clone for Events<C> {
    fn clone(&self) -> Self {
        Self { listeners: self.listeners.clone() }
    }
}
impl<C: EventContext> Default for Events<C> {
    fn default() -> Self {
        Self { listeners: Rc::new(RefCell::new(HashMap::new())) }
    }
}

impl<C: EventContext> Events<C> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn on<E: 'static>(&self, listener: &EventListener<C, E>) {
        self.listeners.borrow_mut()
            .entry(EventKey::Class(TypeId::of::<E>()))
            .or_insert_with(ListenerSeq::new)
            .add(listener.callback.clone());
    }

    pub fn run<T: Eq + Hash + 'static>(
        &self,
        trigger: T,
        listener: impl for<'a> Fn(&Events<C>, &mut C::Context<'a>) -> Result<(), C::Error> + 'static,
    ) {
        let callback: Rc<Callback<C>> = Rc::new(move |events, context, _| listener(events, context));
        self.listeners.borrow_mut()
            .entry(EventKey::Trigger(TriggerKey::new(trigger)))
            .or_insert_with(ListenerSeq::new)
            .add(callback);
    }

    pub fn remove<E: 'static>(&self, listener: &EventListener<C, E>) -> bool {
        // Events.remove uses ObjectMap.get(type, supplier), even for an absent class.
        self.listeners.borrow_mut()
            .entry(EventKey::Class(TypeId::of::<E>()))
            .or_insert_with(ListenerSeq::new)
            .remove(&listener.callback)
    }

    pub fn fire<'a, E: 'static>(&self, context: &mut C::Context<'a>, event: &mut E) -> Result<(), C::Error> {
        self.fire_as::<E, E>(context, event)
    }

    /// Events.fire(Class<?> ctype, T type): the lookup class is independent of
    /// the event object. A mismatched listener downcast fails at its invocation.
    pub fn fire_as<'a, Class: 'static, E: 'static>(
        &self,
        context: &mut C::Context<'a>,
        event: &mut E,
    ) -> Result<(), C::Error> {
        self.dispatch(&EventKey::Class(TypeId::of::<Class>()), context, event)
    }

    /// Runtime class lookup used by the script host for Events.fire(Class, T).
    /// The payload is still the caller's original event handle, not a copy of
    /// its fields; each listener performs the same typed cast as fire_as.
    pub fn fire_erased_class<'a>(
        &self,
        class: TypeId,
        context: &mut C::Context<'a>,
        event: &mut dyn Any,
    ) -> Result<(), C::Error> {
        self.dispatch(&EventKey::Class(class), context, event)
    }
    pub fn fire_trigger<'a, T: Clone + Eq + Hash + 'static>(
        &self,
        context: &mut C::Context<'a>,
        mut trigger: T,
    ) -> Result<(), C::Error> {
        self.dispatch(&EventKey::Trigger(TriggerKey::new(trigger.clone())), context, &mut trigger)
    }

    fn dispatch<'a>(
        &self,
        key: &EventKey,
        context: &mut C::Context<'a>,
        event: &mut dyn Any,
    ) -> Result<(), C::Error> {
        let (len, items) = {
            let registry = self.listeners.borrow();
            let Some(listeners) = registry.get(key) else { return Ok(()); };
            (listeners.size, listeners.items.clone())
        };
        for index in 0..len {
            // Java reads items[i] on each iteration; it does not snapshot Cons objects.
            // Removing a listener can shift entries and leave a null slot inside len.
            let callback = items.borrow()[index].as_ref().unwrap().clone();
            callback(self, context, event)?;
        }
        Ok(())
    }

    pub fn clear(&self) {
        self.listeners.borrow_mut().clear();
    }
}
