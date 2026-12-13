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

/// One layout for the texture, entity transform, input and the overlaid table.
pub struct MinimapView {
    pub bounds: Rect,
    world: [i32; 2],
    margins: [f32; 2],
    back: Bounds,
    title: [f32; 2],
}

impl MinimapView {
    pub fn convert(&self, point: [f32; 2]) -> Vec2 {
        let r = &self.bounds;
        let [mx, my] = self.margins;
        Vec2::new(
            (point[0] - (r.x - mx)) * (1.0 / r.width) * (self.world[0] as f32 * TILE_SIZE) - TILE_SIZE / 2.0,
            (point[1] - (r.y - my)) * (1.0 / r.height) * (self.world[1] as f32 * TILE_SIZE) - TILE_SIZE / 2.0,
        )
    }

    fn pan_to(&self, point: [f32; 2]) -> Vec2 {
        // ElementGestureListener supplies actor-local coordinates to convert().
        let p = self.convert([point[0] - self.margins[0], point[1] - self.margins[1]]);
        Vec2::new(p.x.clamp(-TILE_SIZE/2.0, self.world[0] as f32*TILE_SIZE+TILE_SIZE/2.0),
            p.y.clamp(-TILE_SIZE/2.0, self.world[1] as f32*TILE_SIZE+TILE_SIZE/2.0))
    }
}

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
    pub fn pointer(&self) -> [f32; 2] { self.pointer }
    pub fn resize_pointer(&mut self, delta_height: f32) {
        self.pointer[1] += delta_height;
        self.drag_origin[1] += delta_height;
    }
    pub fn pressed_button(&self) -> Option<Key> {
        if self.back_pressed { Some(Key::MouseLeft) } else { self.dragging }
    }
    pub fn cancel_pointer(&mut self) {self.dragging=None;self.back_pressed=false;self.panning=false;self.touch_up();}
    fn map_bounds(&self, screen: [f32;2], scale: f32, world: [i32;2], ratio: f32) -> Rect {
        let size = 5.0 * scale * self.zoom * world[0] as f32;
        Rect::new(screen[0]/2.0+self.pan_x*self.zoom-size/2.0,
            screen[1]/2.0+self.pan_y*self.zoom-size*ratio/2.0, size, size*ratio)
    }
    pub fn bounds(&self, screen: [f32;2], scale: f32, world: [i32;2]) -> Rect {
        self.map_bounds(screen, scale, world, world[1] as f32 / world[0] as f32)
    }
    pub fn view(&self, screen: [f32;2], scale: f32, world: [i32;2], margins: [f32;2]) -> MinimapView {
        MinimapView {
            bounds: self.bounds(screen, scale, world), world, margins,
            back: Self::back_bounds(screen, scale),
            title: [screen[0]/2.0, screen[1]-10.0*scale],
        }
    }
    pub fn desktop_view(&self, screen: [f32;2], scale: f32, world: [i32;2], ratio: f32,
        edge_padding: i32) -> MinimapView {
        // UI.updateMargins applies the scaled padding on the long axis. The
        // fill actor draws in window space, while Table lays out in the root.
        let padding = (edge_padding as f32 * scale).trunc();
        let margins = if screen[1] > screen[0] { [0.0, padding] } else { [padding, 0.0] };
        let mut back = Self::back_bounds(screen, scale);
        back.x = back.x.round();
        let top = screen[1] - margins[1];
        // Table.layout rounds cell Y from the top before flipping to stage Y.
        let cell_y = top - margins[1] - back.y - back.height;
        back.width = back.width.round();
        back.height = back.height.round();
        back.y = top - cell_y.round() - back.height;
        MinimapView {
            bounds: self.map_bounds(screen, scale, world, ratio), world, margins, back,
            title: [screen[0]/2.0, top - (10.0 * scale).round()],
        }
    }
    pub fn convert(&self, point: [f32;2], screen: [f32;2], scale: f32,
        world: [i32;2], margins: [f32;2]) -> Vec2 {
        self.view(screen, scale, world, margins).convert(point)
    }
    pub fn pan_to(&self, point: [f32;2], screen: [f32;2], scale: f32,
        world: [i32;2], margins: [f32;2]) -> Vec2 {
        self.view(screen, scale, world, margins).pan_to(point)
    }
    pub fn toggle(&mut self, available: bool, screen: [f32;2], scale: f32,
        world: [i32;2], center: [f32;2]) {
        let view = self.view(screen, scale, world, [0.0;2]);
        self.toggle_view(available, &view, center);
    }
    pub fn toggle_view(&mut self, available: bool, view: &MinimapView, center: [f32;2]) {
        if available {
            let r = &view.bounds;
            let world = view.world;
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
        let view = self.view(screen, scale, world, margins);
        self.input_view(event, &view)
    }
    pub fn input_view(&mut self, event: &UiInput, view: &MinimapView) -> Option<MinimapAction> {
        match *event {
            UiInput::PointerMoved {x,y} => {
                let delta=[x-self.pointer[0],y-self.pointer[1]]; self.pointer=[x,y];
                if let Some(button)=self.dragging {
                    if (x-self.drag_origin[0]).abs()>=20.0 || (y-self.drag_origin[1]).abs()>=20.0 {self.panning=true;}
                    if !self.panning {return None;}
                    if button == Key::MouseRight { return Some(MinimapAction::PanCamera(view.pan_to([x,y]))); }
                    self.pan(delta);
                }
            }
            UiInput::PointerDown | UiInput::PointerMiddleDown | UiInput::PointerRightDown
                if view.back.contains(self.pointer[0], self.pointer[1]) => {
                // The button is above the map, even for a non-activating click.
                if matches!(event, UiInput::PointerDown) { self.back_pressed = true; }
            }
            UiInput::PointerDown => self.begin_drag(Key::MouseLeft),
            UiInput::PointerMiddleDown => self.begin_drag(Key::MouseMiddle),
            UiInput::PointerRightDown => {
                self.begin_drag(Key::MouseRight);
                return Some(MinimapAction::PanCamera(view.pan_to(self.pointer)));
            }
            UiInput::PointerUp if self.back_pressed => {
                self.back_pressed = false;
                if view.back.contains(self.pointer[0], self.pointer[1]) {
                    self.hide();
                }
            }
            UiInput::PointerUp if self.dragging == Some(Key::MouseLeft) => self.cancel_pointer(),
            UiInput::PointerMiddleUp if self.dragging == Some(Key::MouseMiddle) => self.cancel_pointer(),
            UiInput::PointerRightUp if self.dragging == Some(Key::MouseRight) => self.cancel_pointer(),
            UiInput::Scroll { amount } => {
                // pan_x/y stay in unzoomed pixels, so the screen center stays fixed.
                self.zoom = (self.zoom - amount / 10.0 * self.zoom).clamp(0.25, 10.0);
            }
            _ => {},
        }
        None
    }
    pub fn draw_controls(&self, draw: &mut DrawList, view: &MinimapView, scale: f32, bundle: &Bundle, styles: &Styles, icon_size: f32) {
        draw.color=WHITE;
        draw.text(bundle.resolve("@minimap"),view.title,scale,0.0,align::TOP,FontKind::Outline);
        let b=view.back;
        let hover=b.contains(self.pointer[0],self.pointer[1]);
        styles.get("defaultt").drawable(if self.back_pressed && hover {"down"} else if hover {"over"} else {"up"}).unwrap().draw(draw,b,scale,1.0);
        crate::ui::icon_draw::centered(draw,icon_code("leftOpen").unwrap(),[b.x+12.0*scale+icon_size/2.0,b.y+b.height/2.0]);
        draw.text(bundle.resolve("@back"),[b.x+(b.width+icon_size)/2.0,b.y+b.height/2.0],scale,0.0,align::CENTER,FontKind::Default);
        draw.reset();
    }
}
