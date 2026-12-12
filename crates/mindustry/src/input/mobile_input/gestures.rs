// Source: core/src/mindustry/input/MobileInput.java:touchDown,longPress
use super::{MobileInput, MobilePayloadTarget};
use crate::{
    ContentId,
    arc::{graphics::Color, math::{Vec2, Rect, Mathf}},
    core::{World, runtime_context::UnitFrameContext},
    entities::{UnitWorld, entity_pool::EntityHandle},
    input::{PlaceMode, remote_payload},
    world::{TILE_SIZE, build::BuildEnvironment, meta::VisibilityContext},
};
#[derive(Clone, Debug)]
pub enum MobileGestureEvent {
    TappedBuilding(crate::world::BuildingRef),
    ShowInventory(crate::EntityId),
    HideInventory,
    PingLocation(Vec2),
}
use std::{io, cell::RefCell, rc::Rc, collections::HashSet};
use crate::{
    entities::{CombatWorld, comp::Player, units::{BuildPlan, BuildPlanRef}},
    game::{Schematics, event_type::{LineConfirmEvent, Trigger}},
    input::{InputHandler, placement::Placement},
    net::input_calls::{InputCall, call_input},
    world::build::Build,
};

impl MobileInput {
    pub fn tap(&mut self, point:Vec2, screen_point:[f32;2], count:i32, scene_has_mouse:bool, locked:bool, double_tap_mine:bool, world:&mut World, units:&mut UnitWorld, combat:&mut CombatWorld, frame:&mut UnitFrameContext<'_, '_>, player_handle:&EntityHandle, visibility:&VisibilityContext, advanced_launch_pad_unlocked:bool, sun_id:ContentId, config:&mut crate::ui::fragments::block_config_fragment::BlockConfigFragment, unlock_events:&mut Vec<crate::ctype::ContentValue>)->io::Result<Vec<MobileGestureEvent>> {
        let mut events=Vec::new();
        if frame.state.is_menu() || self.line_mode || locked {return Ok(events);}
        let (x,y)=self.handler.tile_position(world,point.x,point.y,self.is_breaking());
        let Some(cursor)=world.tile(x,y) else {return Ok(events);};
        if scene_has_mouse {return Ok(events);}
        let pos=cursor.pos();
        call_input(frame,world,units,combat,Some(player_handle.id()),InputCall::TileTap{tile:Some(pos)})?;
        let linked=world.tile_at(pos).unwrap().build.as_ref().map(|reference|world.resolve_building_ref(units,reference,None).tile).unwrap_or(pos);
        let player=frame.players.resolve_handle(player_handle);
        self.check_targets(point.x,point.y,player,world,units,combat,frame);
        let player=frame.players.resolve_handle(player_handle);
        let environment=BuildEnvironment{state:frame.state,fog:frame.fog,visibility,advanced_launch_pad_unlocked,sun_id};
        let block=self.handler.block.clone();
        if self.has_plan(world,x,y) && !self.handler.command_mode {
            self.remove_plan(&self.get_plan(world,x,y).unwrap());
        } else if self.mode==PlaceMode::Placing && self.is_placing()
            && self.handler.valid_place(&environment.context(world,units),player,x,y,block.as_ref().unwrap(),self.handler.rotation,false)
            && !self.check_overlap_placement(world,units,player,x,y,world.resolve_block(block.as_ref().unwrap())) {
            let block=world.resolve_block(block.as_ref().unwrap());
            let plan:BuildPlanRef=BuildPlan::configured(x,y,self.handler.rotation,block,block.next_config()).into();
            self.last_placed=Some(plan.clone()); self.handler.select_plans.push(plan);
        } else if self.mode==PlaceMode::Breaking
            && Build::valid_break(&environment.context(world,units),player.team,world.tile_at(linked).unwrap().x as i32,world.tile_at(linked).unwrap().y as i32)
            && !self.has_plan(world,world.tile_at(linked).unwrap().x as i32,world.tile_at(linked).unwrap().y as i32) {
            let tile=world.tile_at(linked).unwrap();self.handler.select_plans.push(BuildPlan::breaking(tile.x as i32,tile.y as i32,world).into());
        } else if (self.handler.command_mode && !self.handler.command_units.borrow().is_empty()) || !self.handler.command_buildings.is_empty() {
            self.handler.command_tap_position(point,self.queue_command_mode,world,units,combat,frame,player_handle)?;
        } else if self.handler.command_mode {
            self.mobile_tap_command_unit(point,world,units,combat,frame,player_handle)?;
        } else if count==3 && frame.services.net.active() {events.push(MobileGestureEvent::PingLocation(point));}
        else {
            if count==2 {
                self.payload_target=None;
                let unit=self.unit_tapped.clone().filter(|reference|{let unit=units.resolve_ref(world,reference,None);frame.state.rules.borrow().possession_allowed && unit.is_ai() && unit.team==player.team && !unit.dead && crate::input::remote_control::player_controllable(world,units,reference)});
                if let Some(unit)=unit {
                    crate::input::remote_control::call_unit_control(frame,world,units,combat,Some(player_handle.id()),Some(&unit))?;self.handler.recent_respawn_timer=1.0;
                } else if let Some(building)=self.building_tapped.clone().filter(|_|frame.state.rules.borrow().possession_allowed) {
                    crate::input::remote_control::call_building_control_select(frame,world,units,combat,Some(player_handle.id()),Some(&building))?;self.handler.recent_respawn_timer=1.0;
                } else {
                    let player=frame.players.resolve_handle(player_handle);
                    // BuildingComp.onConfigureTapped is false, with no overrides in the pinned source.
                    if !self.handler.try_begin_mine(Some(pos),player,world,units,false,double_tap_mine) {
                        let unlocks = crate::ctype::RuntimeUnlockContext {
                            state: frame.state,
                            network_client: units.network_client,
                            settings: frame.services.settings,
                            unlocked_event: |content| unlock_events.push(content),
                        };
                        self.mobile_tile_tapped(world.tile_at(linked).unwrap().build_id(),screen_point,world,units,frame.state,player,visibility,advanced_launch_pad_unlocked,sun_id,config,&unlocks,&mut events)?;
                    }
                }
                return Ok(events);
            }
            let player=frame.players.resolve_handle(player_handle);
            self.unit_tapped=self.handler.selected_unit(point.x,point.y,player,world,units,&frame.state.rules.borrow())?;
            self.building_tapped=self.handler.selected_control_build(point.x,point.y,player,world,units,frame.state)?;
            let environment=BuildEnvironment{state:frame.state,fog:frame.fog,visibility,advanced_launch_pad_unlocked,sun_id};
            let unlocks = crate::ctype::RuntimeUnlockContext {
                state: frame.state,
                network_client: units.network_client,
                settings: frame.services.settings,
                unlocked_event: |content| unlock_events.push(content),
            };
            if !self.mobile_try_repair(Some(pos),player,world,units,&environment,&unlocks)?
                && !self.handler.try_stop_mine(player,world,units,frame.state)
                && !self.handler.can_tap_player(point.x,point.y,player,world,units)
                && !self.mobile_tile_tapped(world.tile_at(linked).unwrap().build_id(),screen_point,world,units,frame.state,player,visibility,advanced_launch_pad_unlocked,sun_id,config,&unlocks,&mut events)?
                && self.mode==PlaceMode::None && !double_tap_mine {
                self.handler.try_begin_mine(Some(pos),frame.players.resolve_handle(player_handle),world,units,false,double_tap_mine);
            }
        }
        Ok(events)
    }

    fn mobile_try_repair(&self,pos:Option<crate::TilePosition>,player:&Player,world:&mut World,units:&mut UnitWorld,environment:&BuildEnvironment<'_>,unlocks:&impl crate::ctype::UnlockContext)->io::Result<bool> {
        let Some(building)=pos.and_then(|pos|world.build_at(pos)) else{return Ok(false);};
        let block=world.resolve_block(&building.block);
        if environment.state.rules.borrow().editor || player.team==crate::game::team::DERELICT || building.team!=crate::game::team::DERELICT || !block.unlocked_now_host(unlocks)
            || !Build::valid_place(&environment.context(world,units),&building.block,player.team,building.tile_x(),building.tile_y(),building.rotation,true,true) {return Ok(false);}
        let config=world.building_configuration(building.id).map_err(io::Error::other)?;
        let plan=BuildPlan::configured(building.tile_x(),building.tile_y(),building.rotation,block,if matches!(config,crate::io::type_io::Object::Null){None}else{Some(Rc::new(config))});
        units.with_unit_ref_mut_access(world,player.unit.as_ref().unwrap(),|unit,world,units|{unit.add_build(plan,true,units.resolve_unit_type(unit.type_ref()),world);});
        Ok(true)
    }

    fn mobile_tile_tapped(&mut self,id:Option<crate::EntityId>,pointer:[f32;2],world:&World,units:&UnitWorld,state:&crate::game::GameState,player:&Player,visibility:&VisibilityContext,advanced_launch_pad_unlocked:bool,sun_id:ContentId,config:&mut crate::ui::fragments::block_config_fragment::BlockConfigFragment,unlocks:&impl crate::ctype::UnlockContext,events:&mut Vec<MobileGestureEvent>)->io::Result<bool> {
        self.handler.plan_config.borrow_mut().hide();
        let Some(id)=id else {events.push(MobileGestureEvent::HideInventory);config.hide_config();self.handler.command_buildings.clear();return Ok(false);};
        let building=&world.buildings[&id];let block=world.resolve_block(&building.block);
        let interactable=crate::game::Teams::can_interact(player.team,building.team);let mut consumed=false;
        let context=crate::ui::fragments::block_config_fragment::BuildingConfigContext{units,game:state,visibility,advanced_launch_pad_unlocked,planet:state.get_planet(),sun:sun_id};
        if crate::input::command_selection_queries::is_commandable_building(world,building,&state.rules.borrow()) && self.handler.command_mode {consumed=true;}
        else if block.configurable && interactable {
            consumed=true;
            if !config.is_shown() || config.on_configure_build_tapped(world,id,&context) {config.show_config_tapped(world,id,unlocks,&context)?;}
        } else if !config.has_config_mouse(pointer) {
            if config.is_shown() && config.on_configure_build_tapped(world,id,&context) {consumed=true;config.hide_config();}
            consumed|=config.is_shown();
        }
        if !consumed && interactable {events.push(MobileGestureEvent::TappedBuilding(building.reference.clone()));}
        let mut showed=false;
        if interactable && block.consumes_tap {consumed=true;}
        else if interactable && block.synthetic() && (!consumed || block.allow_config_inventory) && block.has_items && building.items.as_ref().unwrap().total()>0 {events.push(MobileGestureEvent::ShowInventory(id));consumed=true;showed=true;}
        if !showed {events.push(MobileGestureEvent::HideInventory);}
        Ok(consumed)
    }

    fn mobile_tap_command_unit(&mut self,point:Vec2,world:&mut World,units:&mut UnitWorld,combat:&mut CombatWorld,frame:&mut UnitFrameContext<'_, '_>,player:&EntityHandle)->io::Result<()> {
        use crate::input::command_selection_queries::{selected_command_unit,is_commandable_building};
        let team=frame.players.resolve_handle(player).team;
        if let Some(unit)=selected_command_unit(world,units,team,point.x,point.y) {
            let mut selected=self.handler.command_units.borrow_mut();
            if let Some(index)=selected.iter().position(|other|other==&unit) {selected.remove(index);} else {selected.push(unit);}
            self.handler.command_buildings.clear();
        } else {
            self.handler.command_units.borrow_mut().clear();
            if let Some(building)=world.build_world(point.x,point.y).filter(|building|building.team==team && is_commandable_building(world,building,&frame.state.rules.borrow())) {
                if let Some(index)=self.handler.command_buildings.iter().position(|other|other==&building.reference) {self.handler.command_buildings.swap_remove(index);} else {self.handler.command_buildings.push(building.reference.clone());}
            } else {self.handler.command_buildings.clear();}
        }
        frame.fire_trigger(world,units,combat,Trigger::UnitCommandChange)
    }


    pub fn touch_up(&mut self, point: Vec2, renderer_scale: f32, any_touch: bool, camera: Vec2, world: &mut World, units: &mut UnitWorld, combat: &mut CombatWorld, frame: &mut UnitFrameContext<'_, '_>, player_handle: &EntityHandle, visibility: &VisibilityContext, advanced_launch_pad_unlocked: bool, sun_id: ContentId) -> io::Result<bool> {
        self.last_zoom = renderer_scale;
        if !any_touch { self.down = false; }
        self.manual_shooting = false; self.selecting = false;
        let (x, y) = self.handler.tile_position(world, point.x, point.y, self.is_breaking());
        if self.line_mode {
            if self.mode == PlaceMode::Placing && self.is_placing() {
                {
                    let player = frame.players.resolve_handle(player_handle);
                    let environment = BuildEnvironment { state: frame.state, fog: frame.fog, visibility, advanced_launch_pad_unlocked, sun_id };
                    self.flush_mobile_line(world, units, player, &environment);
                }
                frame.fire_event(world, units, combat, &mut LineConfirmEvent::new(), None, None)?;
            } else if self.mode == PlaceMode::Breaking {
                self.remove_mobile_selection(x, y, world, units, combat, frame, player_handle, visibility, advanced_launch_pad_unlocked, sun_id)?;
            }
            self.line_mode = false;
        } else if self.mode == PlaceMode::SchematicSelect {
            self.handler.select_plans.clear();
            let player = frame.players.resolve_handle(player_handle);
            let environment = BuildEnvironment { state: frame.state, fog: frame.fog, visibility, advanced_launch_pad_unlocked, sun_id };
            let schematic = Schematics::create(world, &environment, Some(player.team), self.line_start_x, self.line_start_y, self.last_line_x, self.last_line_y, 128).map_err(io::Error::other)?;
            self.use_schematic(Rc::new(RefCell::new(schematic)), camera, world, &environment, units.network_client, true);
            if self.handler.select_plans.is_empty() { self.last_schematic = None; }
            self.schematic_mode = false; self.mode = PlaceMode::None;
        } else if self.mode == PlaceMode::RebuildSelect {
            let player = frame.players.resolve_handle(player_handle);
            let environment = BuildEnvironment { state: frame.state, fog: frame.fog, visibility, advanced_launch_pad_unlocked, sun_id };
            self.rebuild_mobile_area(player, world, units, &environment)?;
            self.mode = PlaceMode::None;
        } else if !frame.players.resolve_handle(player_handle).dead(world, units) {
            let building = world.tile(x, y).and_then(|tile| tile.build_id());
            let paused = frame.state.is_paused();
            self.handler.try_drop_items(building, point.x, point.y, player_handle, world, units, combat, frame, paused)?;
        }

        self.handler.select_units_rect(point, world, units, combat, frame, player_handle)?;
        Ok(false)
    }

    fn flush_mobile_line(&mut self, world: &World, units: &UnitWorld, player: &Player, environment: &BuildEnvironment<'_>) {
        for reference in self.handler.line_plans.clone() {
            let plan = reference.borrow();
            let Some(block) = &plan.block else { continue; };
            if !self.handler.valid_place(&environment.context(world, units), player, plan.x, plan.y, block, plan.rotation, true) { continue; }
            let size = world.resolve_block(block).size;
            let other = self.handler.plan_at(player, units, world, plan.x, plan.y, size).cloned();
            let replace = other.as_ref().is_some_and(|other| { let other=other.borrow(); !other.breaking && other.x==plan.x && other.y==plan.y && world.resolve_block(other.block.as_ref().unwrap()).size==size });
            if other.is_none() || replace {
                if let Some(other)=other { self.handler.select_plans.retain(|candidate| !candidate.ptr_eq(&other)); }
                self.handler.select_plans.push(plan.copy().into());
            }
        }
    }

    fn remove_mobile_selection(&mut self, x2:i32, y2:i32, world:&mut World, units:&mut UnitWorld, combat:&mut CombatWorld, frame:&mut UnitFrameContext<'_, '_>, player_handle:&EntityHandle, visibility:&VisibilityContext, advanced_launch_pad_unlocked:bool, sun_id:ContentId)->io::Result<()> {
        let x1=self.line_start_x; let y1=self.line_start_y;
        let area=Placement::normalize_area(x1,y1,x2,y2,self.handler.rotation,false,InputHandler::MAX_LENGTH);
        let bounds=Rect::new(area.x as f32*TILE_SIZE,area.y as f32*TILE_SIZE,(area.x2-area.x) as f32*TILE_SIZE,(area.y2-area.y) as f32*TILE_SIZE);
        let mut removed=Vec::new();
        {
            let player=frame.players.resolve_handle(player_handle);
            let environment=BuildEnvironment{state:frame.state,fog:frame.fog,visibility,advanced_launch_pad_unlocked,sun_id};
            for dx in 0..=(area.x2-area.x).abs() { for dy in 0..=(area.y2-area.y).abs() {
                let Some(tile)=world.tile_building(x1+dx*(x2-x1).signum(),y1+dy*(y2-y1).signum()) else {continue;};
                if Build::valid_break(&environment.context(world,units),player.team,tile.x as i32,tile.y as i32)
                    && !self.handler.select_plans.iter().any(|plan|plan.borrow().tile(world).is_some_and(|other|other.pos()==tile.pos())) {
                    self.handler.select_plans.push(BuildPlan::breaking(tile.x as i32,tile.y as i32,world).into());
                }
            }}
            if !player.dead(world,units) {
                let reference=player.unit.as_ref().unwrap();
                units.with_unit_ref_mut(world,reference,|unit,world|unit.plans.retain(|plan|{let plan=plan.borrow();plan.breaking || !plan.bounds(world).overlaps(bounds)}));
                self.handler.select_plans.retain(|plan|{let plan=plan.borrow();plan.breaking || !plan.bounds(world).overlaps(bounds)});
            }
            frame.state.teams.get(player.team).unwrap().plans.borrow_mut().retain(|reference|{
                let mut plan=reference.borrow_mut();
                if Build::bounds(world.resolve_block(&plan.block),plan.x as i32,plan.y as i32).overlaps(bounds) {
                    removed.push(crate::arc::math::geom::Point2::pack(plan.x as i32,plan.y as i32));plan.removed=true;false
                } else {true}
            });
        }
        if !removed.is_empty() && frame.services.net.active() {call_input(frame,world,units,combat,Some(player_handle.id()),InputCall::DeletePlans{positions:removed})?;}
        Ok(())
    }

    fn rebuild_mobile_area(&self,player:&Player,world:&mut World,units:&mut UnitWorld,environment:&BuildEnvironment<'_>)->io::Result<()> {
        let area=Placement::normalize_area(self.line_start_x,self.line_start_y,self.last_line_x,self.last_line_y,self.handler.rotation,false,999_999_999);
        let bounds=Rect::new(area.x as f32*TILE_SIZE,area.y as f32*TILE_SIZE,(area.x2-area.x) as f32*TILE_SIZE,(area.y2-area.y) as f32*TILE_SIZE);
        let unit=player.unit.as_ref().unwrap();
        for reference in environment.state.teams.get(player.team).unwrap().plans.borrow().iter() {
            let plan=reference.borrow(); let block=world.resolve_block(&plan.block);
            if Build::bounds(block,plan.x as i32,plan.y as i32).overlaps(bounds) {
                let build=BuildPlan::configured(plan.x as i32,plan.y as i32,plan.rotation as i32,block,plan.config.clone());
                units.with_unit_ref_mut_access(world,unit,|unit,world,units|{unit.add_build(build,true,units.resolve_unit_type(unit.type_ref()),world);});
            }
        }
        let mut found=HashSet::new();
        for x in area.x..=area.x2 {for y in area.y..=area.y2 {
            let Some(building)=world.build(x,y) else {continue;};
            if !found.insert(building.tile) || environment.state.rules.borrow().editor || player.team==crate::game::team::DERELICT || building.team!=crate::game::team::DERELICT {continue;}
            let block=world.resolve_block(&building.block);
            if !block.unlocked_now_rules(environment.state.is_campaign(),units.network_client,&environment.state.rules.borrow().researched)
                || !Build::valid_place(&environment.context(world,units),&building.block,player.team,building.tile_x(),building.tile_y(),building.rotation,true,true) {continue;}
            let config=world.building_configuration(building.id).map_err(io::Error::other)?;
            let build=BuildPlan::configured(building.tile_x(),building.tile_y(),building.rotation,block,if matches!(config,crate::io::type_io::Object::Null){None}else{Some(Rc::new(config))});
            units.with_unit_ref_mut_access(world,unit,|unit,world,units|{unit.add_build(build,true,units.resolve_unit_type(unit.type_ref()),world);});
        }}
        Ok(())
    }
    pub fn touch_down(&mut self, point: Vec2, pointer: i32, scene_has_mouse: bool, keyboard: bool, locked: bool, world: &World, units: &UnitWorld, frame: &mut UnitFrameContext<'_, '_>, player_handle: &EntityHandle) -> bool {
        if frame.state.is_menu() || locked { return false; }
        self.down = true;
        let player = frame.players.resolve_handle_mut(player_handle);
        if player.dead(world, units) { return false; }
        let (x, y) = self.handler.tile_position(world, point.x, point.y, self.is_breaking());
        let Some(cursor) = world.tile(x, y) else { return false; };
        if scene_has_mouse { return false; }
        self.selecting = self.has_plan(world, cursor.x as i32, cursor.y as i32) && !self.handler.command_mode;
        if pointer == 0 && !self.selecting {
            if self.schematic_mode && self.handler.block.is_none() {
                self.mode = if self.rebuild_mode { PlaceMode::RebuildSelect } else { PlaceMode::SchematicSelect };
                self.line_start_x = x; self.line_start_y = y; self.last_line_x = x; self.last_line_y = y;
            } else if !self.handler.try_tap_player(point.x, point.y, player, world, units) && keyboard {
                player.shooting = !frame.state.is_editor();
            }
        }
        false
    }

    pub fn long_press(&mut self, point: Vec2, scene_has_mouse: bool, locked: bool, world: &World, units: &UnitWorld, frame: &mut UnitFrameContext<'_, '_>, player_handle: &EntityHandle, visibility: &VisibilityContext, advanced_launch_pad_unlocked: bool, sun_id: ContentId, diagonal: bool, swap_diagonal: bool, conveyor_pathfinding: bool, block_replace: bool) -> io::Result<bool> {
        let player = frame.players.resolve_handle(player_handle);
        if frame.state.is_menu() || player.dead(world, units) || locked { return Ok(false); }
        let (x, y) = self.handler.tile_position(world, point.x, point.y, self.is_breaking());
        if scene_has_mouse || self.schematic_mode { return Ok(false); }
        if self.mode == PlaceMode::None {
            if self.handler.command_mode {
                self.handler.command_rect = true;
                self.handler.command_rect_x = point.x; self.handler.command_rect_y = point.y;
            } else {
                let carrier = player.unit(world, units).unwrap();
                if remote_payload::is_payload_unit(carrier) {
                    let definition = units.resolve_unit_type(carrier.type_ref());
                    let mut nearest = None;
                    let mut nearest_distance = 0.0;
                    for reference in units.units_in_rect(world, Some(player.team), Rect::new(point.x - 8.0, point.y - 8.0, 16.0, 16.0)) {
                        let target = units.resolve_ref(world, &reference, None);
                        if !target.is_valid() || !target.within(point.x, point.y, 8.0 + target.hit_size / 2.0) || !target.is_ai() || !target.is_grounded()
                            || !units.can_pickup_unit_payload(world, carrier, definition, target) || !target.within(point.x, point.y, target.hit_size + 8.0) { continue; }
                        let distance = Mathf::dst2(target.x, target.y, point.x, point.y);
                        if nearest.is_none() || distance < nearest_distance { nearest = Some(reference); nearest_distance = distance; }
                    }
                    if let Some(target) = nearest { self.payload_target = Some(MobilePayloadTarget::Unit(target)); } else {
                        let building = world.build_world(point.x, point.y);
                        let mut selected = false;
                        if let Some(building) = building.filter(|building| building.team == player.team) {
                            let block = world.resolve_block(&building.block);
                            let can_pickup = world.building_can_pickup_ref(units, &building.reference, None).map_err(io::Error::other)?
                                && carrier.payload_used(world, units) + (block.size * block.size) as f32 * TILE_SIZE * TILE_SIZE <= definition.payload_capacity + 0.001;
                            if can_pickup || world.building_payload_ref(units, &building.reference, None).map_err(io::Error::other)?
                                .is_some_and(|payload| carrier.can_pickup_payload(&payload, definition, world, units)) {
                                self.payload_target = Some(MobilePayloadTarget::Building(building.reference.clone())); selected = true;
                            }
                        }
                        if !selected {
                            if !carrier.payloads.is_empty() { self.payload_target = Some(MobilePayloadTarget::Position(point)); } else { self.manual_shooting = true; self.target = None; }
                        }
                    }
                } else { self.manual_shooting = true; self.target = None; }
            }
            if !frame.state.is_paused() { frame.emit_plain_effect(&world.timers, "select", point.x, point.y, 0.0, Color::WHITE); }
        } else {
            let Some(cursor) = world.tile(x, y) else { return Ok(false); };
            self.line_start_x = cursor.x as i32; self.line_start_y = cursor.y as i32;
            self.last_line_x = cursor.x as i32; self.last_line_y = cursor.y as i32; self.line_mode = true;
            if self.mode == PlaceMode::Breaking {
                if !frame.state.is_paused() { frame.emit_plain_effect(&world.timers, "tapBlock", cursor.x as f32*TILE_SIZE, cursor.y as f32*TILE_SIZE, 1.0, Color::WHITE); }
            } else if let Some(block) = &self.handler.block {
                let block = world.resolve_block(block); let offset = block.offset; let size = block.size;
                let environment = BuildEnvironment { state: frame.state, fog: frame.fog, visibility, advanced_launch_pad_unlocked, sun_id };
                self.handler.update_line(world, units, &environment, player.team, self.line_start_x, self.line_start_y, x, y, diagonal, true, swap_diagonal, conveyor_pathfinding, block_replace);
                if !frame.state.is_paused() { frame.emit_plain_effect(&world.timers, "tapBlock", cursor.x as f32*TILE_SIZE+offset, cursor.y as f32*TILE_SIZE+offset, size as f32, Color::WHITE); }
            }
        }
        Ok(false)
    }
}
