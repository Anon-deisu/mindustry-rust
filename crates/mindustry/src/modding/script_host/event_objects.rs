// Source: core/src/mindustry/game/EventType.java
// Source: core/src/mindustry/entities/comp/BulletComp.java
// Source: core/src/mindustry/game/Schematic.java
// Source: core/src/mindustry/type/{Sector,ItemStack}.java
use super::{GameHost, HostError, HostHandle, HostReference, HostValue, number_value};
use crate::{
    ctype::{ContentRef, ContentType},
    entities::entity_pool::EntityHandle,
    game::SchematicHandle,
    type_::SectorId,
    world::command_building::CommandPositionRef,
};
use std::{cell::RefCell, rc::Rc};

/// ItemStack.item keeps the Item itself, even when a patch reuses its ID.
#[derive(Debug)]
pub(super) struct CapturedStack {
    item: ContentRef,
    amount: i32,
}

#[derive(Clone, Debug)]
pub(super) enum EventObject {
    Bullet(EntityHandle),
    Stack(Rc<RefCell<CapturedStack>>),
    Position(CommandPositionRef),
    Schematic(SchematicHandle),
    Sector(SectorId),
}

impl EventObject {
    pub(super) fn bullet(handle: &EntityHandle) -> HostValue {
        HostHandle::new(
            "mindustry.gen.Bullet",
            format!("bullet:{}", handle.allocation_id()),
        )
        .retaining(HostReference::EventObject(Self::Bullet(handle.clone())))
    }
    pub(super) fn stack(item: ContentRef, amount: i32) -> HostValue {
        let stack = Rc::new(RefCell::new(CapturedStack { item, amount }));
        HostHandle::new(
            "mindustry.type.ItemStack",
            format!("stack:{:p}", Rc::as_ptr(&stack)),
        )
        .retaining(HostReference::EventObject(Self::Stack(stack)))
    }
    pub(super) fn position(value: &CommandPositionRef) -> HostValue {
        HostHandle::new(
            "arc.math.geom.Vec2",
            format!("command-position:{:p}", Rc::as_ptr(value)),
        )
        .retaining(HostReference::EventObject(Self::Position(value.clone())))
    }
    pub(super) fn schematic(value: &SchematicHandle) -> HostValue {
        HostHandle::new(
            "mindustry.game.Schematic",
            format!("schematic:{:p}", Rc::as_ptr(value)),
        )
        .retaining(HostReference::EventObject(Self::Schematic(value.clone())))
    }
    pub(super) fn sector(value: SectorId) -> HostValue {
        HostHandle::new(
            "mindustry.type.Sector",
            format!("sector:{}:{}", value.planet, value.id),
        )
        .retaining(HostReference::EventObject(Self::Sector(value)))
    }
    pub(super) fn field(&self, host: &GameHost<'_>, field: &str) -> Result<HostValue, HostError> {
        use HostValue::{Bool, Number};
        Ok(match (self, field) {
            (Self::Sector(s), "id") => Number(s.id.into()),
            (Self::Sector(s), "planet") => GameHost::content(ContentType::Planet, s.planet),
            (Self::Position(p), "x") => Number(p.borrow().x.into()),
            (Self::Position(p), "y") => Number(p.borrow().y.into()),
            (Self::Stack(s), "item") => GameHost::resource_value(s.borrow().item.clone()),
            (Self::Stack(s), "amount") => Number(s.borrow().amount.into()),
            (Self::Schematic(s), "width") => Number(s.borrow().width.into()),
            (Self::Schematic(s), "height") => Number(s.borrow().height.into()),
            (Self::Bullet(reference), _) => {
                let bullet = host.logic.combat.captured_bullet_ref(reference);
                match field {
                    "id" => Number(bullet.id.into()),
                    "type" => GameHost::content(ContentType::Bullet, bullet.type_id),
                    "team" => GameHost::team_value(bullet.team),
                    "owner" | "shooter" => {
                        use crate::entities::bullet::BulletOwner;
                        let entity = if field == "owner" {
                            &bullet.owner
                        } else {
                            &bullet.shooter
                        };
                        match entity {
                            Some(BulletOwner::Unit(unit)) => GameHost::unit_value(unit),
                            Some(BulletOwner::Building(build)) => GameHost::building_value(build),
                            Some(BulletOwner::Bullet(handle)) => Self::bullet(handle),
                            None => HostValue::Null,
                        }
                    }
                    "x" => Number(bullet.x.into()),
                    "y" => Number(bullet.y.into()),
                    "lastX" => Number(bullet.last_x.into()),
                    "lastY" => Number(bullet.last_y.into()),
                    "deltaX" => Number(bullet.delta_x.into()),
                    "deltaY" => Number(bullet.delta_y.into()),
                    "damage" => Number(bullet.damage.into()),
                    "hitSize" => Number(bullet.hit_size.into()),
                    "time" => Number(bullet.time.into()),
                    "lifetime" => Number(bullet.lifetime.into()),
                    "fdata" => Number(bullet.fdata.into()),
                    "keepAlive" => Bool(bullet.keep_alive),
                    "justSpawned" => Bool(bullet.just_spawned),
                    "aimTile" => bullet
                        .aim_tile
                        .clone()
                        .map_or(HostValue::Null, GameHost::tile_value),
                    "aimX" => Number(bullet.aim_x.into()),
                    "aimY" => Number(bullet.aim_y.into()),
                    "originX" => Number(bullet.origin_x.into()),
                    "originY" => Number(bullet.origin_y.into()),
                    "absorbed" => Bool(bullet.absorbed),
                    "hit" => Bool(bullet.hit),
                    "frags" => Number(bullet.frags.into()),
                    _ => return Err(HostError::new(format!("Unknown Bullet field '{field}'"))),
                }
            }
            _ => {
                return Err(HostError::new(format!(
                    "Unknown event object field '{field}'"
                )));
            }
        })
    }

    pub(super) fn set(
        &self,
        host: &mut GameHost<'_>,
        field: &str,
        value: HostValue,
    ) -> Result<(), HostError> {
        match (self, field) {
            (Self::Position(p), "x") => p.borrow_mut().x = number_value(value)? as f32,
            (Self::Position(p), "y") => p.borrow_mut().y = number_value(value)? as f32,
            (Self::Stack(s), "amount") => s.borrow_mut().amount = number_value(value)? as i32,
            (Self::Stack(s), "item") => {
                let HostValue::Object(item) = value else {
                    return Err(HostError::new("Expected Item"));
                };
                let reference = item.resource()?;
                if reference.key().content_type != ContentType::Item {
                    return Err(HostError::new("Expected Item"));
                }
                s.borrow_mut().item = reference.clone();
            }
            (Self::Schematic(s), "width") => s.borrow_mut().width = number_value(value)? as i32,
            (Self::Schematic(s), "height") => s.borrow_mut().height = number_value(value)? as i32,
            (Self::Bullet(reference), _) => {
                let bullet = host.logic.combat.captured_bullet_mut(reference);
                match field {
                    "x" => bullet.x = number_value(value)? as f32,
                    "y" => bullet.y = number_value(value)? as f32,
                    "team" => bullet.team = GameHost::team(value)?,
                    "damage" => bullet.damage = number_value(value)? as f32,
                    "hitSize" => bullet.hit_size = number_value(value)? as f32,
                    "time" => bullet.time = number_value(value)? as f32,
                    "lifetime" => bullet.lifetime = number_value(value)? as f32,
                    "fdata" => bullet.fdata = number_value(value)? as f32,
                    "keepAlive" => bullet.keep_alive = super::bool_value(value)?,
                    "justSpawned" => bullet.just_spawned = super::bool_value(value)?,
                    "aimX" => bullet.aim_x = number_value(value)? as f32,
                    "aimY" => bullet.aim_y = number_value(value)? as f32,
                    "originX" => bullet.origin_x = number_value(value)? as f32,
                    "originY" => bullet.origin_y = number_value(value)? as f32,
                    "absorbed" => bullet.absorbed = super::bool_value(value)?,
                    "hit" => bullet.hit = super::bool_value(value)?,
                    "frags" => bullet.frags = number_value(value)? as i32,
                    _ => return Err(HostError::new(format!("Unknown Bullet field '{field}'"))),
                }
            }
            _ => {
                return Err(HostError::new(format!(
                    "Cannot set event object field '{field}'"
                )));
            }
        }
        Ok(())
    }

    pub(super) fn call(
        &self,
        host: &GameHost<'_>,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        use HostValue::{Bool, Number, String};
        let world = &host.logic.world;
        Ok(match (self, name, args) {
            (Self::Bullet(reference), "isAdded", []) => {
                Bool(host.logic.combat.captured_bullet_ref(reference).added)
            }
            (Self::Bullet(reference), "rotation", []) => Number(
                host.logic
                    .combat
                    .captured_bullet_ref(reference)
                    .rotation()
                    .into(),
            ),
            (Self::Schematic(s), "name", []) => String(s.borrow().name().to_owned()),
            (Self::Schematic(s), "description", []) => String(s.borrow().description().to_owned()),
            (Self::Schematic(s), "hasCore", []) => Bool(s.borrow().has_core(&world.blocks)),
            (Self::Schematic(s), "findCore", []) => GameHost::block_value(
                &s.borrow()
                    .find_core(&world.blocks)
                    .map_err(HostError::new)?,
            ),
            (Self::Schematic(s), "powerConsumption", []) => {
                Number(s.borrow().power_consumption(&world.blocks).into())
            }
            (Self::Schematic(s), "getSteamID", []) => s
                .borrow()
                .steam_id()
                .map_or(HostValue::Null, |id| String(id.to_owned())),
            (Self::Schematic(s), "steamTitle", []) => String(s.borrow().steam_title().to_owned()),
            (Self::Schematic(s), "steamDescription", []) => {
                String(s.borrow().steam_description().to_owned())
            }
            (Self::Schematic(s), "steamTag", []) => String(s.borrow().steam_tag().to_owned()),
            (Self::Stack(s), "copy", []) => {
                let stack = s.borrow();
                Self::stack(stack.item.clone(), stack.amount)
            }
            (Self::Stack(s), "toString", []) => {
                let stack = s.borrow();
                String(format!(
                    "{}: {}",
                    world.resolve_item(&stack.item).localized_name,
                    stack.amount
                ))
            }
            _ => {
                return Err(HostError::new(format!(
                    "No matching event object method '{name}'"
                )));
            }
        })
    }
}
