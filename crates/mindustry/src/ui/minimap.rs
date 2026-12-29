// Source: core/src/mindustry/ui/Minimap.java
use crate::{ui::{UiInput, element::Bounds}, arc::math::Vec2, world::TILE_SIZE};

#[derive(Default)]
pub struct Minimap {
    pointer: [f32;2], down: Option<[f32;2]>, valid_tap: bool, right_down: bool,
}
#[derive(Clone, Copy, Debug)]
pub enum MinimapAction { Toggle, PanCamera(Vec2), ZoomBy(f32), SetZoom(f32) }
impl Minimap {
    pub fn pointer_position(&mut self, point:[f32;2]) {self.pointer=point;}
    pub fn cancel_pointer(&mut self) {self.down=None;self.valid_tap=false;self.right_down=false;}
    pub fn bounds(screen: [f32;2], scale: f32) -> Bounds {
        Bounds::new(screen[0]-150.0*scale,screen[1]-150.0*scale,150.0*scale,150.0*scale)
    }
    pub fn image_bounds(screen: [f32;2], scale: f32) -> Bounds {
        let b=Self::bounds(screen,scale);
        Bounds::new(b.x+5.0*scale,b.y+5.0*scale,140.0*scale,140.0*scale)
    }
    pub fn has_mouse(&self,screen:[f32;2],scale:f32)->bool {
        let b=Self::bounds(screen,scale); b.contains(self.pointer[0],self.pointer[1]) || self.down.is_some()
    }
    pub fn input(&mut self,event:&UiInput,screen:[f32;2],scale:f32,world:[i32;2],uv:Option<[f32;4]>,mobile:bool)->(bool,Option<MinimapAction>) {
        if let UiInput::PointerMoved{x,y}=*event {self.pointer=[x,y];}
        let b=Self::bounds(screen,scale);
        let over=b.contains(self.pointer[0],self.pointer[1]);
        match *event {
            UiInput::PointerDown if over => {self.down=Some(self.pointer);self.valid_tap=true;}
            UiInput::PointerMoved{..} if self.down.is_some() => {
                let p=self.down.unwrap();
                if !over || (p[0]-self.pointer[0]).abs()>=11.0*scale || (p[1]-self.pointer[1]).abs()>=11.0*scale {self.valid_tap=false;}
                if mobile {let max=world[0].min(world[1]) as f32/32.0;return(true,Some(MinimapAction::SetZoom(1.0+(self.pointer[1]-b.y)/b.height*(max-1.0))));}
            }
            UiInput::PointerUp if self.down.is_some() => {
                self.down=None;
                return(true,(self.valid_tap&&over).then_some(MinimapAction::Toggle));
            }
            UiInput::PointerRightDown if Self::image_bounds(screen,scale).contains(self.pointer[0],self.pointer[1]) => {self.right_down=true;}
            UiInput::PointerRightUp => {
                let pressed=std::mem::take(&mut self.right_down);
                if !pressed||!over {return(false,None);}
                if let Some([u,v,u2,v2])=uv {
                    let i=Self::image_bounds(screen,scale);
                    if i.contains(self.pointer[0],self.pointer[1]) {
                        let sx=(self.pointer[0]-i.x-5.0*scale)/i.width;let sy=(self.pointer[1]-i.y-5.0*scale)/i.height;
                        return(true,Some(MinimapAction::PanCamera(Vec2::new((u+(u2-u)*sx)*world[0] as f32*TILE_SIZE,((1.0-v2)+(v2-v)*sy)*world[1] as f32*TILE_SIZE))));
                    }
                }
            }
            // SdlInput sends the negative wheel delta to Scene.scrolled.
            UiInput::Scroll{amount} if over => return(true,Some(MinimapAction::ZoomBy(-amount))),
            _ => {},
        }
        (matches!(event,UiInput::PointerMoved{..}|UiInput::PointerDown|UiInput::PointerUp|UiInput::PointerRightDown|UiInput::PointerRightUp|UiInput::Scroll{..})&&(over||self.down.is_some()),None)
    }
}
