// Source: core/src/mindustry/ui/{Minimap.java,fragments/MinimapFragment.java}
// Source: core/src/mindustry/core/Control.java (indicators)
// Source: core/src/mindustry/input/DesktopInput.java (minimap binding)
use super::Application;
use mindustry::{
    arc::{events::EventListener, graphics::Color, math::{Vec2, geom::Rect}},
    core::simulation_events::{SimulationEventBus, SimulationEvents},
    entities::comp::world_label_comp::WorldLabelDrawContext,
    game::{AttackIndicators, event_type::{BuildDamageEvent, ResetEvent}},
    graphics::{Layer, draw::{DrawList, FontKind, RegionSource, align},
        minimap_renderer::{MinimapDrawContext, MinimapRegion},
        objective_marker_renderer::{MarkerChannel, MarkerDrawContext}},
    input::{Binding, Key},
    ui::{UiInput, menus::PingTarget, minimap::{Minimap, MinimapAction},
        fragments::minimap_fragment::{MinimapAction as FullAction, MinimapView}},
};
use std::{cell::RefCell, collections::BTreeMap, error::Error, io, rc::Rc, time::Instant};

struct TouchPoint { current: [f32;2], initial: [f32;2], tap: bool, slot:u8 }
#[derive(Default)]
pub(super) struct NativeMinimapState {
    indicators: Rc<RefCell<AttackIndicators>>,
    mouse_sample: [f32; 2],
    mouse_height: f32,
    touches: BTreeMap<u64,TouchPoint>,
    pinch_distance: Option<f32>,
    mini_touch: Option<u64>,
    last_tap: Option<(Instant,[f32;2],u8)>,
    tap_count: usize,
}
impl NativeMinimapState {
    pub(super) fn update_indicators(&self, delta:f32) {self.indicators.borrow_mut().update(delta);}
}
pub(super) fn register_control_indicators(events:&SimulationEventBus,state:&NativeMinimapState) {
    let indicators=Rc::clone(&state.indicators);
    events.on(&EventListener::<SimulationEvents,BuildDamageEvent>::new(move |_,context,event| {
        let build=context.building(event.build().as_ref().unwrap());
        if build.team==context.players.player(context.local_player_id.unwrap()).team {
            indicators.borrow_mut().add(build.tile_x(),build.tile_y());
        }
        Ok(())
    }));
    let indicators=Rc::clone(&state.indicators);
    events.on(&EventListener::<SimulationEvents,ResetEvent>::new(move |_,_,_| {
        indicators.borrow_mut().clear(); Ok(())
    }));
}

impl Application {
    fn minimap_screen(&self)->([f32;2],f32,[i32;2],[f32;2]) {
        let window=&self.native.as_ref().unwrap().surface;
        let size=window.inner_size();
        ([size.width as f32,size.height as f32],self.ui_scale,
            [self.logic.world.width(),self.logic.world.height()],
            [self.ui.menu.platform.margin_left,self.ui.menu.platform.margin_bottom])
    }
    fn mini_screen(&self)->[f32;2] {
        let (screen,_,_,_)=self.minimap_screen();
        [screen[0]-self.ui.menu.platform.margin_right,screen[1]-self.ui.menu.platform.margin_top]
    }
    fn full_map_view(&self, screen: [f32; 2], scale: f32, world: [i32; 2],
        margins: [f32; 2]) -> MinimapView {
        if self.input_controller.is_mobile() {
            return self.ui.minimapfrag.view(screen, scale, world, margins);
        }
        let texture = self.native.as_ref().unwrap().renderer.minimap_texture();
        let ratio = match texture {
            Some(texture) => texture.height / texture.width,
            None => 1.0, // MinimapFragment.getRectBounds before the texture exists.
        };
        self.ui.minimapfrag.desktop_view(screen, scale, world, ratio,
            self.ui.settings.settings.get_int("uiEdgePadding"))
    }
    fn sync_full_map_mouse(&mut self, height: f32, motion_pending: bool) {
        // winit button events have no position. A stationary cursor retains
        // its top-left pixel across resize, including the drag's last sample.
        let state = &mut self.native_minimap;
        let map = &mut self.ui.minimapfrag;
        if height != state.mouse_height {
            map.resize_pointer(height - state.mouse_height);
            state.mouse_height = height;
        }
        // The pending motion must reach the gesture with the previous point
        // intact. Other actors may have received motion since our last event.
        if !motion_pending && self.input.pointer != state.mouse_sample {
            map.pointer_position(self.input.pointer);
        }
        state.mouse_sample = self.input.pointer;
    }
    fn cancel_released_map_press(&mut self) {
        // A release handled by a higher actor or focus loss has no map event.
        if self.native_minimap.touches.is_empty()
            && self.ui.minimapfrag.pressed_button().is_some_and(|key| !self.input.pressed(key))
        {
            self.ui.minimapfrag.cancel_pointer();
        }
    }
    fn mini_visible(&self)->bool {
        self.logic.state.is_game() && self.ui.hud.shown() && self.ui.settings.settings.get_bool("minimap")
    }
    pub(super) fn native_minimap_has_mouse(&self)->bool {
        if !self.logic.state.is_game() {return false;}
        if self.ui.minimapfrag.shown() {return true;}
        let (_,scale,_,_)=self.minimap_screen();
        self.mini_visible() && Minimap::bounds(self.mini_screen(),scale).contains(self.input.pointer[0],self.input.pointer[1])
    }
    pub(super) fn native_minimap_pointer_down_handled(&self,button:Key)->bool {
        if !self.logic.state.is_game() {return false;}
        if self.ui.minimapfrag.shown() {return true;}
        if !self.mini_visible() {return false;}
        let (_,scale,_,_)=self.minimap_screen();
        let b=match button {
            Key::MouseLeft=>Minimap::bounds(self.mini_screen(),scale),
            Key::MouseRight=>Minimap::image_bounds(self.mini_screen(),scale),
            _=>return false,
        };
        b.contains(self.input.pointer[0],self.input.pointer[1])
    }
    fn toggle_native_minimap(&mut self) {
        let (screen,scale,world,margins)=self.minimap_screen();
        let player=self.logic.players.player(self.local_player_id);
        let center=if player.dead(&self.logic.world,&self.logic.units) {[self.camera.x,self.camera.y]} else {[player.x,player.y]};
        let available=self.native.as_ref().unwrap().renderer.minimap_texture().is_some();
        let view = self.full_map_view(screen, scale, world, margins);
        self.ui.minimapfrag.toggle_view(available, &view, center);
        self.native_minimap.mouse_sample = self.input.pointer;
        self.native_minimap.mouse_height = screen[1];
        self.ui.minimapfrag.pointer_position(self.input.pointer);
    }
    fn minimap_pan_camera(&mut self,position:Vec2) {
        if let Some(position)=self.input_controller.pan_camera(position,self.native_launch.renderer.is_cutscene()) {
            self.camera.x=position.x;self.camera.y=position.y;
        }
    }
    pub(super) fn request_location_ping(&mut self, target: PingTarget) -> io::Result<()> {
        let ctrl = if cfg!(target_os = "macos") {
            self.input.pressed(Key::Sym)
        } else {
            self.input.pressed(Key::ControlLeft) || self.input.pressed(Key::ControlRight)
        };
        if ctrl {
            self.ui.menus.ping_text(target, self.ui.bundle.resolve("@ping.text").to_owned());
            Ok(())
        } else {
            self.send_location_ping(target, None)
        }
    }
    pub(super) fn send_location_ping(&mut self, target: PingTarget, text: Option<&str>) -> io::Result<()> {
        // MinimapFragment copies its point on keyDown. DesktopInput reads
        // mouseWorld inside the confirmation callback, after any cursor motion.
        let [x, y] = match target {
            PingTarget::Minimap(point) => point,
            PingTarget::WorldCursor => {
                let size = self.native.as_ref().unwrap().surface.inner_size();
                self.input_controller.as_desktop_mut().unwrap()
                    .sample_mouse_world(self.input.pointer, size.width, size.height)
            }
        };
        self.submit_location_ping_optional(x, y, text)
    }
    pub(super) fn update_native_minimap_input(&mut self)->io::Result<()> {
        if !self.logic.state.is_game() {return Ok(());}
        let field=self.native_text_focus() || self.ui.config.has_keyboard_focus()
            || self.input_controller.handler().plan_config.borrow().has_keyboard_focus() || self.ui.chat.shown;
        if !self.ui.has_dialog() && !field && self.input.tap(&self.bindings,Binding::Minimap) {
            self.toggle_native_minimap();
        }
        if self.ui.minimapfrag.shown() && self.input.tap(&self.bindings,Binding::Menu) {
            self.ui.minimapfrag.hide();
        }
        if self.ui.minimapfrag.shown() && self.input_controller.as_desktop().is_some()
            && self.native_minimap.touches.is_empty() {
            let height = self.native.as_ref().unwrap().surface.inner_size().height as f32;
            self.sync_full_map_mouse(height, false);
            self.cancel_released_map_press();
        }
        if self.ui.minimapfrag.shown() && !self.ui.has_dialog() && !field && !self.ui.chat.shown
            && self.input.tap(&self.bindings,Binding::Ping) {
            let(screen,scale,world,margins)=self.minimap_screen();
            let view = self.full_map_view(screen, scale, world, margins);
            let p = view.convert(self.ui.minimapfrag.pointer());
            self.request_location_ping(PingTarget::Minimap([p.x, p.y]))?;
        }
        Ok(())
    }
    pub(super) fn input_native_minimap(&mut self,event:&UiInput)->io::Result<bool> {
        if !self.logic.state.is_game() || self.ui.has_dialog() {return Ok(false);}
        let (screen,scale,world,margins)=self.minimap_screen();
        if self.ui.minimapfrag.shown() {
            match event {
                // Binding::Menu handles closing in update_native_minimap_input.
                // Raw Escape must not also reach the pause dialog.
                UiInput::KeyEscape => return Ok(!self.ui.chat.shown && !self.native_text_focus()),
                UiInput::PointerDown | UiInput::PointerRightDown | UiInput::PointerMiddleDown
                | UiInput::PointerUp | UiInput::PointerRightUp | UiInput::PointerMiddleUp
                | UiInput::PointerMoved { .. } | UiInput::Scroll { .. } => {}
                _ => return Ok(false),
            }
            let moved = matches!(event, UiInput::PointerMoved { .. });
            if self.input_controller.as_desktop().is_some() {
                self.sync_full_map_mouse(screen[1], moved);
            } else if !moved {
                self.ui.minimapfrag.pointer_position(self.input.pointer);
            }
            if moved { self.cancel_released_map_press(); }
            let view = self.full_map_view(screen, scale, world, margins);
            if let Some(FullAction::PanCamera(p)) = self.ui.minimapfrag.input_view(event, &view) {
                self.minimap_pan_camera(p);
            }
            return Ok(true);
        }
        if !self.mini_visible() {return Ok(false);}
        let screen=self.mini_screen();
        let uv=self.native.as_mut().unwrap().renderer.minimap.get_region(&self.logic.world,[self.camera.x,self.camera.y]).map(|r|r.uv);
        let(consumed,action)=self.ui.minimap.input(event,screen,scale,world,uv,self.ui.hud.mobile);
        match action {
            Some(MinimapAction::Toggle)=>self.toggle_native_minimap(),
            Some(MinimapAction::PanCamera(p))=>self.minimap_pan_camera(p),
            Some(MinimapAction::ZoomBy(amount))=>self.native.as_mut().unwrap().renderer.minimap.zoom_by(amount,&self.logic.world),
            Some(MinimapAction::SetZoom(amount))=>self.native.as_mut().unwrap().renderer.minimap.set_zoom(amount,&self.logic.world),
            None=>{},
        }
        Ok(consumed)
    }
    pub(super) fn touch_native_minimap(&mut self,touch:&crate::client_input::Touch)->io::Result<bool> {
        let height = self.native.as_ref().unwrap().surface.inner_size().height as f32;
        let point = [touch.location.x as f32, height - touch.location.y as f32];
        self.touch_native_minimap_at(touch, point)
    }
    /// Mobile input passes the canonical bottom-left point from NativeMobileInput.
    pub(super) fn touch_native_minimap_at(&mut self,touch:&crate::client_input::Touch,point:[f32;2])->io::Result<bool> {
        use crate::client_input::TouchPhase;
        let owned=self.native_minimap.touches.contains_key(&touch.id);
        let existing_focus=owned || self.native_minimap.mini_touch==Some(touch.id);
        if !existing_focus && (!self.logic.state.is_game() || self.ui.has_dialog()) {return Ok(false);}
        let(screen,scale,world,margins)=self.minimap_screen();
        let mini_owned=self.native_minimap.mini_touch==Some(touch.id);
        if mini_owned || (!self.ui.minimapfrag.shown() && !owned) {
            if !mini_owned && (!self.mini_visible() || touch.phase!=TouchPhase::Started || self.native_minimap.mini_touch.is_some()) {return Ok(false);}
            let event=match touch.phase {
                TouchPhase::Started=>UiInput::PointerDown,
                TouchPhase::Ended=>UiInput::PointerUp,
                TouchPhase::Moved=>UiInput::PointerMoved{x:point[0],y:point[1]},
                TouchPhase::Cancelled=>{self.ui.minimap.cancel_pointer();self.native_minimap.mini_touch=None;return Ok(true);}
            };
            let screen=self.mini_screen();
            let uv=self.native.as_mut().unwrap().renderer.minimap.get_region(&self.logic.world,[self.camera.x,self.camera.y]).map(|r|r.uv);
            if touch.phase!=TouchPhase::Moved {self.ui.minimap.pointer_position(point);}
            let(consumed,action)=self.ui.minimap.input(&event,screen,scale,world,uv,self.ui.hud.mobile);
            if touch.phase==TouchPhase::Started && consumed {self.native_minimap.mini_touch=Some(touch.id);}
            if touch.phase==TouchPhase::Ended {self.native_minimap.mini_touch=None;}
            match action {
                Some(MinimapAction::Toggle)=>self.toggle_native_minimap(),
                Some(MinimapAction::PanCamera(p))=>self.minimap_pan_camera(p),
                Some(MinimapAction::SetZoom(amount))=>self.native.as_mut().unwrap().renderer.minimap.set_zoom(amount,&self.logic.world),
                Some(MinimapAction::ZoomBy(amount))=>self.native.as_mut().unwrap().renderer.minimap.zoom_by(amount,&self.logic.world),
                None=>{},
            }
            return Ok(consumed);
        }
        if touch.phase==TouchPhase::Started && self.native_minimap.touches.len()==2 {return Ok(false);}
        if touch.phase!=TouchPhase::Started && !owned {return Ok(false);}
        match touch.phase {
            TouchPhase::Started=>{
                let slot=if self.native_minimap.touches.values().any(|p|p.slot==0){1}else{0};
                self.native_minimap.touches.insert(touch.id,TouchPoint{current:point,initial:point,tap:true,slot});
                if self.native_minimap.touches.len()==2 {
                    let mut points=self.native_minimap.touches.values_mut();
                    let a=points.next().unwrap();a.tap=false;let a=a.current;
                    let b=points.next().unwrap();b.tap=false;
                    self.native_minimap.pinch_distance=Some((a[0]-b.current[0]).hypot(a[1]-b.current[1]));
                } else {
                    self.ui.minimapfrag.input(&UiInput::PointerMoved{x:point[0],y:point[1]},screen,scale,world,margins);
                    self.ui.minimapfrag.input(&UiInput::PointerDown,screen,scale,world,margins);
                }
            }
            TouchPhase::Moved=>{
                let p=self.native_minimap.touches.get_mut(&touch.id).unwrap();
                p.current=point;
                if (point[0]-p.initial[0]).abs()>=20.0||(point[1]-p.initial[1]).abs()>=20.0 {p.tap=false;}
                if let Some(initial)=self.native_minimap.pinch_distance {
                    let mut points=self.native_minimap.touches.values();let a=points.next().unwrap().current;let b=points.next().unwrap().current;
                    self.ui.minimapfrag.pinch(initial,(a[0]-b[0]).hypot(a[1]-b[1]));
                } else {
                    self.ui.minimapfrag.input(&UiInput::PointerMoved{x:point[0],y:point[1]},screen,scale,world,margins);
                }
            }
            TouchPhase::Ended|TouchPhase::Cancelled=>{
                let p=self.native_minimap.touches.remove(&touch.id).unwrap();
                self.native_minimap.pinch_distance=None;
                if touch.phase==TouchPhase::Cancelled {self.ui.minimapfrag.cancel_pointer();} else {
                    self.ui.minimapfrag.input(&UiInput::PointerUp,screen,scale,world,margins);
                }
                if let Some(remaining)=self.native_minimap.touches.values().next() {
                    self.ui.minimapfrag.resume_pan(remaining.current);
                }
                if touch.phase==TouchPhase::Ended && p.tap {
                    let now=Instant::now();
                    let repeated=self.native_minimap.last_tap.is_some_and(|(time,previous,id)|id==p.slot&&now.duration_since(time).as_secs_f32()<=0.4&&(previous[0]-point[0]).abs()<20.0&&(previous[1]-point[1]).abs()<20.0);
                    self.native_minimap.tap_count=if repeated{self.native_minimap.tap_count+1}else{1};
                    self.native_minimap.last_tap=Some((now,point,p.slot));
                    if self.ui.hud.mobile && self.native_minimap.tap_count==2 {
                        let p=self.ui.minimapfrag.convert([point[0]-margins[0],point[1]-margins[1]],screen,scale,world,margins);
                        self.submit_location_ping_optional(p.x,p.y,None)?;
                    }
                }
            }
        }
        Ok(true)
    }
    pub(super) fn draw_native_minimap(&mut self)->Result<(),Box<dyn Error>> {
        if !self.logic.state.is_game() {return Ok(());}
        let(screen,scale,world,margins)=self.minimap_screen();
        let full=self.ui.minimapfrag.shown();
        if !full && !self.mini_visible() {return Ok(());}
        self.draw_list.reset();self.draw_list.z=Layer::MAX+1.0;
        let full_view = full.then(|| self.full_map_view(screen, scale, world, margins));
        let bounds=if let Some(view) = &full_view {
            // Fill.crect covers the window, including margins and any area
            // exposed by zooming out or dragging the texture off-screen.
            self.draw_list.color = Color::BLACK;
            self.draw_list.rect(0.0, 0.0, screen[0], screen[1]);
            self.draw_list.color = Color::WHITE;
            view.bounds
        } else {
            let b=Minimap::bounds(self.mini_screen(),scale);
            self.draw_list.nine_patch("pane",b.rect(),scale);
            let b=Minimap::image_bounds(self.mini_screen(),scale);
            Rect::new(b.x,b.y,b.width,b.height)
        };
        let region=if full {
            self.native.as_ref().unwrap().renderer.minimap_texture().map(|_|MinimapRegion{uv:[0.0,0.0,1.0,1.0]})
        } else {self.native.as_mut().unwrap().renderer.minimap.get_region(&self.logic.world,[self.camera.x,self.camera.y])};
        if let Some(region)=region {
            let view=self.camera.view(screen[0] as u32,screen[1] as u32);
            let spawn_icon=self.native.as_ref().unwrap().renderer.icon_region("units");
            let mut frame={
                let indicators=self.native_minimap.indicators.borrow();
                let context=MinimapDrawContext{
                    logic:&self.logic,player_team:self.logic.players.player(self.local_player_id).team,
                    camera:[self.camera.x,self.camera.y],camera_bounds:Rect::new(view.x-view.width/2.0,view.y-view.height/2.0,view.width,view.height),
                    bounds,full_view:full,ui_scale:scale,network_active:self.net.active(),
                    show_pings:self.ui.settings.settings.get_bool_or("showpings",true),mobile:self.ui.hud.mobile,
                    time:self.logic.time.time,global_time:self.logic.time.global_time,indicators:indicators.list(),spawn_icon:&spawn_icon,
                };
                self.native.as_mut().unwrap().renderer.prepare_minimap_entities(&context)
            };
            let marker_context=MarkerDrawContext{global_time:self.logic.time.global_time,ui_scale:scale,
                settings:&self.ui.settings.settings, system_language:self.ui.system_locale.split('_').next().unwrap(), mobile:self.ui.hud.mobile,
                label:WorldLabelDrawContext{ui_scale:scale,camera_scale:self.camera.scale,pixelate:self.ui.settings.settings.get_bool("pixelate")}};
            crate::native_markers::draw_channel(&mut self.logic,&mut self.native.as_mut().unwrap().renderer,
                &self.planets,&self.sector_presets,&self.ui.bundle,MarkerChannel::Minimap,marker_context,&mut frame.overlays)?;
            if !full {self.draw_list.push_clip([bounds.x,bounds.y,bounds.width,bounds.height]);}
            self.native.as_mut().unwrap().renderer.submit_minimap(region,[bounds.x,bounds.y,bounds.width,bounds.height],frame,&mut self.draw_list);
            if !full {self.draw_list.pop_clip();}
        }
        if let Some(view) = &full_view {
            let icon_size=self.native.as_ref().unwrap().renderer.glyph_min_size(mindustry::ui::fonts::icon_code("leftOpen").unwrap(),FontKind::Icon);
            self.ui.minimapfrag.draw_controls(&mut self.draw_list,view,scale,&self.ui.bundle,&self.ui.styles,icon_size);
        } else {
            let show_position=self.ui.settings.settings.get_bool("position");
            let show_mouse=self.ui.settings.settings.get_bool("mouseposition");
            if show_position||show_mouse {
                let player=self.logic.players.player(self.local_player_id);
                let mut text=String::new();
                if show_position {text.push_str(&format!("{},{}\n",mindustry::core::World::to_tile(player.x),mindustry::core::World::to_tile(player.y)));}
                if show_mouse {let point=self.camera.world_point(self.input.pointer,screen[0] as u32,screen[1] as u32);
                    text.push_str(&format!("[lightgray]{},{}",mindustry::core::World::to_tile(point[0]),mindustry::core::World::to_tile(point[1])));}
                let b=Minimap::bounds(self.mini_screen(),scale);
                self.draw_list.text(text,[b.x+b.width/2.0,b.y],scale,0.0,align::TOP,FontKind::Outline);
            }
        }
        self.draw_list.reset();
        Ok(())
    }
}
