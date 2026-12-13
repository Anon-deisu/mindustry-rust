// Source: core/src/mindustry/input/MobileInput.java:743-912
// Source: core/src/mindustry/input/InputHandler.java:942-1040
use super::MobileInput;
use crate::{ContentId, arc::math::{Mathf, Vec2}, core::{World, runtime_context::UnitFrameContext}, entities::{CombatWorld, UnitWorld, comp::Player, entity_pool::EntityHandle, units::BuildPlanRef}, game::GameState, input::{Binding, BindingValue, InputState, Key, KeyBindings, PlaceMode, command_selection_queries::is_commandable_unit, remote_control}, world::{build::BuildEnvironment, meta::VisibilityContext}};
use std::io;

/// Actual scene/input/camera values borrowed for this update.
pub struct MobileUpdateView<'a> {
    pub input: &'a InputState, pub bindings: &'a KeyBindings,
    pub pointer_screen: Vec2, pub cursor_world: Vec2, pub screen_size: Vec2, pub camera_size: Vec2, pub camera: &'a mut Vec2,
    pub scene_has_field: bool, pub scene_has_keyboard: bool, pub scene_has_scroll: bool, pub chat_shown: bool,
    pub touched_primary: bool, pub renderer_is_cutscene: bool, pub delta: f32, pub now: f32,
}
impl MobileInput {
    pub fn update_state(&mut self, state: &GameState, config: &mut crate::ui::fragments::block_config_fragment::BlockConfigFragment) {
        self.handler.update_state(state);
        if state.is_menu() {
            config.force_hide(); self.handler.select_plans.clear(); self.removals.clear(); self.mode=PlaceMode::None;
            self.manual_shooting=false; self.payload_target=None;
        }
    }
    pub fn reset(&mut self, player: &mut Player) {
        self.handler.reset(player); self.manual_shooting=false; self.down=false;
    }
    pub fn get_synced_plans(&self, out: &mut Vec<BuildPlanRef>) {
        for plan in self.handler.last_plans.iter().chain(self.handler.select_plans.iter()) {
            if !plan.borrow().breaking { out.push(plan.clone()); }
        }
    }
    fn binding_released(input:&InputState,bindings:&KeyBindings,binding:Binding)->bool {
        match bindings.get(binding) { BindingValue::Key(key)=>input.released(key), BindingValue::Axis(a,b)=>input.released(a)||input.released(b) }
    }
    fn binding_axis_tap(input:&InputState,bindings:&KeyBindings,binding:Binding)->f32 {
        match bindings.get(binding) { BindingValue::Key(Key::Scroll)=>input.scroll, BindingValue::Key(key)=>input.tapped(key) as u8 as f32, BindingValue::Axis(a,b)=>input.tapped(b) as i32 as f32-input.tapped(a) as i32 as f32 }
    }
    /// Returns the original scaleCamera delta, consumed once by the native renderer.
    pub fn update(&mut self,view:&mut MobileUpdateView<'_>,player_handle:&EntityHandle,world:&mut World,units:&mut UnitWorld,combat:&mut CombatWorld,frame:&mut UnitFrameContext<'_, '_>,visibility:&VisibilityContext,advanced_launch_pad_unlocked:bool,sun_id:ContentId)->io::Result<f32> {
        let camera_origin=*view.camera;
        let team=frame.players.resolve_handle(player_handle).team;
        if let Some(reference)=&self.handler.spectating {
            let unit=units.resolve_ref(world,reference,None);
            if !unit.is_valid()||unit.team!=team {self.handler.spectating=None;}
        }
        if self.handler.cutscene.active()&&!view.renderer_is_cutscene {view.camera.lerp_delta(self.handler.cutscene.pan(),self.handler.cutscene.speed(),view.delta);} else {self.handler.cutscene.set_zoom(-1.0);}
        self.handler.item_deposit_cooldown-=view.delta/60.0;
        self.handler.validate_command_buildings(team, world, units, &frame.state.rules.borrow());
        if !self.handler.command_mode {self.handler.command_rect=false;}
        {
            let player=frame.players.resolve_handle_mut(player_handle);
            if player.is_builder(world,units) {
                let reference=player.unit.as_ref().unwrap().clone();
                let unit=units.resolve_ref_mut(world,&reference,None);
                if self.handler.last_unit.as_ref()!=Some(&reference)&&unit.plans.len()<=1 {unit.plans.extend(self.handler.last_plans.iter().cloned());}
                if self.handler.last_plans.len()!=unit.plans.len()||self.handler.last_plans.first().zip(unit.plans.front()).is_some_and(|(a,b)|!a.ptr_eq(b)) {self.handler.last_plans=unit.plans.iter().cloned().collect();}
            }
            self.handler.last_unit=player.unit.clone(); player.typing=view.chat_shown;
            if player.dead(world,units) {self.handler.dropping_item=false;}
            if player.is_builder(world,units) {player.unit_mut(world,units).unwrap().update_building=self.handler.is_building;}
            if self.handler.locked(view.renderer_is_cutscene) {self.handler.block=None;}
            player.selected_block=self.handler.block.clone(); player.selected_rotation=self.handler.rotation; self.handler.was_shooting=player.shooting;
            self.handler.update_controlled_type(player,world,units,view.delta);
        }
        if let Some(controlled)=self.handler.controlled_type.clone() {
            let player=frame.players.resolve_handle(player_handle);
            if player.dead(world,units)&&units.resolve_unit_type(&controlled).player_controllable {
                let(x,y)=(player.x,player.y); let mut closest=None; let mut distance=0.0; let group=units.unit_group.clone();
                for index in 0..group.size() {
                    let reference=group.index(index); let unit=units.resolve_ref(world,&reference,None);
                    if unit.team!=team||unit.is_player()||unit.type_ref()!=&controlled||unit.dead||!remote_control::player_controllable(world,units,&reference) {continue;}
                    let d=(unit.x-x).powi(2)+(unit.y-y).powi(2);
                    if closest.is_none()||d<distance {closest=Some(reference);distance=d;}
                }
                if let Some(reference)=closest {
                    if !frame.services.net.client()||self.control_interval.get(0,70.0,view.now) {
                        self.handler.recent_respawn_timer=1.0; remote_control::call_unit_control(frame,world,units,combat,Some(player_handle.id()),Some(&reference))?;
                    }
                }
            }
        }
        let locked=self.handler.locked(view.renderer_is_cutscene);
        if !self.handler.command_mode {self.queue_command_mode=false;} else {self.mode=PlaceMode::None;self.schematic_mode=false;}
        if self.handler.block.is_some() {self.rebuild_mode=false;}
        if frame.players.resolve_handle(player_handle).dead(world,units) {self.mode=PlaceMode::None;self.manual_shooting=false;self.payload_target=None;}
        if locked||self.handler.block.is_some()||view.scene_has_field||self.has_schematic() {self.handler.command_mode=false;}
        self.handler.command_units.borrow_mut().retain(|reference| {let unit=units.resolve_ref(world,reference,None);is_commandable_unit(unit)&&unit.is_valid()&&unit.team==team});
        if !self.handler.command_mode {self.handler.command_buildings.clear();self.handler.command_units.borrow_mut().clear();}
        let axis=Self::binding_axis_tap(view.input,view.bindings,Binding::Zoom);
        let player=frame.players.resolve_handle(player_handle);
        let rotates=self.handler.block.as_ref().is_some_and(|block|world.resolve_block(block).rotate);
        let zoom=if !locked&&!view.scene_has_keyboard&&!view.scene_has_scroll&&axis.abs()>0.0&&!view.input.down(view.bindings,Binding::RotatePlaced)&&(view.input.down(view.bindings,Binding::DiagonalPlacement)||((!player.is_builder(world,units)||!self.is_placing()||!rotates)&&self.handler.select_plans.is_empty())) {axis} else {0.0};
        let keyboard=frame.services.settings.get_bool("keyboard");
        if !keyboard&&!locked&&!view.scene_has_keyboard {
            let mut movement=Vec2::new(view.input.axis(view.bindings,Binding::MoveX),view.input.axis(view.bindings,Binding::MoveY));movement.nor().scl(view.delta*6.0);view.camera.add(movement);
            if movement.x!=0.0||movement.y!=0.0 {self.handler.spectating=None;}
        }
        if keyboard {
            let player=frame.players.resolve_handle_mut(player_handle);
            if Self::binding_released(view.input,view.bindings,Binding::Select) {player.shooting=false;}
            if player.shooting&&!self.can_shoot(player,world,units,frame.state) {player.shooting=false;}
        }
        if !frame.players.resolve_handle(player_handle).dead(world,units)&&!frame.state.is_paused()&&!locked {
            let autotarget=frame.services.settings.get_bool("autotarget");
            self.update_movement(player_handle,world,units,combat,frame,*view.camera,Vec2::new(view.cursor_world.x+view.camera.x-camera_origin.x,view.cursor_world.y+view.camera.y-camera_origin.y),view.delta,autotarget)?;
        }
        if self.mode==PlaceMode::None {self.line_mode=false;}
        if self.line_mode&&self.mode==PlaceMode::Placing&&self.handler.block.is_none() {self.line_mode=false;}
        if self.handler.block.is_some()&&self.mode==PlaceMode::None {self.mode=PlaceMode::Placing;}
        if self.handler.block.is_none()&&self.mode==PlaceMode::Placing {self.mode=PlaceMode::None;}
        if self.handler.block.is_some() {self.schematic_mode=false;}
        if !self.schematic_mode&&matches!(self.mode,PlaceMode::SchematicSelect|PlaceMode::RebuildSelect) {self.mode=PlaceMode::None;}
        if !self.rebuild_mode&&self.mode==PlaceMode::RebuildSelect {self.mode=PlaceMode::None;}
        if matches!(self.mode,PlaceMode::SchematicSelect|PlaceMode::RebuildSelect) {
            self.last_line_x=World::to_tile(view.cursor_world.x+view.camera.x-camera_origin.x);self.last_line_y=World::to_tile(view.cursor_world.y+view.camera.y-camera_origin.y);self.auto_pan(view.camera,view.pointer_screen,view.screen_size,view.camera_size);
        }
        if self.last_block!=self.handler.block&&self.mode==PlaceMode::Breaking&&self.handler.block.is_some() {self.mode=PlaceMode::Placing;self.last_block=self.handler.block.clone();}
        if self.line_mode {
            self.line_scale=Mathf::lerp_delta(self.line_scale,1.0,0.1,view.delta);
            if view.touched_primary {self.auto_pan(view.camera,view.pointer_screen,view.screen_size,view.camera_size);}
            let(x,y)=self.handler.tile_position(world,view.cursor_world.x+view.camera.x-camera_origin.x,view.cursor_world.y+view.camera.y-camera_origin.y,self.mode==PlaceMode::Breaking);
            if (self.last_line_x!=x||self.last_line_y!=y)&&self.is_placing() {
                self.last_line_x=x;self.last_line_y=y;
                let environment=BuildEnvironment{state:frame.state,fog:frame.fog,visibility,advanced_launch_pad_unlocked,sun_id};
                self.handler.update_line(world,units,&environment,team,self.line_start_x,self.line_start_y,x,y,view.input.down(view.bindings,Binding::DiagonalPlacement),true,frame.services.settings.get_bool("swapdiagonal"),frame.services.settings.get_bool("conveyorpathfinding"),frame.services.settings.get_bool("blockreplace"));
            }
        } else {self.handler.line_plans.clear();self.line_scale=0.0;}
        // Preserve the source loop's extra decrement after Seq.remove.
        let mut i=self.removals.len() as isize-1;
        while i>=0 {if self.removals[i as usize].borrow().anim_scale<=0.0001 {self.removals.remove(i as usize);i-=1;}i-=1;}
        let player=frame.players.resolve_handle_mut(player_handle);
        if player.shooting&&!player.dead(world,units) {
            let unit=player.unit(world,units).unwrap();let definition=units.resolve_unit_type(unit.type_ref());
            if unit.actively_building(definition,world,&frame.state.rules.borrow(),frame.state.is_editor())||unit.mining(definition,world,&frame.state.rules.borrow(),frame.state.is_editor()) {player.shooting=false;}
        }
        Ok(zoom)
    }
    pub fn can_shoot(&self,player:&Player,world:&World,units:&UnitWorld,state:&GameState)->bool {
        let unit=player.unit(world,units).unwrap();let definition=units.resolve_unit_type(unit.type_ref());
        self.handler.block.is_none()&&!self.handler.dropping_item&&!unit.actively_building(definition,world,&state.rules.borrow(),state.is_editor())&&!(unit.entity_kind==crate::type_::UnitEntityKind::Mech&&unit.is_flying())&&!unit.mining(definition,world,&state.rules.borrow(),state.is_editor())&&!self.handler.command_mode
    }
}
