// Source: core/src/mindustry/graphics/Pixelator.java
// Source: core/src/mindustry/core/Renderer.java (getScale/setScale/landScale)
use super::Viewport;

/// The camera values captured by one drawPixelate/register pair. Framebuffer
/// ownership belongs to the native renderer; these are the original CPU steps.
pub struct Pixelator {
    pub view: Viewport,
    pub buffer_size: [u32; 2],
    pub target_scale: f32,
    pub previous_position: [f32; 2],
    pub previous_scale: f32,
}

impl Pixelator {
    pub fn draw_pixelate(
        mut view: Viewport,
        target_scale: f32,
        scale_bounds: [f32; 2],
        screen: [u32; 2],
        cutscene: bool,
        land_scale: f32,
    ) -> Self {
        let previous_position = [view.x, view.y];
        // Renderer.getScale is targetscale, not the interpolated camerascale.
        // setScale changes that target only; camera dimensions already came
        // from the display scale earlier in Renderer.update.
        let scale = (target_scale as i32 as f32)
            .min(scale_bounds[1])
            .max(scale_bounds[0]);
        view.width = view.width as i32 as f32;
        view.height = view.height as i32 as f32;
        view.x = view.x as i32 as f32 + if view.width as i32 % 2 == 0 { 0.0 } else { 0.5 };
        view.y = view.y as i32 as f32
            + if view.height as i32 % 2 == 0 {
                0.0
            } else {
                0.5
            };

        let mut width = view.width as i32;
        let mut height = view.height as i32;
        if cutscene {
            width = (view.width * land_scale / scale) as i32;
            height = (view.height * land_scale / scale) as i32;
        }
        // Mathf.clamp uses max(min(value, max), min), including small windows.
        width = width.min(screen[0] as i32).max(2);
        height = height.min(screen[1] as i32).max(2);
        Self {
            view,
            buffer_size: [width as u32, height as u32],
            target_scale: scale,
            previous_position,
            previous_scale: target_scale.min(scale_bounds[1]).max(scale_bounds[0]),
        }
    }
}
