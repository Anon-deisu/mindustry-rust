// Source: core/src/mindustry/world/blocks/payloads/PayloadBlock.java
use super::Payload;
use crate::{
    arc::math::{Angles, Vec2},
    world::{
        Block, Building, TILE_SIZE,
        meta::{BlockGroup, env},
    },
};

#[derive(Clone, Debug)]
pub struct PayloadBlock {
    pub payload_speed: f32,
    pub payload_rotate_speed: f32,
    pub region_suffix: String,
}
impl PayloadBlock {
    pub fn new(block: &mut Block) -> Self {
        block.update = true;
        block.sync = true;
        block.group = BlockGroup::Payloads;
        block.accepts_unit_payloads = true;
        block.env_enabled |= env::SPACE | env::UNDERWATER;
        Self {
            payload_speed: 0.7,
            payload_rotate_speed: 3.0,
            region_suffix: String::new(),
        }
    }
    pub fn factory_region(
        &self,
        block: &Block,
        suffix: &str,
        mod_name: Option<&str>,
        regions: &impl crate::graphics::draw::RegionSource,
    ) -> crate::graphics::draw::TextureRegion {
        let name = format!("{}{suffix}", block.name);
        if regions.has_region(&name) {
            return regions.region(&name);
        }
        if let Some(mod_name) = mod_name {
            let name = format!(
                "{mod_name}-factory{suffix}-{}{}",
                block.size, self.region_suffix
            );
            if regions.has_region(&name) {
                return regions.region(&name);
            }
        }
        regions.region(&format!(
            "factory{suffix}-{}{}",
            block.size, self.region_suffix
        ))
    }
}
pub struct PayloadBlockState {
    pub payload: Option<Payload>,
    pub pay_vector: Vec2,
    pub pay_rotation: f32,
    pub carried: bool,
}
impl Default for PayloadBlockState {
    fn default() -> Self {
        Self {
            payload: None,
            pay_vector: Vec2::new(0.0, 0.0),
            pay_rotation: 0.0,
            carried: false,
        }
    }
}
impl PayloadBlockState {
    pub fn draw_team_top(&mut self) {
        self.carried = false;
    }
    pub fn accept_payload(&self) -> bool {
        self.payload.is_none()
    }
    pub fn handle_payload(
        &mut self,
        building: &Building,
        base: &Block,
        block: &PayloadBlock,
        source_position: (f32, f32),
        payload: Payload,
    ) {
        let (x, y, extent) = match &payload {
            Payload::Unit(unit) => (
                unit.unit.x,
                unit.unit.y,
                base.size as f32 * TILE_SIZE * 0.7 + unit.unit.hit_size / 2.0,
            ),
            Payload::Build(_) => (
                source_position.0,
                source_position.1,
                base.size as f32 * TILE_SIZE / 2.0,
            ),
        };
        self.pay_vector = Vec2::new(
            (x - building.x).clamp(-extent, extent),
            (y - building.y).clamp(-extent, extent),
        );
        self.pay_rotation = payload.rotation();
        self.payload = Some(payload);
        self.update_payload(building);
    }
    pub fn handle_unit_payload(
        &mut self,
        building: &Building,
        base: &Block,
        block: &PayloadBlock,
        payload: Payload,
    ) {
        let position = (payload.x(), payload.y());
        let rotation = payload.rotation();
        self.payload = Some(payload);
        self.finish_unit_payload(building, base, position, rotation);
    }
    pub fn finish_unit_payload(
        &mut self,
        building: &Building,
        base: &Block,
        position: (f32, f32),
        rotation: f32,
    ) {
        let extent = match self.payload.as_ref() {
            Some(Payload::Unit(unit)) => {
                base.size as f32 * TILE_SIZE * 0.7 + unit.unit.hit_size / 2.0
            }
            _ => base.size as f32 * TILE_SIZE / 2.0,
        };
        self.pay_vector = Vec2::new(
            (position.0 - building.x).clamp(-extent, extent),
            (position.1 - building.y).clamp(-extent, extent),
        );
        self.pay_rotation = rotation;
    }
    pub fn update_payload(&mut self, building: &Building) {
        if let Some(payload) = &mut self.payload {
            payload.set(
                building.x + self.pay_vector.x,
                building.y + self.pay_vector.y,
                self.pay_rotation,
            );
        }
    }
    pub fn has_arrived(&self) -> bool {
        self.pay_vector.x.abs() < 0.01 && self.pay_vector.y.abs() < 0.01
    }
    pub fn move_in_payload(
        &mut self,
        building: &Building,
        base: &Block,
        block: &PayloadBlock,
        delta: f32,
        rotate: bool,
    ) -> bool {
        if self.payload.is_none() {
            return false;
        }
        self.update_payload(building);
        if rotate {
            self.pay_rotation = Angles::move_toward(
                self.pay_rotation,
                if base.rotate {
                    building.rotation as f32 * 90.0
                } else {
                    90.0
                },
                block.payload_rotate_speed * building.delta(delta),
            );
        }
        approach_vector(
            &mut self.pay_vector,
            Vec2::new(0.0, 0.0),
            block.payload_speed * building.delta(delta),
        );
        self.has_arrived()
    }
    pub fn approach_out(
        &mut self,
        building: &Building,
        base: &Block,
        block: &PayloadBlock,
        delta: f32,
    ) -> (Vec2, bool) {
        self.update_payload(building);
        let angle = building.rotation as f32 * 90.0;
        let extent = base.size as f32 * TILE_SIZE / 2.0;
        let dest = Vec2::new(
            crate::arc::math::Mathf::cos_deg(angle) * extent,
            crate::arc::math::Mathf::sin_deg(angle) * extent,
        );
        self.pay_rotation = Angles::move_toward(
            self.pay_rotation,
            angle,
            block.payload_rotate_speed * building.delta(delta),
        );
        approach_vector(
            &mut self.pay_vector,
            dest,
            block.payload_speed * building.delta(delta),
        );
        let arrived = (self.pay_vector.x - dest.x).powi(2) + (self.pay_vector.y - dest.y).powi(2)
            <= 0.001 * 0.001;
        if arrived {
            self.pay_vector.x = self.pay_vector.x.clamp(-extent, extent);
            self.pay_vector.y = self.pay_vector.y.clamp(-extent, extent);
        }
        (dest, arrived)
    }
}
fn approach_vector(value: &mut Vec2, target: Vec2, amount: f32) {
    let dx = target.x - value.x;
    let dy = target.y - value.y;
    let length = (dx * dx + dy * dy).sqrt();
    if length <= amount {
        *value = target;
    } else {
        value.x += dx / length * amount;
        value.y += dy / length * amount;
    }
}
