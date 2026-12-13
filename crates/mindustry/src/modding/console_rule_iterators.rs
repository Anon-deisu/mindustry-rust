// Source: arc-core/src/arc/struct/{ObjectSet,ObjectMap}.java
//! Retained source cursors. Each native call borrows one live table briefly;
//! callbacks run in JS after this call returns. Entries.next reuses one entry.
use super::{
    console_host::{CanonicalRuntime, HostObject, error, number, object, string},
    console_rule_children::RuleCollectionObject,
    script_host::{HostError, HostValue},
};
use crate::{ctype::{ContentRef, ContentValue}, game::rules_collections::{RuleCursorRef, RuleMapCursorRef}};
use std::{cell::RefCell, rc::Rc};

#[derive(Clone, Debug)]
enum Cursor {
    Set(RuleCursorRef),
    IntMap(RuleMapCursorRef<ContentRef, i32>),
    Strings(RuleMapCursorRef<String, String>),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum IteratorKind { Set, Entries, Keys, Values }

#[derive(Clone, Debug)]
pub struct RuleIteratorObject {
    collection: RuleCollectionObject,
    cursor: Cursor,
    kind: IteratorKind,
}

impl RuleIteratorObject {
    pub(super) fn new(collection: RuleCollectionObject, kind: IteratorKind) -> Self {
        let map_kind = match kind { IteratorKind::Entries => 0, IteratorKind::Keys => 1, IteratorKind::Values => 2, IteratorKind::Set => 0 };
        let cursor = match &collection {
            RuleCollectionObject::Blocks(v) | RuleCollectionObject::Units(v) => Cursor::Set(v.iterator_cursor()),
            RuleCollectionObject::Content(v) => Cursor::Set(v.iterator_cursor()),
            RuleCollectionObject::Flags(v) => Cursor::Set(v.iterator_cursor()),
            RuleCollectionObject::BlockLimits(v) => Cursor::IntMap(v.iterator_cursor(map_kind)),
            RuleCollectionObject::Tags(v) | RuleCollectionObject::Strings(v) => Cursor::Strings(v.iterator_cursor(map_kind)),
        };
        Self { collection, cursor, kind }
    }
    fn cursor_id(&self) -> usize {
        match &self.cursor {
            Cursor::Set(v) => Rc::as_ptr(v) as usize,
            Cursor::IntMap(v) => Rc::as_ptr(v) as usize,
            Cursor::Strings(v) => Rc::as_ptr(v) as usize,
        }
    }
    pub fn identity_key(&self) -> String { format!("ruleiterator:{}", self.cursor_id()) }
    pub fn class_name(&self) -> &'static str {
        match (&self.collection, self.kind) {
            (_, IteratorKind::Set) => "arc.struct.ObjectSet$ObjectSetIterator",
            (RuleCollectionObject::BlockLimits(_), IteratorKind::Entries) => "arc.struct.ObjectIntMap$Entries",
            (RuleCollectionObject::BlockLimits(_), IteratorKind::Keys) => "arc.struct.ObjectIntMap$Keys",
            (RuleCollectionObject::BlockLimits(_), IteratorKind::Values) => "arc.struct.ObjectIntMap$Values",
            (_, IteratorKind::Entries) => "arc.struct.ObjectMap$Entries",
            (_, IteratorKind::Keys) => "arc.struct.ObjectMap$Keys",
            (_, IteratorKind::Values) => "arc.struct.ObjectMap$Values",
        }
    }
    pub fn methods(&self) -> &'static [&'static str] {
        if self.kind == IteratorKind::Entries || (self.kind == IteratorKind::Values && matches!(self.collection, RuleCollectionObject::BlockLimits(_))) { &["hasNext", "next", "remove", "reset", "iterator"] }
        else { &["hasNext", "next", "remove", "reset", "iterator", "toSeq"] }
    }
    fn state(&self) -> (bool, bool, isize) {
        match &self.cursor {
            Cursor::Set(v) => { let v=v.borrow(); (v.valid,v.has_next,v.current_index) },
            Cursor::IntMap(v) => { let v=v.borrow(); (v.position.valid,v.position.has_next,v.position.current_index) },
            Cursor::Strings(v) => { let v=v.borrow(); (v.position.valid,v.position.has_next,v.position.current_index) },
        }
    }
    pub fn get(&self, name: &str) -> Result<HostValue, HostError> {
        match name { "hasNext" => Ok(HostValue::Bool(self.state().1)), _ => Err(error(format!("Iterator has no field '{name}'"))) }
    }
    pub fn set(&self, name: &str, value: HostValue) -> Result<(), HostError> {
        let HostValue::Bool(value)=value else {return Err(error("Expected boolean"));};
        if name != "hasNext" { return Err(error(format!("Iterator has no field '{name}'"))); }
        match &self.cursor {
            Cursor::Set(v) => v.borrow_mut().has_next=value,
            Cursor::IntMap(v) => v.borrow_mut().position.has_next=value,
            Cursor::Strings(v) => v.borrow_mut().position.has_next=value,
        }
        Ok(())
    }
    fn next(&self) -> Result<HostValue, HostError> {
        let (valid, has_next, _) = self.state();
        if !has_next { return Err(error("NoSuchElementException")); }
        if !valid { return Err(error("#iterator() cannot be used nested.")); }
        let value = match (&self.collection, &self.cursor) {
            (RuleCollectionObject::Blocks(v), Cursor::Set(c)) => v.cursor_next(&mut c.borrow_mut()).map(|v| object(HostObject::Content(ContentValue::Block(v)))),
            (RuleCollectionObject::Units(v), Cursor::Set(c)) => v.cursor_next(&mut c.borrow_mut()).map(|v| object(HostObject::Content(ContentValue::Unit(v)))),
            (RuleCollectionObject::Content(v), Cursor::Set(c)) => v.cursor_next(&mut c.borrow_mut()).map(|v| object(HostObject::Content(v))),
            (RuleCollectionObject::Flags(v), Cursor::Set(c)) => v.cursor_next(&mut c.borrow_mut()).map(HostValue::String),
            (RuleCollectionObject::BlockLimits(v), Cursor::IntMap(c)) => {
                let pair = v.cursor_next(&mut c.borrow_mut());
                match (self.kind, pair) {
                    (IteratorKind::Keys, Some((key, _))) => Some(object(HostObject::Content(ContentValue::Block(key)))),
                    (IteratorKind::Values, Some((_, value))) => Some(HostValue::Number(value as f64)),
                    _ => None,
                }
            },
            (RuleCollectionObject::Tags(v) | RuleCollectionObject::Strings(v), Cursor::Strings(c)) => {
                let pair = v.cursor_next(&mut c.borrow_mut());
                match (self.kind, pair) {
                    (IteratorKind::Keys, Some((key, _))) => Some(HostValue::String(key)),
                    (IteratorKind::Values, Some((_, value))) => Some(HostValue::String(value)),
                    _ => None,
                }
            },
            _ => unreachable!(),
        };
        if self.kind == IteratorKind::Entries {
            return Ok(object(HostObject::RuleEntry(RuleEntryObject::from_iterator(self))));
        }
        Ok(value.unwrap_or_else(|| if self.kind == IteratorKind::Values && matches!(self.collection, RuleCollectionObject::BlockLimits(_)) { HostValue::Number(0.0) } else { HostValue::Null }))
    }
    fn reset(&self) {
        match (&self.collection, &self.cursor) {
            (RuleCollectionObject::Blocks(v) | RuleCollectionObject::Units(v), Cursor::Set(c)) => v.cursor_reset(&mut c.borrow_mut()),
            (RuleCollectionObject::Content(v), Cursor::Set(c)) => v.cursor_reset(&mut c.borrow_mut()),
            (RuleCollectionObject::Flags(v), Cursor::Set(c)) => v.cursor_reset(&mut c.borrow_mut()),
            (RuleCollectionObject::BlockLimits(v), Cursor::IntMap(c)) => v.cursor_reset(&mut c.borrow_mut()),
            (RuleCollectionObject::Tags(v) | RuleCollectionObject::Strings(v), Cursor::Strings(c)) => v.cursor_reset(&mut c.borrow_mut()),
            _ => unreachable!(),
        }
    }
    fn remove(&self) -> Result<(),HostError> {
        if self.state().2 < 0 { return Err(error("next must be called before remove.")); }
        match (&self.collection, &self.cursor) {
            (RuleCollectionObject::Blocks(v) | RuleCollectionObject::Units(v), Cursor::Set(c)) => v.cursor_remove(&mut c.borrow_mut()),
            (RuleCollectionObject::Content(v), Cursor::Set(c)) => v.cursor_remove(&mut c.borrow_mut()),
            (RuleCollectionObject::Flags(v), Cursor::Set(c)) => v.cursor_remove(&mut c.borrow_mut()),
            (RuleCollectionObject::BlockLimits(v), Cursor::IntMap(c)) => v.cursor_remove(&mut c.borrow_mut()),
            (RuleCollectionObject::Tags(v) | RuleCollectionObject::Strings(v), Cursor::Strings(c)) => v.cursor_remove(&mut c.borrow_mut()),
            _ => unreachable!(),
        }
        Ok(())
    }
    pub(super) fn call(&self, runtime:&mut CanonicalRuntime<'_>, name:&str, args:&[HostValue])->Result<HostValue,HostError> {
        match (name,args) {
            ("hasNext",[]) => { let (valid,next,_)=self.state(); if !valid {return Err(error("#iterator() cannot be used nested."));} Ok(HostValue::Bool(next)) },
            ("next",[]) => self.next(),
            ("reset",[]) => { self.reset(); Ok(HostValue::Undefined) },
            ("remove",[]) => { self.remove()?; Ok(HostValue::Undefined) },
            ("iterator",[]) => Ok(object(HostObject::RuleIterator(self.clone()))),
            ("toSeq",[]) => {
                let values=RuleSequenceObject::new();
                while self.state().1 { values.0.borrow_mut().push(self.next()?); }
                Ok(object(HostObject::RuleSequence(values)))
            },
            ("toSeq",[HostValue::Object(target)]) => {
                use super::script_host::HostRuntime;
                while self.state().1 { runtime.call(target,"add",&[self.next()?])?; }
                Ok(object(target.clone()))
            },
            _=>Err(error(format!("No {}.{name} overload for {} arguments",self.class_name(),args.len()))),
        }
    }
}

#[derive(Clone, Debug)]
pub enum RuleEntryObject {
    IntMap(Rc<RefCell<(Option<ContentRef>,Option<i32>)>>),
    Strings(Rc<RefCell<(Option<String>,Option<String>)>>),
}
impl RuleEntryObject {
    fn from_iterator(iterator:&RuleIteratorObject)->Self {
        match &iterator.cursor {
            Cursor::IntMap(cursor)=>Self::IntMap(cursor.borrow().entry.clone()),
            Cursor::Strings(cursor)=>Self::Strings(cursor.borrow().entry.clone()),
            Cursor::Set(_)=>unreachable!(),
        }
    }
    pub fn identity_key(&self)->String {
        let id=match self { Self::IntMap(v)=>Rc::as_ptr(v) as usize,Self::Strings(v)=>Rc::as_ptr(v) as usize };
        format!("ruleentry:{id}")
    }
    pub fn class_name(&self)->&'static str { match self {Self::IntMap(_)=>"arc.struct.ObjectIntMap$Entry",Self::Strings(_)=>"arc.struct.ObjectMap$Entry"} }
    pub fn get(&self,name:&str)->Result<HostValue,HostError> {
        match (self,name) {
            (Self::IntMap(v),"key")=>Ok(v.borrow().0.as_ref().map_or(HostValue::Null,|k|object(HostObject::Content(ContentValue::Block(k.clone()))))),
            (Self::IntMap(v),"value")=>Ok(HostValue::Number(v.borrow().1.unwrap_or(0) as f64)),
            (Self::Strings(v),"key")=>Ok(v.borrow().0.as_ref().map_or(HostValue::Null,|k|HostValue::String(k.clone()))),
            (Self::Strings(v),"value")=>Ok(v.borrow().1.as_ref().map_or(HostValue::Null,|v|HostValue::String(v.clone()))),
            _=>Err(error(format!("Entry has no field '{name}'"))),
        }
    }
    pub fn set(&self,name:&str,value:HostValue)->Result<(),HostError> {
        match (self,name) {
            (Self::IntMap(v),"key")=>{ let key=match value { HostValue::Null=>None,HostValue::Object(HostObject::Content(ContentValue::Block(key)))=>Some(key),_=>return Err(error("Expected Block")) };v.borrow_mut().0=key;},
            (Self::IntMap(v),"value")=>v.borrow_mut().1=Some(number(&value)? as i32),
            (Self::Strings(v),"key")=>v.borrow_mut().0=if matches!(value,HostValue::Null){None}else{Some(string(&value)?.to_owned())},
            (Self::Strings(v),"value")=>v.borrow_mut().1=if matches!(value,HostValue::Null){None}else{Some(string(&value)?.to_owned())},
            _=>return Err(error(format!("Entry has no field '{name}'"))),
        }
        Ok(())
    }
    pub fn text(&self,runtime:&mut CanonicalRuntime<'_>)->Result<String,HostError> {
        Ok(format!("{}={}",value_text(runtime,self.get("key")?)?,value_text(runtime,self.get("value")?)?))
    }
}

/// toSeq explicitly allocates a sequence in Arc. It owns these values; it is
/// never used in place of a live collection iterator.
#[derive(Clone, Debug)]
pub struct RuleSequenceObject(Rc<RefCell<Vec<HostValue>>>);
impl RuleSequenceObject {
    pub(super) fn new()->Self {Self(Rc::new(RefCell::new(Vec::new())))}
    pub fn identity_key(&self)->String {format!("ruleseq:{}",Rc::as_ptr(&self.0) as usize)}
    pub fn get(&self,name:&str)->Result<HostValue,HostError> {match name {"size"=>Ok(HostValue::Number(self.0.borrow().len() as f64)),_=>Err(error(format!("Seq has no field '{name}'")))}}
    pub fn set(&self,name:&str,_:HostValue)->Result<(),HostError>{Err(error(format!("Seq.{name} is not writable")))}
    pub fn methods(&self)->&'static [&'static str]{&["get","set","add","remove","clear","isEmpty","copy","contains","toString"]}
    pub(super) fn call(&self,runtime:&mut CanonicalRuntime<'_>,name:&str,args:&[HostValue])->Result<HostValue,HostError>{
        match (name,args) {
            ("get",[index])=>{let index=sequence_index(index)?;self.0.borrow().get(index).cloned().ok_or_else(||error("IndexOutOfBoundsException"))},
            ("set",[index,value])=>{let index=sequence_index(index)?;let mut values=self.0.borrow_mut();let slot=values.get_mut(index).ok_or_else(||error("IndexOutOfBoundsException"))?;*slot=value.clone();Ok(HostValue::Undefined)},
            ("add",[value])=>{self.0.borrow_mut().push(value.clone());Ok(object(HostObject::RuleSequence(self.clone())))},
            ("remove",[index])=>{let index=sequence_index(index)?;let mut values=self.0.borrow_mut();if index>=values.len(){return Err(error("IndexOutOfBoundsException"));}Ok(values.remove(index))},
            ("clear",[])=>{self.0.borrow_mut().clear();Ok(HostValue::Undefined)},
            ("isEmpty",[])=>Ok(HostValue::Bool(self.0.borrow().is_empty())),
            ("copy",[])=>Ok(object(HostObject::RuleSequence(Self(Rc::new(RefCell::new(self.0.borrow().clone())))))),
            ("contains",[value])=>Ok(HostValue::Bool(self.0.borrow().iter().any(|v|value_equal(v,value)))),
            ("toString",[])=>Ok(HostValue::String(self.text(runtime)?)),
            _=>Err(error(format!("No Seq.{name} overload for {} arguments",args.len()))),
        }
    }
    pub fn text(&self,runtime:&mut CanonicalRuntime<'_>)->Result<String,HostError>{
        let values=self.0.borrow().clone();let text=values.into_iter().map(|v|value_text(runtime,v)).collect::<Result<Vec<_>,_>>()?;Ok(format!("[{}]",text.join(", ")))
    }
}
fn value_equal(a:&HostValue,b:&HostValue)->bool {
    match(a,b){
        (HostValue::Null,HostValue::Null)|(HostValue::Undefined,HostValue::Undefined)=>true,
        (HostValue::String(a),HostValue::String(b))=>a==b,(HostValue::Number(a),HostValue::Number(b))=>a==b,(HostValue::Bool(a),HostValue::Bool(b))=>a==b,
        (HostValue::Object(a),HostValue::Object(b))=>a.identity_key()==b.identity_key(),_=>false,
    }
}
fn value_text(runtime:&mut CanonicalRuntime<'_>,value:HostValue)->Result<String,HostError>{
    use super::script_host::HostRuntime;
    Ok(match value {
        HostValue::Null=>"null".into(),HostValue::Undefined=>"undefined".into(),HostValue::String(v)=>v,HostValue::Number(v)=>v.to_string(),HostValue::Bool(v)=>v.to_string(),
        HostValue::Object(v)=>match runtime.call(&v,"toString",&[])? {HostValue::String(s)=>s,_=>unreachable!()},
        HostValue::Array(_)=>return Err(error("Expected native sequence value")),
    })
}

fn sequence_index(value:&HostValue)->Result<usize,HostError> {
    let index=number(value)? as i32;
    if index < 0 { Err(error("IndexOutOfBoundsException")) } else { Ok(index as usize) }
}
