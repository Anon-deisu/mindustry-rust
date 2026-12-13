//! Scoped access to the live application from Boa. JS owns canonical references,
//! never body snapshots, service borrows, or pointers to an application frame.
use super::{
    console_host::HostObject,
    scripts::{ScriptError, call_global},
};
use boa_engine::{
    Context, Finalize, JsData, JsError, JsNativeError, JsObject, JsResult, JsString, JsValue,
    NativeFunction, Trace, object::builtins::JsArray,
};
use std::{
    cell::{Cell, RefCell, RefMut},
    fmt,
    ptr::NonNull,
    rc::Rc,
};

#[derive(Clone, Debug)]
pub enum HostValue {
    Undefined,
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Object(HostObject),
    Array(Vec<HostValue>),
}

#[derive(Clone, Debug)]
pub struct HostError {
    message: String,
}
impl HostError {
    pub fn new(message: String) -> Self {
        Self { message }
    }
}
impl fmt::Display for HostError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}
impl std::error::Error for HostError {}
impl From<HostError> for JsError {
    fn from(value: HostError) -> Self {
        JsNativeError::error().with_message(value.message).into()
    }
}

/// Argument conversion and result wrapping happen outside each operation.
/// Implementations resolve references against current owning slots. Ordinary
/// predicate callbacks are staged in JS; a synchronous native event explicitly
/// reborrows its event context into a distinct HostRuntime before dispatch.
pub trait HostRuntime {
    fn root(&mut self, name: &str) -> Result<HostValue, HostError>;
    fn get(&mut self, object: &HostObject, name: &str) -> Result<HostValue, HostError>;
    fn set(&mut self, object: &HostObject, name: &str, value: HostValue) -> Result<(), HostError>;
    fn call(
        &mut self,
        object: &HostObject,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError>;
}

/// Stable owner shared by Scripts and its actual native event listeners.
#[derive(Clone)]
pub struct ScriptEngine {
    context: Rc<RefCell<Context>>,
    retired_callbacks: Rc<RefCell<Vec<u64>>>,
}
impl ScriptEngine {
    pub(super) fn new(context: Context) -> Self {
        Self {
            context: Rc::new(RefCell::new(context)),
            retired_callbacks: Rc::new(RefCell::new(Vec::new())),
        }
    }
    pub(super) fn borrow_mut(&self) -> RefMut<'_, Context> {
        self.context.borrow_mut()
    }
    /// The last native listener owner retires its callback without entering JS
    /// from Drop. A fire's retained old ListenerArray keeps this lease alive
    /// after Events.clear, exactly as Arc's backing-array dispatch does.
    pub fn retire_callback(&self, callback: u64) {
        self.retired_callbacks.borrow_mut().push(callback);
    }
    pub(super) fn collect_retired_callbacks(&self, context: &mut Context) -> JsResult<()> {
        let callbacks = std::mem::take(&mut *self.retired_callbacks.borrow_mut());
        for callback in callbacks {
            call_global(
                context,
                "__releaseHostCallback",
                &[JsValue::from(callback as f64)],
            )?;
        }
        Ok(())
    }
    pub fn dispatch(
        &self,
        callback: u64,
        payload: HostValue,
        runtime: &mut dyn HostRuntime,
    ) -> Result<(), ScriptError> {
        self.dispatch_result(callback, payload, runtime, |_| ())
    }
    /// Synchronous Java boolean callbacks apply JavaScript's boolean conversion.
    /// They share the event dispatcher so reentrancy and exception transport are
    /// identical to void callbacks; only a successful return is converted.
    pub fn dispatch_bool(
        &self,
        callback: u64,
        payload: HostValue,
        runtime: &mut dyn HostRuntime,
    ) -> Result<bool, ScriptError> {
        self.dispatch_result(callback, payload, runtime, |value| value.to_boolean())
    }
    fn dispatch_result<R>(
        &self,
        callback: u64,
        payload: HostValue,
        runtime: &mut dyn HostRuntime,
        result: impl FnOnce(JsValue) -> R,
    ) -> Result<R, ScriptError> {
        let native_context = ACTIVE_CONTEXT
            .with(|slot| slot.get())
            .filter(|pointer| pointer.as_ptr() == self.context.as_ptr());
        let result = with_runtime(runtime, || {
            self.with_context(|context| {
                self.collect_retired_callbacks(context)?;
                let payload = into_js(payload, context)?;
                call_global(
                    context,
                    "__dispatchHostEvent",
                    &[JsValue::from(callback as f64), payload],
                )
                .map(result)
            })
        });
        result.map_err(|error| {
            if let Some(context) = native_context {
                NATIVE_EXCEPTIONS.with(|frames| {
                    let mut frames = frames.borrow_mut();
                    let frame = frames
                        .last_mut()
                        .expect("Native Context capability has an exception frame");
                    assert_eq!(frame.context, context);
                    frame.error = Some(error.clone());
                });
            }
            ScriptError {
                file: "event".into(),
                message: error.to_string(),
            }
        })
    }
    pub fn release_callback(&self, callback: u64) -> Result<bool, ScriptError> {
        self.with_context(|context| {
            self.collect_retired_callbacks(context)?;
            call_global(
                context,
                "__releaseHostCallback",
                &[JsValue::from(callback as f64)],
            )
            .map(|value| value.as_boolean().unwrap())
        })
        .map_err(|error| ScriptError {
            file: "event".into(),
            message: error.to_string(),
        })
    }
    fn with_context<R>(&self, action: impl FnOnce(&mut Context) -> R) -> R {
        let current = ACTIVE_CONTEXT.with(|slot| slot.get());
        if let Some(pointer) = current.filter(|p| p.as_ptr() == self.context.as_ptr()) {
            // Consume this native-call capability until the callback returns.
            // Nested native calls install their own shorter Context capability.
            let guard = ContextGuard(ACTIVE_CONTEXT.with(|slot| slot.replace(None)));
            // SAFETY: native_context establishes the unique suspended callback
            // borrow. Same-owner pointer equality excludes every other engine.
            let result = action(unsafe { &mut *pointer.as_ptr() });
            drop(guard);
            result
        } else {
            let mut context = self.context.borrow_mut();
            let result = action(&mut context);
            context.clear_kept_objects();
            result
        }
    }
}

struct RuntimeFrame<'a> {
    runtime: &'a mut dyn HostRuntime,
    busy: Cell<bool>,
}
thread_local! {
    static CURRENT: RefCell<Option<NonNull<RuntimeFrame<'static>>>> = const { RefCell::new(None) };
    static ACTIVE_CONTEXT: Cell<Option<NonNull<Context>>> = const { Cell::new(None) };
    // JsError is an ordinary Rust root here, traced through its contained Gc
    // handles. The stack never resides inside a NativeReceiver or other Gc data.
    static NATIVE_EXCEPTIONS: RefCell<Vec<NativeException>> = const { RefCell::new(Vec::new()) };
}
struct NativeException {
    context: NonNull<Context>,
    error: Option<JsError>,
}
struct ExceptionGuard;
impl Drop for ExceptionGuard {
    fn drop(&mut self) {
        NATIVE_EXCEPTIONS.with(|frames| {
            frames.borrow_mut().pop();
        });
    }
}
struct RuntimeGuard(Option<NonNull<RuntimeFrame<'static>>>);
impl Drop for RuntimeGuard {
    fn drop(&mut self) {
        CURRENT.with(|slot| *slot.borrow_mut() = self.0);
    }
}
struct BusyGuard<'a>(&'a Cell<bool>);
impl Drop for BusyGuard<'_> {
    fn drop(&mut self) {
        self.0.set(false);
    }
}
struct ContextGuard(Option<NonNull<Context>>);
impl Drop for ContextGuard {
    fn drop(&mut self) {
        ACTIVE_CONTEXT.with(|slot| slot.set(self.0));
    }
}

/// Native function entry lends its Context only while it invokes a provider.
/// Providers never receive this pointer; an actual event listener may consume
/// it through its matching ScriptEngine and reborrow the suspended Context.
fn native_context<R>(
    context: &mut Context,
    action: impl FnOnce() -> Result<R, HostError>,
) -> JsResult<R> {
    let pointer = NonNull::from(context);
    NATIVE_EXCEPTIONS.with(|frames| {
        frames.borrow_mut().push(NativeException {
            context: pointer,
            error: None,
        })
    });
    let exception_guard = ExceptionGuard;
    let guard = ContextGuard(ACTIVE_CONTEXT.with(|slot| slot.replace(Some(pointer))));
    let result = action();
    let exception =
        NATIVE_EXCEPTIONS.with(|frames| frames.borrow_mut().last_mut().unwrap().error.take());
    drop(guard);
    drop(exception_guard);
    match result {
        Ok(value) => Ok(value),
        Err(error) => Err(match exception {
            Some(original) => original,
            None => error.into(),
        }),
    }
}

/// The only lifetime-erased application access in the JS host.
///
/// SAFETY INVARIANT: `frame` stays on this stack until `action` returns or
/// unwinds; the guard restores the preceding scope before `frame` is dropped.
/// The TLS slot is never exposed to JS. Each provider frame's busy flag forbids
/// borrowing that provider again while it runs. A synchronous native event may
/// create a distinct provider by safely reborrowing the event's current owning
/// parts, then dispatch on the suspended native Context. Argument coercion and
/// result wrapping happen outside the provider borrow; callback dispatch takes
/// the Context capability and restores it on return/unwind.
pub(crate) fn with_runtime<R>(runtime: &mut dyn HostRuntime, action: impl FnOnce() -> R) -> R {
    let mut frame = RuntimeFrame {
        runtime,
        busy: Cell::new(false),
    };
    let pointer = NonNull::from(&mut frame).cast::<RuntimeFrame<'static>>();
    let guard = RuntimeGuard(CURRENT.with(|slot| slot.replace(Some(pointer))));
    let result = action();
    drop(guard);
    result
}

fn with_current<R>(
    action: impl FnOnce(&mut dyn HostRuntime) -> Result<R, HostError>,
) -> Result<R, HostError> {
    let pointer = CURRENT.with(|slot| *slot.borrow()).ok_or_else(|| {
        HostError::new("Host access requires an active application runtime".into())
    })?;
    // SAFETY: the scoped stack frame is alive. The busy flag and runtime are
    // disjoint fields; reentry may inspect busy, but cannot reborrow runtime.
    let busy = unsafe { &(*pointer.as_ptr()).busy };
    if busy.replace(true) {
        return Err(HostError::new(
            "A native callback must enter its event's runtime scope".into(),
        ));
    }
    let guard = BusyGuard(busy);
    // SAFETY: busy was false and remains true through this operation. No second
    // access to this runtime can proceed until guard releases the borrow.
    let result = action(unsafe { &mut *(*pointer.as_ptr()).runtime });
    drop(guard);
    result
}

#[derive(Debug)]
struct NativeReceiver(HostObject);
impl Finalize for NativeReceiver {}
// SAFETY: HostObject contains only canonical Rust handles and scalar identity;
// no JsValue, JsObject, Gc, or pointer to HostRuntime is stored in this data.
unsafe impl Trace for NativeReceiver {
    boa_engine::gc::empty_trace!();
}
impl JsData for NativeReceiver {}

fn argument(args: &[JsValue], index: usize) -> JsResult<&JsValue> {
    args.get(index).ok_or_else(|| {
        JsNativeError::typ()
            .with_message(format!("Missing host argument {}", index + 1))
            .into()
    })
}
fn receiver(value: &JsValue) -> JsResult<HostObject> {
    value
        .as_object()
        .and_then(|object| object.downcast_ref::<NativeReceiver>().map(|v| v.0.clone()))
        .ok_or_else(|| {
            JsNativeError::typ()
                .with_message("Expected a canonical native receiver")
                .into()
        })
}
fn member(value: &JsValue) -> JsResult<String> {
    value
        .as_string()
        .map(JsString::to_std_string_escaped)
        .ok_or_else(|| {
            JsNativeError::typ()
                .with_message("Host member name must be a string")
                .into()
        })
}

pub(crate) fn into_js(value: HostValue, context: &mut Context) -> JsResult<JsValue> {
    Ok(match value {
        HostValue::Undefined => JsValue::undefined(),
        HostValue::Null => JsValue::null(),
        HostValue::Bool(value) => value.into(),
        HostValue::Number(value) => value.into(),
        HostValue::String(value) => JsString::from(value).into(),
        HostValue::Array(values) => {
            let values = values
                .into_iter()
                .map(|value| into_js(value, context))
                .collect::<JsResult<Vec<_>>>()?;
            JsArray::from_iter(values, context).into()
        }
        HostValue::Object(object) => {
            let identity: JsValue = JsString::from(object.identity_key()).into();
            let class: JsValue = JsString::from(object.class_name()).into();
            let fields: JsValue = JsArray::from_iter(
                object.fields().iter().map(|s| JsString::from(*s).into()),
                context,
            )
            .into();
            let methods: JsValue = JsArray::from_iter(
                object.methods().iter().map(|s| JsString::from(*s).into()),
                context,
            )
            .into();
            let native = JsObject::from_proto_and_data(None, NativeReceiver(object));
            call_global(
                context,
                "__wrapNativeReceiver",
                &[native.into(), identity, class, fields, methods],
            )?
        }
    })
}

fn from_js(value: &JsValue, context: &mut Context) -> JsResult<HostValue> {
    if value.is_undefined() {
        return Ok(HostValue::Undefined);
    }
    if value.is_null() {
        return Ok(HostValue::Null);
    }
    if let Some(value) = value.as_boolean() {
        return Ok(HostValue::Bool(value));
    }
    if let Some(value) = value.as_number() {
        return Ok(HostValue::Number(value));
    }
    if let Some(value) = value.as_string() {
        return Ok(HostValue::String(value.to_std_string_escaped()));
    }
    let object = value
        .as_object()
        .ok_or_else(|| JsNativeError::typ().with_message("Unsupported native argument type"))?;
    if object.is_array() {
        let array = JsArray::from_object(object.clone())?;
        let mut values = Vec::new();
        for index in 0..array.length(context)? {
            values.push(from_js(&array.at(index as i64, context)?, context)?);
        }
        return Ok(HostValue::Array(values));
    }
    let native = call_global(context, "__unwrapNativeReceiver", &[value.clone()])?;
    Ok(HostValue::Object(receiver(&native)?))
}

fn root(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let name = member(argument(args, 0)?)?;
    let value = native_context(context, || with_current(|runtime| runtime.root(&name)))?;
    into_js(value, context)
}
fn get(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let receiver = receiver(argument(args, 0)?)?;
    let name = member(argument(args, 1)?)?;
    let value = native_context(context, || {
        with_current(|runtime| runtime.get(&receiver, &name))
    })?;
    into_js(value, context)
}
fn set(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let receiver = receiver(argument(args, 0)?)?;
    let name = member(argument(args, 1)?)?;
    let value = from_js(argument(args, 2)?, context)?;
    native_context(context, || {
        with_current(|runtime| runtime.set(&receiver, &name, value))
    })?;
    Ok(JsValue::undefined())
}
fn call(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let receiver = receiver(argument(args, 0)?)?;
    let name = member(argument(args, 1)?)?;
    let values = args[2..]
        .iter()
        .map(|value| from_js(value, context))
        .collect::<JsResult<Vec<_>>>()?;
    let value = native_context(context, || {
        with_current(|runtime| runtime.call(&receiver, &name, &values))
    })?;
    into_js(value, context)
}

pub(crate) fn functions() -> [(&'static str, usize, NativeFunction); 4] {
    [
        ("__hostRoot", 1, NativeFunction::from_fn_ptr(root)),
        ("__hostGet", 2, NativeFunction::from_fn_ptr(get)),
        ("__hostSet", 3, NativeFunction::from_fn_ptr(set)),
        ("__hostCall", 2, NativeFunction::from_fn_ptr(call)),
    ]
}
