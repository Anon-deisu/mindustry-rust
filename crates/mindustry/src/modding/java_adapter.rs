// Source: core/assets/scripts/global.js (extend / JavaAdapter call contract)
//! Native Rust callback adapter. The object is retained by Boa's tracing GC and
//! invokes script overrides on the same receiver used by native host consumers.
//! Java bytecode classes and Rhino's generated JVM subclasses are not provided.
use super::scripts::Scripts;
use boa_engine::{JsObject, JsResult, JsValue};

#[derive(Clone, Debug)]
pub struct JavaAdapter {
    object: JsObject,
}
impl JavaAdapter {
    pub fn new(
        scripts: &mut Scripts,
        base: JsObject,
        definition: JsObject,
        arguments: &[JsValue],
    ) -> JsResult<Self> {
        let mut values = vec![base.into(), definition.into()];
        values.extend_from_slice(arguments);
        let value = super::scripts::call_global(&mut scripts.context(), "JavaAdapter", &values)?;
        Ok(Self {
            object: value.as_object().unwrap().clone(),
        })
    }
    pub fn object(&self) -> &JsObject {
        &self.object
    }
    pub fn call(
        &self,
        scripts: &mut Scripts,
        method: &str,
        arguments: &[JsValue],
    ) -> JsResult<JsValue> {
        scripts.call(&self.object, method, arguments)
    }
    pub fn call_super(
        &self,
        scripts: &mut Scripts,
        method: &str,
        arguments: &[JsValue],
    ) -> JsResult<JsValue> {
        self.call(scripts, &format!("super${method}"), arguments)
    }
}
