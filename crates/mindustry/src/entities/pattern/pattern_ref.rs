// Source: core/src/mindustry/entities/pattern/{ShootPattern,ShootAlternate,ShootBarrel,ShootHelix,ShootMulti,ShootSine,ShootSpread,ShootSummon}.java
//! Original pattern objects. A callback may mutate their fields between shots.
use super::{Pattern, ShootPattern, ShootAlternate, ShootBarrel, ShootHelix, ShootMulti, ShootSine, ShootSpread, ShootSummon, Shot, ShotHandler, TryShotHandler};
use crate::arc::math::{Mathf, Rand, Vec2};
use std::{cell::{Ref, RefCell, RefMut}, rc::Rc};

#[derive(Clone, Debug)]
pub enum PatternRef {
    Single(Rc<RefCell<ShootPattern>>),
    Alternate(Rc<RefCell<ShootAlternate>>),
    Barrel(Rc<RefCell<ShootBarrel>>),
    Helix(Rc<RefCell<ShootHelix>>),
    Multi(Rc<RefCell<ShootMulti>>),
    Sine(Rc<RefCell<ShootSine>>),
    Spread(Rc<RefCell<ShootSpread>>),
    Summon(Rc<RefCell<ShootSummon>>),
}
impl Default for PatternRef { fn default() -> Self { Pattern::default().into() } }
impl From<Pattern> for PatternRef {
    fn from(pattern: Pattern) -> Self {
        match pattern {
            Pattern::Single(p) => Self::Single(Rc::new(RefCell::new(p))),
            Pattern::Alternate(p) => Self::Alternate(Rc::new(RefCell::new(p))),
            Pattern::Barrel(p) => Self::Barrel(Rc::new(RefCell::new(p))),
            Pattern::Helix(p) => Self::Helix(Rc::new(RefCell::new(p))),
            Pattern::Multi(p) => Self::Multi(Rc::new(RefCell::new(p))),
            Pattern::Sine(p) => Self::Sine(Rc::new(RefCell::new(p))),
            Pattern::Spread(p) => Self::Spread(Rc::new(RefCell::new(p))),
            Pattern::Summon(p) => Self::Summon(Rc::new(RefCell::new(p))),
        }
    }
}
impl PatternRef {
    pub fn new(pattern: Pattern) -> Self { pattern.into() }
    pub fn base(&self) -> Ref<'_, ShootPattern> {
        match self {
            Self::Single(p) => p.borrow(),
            Self::Alternate(p) => Ref::map(p.borrow(), |p| &p.base),
            Self::Barrel(p) => Ref::map(p.borrow(), |p| &p.base),
            Self::Helix(p) => Ref::map(p.borrow(), |p| &p.base),
            Self::Multi(p) => Ref::map(p.borrow(), |p| &p.base),
            Self::Sine(p) => Ref::map(p.borrow(), |p| &p.base),
            Self::Spread(p) => Ref::map(p.borrow(), |p| &p.base),
            Self::Summon(p) => Ref::map(p.borrow(), |p| &p.base),
        }
    }
    pub fn base_mut(&self) -> RefMut<'_, ShootPattern> {
        match self {
            Self::Single(p) => p.borrow_mut(),
            Self::Alternate(p) => RefMut::map(p.borrow_mut(), |p| &mut p.base),
            Self::Barrel(p) => RefMut::map(p.borrow_mut(), |p| &mut p.base),
            Self::Helix(p) => RefMut::map(p.borrow_mut(), |p| &mut p.base),
            Self::Multi(p) => RefMut::map(p.borrow_mut(), |p| &mut p.base),
            Self::Sine(p) => RefMut::map(p.borrow_mut(), |p| &mut p.base),
            Self::Spread(p) => RefMut::map(p.borrow_mut(), |p| &mut p.base),
            Self::Summon(p) => RefMut::map(p.borrow_mut(), |p| &mut p.base),
        }
    }
    pub fn allocation_id(&self) -> usize {
        match self {
            Self::Single(p) => Rc::as_ptr(p) as usize,
            Self::Alternate(p) => Rc::as_ptr(p) as usize,
            Self::Barrel(p) => Rc::as_ptr(p) as usize,
            Self::Helix(p) => Rc::as_ptr(p) as usize,
            Self::Multi(p) => Rc::as_ptr(p) as usize,
            Self::Sine(p) => Rc::as_ptr(p) as usize,
            Self::Spread(p) => Rc::as_ptr(p) as usize,
            Self::Summon(p) => Rc::as_ptr(p) as usize,
        }
    }
    pub fn reference_count(&self) -> usize {
        match self {
            Self::Single(p) => Rc::strong_count(p),
            Self::Alternate(p) => Rc::strong_count(p),
            Self::Barrel(p) => Rc::strong_count(p),
            Self::Helix(p) => Rc::strong_count(p),
            Self::Multi(p) => Rc::strong_count(p),
            Self::Sine(p) => Rc::strong_count(p),
            Self::Spread(p) => Rc::strong_count(p),
            Self::Summon(p) => Rc::strong_count(p),
        }
    }
    pub fn ptr_eq(&self, other: &Self) -> bool { self.allocation_id() == other.allocation_id() }
    pub fn source_copy_shallow(&self) -> Self {
        match self {
            Self::Single(p) => Pattern::Single(p.borrow().clone()),
            Self::Alternate(p) => Pattern::Alternate(p.borrow().clone()),
            Self::Barrel(p) => Pattern::Barrel(p.borrow().clone()),
            Self::Helix(p) => Pattern::Helix(p.borrow().clone()),
            Self::Multi(p) => Pattern::Multi(p.borrow().clone()),
            Self::Sine(p) => Pattern::Sine(p.borrow().clone()),
            Self::Spread(p) => Pattern::Spread(p.borrow().clone()),
            Self::Summon(p) => Pattern::Summon(p.borrow().clone()),
        }.into()
    }
    pub fn flip(&self) {
        match self {
            Self::Alternate(p) => { let mut p = p.borrow_mut(); p.mirror = !p.mirror; }
            Self::Barrel(p) => {
                let old = p.borrow().barrels.clone();
                p.borrow_mut().barrels = old.source_copy_shallow();
                let barrels = p.borrow().barrels.clone();
                let mut i = 0;
                while i < barrels.len() {
                    barrels.set(i, -barrels.get(i));
                    barrels.set(i + 2, -barrels.get(i + 2));
                    i += 3;
                }
            }
            Self::Multi(p) => {
                let source = p.borrow().source.as_ref().unwrap().source_copy_shallow();
                p.borrow_mut().source = Some(source.clone());
                source.flip();
                let dest = p.borrow().dest.source_copy_shallow();
                p.borrow_mut().dest = dest;
                let mut i = 0;
                while i < p.borrow().dest.len() {
                    let child = p.borrow().dest.get(i).source_copy_shallow();
                    p.borrow().dest.set(i, child.clone());
                    child.flip();
                    i += 1;
                }
            }
            Self::Single(_) | Self::Helix(_) | Self::Sine(_) | Self::Spread(_) | Self::Summon(_) => {}
        }
    }
    pub fn shoot(&self, total_shots: i32, random: &mut Rand, handler: &mut ShotHandler<'_>, increment: Option<&mut dyn FnMut()>) {
        match self.try_shoot(total_shots, random, &mut |shot, random| {
            handler(shot, random); Ok::<(), std::convert::Infallible>(())
        }, increment) { Ok(()) => (), Err(never) => match never {} }
    }
    pub fn try_shoot<E>(&self, total_shots: i32, random: &mut Rand, handler: &mut TryShotHandler<'_, E>, mut increment: Option<&mut dyn FnMut()>) -> Result<(), E> {
        if let Self::Multi(p) = self {
            let source = p.borrow().source.as_ref().unwrap().clone();
            return source.try_shoot(total_shots, random, &mut |source, random| {
                let dest = p.borrow().dest.clone();
                for pattern in dest.iter() {
                    pattern.try_shoot(total_shots, random, &mut |dest, random| {
                        let mut shot = Shot::new(source.x + dest.x, source.y + dest.y, source.rotation + dest.rotation, source.delay + dest.delay);
                        shot.mover = match (source.mover.clone(), dest.mover) {
                            (None, None) => None,
                            (first, second) => Some(Rc::new(move |bullet, delta| {
                                if let Some(first) = &first { first(bullet, delta); }
                                if let Some(second) = &second { second(bullet, delta); }
                            })),
                        };
                        handler(shot, random)
                    }, None)?;
                }
                Ok(())
            }, increment);
        }
        let mut i = 0;
        while i < self.base().shots {
            match self {
                Self::Single(p) => {
                    let delay = { let p = p.borrow(); p.first_shot_delay + p.shot_delay * i as f32 };
                    handler(Shot::new(0.0, 0.0, 0.0, delay), random)?;
                }
                Self::Alternate(p) => {
                    let shot = {
                        let p = p.borrow();
                        let index = (total_shots.wrapping_add(i).wrapping_add(p.barrel_offset) % p.barrels) as f32 - (p.barrels - 1) as f32 / 2.0;
                        Shot::new(index * p.spread * if p.mirror { -1.0 } else { 1.0 }, 0.0, 0.0, p.base.first_shot_delay + p.base.shot_delay * i as f32)
                    };
                    handler(shot, random)?;
                    if let Some(increment) = increment.as_deref_mut() { increment(); }
                }
                Self::Barrel(p) => {
                    let shot = {
                        let p = p.borrow();
                        let index = ((i.wrapping_add(total_shots).wrapping_add(p.barrel_offset) % (p.barrels.len() / 3) as i32) * 3) as usize;
                        Shot::new(p.barrels.get(index), p.barrels.get(index + 1), p.barrels.get(index + 2), p.base.first_shot_delay + p.base.shot_delay * i as f32)
                    };
                    handler(shot, random)?;
                    if let Some(increment) = increment.as_deref_mut() { increment(); }
                }
                Self::Helix(p) => {
                    for sign in [-1.0, 1.0] {
                        let delay = { let p = p.borrow(); p.base.first_shot_delay + p.base.shot_delay * i as f32 };
                        let owner = p.clone();
                        let mut shot = Shot::new(0.0, 0.0, 0.0, delay);
                        shot.mover = Some(Rc::new(move |bullet, delta| {
                            let movement = { let p = owner.borrow(); Mathf::sin_scaled(bullet.time() + p.offset, p.scl, p.mag * sign) };
                            bullet.move_relative(0.0, movement, delta);
                        }));
                        handler(shot, random)?;
                    }
                }
                Self::Sine(p) => {
                    let shot = { let p = p.borrow(); Shot::new(0.0, 0.0, Mathf::sin_scaled(i.wrapping_add(total_shots) as f32, p.scl, p.mag), p.base.first_shot_delay + p.base.shot_delay * i as f32) };
                    handler(shot, random)?;
                }
                Self::Spread(p) => {
                    let shot = { let p = p.borrow(); Shot::new(0.0, 0.0, i as f32 * p.spread - (p.base.shots - 1) as f32 * p.spread / 2.0, p.base.first_shot_delay + p.base.shot_delay * i as f32) };
                    handler(shot, random)?;
                }
                Self::Summon(p) => {
                    let angle = random.random_max(360.0);
                    let radius = p.borrow().radius;
                    let length = random.random_max(radius);
                    let mut offset = Vec2::ZERO;
                    offset.trns(angle, length);
                    let shot = { let p = p.borrow(); Shot::new(p.x + offset.x, p.y + offset.y, random.range(p.spread), p.base.first_shot_delay + p.base.shot_delay * i as f32) };
                    handler(shot, random)?;
                }
                Self::Multi(_) => {},
            }
            i += 1;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default)]
pub struct PatternArray(Rc<RefCell<Vec<PatternRef>>>);
impl PatternArray {
    pub fn from_refs(values: Vec<PatternRef>) -> Self { Self(Rc::new(RefCell::new(values))) }
    pub fn borrow(&self) -> Ref<'_, [PatternRef]> { Ref::map(self.0.borrow(), |values| values.as_slice()) }
    pub fn borrow_mut(&self) -> RefMut<'_, [PatternRef]> { RefMut::map(self.0.borrow_mut(), |values| values.as_mut_slice()) }
    pub fn len(&self) -> usize { self.0.borrow().len() }
    pub fn is_empty(&self) -> bool { self.0.borrow().is_empty() }
    pub fn get(&self, i: usize) -> PatternRef { self.0.borrow()[i].clone() }
    pub fn set(&self, i: usize, value: PatternRef) { self.0.borrow_mut()[i] = value; }
    pub fn source_copy_shallow(&self) -> Self { Self::from_refs(self.0.borrow().clone()) }
    pub fn iter(&self) -> PatternIter { PatternIter { values: self.clone(), index: 0, length: self.len() } }
    pub fn allocation_id(&self) -> usize { Rc::as_ptr(&self.0) as usize }
    pub fn reference_count(&self) -> usize { Rc::strong_count(&self.0) }
}
impl From<Vec<Pattern>> for PatternArray {
    fn from(values: Vec<Pattern>) -> Self { Self::from_refs(values.into_iter().map(PatternRef::new).collect()) }
}
pub struct PatternIter { values: PatternArray, index: usize, length: usize }
impl Iterator for PatternIter {
    type Item = PatternRef;
    fn next(&mut self) -> Option<Self::Item> {
        if self.index == self.length { return None; }
        let value = self.values.get(self.index); self.index += 1; Some(value)
    }
}

#[derive(Clone, Debug)]
pub struct BarrelArray(Rc<RefCell<Vec<f32>>>);
impl BarrelArray {
    pub fn borrow(&self) -> Ref<'_, [f32]> { Ref::map(self.0.borrow(), |values| values.as_slice()) }
    pub fn borrow_mut(&self) -> RefMut<'_, [f32]> { RefMut::map(self.0.borrow_mut(), |values| values.as_mut_slice()) }
    pub fn len(&self) -> usize { self.0.borrow().len() }
    pub fn is_empty(&self) -> bool { self.0.borrow().is_empty() }
    pub fn get(&self, i: usize) -> f32 { self.0.borrow()[i] }
    pub fn set(&self, i: usize, value: f32) { self.0.borrow_mut()[i] = value; }
    pub fn source_copy_shallow(&self) -> Self { Self::from(self.0.borrow().clone()) }
    pub fn allocation_id(&self) -> usize { Rc::as_ptr(&self.0) as usize }
    pub fn reference_count(&self) -> usize { Rc::strong_count(&self.0) }
}
impl From<Vec<f32>> for BarrelArray { fn from(values: Vec<f32>) -> Self { Self(Rc::new(RefCell::new(values))) } }
