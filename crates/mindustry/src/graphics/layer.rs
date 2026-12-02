// Source: core/src/mindustry/graphics/Layer.java
//! Original rendering layer order.
pub struct Layer;
impl Layer {
    pub const MIN: f32 = -11.0;
    pub const BACKGROUND: f32 = -10.0;
    pub const FLOOR: f32 = 0.0;
    pub const SCORCH: f32 = 10.0;
    pub const DEBRIS: f32 = 20.0;
    pub const BLOCK_UNDER: f32 = 29.5;
    pub const BLOCK: f32 = 30.0;
    pub const BLOCK_CRACKS: f32 = 30.0 + 0.1;
    pub const BLOCK_AFTER_CRACKS: f32 = 30.0 + 0.2;
    pub const BLOCK_ADDITIVE: f32 = 31.0;
    pub const BLOCK_PROP: f32 = 32.0;
    pub const BLOCK_OVER: f32 = 35.0;
    pub const BLOCK_BUILDING: f32 = 40.0;
    pub const TURRET: f32 = 50.0;
    pub const TURRET_HEAT: f32 = 50.1;
    pub const GROUND_UNIT: f32 = 60.0;
    pub const POWER: f32 = 70.0;
    pub const LEG_UNIT: f32 = 75.0;
    pub const DARKNESS: f32 = 80.0;
    pub const PLANS: f32 = 85.0;
    pub const FLYING_UNIT_LOW: f32 = 90.0;
    pub const BULLET: f32 = 100.0;
    pub const EFFECT: f32 = 110.0;
    pub const FLYING_UNIT: f32 = 115.0;
    pub const OVERLAY_UI: f32 = 120.0;
    pub const BUILD_BEAM: f32 = 122.0;
    pub const SHIELDS: f32 = 125.0;
    pub const WEATHER: f32 = 130.0;
    pub const LIGHT: f32 = 140.0;
    pub const PLAYER_NAME: f32 = 150.0;
    pub const FOG_OF_WAR: f32 = 155.0;
    pub const SPACE: f32 = 160.0;
    pub const END: f32 = 200.0;
    pub const END_PIXELED: f32 = 210.0;
    pub const MAX: f32 = 220.0;
}
