// Source: core/src/mindustry/world/blocks/payloads/Payload.java
use super::{UnitPayload,BuildPayload};
use crate::{ContentId,world::{Block,TILE_SIZE}};
pub enum Payload{Unit(UnitPayload),Build(BuildPayload)}
impl Payload{
    pub const PAYLOAD_UNIT:u8=0;pub const PAYLOAD_BLOCK:u8=1;
    pub fn set(&mut self,x:f32,y:f32,rotation:f32){match self{Self::Unit(p)=>p.set(x,y,rotation),Self::Build(p)=>p.set(x,y)}}
    pub fn x(&self)->f32{match self{Self::Unit(p)=>p.unit.x,Self::Build(p)=>p.build.x}}
    pub fn y(&self)->f32{match self{Self::Unit(p)=>p.unit.y,Self::Build(p)=>p.build.y}}
    pub fn rotation(&self)->f32{match self{Self::Unit(p)=>p.unit.rotation,Self::Build(_)=>0.0}}
    pub fn size(&self,blocks:&[Block])->f32{match self{Self::Unit(p)=>p.unit.hit_size,Self::Build(p)=>blocks[p.build.block as usize].size as f32*TILE_SIZE}}
    pub fn fits(&self,size:f32,blocks:&[Block])->bool{self.size(blocks)/TILE_SIZE<=size}
    pub fn is_dead(&self)->bool{match self{Self::Unit(_)=>false,Self::Build(p)=>p.build.dead}}
    pub fn content_id(&self)->ContentId{match self{Self::Unit(p)=>p.unit.type_id,Self::Build(p)=>p.build.block}}
    pub fn content_equals(&self,other:&Self)->bool{matches!((self,other),(Self::Unit(a),Self::Unit(b))if a.unit.type_id==b.unit.type_id)||matches!((self,other),(Self::Build(a),Self::Build(b))if a.build.block==b.build.block)}
}
