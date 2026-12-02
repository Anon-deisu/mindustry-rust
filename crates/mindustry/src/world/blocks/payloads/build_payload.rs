// Source: core/src/mindustry/world/blocks/payloads/BuildPayload.java
use crate::{TeamId,world::{Block,Building}};
pub struct BuildPayload{pub build:Building}
impl BuildPayload{
    pub fn new(block:&Block,team:TeamId,content_counts:(usize,usize),graph_id:i32)->Self{Self{build:Building::new(block,team,content_counts,graph_id)}}
    pub fn from_building(build:Building)->Self{Self{build}}
    pub fn set(&mut self,x:f32,y:f32){self.build.x=x;self.build.y=y;}
}
