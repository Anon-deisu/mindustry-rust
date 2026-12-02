// Source: core/src/mindustry/world/blocks/payloads/PayloadLoader.java
use crate::{ContentId,world::{Block,Building}};
use super::{Payload,PayloadBlock,PayloadBlockState};
#[derive(Clone,Debug)]
pub struct PayloadLoader {pub payload:PayloadBlock,pub timer_load:usize,pub load_time:f32,pub items_loaded:i32,pub liquids_loaded:f32,pub max_block_size:i32,pub max_power_consumption:f32,pub load_power_dynamic:bool,pub base_power_use:f32}
impl PayloadLoader{
    pub fn new(mut payload:PayloadBlock)->Self{let block=&mut payload.block;let timer_load=block.timers as usize;block.timers+=1;block.has_items=true;block.has_liquids=true;block.has_power=true;block.item_capacity=100;block.liquid_capacity=100.0;block.update=true;block.outputs_payload=true;block.size=3;block.rotate=true;block.can_overdrive=false;
        Self{payload,timer_load,load_time:2.0,items_loaded:8,liquids_loaded:40.0,max_block_size:3,max_power_consumption:40.0,load_power_dynamic:true,base_power_use:0.0}}
    pub fn init(&mut self){if self.load_power_dynamic{self.base_power_use=self.payload.block.cons_power.as_ref().map_or(0.0,|consumer|consumer.usage);}}
    pub fn accept_payload(&self,state:&PayloadLoaderState,payload:&Payload,blocks:&[Block])->bool{
        if state.base.payload.is_some()||!payload.fits(self.max_block_size as f32,blocks){return false;}let Payload::Build(build)=payload else{return false;};let block=&blocks[build.build.block as usize];
        (block.has_items&&block.unloadable&&block.item_capacity>=10&&block.size<=self.max_block_size)||(block.has_liquids&&block.liquid_capacity>=10.0)||block.cons_power.as_ref().is_some_and(|power|power.buffered)
    }
    pub fn accept_item(&self,building:&Building,source_is_unloader:bool)->bool{building.items.as_ref().unwrap().total()<self.payload.block.item_capacity&&!source_is_unloader}
    pub fn accept_liquid(&self,building:&Building,liquid:ContentId,source_is_unloader:bool)->bool{let module=building.liquids.as_ref().unwrap();(module.current()==liquid||module.current_amount()<0.2)&&!source_is_unloader}
}
#[derive(Default)]
pub struct PayloadLoaderState{pub base:PayloadBlockState,pub exporting:bool}
impl PayloadLoaderState{
    pub fn has_battery(&self,blocks:&[Block])->bool{match &self.base.payload{Some(Payload::Build(payload))=>blocks[payload.build.block as usize].cons_power.as_ref().is_some_and(|power|power.buffered),_=>false}}
    pub fn should_consume(&self)->bool{self.base.payload.is_some()}
    pub fn fraction(&self,blocks:&[Block])->f32{let Some(Payload::Build(payload))=&self.base.payload else{return 0.0;};let block=&blocks[payload.build.block as usize];if let Some(items)=&payload.build.items{items.total() as f32/block.item_capacity as f32}else if let Some(liquids)=&payload.build.liquids{liquids.current_amount()/block.liquid_capacity}else if self.has_battery(blocks){payload.build.power.as_ref().unwrap().status}else{0.0}}
    pub fn should_export(&self,building:&Building,blocks:&[Block])->bool{let Some(Payload::Build(payload))=&self.base.payload else{return false;};let block=&blocks[payload.build.block as usize];
        self.exporting||(block.has_liquids&&building.liquids.as_ref().unwrap().current_amount()>=0.1&&payload.build.liquids.as_ref().unwrap().current_amount()>=block.liquid_capacity-0.001)||
        (block.has_items&&building.items.as_ref().unwrap().total()>0&&block.separate_item_capacity&&(0..building.items.as_ref().unwrap().length()).any(|item|payload.build.items.as_ref().unwrap().get(item as ContentId)>=block.item_capacity&&building.items.as_ref().unwrap().get(item as ContentId)>0))||
        (self.has_battery(blocks)&&payload.build.power.as_ref().unwrap().status>=0.999999999)
    }
}
