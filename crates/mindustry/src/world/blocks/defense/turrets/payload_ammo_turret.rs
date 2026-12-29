// Source: core/src/mindustry/world/blocks/defense/turrets/PayloadAmmoTurret.java
use super::Turret;
use crate::{
    ContentId,
    arc::structs::ObjectMap,
    ctype::{ContentRef, ContentType},
    entities::bullet::BulletDefinition,
    io::data::{Reads, Writes},
    type_::PayloadSeq,
    world::blocks::payloads::PayloadContent,
};
use std::io::{Read, Write};

#[derive(Debug)]
pub struct PayloadAmmoTurret {
    pub turret: Turret,
    pub ammo_types: Vec<(PayloadContent, ContentId)>,
    pub ammo_keys: Vec<PayloadContent>,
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
    pub fn new(block: &mut crate::world::Block) -> Self {
        let mut turret = Turret::new(block);
        turret.max_ammo = 3;
        block.accepts_payload = true;
        Self {
            turret,
            ammo_types: Vec::new(),
            ammo_keys: Vec::new(),
        }
    }
    pub fn ammo(&mut self, ammo: impl IntoIterator<Item = (PayloadContent, ContentId)>) {
        self.ammo_types = ammo.into_iter().collect();
    }
    pub fn bullet(&self, content: &PayloadContent) -> Option<ContentId> {
        self.ammo_types
            .iter()
            .find(|entry| &entry.0 == content)
            .map(|entry| entry.1)
    }
    pub fn init(
        &mut self,
        block: &mut crate::world::Block,
        unit_reference: impl Fn(ContentId) -> Result<ContentRef, String>,
    ) -> Result<(), String> {
        use crate::world::consumers::{ConsumePayloadFilter, Consumer};
        // Unlike ItemTurret's OrderedMap, this ObjectMap chooses the next
        // payload by the backing slots of the original Block and UnitType.
        let mut types = ObjectMap::new();
        for (content, _) in &self.ammo_types {
            let reference = match content {
                PayloadContent::Block(block) => block.clone(),
                PayloadContent::Unit(id) => unit_reference(*id)?,
                PayloadContent::Other(_) => continue,
            };
            types.put(reference, content);
        }
        // PayloadSeq can also read non-payload unlockables from a save.
        self.ammo_keys = types
            .values()
            .map(|content| *content.unwrap())
            .chain(self.ammo_types.iter().filter_map(|(content, _)| {
                matches!(content, PayloadContent::Other(_)).then_some(content)
            }))
            .cloned()
            .collect();
        block.remove_consumers(|c| matches!(c, Consumer::PayloadFilter(filter) if filter.turret_ammo));
        block.add_consumer(Consumer::PayloadFilter(
            ConsumePayloadFilter::turret_ammo(&self.ammo_keys),
        ));
        self.turret.init(block);
        Ok(())
    }
    pub fn limit_range(&self, bullets: &mut [BulletDefinition], margin: f32) {
        for (_, id) in &self.ammo_types {
            let bullet = &mut bullets[*id as usize];
            bullet.lifetime = (self.range + margin) / bullet.speed;
        }
    }
    pub fn visit_block_refs(&self, visitor: &mut dyn FnMut(&ContentRef)) {
        for (content, _) in &self.ammo_types {
            if let PayloadContent::Block(reference) = content {
                visitor(reference);
            }
        }
        for content in &self.ammo_keys {
            if let PayloadContent::Block(reference) = content {
                visitor(reference);
            }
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
    pub fn current_ammo(&self, config: &PayloadAmmoTurret) -> Option<PayloadContent> {
        config
            .ammo_keys
            .iter()
            .find(|content| self.payloads.contains(content))
            .cloned()
    }
    pub fn accept_payload(&self, config: &PayloadAmmoTurret, content: &PayloadContent) -> bool {
        self.payloads.total() < config.max_ammo && config.bullet(content).is_some()
    }
    pub fn handle_payload(&mut self, content: PayloadContent) {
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
            .and_then(|content| config.bullet(&content))
    }
    pub fn use_ammo(&mut self, config: &PayloadAmmoTurret) -> Option<ContentId> {
        let content = self.current_ammo(config)?;
        self.payloads.remove_one(content.clone());
        config.bullet(&content)
    }
    pub fn write_state(&self, write: &mut impl Write) -> std::io::Result<()> {
        self.payloads.write(&mut Writes::new(write))
    }
    pub fn read_state(
        &mut self,
        config: &PayloadAmmoTurret,
        read: &mut impl Read,
        resolve: impl FnMut(ContentType, ContentId) -> Option<PayloadContent>,
    ) -> std::io::Result<()> {
        self.payloads.read(&mut Reads::new(read), resolve)?;
        self.payloads
            .remove_all(|content| config.bullet(content).is_none());
        Ok(())
    }
}
