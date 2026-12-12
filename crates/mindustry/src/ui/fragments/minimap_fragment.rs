// Source: core/src/mindustry/ui/fragments/MinimapFragment.java
use crate::{
    arc::math::{geom::Rect, Vec2},
    graphics::draw::{DrawList, FontKind, align},
    input::Key,
    ui::{Bundle, Styles, UiInput, element::{Bounds, WHITE}, fonts::icon_code},
    world::TILE_SIZE,
};

#[derive(Clone, Copy, Debug)]
pub enum MinimapAction { PanCamera(Vec2) }

pub struct MinimapFragment {
    shown: bool,
    pub pan_x: f32,
    pub pan_y: f32,
    pub zoom: f32,
    last_zoom: f32,
    pointer: [f32; 2],
    dragging: Option<Key>,
    back_pressed: bool,
    drag_origin: [f32;2],
    panning: bool,
}
impl Default for MinimapFragment {
    fn default() -> Self {
        Self { shown: false, pan_x: 0.0, pan_y: 0.0, zoom: 1.0,
            last_zoom: -1.0, pointer: [0.0;2], dragging: None, back_pressed: false, drag_origin:[0.0;2], panning:false }
    }
}
impl MinimapFragment {
    pub fn shown(&self) -> bool { self.shown }
    pub fn hide(&mut self) {
        self.shown = false;
        if self.pressed_button().is_some() { self.cancel_pointer(); }
    }
    pub fn pointer_position(&mut self, point: [f32; 2]) { self.pointer = point; }
    pub fn pressed_button(&self) -> Option<Key> {
        if self.back_pressed { Some(Key::MouseLeft) } else { self.dragging }
    }
    pub fn cancel_pointer(&mut self) {self.dragging=None;self.back_pressed=false;self.panning=false;self.touch_up();}
    pub fn bounds(&self, screen: [f32;2], scale: f32, world: [i32;2]) -> Rect {
        let size = 5.0 * scale * self.zoom * world[0] as f32;
        let ratio = world[1] as f32 / world[0] as f32;
        Rect::new(screen[0]/2.0+self.pan_x*self.zoom-size/2.0,
            screen[1]/2.0+self.pan_y*self.zoom-size*ratio/2.0, size, size*ratio)
    }
    pub fn convert(&self, point: [f32;2], screen: [f32;2], scale: f32,
        world: [i32;2], margins: [f32;2]) -> Vec2 {
        let r = self.bounds(screen, scale, world);
        Vec2::new((point[0]-r.x+margins[0])/r.width*world[0] as f32*TILE_SIZE-TILE_SIZE/2.0,
            (point[1]-r.y+margins[1])/r.height*world[1] as f32*TILE_SIZE-TILE_SIZE/2.0)
    }
    pub fn pan_to(&self, point: [f32;2], screen: [f32;2], scale: f32,
        world: [i32;2], margins: [f32;2]) -> Vec2 {
        let p = self.convert([point[0]-margins[0],point[1]-margins[1]], screen, scale, world, margins);
        Vec2::new(p.x.clamp(-TILE_SIZE/2.0, world[0] as f32*TILE_SIZE+TILE_SIZE/2.0),
            p.y.clamp(-TILE_SIZE/2.0, world[1] as f32*TILE_SIZE+TILE_SIZE/2.0))
    }
    pub fn toggle(&mut self, available: bool, screen: [f32;2], scale: f32,
        world: [i32;2], center: [f32;2]) {
        if available {
            let r = self.bounds(screen, scale, world);
            self.pan_x = (r.width/2.0-center[0]/(world[0] as f32*TILE_SIZE)*r.width)/self.zoom;
            self.pan_y = (r.height/2.0-center[1]/(world[1] as f32*TILE_SIZE)*r.height)/self.zoom;
        }
        if self.shown { self.hide(); } else { self.shown = true; }
    }
    pub fn pinch(&mut self, initial_distance: f32, distance: f32) {
        if self.last_zoom < 0.0 { self.last_zoom = self.zoom; }
        self.zoom = (distance/initial_distance*self.last_zoom).clamp(0.25,10.0);
    }
    pub fn pan(&mut self, delta: [f32;2]) {
        self.pan_x += delta[0]/self.zoom; self.pan_y += delta[1]/self.zoom;
    }
    pub fn touch_up(&mut self) { self.last_zoom = self.zoom; }
    pub fn resume_pan(&mut self, point:[f32;2]) { self.pointer=point;self.dragging=Some(Key::MouseLeft);self.panning=true; }
    fn begin_drag(&mut self, button: Key) {
        self.back_pressed = false;
        self.dragging = Some(button);
        self.drag_origin = self.pointer;
        self.panning = false;
    }
    pub fn back_bounds(screen: [f32;2], scale: f32) -> Bounds {
        Bounds::new((screen[0]-220.0*scale)/2.0,10.0*scale,220.0*scale,60.0*scale)
    }
    pub fn input(&mut self, event: &UiInput, screen: [f32;2], scale: f32,
        world: [i32;2], margins: [f32;2]) -> Option<MinimapAction> {
        match *event {
            UiInput::PointerMoved {x,y} => {
                let delta=[x-self.pointer[0],y-self.pointer[1]]; self.pointer=[x,y];
                if let Some(button)=self.dragging {
                    if (x-self.drag_origin[0]).abs()>=20.0 || (y-self.drag_origin[1]).abs()>=20.0 {self.panning=true;}
                    if !self.panning {return None;}
                    if button == Key::MouseRight { return Some(MinimapAction::PanCamera(self.pan_to([x,y],screen,scale,world,margins))); }
                    self.pan(delta);
                }
            }
            UiInput::PointerDown | UiInput::PointerMiddleDown | UiInput::PointerRightDown
                if Self::back_bounds(screen, scale).contains(self.pointer[0], self.pointer[1]) => {
                // The button is above the map, even for a non-activating click.
                self.back_pressed = matches!(event, UiInput::PointerDown);
            }
            UiInput::PointerDown => self.begin_drag(Key::MouseLeft),
            UiInput::PointerMiddleDown => self.begin_drag(Key::MouseMiddle),
            UiInput::PointerRightDown => {
                self.begin_drag(Key::MouseRight);
                return Some(MinimapAction::PanCamera(self.pan_to(self.pointer,screen,scale,world,margins)));
            }
            UiInput::PointerUp if self.back_pressed => {
                self.back_pressed = false;
                if Self::back_bounds(screen, scale).contains(self.pointer[0], self.pointer[1]) {
                    self.hide();
                }
            }
            UiInput::PointerUp if self.dragging == Some(Key::MouseLeft) => self.cancel_pointer(),
            UiInput::PointerMiddleUp if self.dragging == Some(Key::MouseMiddle) => self.cancel_pointer(),
            UiInput::PointerRightUp if self.dragging == Some(Key::MouseRight) => self.cancel_pointer(),
            UiInput::Scroll {amount} => self.zoom=(self.zoom-amount/10.0*self.zoom).clamp(0.25,10.0),
            _ => {},
        }
        None
    }
    pub fn draw_controls(&self, draw: &mut DrawList, screen: [f32;2], scale: f32, bundle: &Bundle, styles: &Styles, icon_size: f32) {
        draw.color=WHITE;
        draw.text(bundle.resolve("@minimap"),[screen[0]/2.0,screen[1]-10.0*scale],scale,0.0,align::TOP,FontKind::Outline);
        let b=Self::back_bounds(screen,scale);
        let hover=b.contains(self.pointer[0],self.pointer[1]);
        styles.get("defaultt").drawable(if self.back_pressed {"down"} else if hover {"over"} else {"up"}).unwrap().draw(draw,b,scale,1.0);
        crate::ui::icon_draw::centered(draw,icon_code("leftOpen").unwrap(),[b.x+12.0*scale+icon_size/2.0,b.y+b.height/2.0]);
        draw.text(bundle.resolve("@back"),[b.x+(b.width+icon_size)/2.0,b.y+b.height/2.0],scale,0.0,align::CENTER,FontKind::Default);
        draw.reset();
    }
}
