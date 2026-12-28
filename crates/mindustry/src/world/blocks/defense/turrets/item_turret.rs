// Source: core/src/mindustry/world/blocks/defense/turrets/ItemTurret.java
use super::{Turret, TurretBuild, turret::TurretEvent};
use crate::{ContentId, entities::bullet::BulletDefinition};
use crate::world::consumers::{
    TurretItemAmmo,
    consume_turret_ammo::{AmmoMultipliers, ammo_multipliers},
};
use std::io::{Read, Write};
#[derive(Debug)]
pub struct ItemTurret {
    pub turret: Turret,
    pub ammo_types: Vec<(ContentId, ContentId)>,
    pub ammo_multipliers: AmmoMultipliers,
}
impl std::ops::Deref for ItemTurret {
    type Target = Turret;
    fn deref(&self) -> &Turret {
        &self.turret
    }
}
impl std::ops::DerefMut for ItemTurret {
    fn deref_mut(&mut self) -> &mut Turret {
        &mut self.turret
    }
}
impl ItemTurret {
    pub fn new(block: &mut crate::world::Block) -> Self {
        let turret = Turret::new(block);
        block.has_items = true;
        Self {
            turret,
            ammo_types: Vec::new(),
            ammo_multipliers: AmmoMultipliers::default(),
        }
    }
    pub fn bullet(&self, item: ContentId) -> Option<ContentId> {
        self.ammo_types
            .iter()
            .find(|entry| entry.0 == item)
            .map(|entry| entry.1)
    }
    pub fn init(&mut self, block: &mut crate::world::Block, bullets: &[BulletDefinition]) {
        self.ammo_multipliers = ammo_multipliers(&self.ammo_types, bullets);
        TurretItemAmmo::install(block, &self.ammo_multipliers);
        for &(_, bullet) in &self.ammo_types {
            if self.turret.target_ground {
                block.place_overlap_range = block.place_overlap_range.max(
                    self.turret.range
                        + bullets[bullet as usize].range_change
                        + self.turret.place_overlap_margin,
                );
            }
        }
        self.turret.init(block);
    }
    pub fn limit_range(&self, bullets: &mut [BulletDefinition], margin: f32) {
        for &(_, bullet) in &self.ammo_types {
            self.turret
                .limit_range(&mut bullets[bullet as usize], margin);
        }
    }
    pub fn accept_item(&self, state: &TurretBuild, item: ContentId) -> bool {
        self.ammo_multipliers
            .get(&item)
            .is_some_and(|mult| state.total_ammo as f32 + mult <= self.max_ammo as f32)
    }
    pub fn accept_stack(&self, state: &TurretBuild, item: ContentId, amount: i32) -> i32 {
        self.ammo_multipliers.get(&item).map_or(0, |mult| {
            (((self.max_ammo - state.total_ammo) as f32 / mult) as i32).min(amount)
        })
    }
    pub fn handle_item(&self, state: &mut TurretBuild, item: ContentId, pyratite: bool) {
        if pyratite {
            state.events.push(TurretEvent::Trigger("flameAmmo".into()));
        }
        if state.total_ammo == 0 {
            state
                .events
                .push(TurretEvent::Trigger("resupplyTurret".into()));
        }
        self.handle_item_ammo(state, item);
    }
    pub fn handle_item_ammo(&self, state: &mut TurretBuild, item: ContentId) {
        let Some(&multiplier) = self.ammo_multipliers.get(&item) else {
            return;
        };
        state.total_ammo = (state.total_ammo as f32 + multiplier) as i32;
        let ammo = state.ammo.get_mut();
        if let Some(index) = ammo.iter().position(|entry| entry.item == item) {
            ammo[index].amount = (ammo[index].amount as f32 + multiplier) as i32;
            let last = ammo.len() - 1;
            ammo.swap(index, last);
        } else {
            ammo.push(ItemEntry {
                item,
                amount: multiplier as i32,
            });
        }
    }
    pub fn handle_stack(
        &self,
        state: &mut TurretBuild,
        item: ContentId,
        amount: i32,
        pyratite: bool,
    ) {
        for _ in 0..amount {
            self.handle_item(state, item, pyratite);
        }
    }
    pub fn remove_stack(&self, _item: ContentId, _amount: i32) -> i32 {
        0
    }
    pub fn write_state(&self, state: &TurretBuild, output: &mut impl Write) -> std::io::Result<()> {
        state.write_base(output)?;
        let ammo = state.ammo.borrow();
        output.write_all(&[ammo.len() as u8])?;
        for entry in ammo.iter() {
            output.write_all(&entry.item.to_be_bytes())?;
            output.write_all(&(entry.amount as i16).to_be_bytes())?;
        }
        Ok(())
    }
    pub fn read_state(
        &self,
        state: &mut TurretBuild,
        input: &mut impl Read,
        revision: i8,
    ) -> std::io::Result<()> {
        self.read_state_mapped(state, input, revision, Some)
    }
    pub fn read_state_mapped(
        &self,
        state: &mut TurretBuild,
        input: &mut impl Read,
        revision: i8,
        mut item_map: impl FnMut(ContentId) -> Option<ContentId>,
    ) -> std::io::Result<()> {
        state.read_base(input, revision)?;
        let ammo = state.ammo.get_mut();
        ammo.clear();
        state.total_ammo = 0;
        let mut size = [0];
        input.read_exact(&mut size)?;
        for _ in 0..size[0] {
            let item = if revision < 2 {
                let mut id = [0];
                input.read_exact(&mut id)?;
                id[0] as i16
            } else {
                read_short(input)?
            };
            let amount = (read_short(input)? as i32).min(self.max_ammo);
            if let Some(item) = item_map(item).filter(|&item| self.bullet(item).is_some()) {
                state.total_ammo += amount;
                ammo.push(ItemEntry { item, amount });
            }
        }
        Ok(())
    }
}
#[derive(Clone, Debug)]
pub struct ItemEntry {
    pub item: ContentId,
    pub amount: i32,
}
fn read_short(input: &mut impl Read) -> std::io::Result<i16> {
    let mut bytes = [0; 2];
    input.read_exact(&mut bytes)?;
    Ok(i16::from_be_bytes(bytes))
}
