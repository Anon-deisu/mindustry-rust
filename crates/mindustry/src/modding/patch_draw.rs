// Source: core/src/mindustry/mod/DataPatcher.java
// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/entities/part/DrawPart.java
// Source: core/src/mindustry/entities/part/RegionPart.java
// Source: core/src/mindustry/world/draw/DrawBlock.java
// Source: core/src/mindustry/world/draw/DrawMulti.java
// Source: core/src/mindustry/world/draw/DrawTurret.java
//! Typed DrawPart paths use the same concrete field table as declarations.
use super::{
    block_content::{
        draw_part::{
            ammo_content, move_field, part_field, read_ammo_parts, read_blending, read_move,
            read_part, read_progress,
        },
        production::{drawer_field, read_drawer},
    },
    patch_fields::{Field, array, index, string},
};
use crate::{
    content::ContentRegistry,
    ctype::ContentValue,
    entities::part::{DrawPart, PartMove, PartProgress},
    graphics::draw::BlendMode,
    io::json_reader::Jval,
    world::{
        Block,
        draw::{DrawInterp, Drawer, DrawerKind, DrawerOwner},
    },
};
use std::collections::HashMap;

type AmmoParts = HashMap<ContentValue, Vec<DrawPart>>;

pub(crate) enum DrawField<'a> {
    Drawer(&'a mut Drawer, &'a mut Block, DrawerOwner),
    OptionalDrawer(&'a mut Option<Drawer>, &'a mut Block),
    Drawers(&'a mut Vec<Drawer>, &'a mut Block, DrawerOwner),
    AmmoParts(&'a mut AmmoParts, &'a str),
    AmmoEntry(&'a mut AmmoParts, ContentValue, &'a str),
    Interp(&'a mut DrawInterp),
    IconOverride(&'a mut Option<Vec<String>>),
    Parts(&'a mut Vec<DrawPart>, Option<&'a str>),
    Part(&'a mut DrawPart, Option<&'a str>),
    Moves(&'a mut Vec<PartMove>),
    Move(&'a mut PartMove),
    Progress(&'a mut PartProgress),
    Blending(&'a mut BlendMode),
    Regions(&'a mut Vec<String>),
}

#[derive(Clone)]
pub(crate) enum DrawSnapshot {
    Drawer(Box<Drawer>),
    OptionalDrawer(Option<Box<Drawer>>),
    Drawers(Vec<Drawer>),
    AmmoParts(AmmoParts),
    Interp(DrawInterp),
    IconOverride(Option<Vec<String>>),
    Parts(Vec<DrawPart>),
    Part(Box<DrawPart>),
    Moves(Vec<PartMove>),
    Move(PartMove),
    Progress(PartProgress),
    Blending(BlendMode),
    Regions(Vec<String>),
}

impl<'a> Field<'a> {
    pub(super) fn drawer(drawer: &'a mut Drawer, block: &'a mut Block) -> Self {
        Self::Draw(DrawField::Drawer(drawer, block, DrawerOwner::Block))
    }
}

fn create_drawer(
    value: &Jval,
    block: &mut Block,
    owner: DrawerOwner,
    registry: &ContentRegistry,
    warnings: &mut Vec<String>,
) -> Result<Drawer, String> {
    let mut drawer = read_drawer(value, registry, warnings)?;
    if matches!(registry.patch_audio(), Some((false, _))) {
        drawer.load_block(block, owner)?;
    }
    Ok(drawer)
}

/// Reflective scalar access shares the complete constructor table, while
/// nested collection and progress types carry their own assignment metadata.
fn drawer_child<'a>(
    drawer: &'a mut Drawer,
    block: &'a mut Block,
    owner: DrawerOwner,
    name: &str,
) -> Result<Field<'a>, String> {
    use DrawerKind::*;
    let draw = match (&mut drawer.kind, name) {
        (_, "iconOverride") => DrawField::IconOverride(&mut drawer.icon_override),
        (Multi(d), "drawers") => DrawField::Drawers(&mut d.drawers, block, owner),
        (BlockParts(d), "parts") => DrawField::Parts(&mut d.parts, Some(&block.name)),
        (Turret(d), "parts") => DrawField::Parts(&mut d.parts, Some(&block.name)),
        (Turret(d), "ammoParts") => DrawField::AmmoParts(&mut d.ammo_parts, &block.name),
        (ArcSmelt(d), "blending") => DrawField::Blending(&mut d.blending),
        (GlowRegion(d), "blending") => DrawField::Blending(&mut d.blending),
        (Particles(d), "blending") => DrawField::Blending(&mut d.blending),
        (Circles(d), "strokeInterp") => DrawField::Interp(&mut d.stroke_interp),
        (CrucibleFlame(d), "particleInterp") => DrawField::Interp(&mut d.particle_interp),
        (Particles(d), "particleInterp") => DrawField::Interp(&mut d.particle_interp),
        (Particles(d), "particleSizeInterp") => DrawField::Interp(&mut d.particle_size_interp),
        (SoftParticles(d), "particleInterp") => DrawField::Interp(&mut d.particle_interp),
        (kind, name) => {
            return drawer_field(kind, name)?
                .ok_or_else(|| format!("Unknown field '{name}' for DrawBlock"));
        }
    };
    Ok(Field::Draw(draw))
}

/// DataPatcher.created loads the new object with the enclosing content's
/// name (or the weapon's name). Editing existing fields is not a load event.
fn create_part(
    value: &Jval,
    parent: Option<&str>,
    registry: &ContentRegistry,
    warnings: &mut Vec<String>,
) -> Result<DrawPart, String> {
    let mut part = read_part(value, registry, warnings)?;
    if let Some(name) = parent
        && matches!(registry.patch_audio(), Some((false, _)))
    {
        part.load(name);
    }
    Ok(part)
}

impl<'a> DrawField<'a> {
    pub(super) fn nested(&self) -> bool {
        !matches!(
            self,
            Self::Progress(_)
                | Self::Blending(_)
                | Self::Interp(_)
                | Self::OptionalDrawer(None, _)
                | Self::IconOverride(None)
        )
    }

    pub(super) fn child(self, name: &str, registry: &ContentRegistry) -> Result<Field<'a>, String> {
        Ok(match self {
            Self::Drawer(drawer, block, owner) => {
                return drawer_child(drawer, block, owner, name);
            }
            Self::OptionalDrawer(Some(drawer), block) => {
                return drawer_child(drawer, block, DrawerOwner::Block, name);
            }
            Self::Drawers(drawers, block, owner) => {
                let i = index(name, drawers.len())?;
                Field::Draw(Self::Drawer(&mut drawers[i], block, owner))
            }
            Self::AmmoParts(parts, parent) => Field::Draw(Self::AmmoEntry(
                parts,
                ammo_content(name, registry)?,
                parent,
            )),
            Self::AmmoEntry(parts, key, parent) => {
                let entries = parts.get_mut(&key).ok_or("No parts for this ammo type")?;
                let i = index(name, entries.len())?;
                Field::Draw(Self::Part(&mut entries[i], Some(parent)))
            }
            Self::Parts(parts, parent) => {
                let i = index(name, parts.len())?;
                Field::Draw(Self::Part(&mut parts[i], parent))
            }
            Self::Part(part, parent) => part_field(part, name, parent)
                .ok_or_else(|| format!("Unknown field '{name}' for DrawPart"))?,
            Self::Moves(moves) => {
                let i = index(name, moves.len())?;
                Field::Draw(Self::Move(&mut moves[i]))
            }
            Self::Move(movement) => move_field(movement, name)
                .ok_or_else(|| format!("Unknown field '{name}' for PartMove"))?,
            Self::Regions(regions) | Self::IconOverride(Some(regions)) => {
                let i = index(name, regions.len())?;
                Field::Text(&mut regions[i])
            }
            _ => {
                return Err(format!(
                    "Cannot resolve child '{name}' on this drawing field"
                ));
            }
        })
    }

    pub(super) fn snapshot(&self) -> DrawSnapshot {
        match self {
            Self::Drawer(v, ..) => DrawSnapshot::Drawer(Box::new((**v).clone())),
            Self::OptionalDrawer(v, _) => DrawSnapshot::OptionalDrawer((**v).clone().map(Box::new)),
            Self::Drawers(v, ..) => DrawSnapshot::Drawers((**v).clone()),
            Self::AmmoParts(v, _) | Self::AmmoEntry(v, _, _) => {
                DrawSnapshot::AmmoParts((**v).clone())
            }
            Self::Interp(v) => DrawSnapshot::Interp(**v),
            Self::IconOverride(v) => DrawSnapshot::IconOverride((**v).clone()),
            Self::Parts(parts, _) => DrawSnapshot::Parts((**parts).clone()),
            Self::Part(part, _) => DrawSnapshot::Part(Box::new((**part).clone())),
            Self::Moves(moves) => DrawSnapshot::Moves((**moves).clone()),
            Self::Move(movement) => DrawSnapshot::Move((**movement).clone()),
            Self::Progress(progress) => DrawSnapshot::Progress((**progress).clone()),
            Self::Blending(blend) => DrawSnapshot::Blending(**blend),
            Self::Regions(regions) => DrawSnapshot::Regions((**regions).clone()),
        }
    }

    pub(super) fn restore(self, previous: DrawSnapshot) -> Result<(), String> {
        match (self, previous) {
            (Self::Drawer(v, ..), DrawSnapshot::Drawer(p)) => *v = *p,
            (Self::OptionalDrawer(v, _), DrawSnapshot::OptionalDrawer(p)) => *v = p.map(|p| *p),
            (Self::Drawers(v, ..), DrawSnapshot::Drawers(p)) => *v = p,
            (Self::AmmoParts(v, _) | Self::AmmoEntry(v, _, _), DrawSnapshot::AmmoParts(p)) => {
                *v = p
            }
            (Self::Interp(v), DrawSnapshot::Interp(p)) => *v = p,
            (Self::IconOverride(v), DrawSnapshot::IconOverride(p)) => *v = p,
            (Self::Parts(target, _), DrawSnapshot::Parts(value)) => *target = value,
            (Self::Part(target, _), DrawSnapshot::Part(value)) => *target = *value,
            (Self::Moves(target), DrawSnapshot::Moves(value)) => *target = value,
            (Self::Move(target), DrawSnapshot::Move(value)) => *target = value,
            (Self::Progress(target), DrawSnapshot::Progress(value)) => *target = value,
            (Self::Blending(target), DrawSnapshot::Blending(value)) => *target = value,
            (Self::Regions(target), DrawSnapshot::Regions(value)) => *target = value,
            _ => return Err("Patch reset record no longer matches the drawing field".into()),
        }
        Ok(())
    }

    pub(super) fn assign(
        self,
        value: &Jval,
        registry: &ContentRegistry,
        warnings: &mut Vec<String>,
    ) -> Result<(), String> {
        match self {
            Self::Drawer(target, block, owner) => {
                *target = create_drawer(value, block, owner, registry, warnings)?
            }
            Self::OptionalDrawer(target, block) => {
                *target = match value {
                    Jval::Null => None,
                    _ => Some(create_drawer(value, block, DrawerOwner::Block, registry, warnings)?),
                };
            }
            Self::Drawers(target, block, owner) => {
                *target = array(value)?
                    .iter()
                    .map(|value| create_drawer(value, block, owner, registry, warnings))
                    .collect::<Result<_, _>>()?;
            }
            Self::AmmoParts(target, parent) => {
                let mut parts = read_ammo_parts(value, registry, warnings)?;
                if matches!(registry.patch_audio(), Some((false, _))) {
                    for part in parts.values_mut().flatten() {
                        part.load(parent);
                    }
                }
                *target = parts;
            }
            Self::AmmoEntry(target, key, parent) => {
                if matches!(value, Jval::String(value) if value == "-") {
                    target.remove(&key);
                } else {
                    let parts = array(value)?
                        .iter()
                        .map(|value| create_part(value, Some(parent), registry, warnings))
                        .collect::<Result<_, _>>()?;
                    target.insert(key, parts);
                }
            }
            Self::Interp(target) => {
                let mut interp = crate::arc::math::Interp::LINEAR;
                Field::InterpValue(&mut interp).assign(value, registry)?;
                *target = DrawInterp::Arc(interp);
            }
            Self::IconOverride(target) => {
                *target = match value {
                    Jval::Null => None,
                    _ => Some(array(value)?.iter().map(string).collect::<Result<_, _>>()?),
                };
            }
            Self::Parts(target, parent) => {
                *target = array(value)?
                    .iter()
                    .map(|value| create_part(value, parent, registry, warnings))
                    .collect::<Result<_, _>>()?;
            }
            Self::Part(target, parent) => *target = create_part(value, parent, registry, warnings)?,
            Self::Moves(target) => {
                *target = array(value)?
                    .iter()
                    .map(|value| read_move(value, registry, warnings))
                    .collect::<Result<_, _>>()?;
            }
            Self::Move(target) => *target = read_move(value, registry, warnings)?,
            Self::Progress(target) => *target = read_progress(value, registry)?,
            Self::Blending(target) => *target = read_blending(value)?,
            Self::Regions(target) => {
                *target = array(value)?.iter().map(string).collect::<Result<_, _>>()?;
            }
        }
        Ok(())
    }

    pub(super) fn append(
        self,
        values: &[Jval],
        registry: &ContentRegistry,
        warnings: &mut Vec<String>,
    ) -> Result<(), String> {
        match self {
            Self::Drawers(target, block, owner) => target.extend(
                values
                    .iter()
                    .map(|value| create_drawer(value, block, owner, registry, warnings))
                    .collect::<Result<Vec<_>, _>>()?,
            ),
            Self::AmmoEntry(target, key, parent) => {
                let parts = target.get_mut(&key).ok_or("No parts for this ammo type")?;
                parts.extend(
                    values
                        .iter()
                        .map(|value| create_part(value, Some(parent), registry, warnings))
                        .collect::<Result<Vec<_>, _>>()?,
                );
            }
            Self::Parts(target, parent) => target.extend(
                values
                    .iter()
                    .map(|value| create_part(value, parent, registry, warnings))
                    .collect::<Result<Vec<_>, _>>()?,
            ),
            Self::Moves(target) => target.extend(
                values
                    .iter()
                    .map(|value| read_move(value, registry, warnings))
                    .collect::<Result<Vec<_>, _>>()?,
            ),
            Self::Regions(target) | Self::IconOverride(Some(target)) => {
                target.extend(values.iter().map(string).collect::<Result<Vec<_>, _>>()?);
            }
            _ => return Err("'+' is valid only for arrays, sequences and sets".into()),
        }
        Ok(())
    }
}
