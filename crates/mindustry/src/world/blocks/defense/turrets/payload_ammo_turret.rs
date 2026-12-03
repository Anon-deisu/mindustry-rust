// Source: core/src/mindustry/world/blocks/defense/turrets/PayloadAmmoTurret.java
use super::Turret;
use crate::{
    ContentId,
    ctype::{ContentKey, ContentType},
    entities::bullet::BulletDefinition,
    io::data::{Reads, Writes},
    type_::PayloadSeq,
};
use std::io::{Read, Write};

#[derive(Clone, Debug)]
pub struct PayloadAmmoTurret {
    pub turret: Turret,
    pub ammo_types: Vec<(ContentKey, ContentId)>,
    pub ammo_keys: Vec<ContentKey>,
}
impl std::ops::Deref for PayloadAmmoTurret {
    type Target = Turret;
    fn deref(&self) -> &Turret {
        &self.turret
    }
}
impl std::ops::DerefMut for PayloadAmmoTurret {
    fn deref_mut(&mut self) -> &mut Turret {
        &mut self.turret
    }
}
impl PayloadAmmoTurret {
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        let mut turret = Turret::new(id, name);
        turret.max_ammo = 3;
        turret.block.accepts_payload = true;
        Self {
            turret,
            ammo_types: Vec::new(),
            ammo_keys: Vec::new(),
        }
    }
    pub fn ammo(&mut self, ammo: impl IntoIterator<Item = (ContentKey, ContentId)>) {
        self.ammo_types = ammo.into_iter().collect();
    }
    pub fn bullet(&self, content: ContentKey) -> Option<ContentId> {
        self.ammo_types
            .iter()
            .find(|entry| entry.0 == content)
            .map(|entry| entry.1)
    }
    pub fn init(&mut self, _bullets: &[BulletDefinition]) {
        self.ammo_keys = self.ammo_types.iter().map(|entry| entry.0).collect();
        self.turret.init();
    }
    pub fn limit_range(&self, bullets: &mut [BulletDefinition], margin: f32) {
        for &(_, id) in &self.ammo_types {
            let bullet = &mut bullets[id as usize];
            bullet.lifetime = (self.range + margin) / bullet.speed;
        }
    }
    pub fn ammo_fraction(&self, total_ammo: i32) -> f32 {
        total_ammo as f32 / self.max_ammo as f32
    }
}

#[derive(Clone, Debug, Default)]
pub struct PayloadAmmoState {
    pub payloads: PayloadSeq,
}
impl PayloadAmmoState {
    pub fn current_ammo(&self, config: &PayloadAmmoTurret) -> Option<ContentKey> {
        config
            .ammo_keys
            .iter()
            .copied()
            .find(|content| self.payloads.contains(*content))
    }
    pub fn accept_payload(&self, config: &PayloadAmmoTurret, content: ContentKey) -> bool {
        self.payloads.total() < config.max_ammo && config.bullet(content).is_some()
    }
    pub fn handle_payload(&mut self, content: ContentKey) {
        self.payloads.add_one(content);
    }
    pub fn has_ammo(&self) -> bool {
        self.payloads.total() > 0
    }
    pub fn consumption_efficiency(&self) -> f32 {
        if self.payloads.any() { 1.0 } else { 0.0 }
    }
    pub fn peek_ammo(&self, config: &PayloadAmmoTurret) -> Option<ContentId> {
        self.current_ammo(config)
            .and_then(|content| config.bullet(content))
    }
    pub fn use_ammo(&mut self, config: &PayloadAmmoTurret) -> Option<ContentId> {
        let content = self.current_ammo(config)?;
        self.payloads.remove_one(content);
        config.bullet(content)
    }
    pub fn write_state(&self, write: &mut impl Write) -> std::io::Result<()> {
        self.payloads.write(&mut Writes::new(write))
    }
    pub fn read_state(
        &mut self,
        config: &PayloadAmmoTurret,
        read: &mut impl Read,
        resolve: impl FnMut(ContentType, ContentId) -> Option<ContentKey>,
    ) -> std::io::Result<()> {
        self.payloads.read(&mut Reads::new(read), resolve)?;
        self.payloads
            .remove_all(|content| config.bullet(content).is_none());
        Ok(())
    }
}
