// Source: core/src/mindustry/graphics/g3d/PlanetParams.java
use crate::{ContentId, arc::math::Vec3};

/// Persistent planet view and non-persistent viewport state. Interface geometry
/// is submitted through PlanetScene, separately from the serialized view.
#[derive(Clone, Debug)]
pub struct PlanetParams {
    pub cam_pos: Vec3,
    pub other_cam_pos: Option<Vec3>,
    pub other_cam_alpha: f32,
    pub cam_up: Vec3,
    pub cam_dir: Vec3,
    pub planet: ContentId,
    pub zoom: f32,
    pub ui_alpha: f32,
    pub draw_ui: bool,
    pub draw_skybox: bool,
    pub view_w: i32,
    pub view_h: i32,
    pub always_draw_atmosphere: bool,
}

impl Default for PlanetParams {
    fn default() -> Self {
        Self {
            cam_pos: Vec3 {
                x: 0.0,
                y: 0.0,
                z: 4.0,
            },
            other_cam_pos: None,
            other_cam_alpha: 0.0,
            cam_up: Vec3 {
                x: 0.0,
                y: 1.0,
                z: 0.0,
            },
            cam_dir: Vec3 {
                x: 0.0,
                y: 0.0,
                z: -1.0,
            },
            planet: crate::content::Planets::SERPULO,
            zoom: 1.0,
            ui_alpha: 1.0,
            draw_ui: false,
            draw_skybox: true,
            view_w: -1,
            view_h: -1,
            always_draw_atmosphere: false,
        }
    }
}
