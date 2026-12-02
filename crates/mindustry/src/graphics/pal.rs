// Source: core/src/mindustry/graphics/Pal.java
use crate::arc::graphics::Color;
pub struct Pal;
impl Pal {
    pub const WATER: Color = Color {
        r: 89.0 / 255.0,
        g: 106.0 / 255.0,
        b: 184.0 / 255.0,
        a: 1.0,
    };
    pub const DARK_OUTLINE: Color = Color {
        r: 45.0 / 255.0,
        g: 47.0 / 255.0,
        b: 57.0 / 255.0,
        a: 1.0,
    };
    pub const THORIUM_PINK: Color = Color {
        r: 249.0 / 255.0,
        g: 163.0 / 255.0,
        b: 199.0 / 255.0,
        a: 1.0,
    };
    pub const COAL_BLACK: Color = Color {
        r: 39.0 / 255.0,
        g: 39.0 / 255.0,
        b: 39.0 / 255.0,
        a: 1.0,
    };
    pub const ITEMS: Color = Color {
        r: 46.0 / 255.0,
        g: 167.0 / 255.0,
        b: 86.0 / 255.0,
        a: 1.0,
    };
    pub const COMMAND: Color = Color {
        r: 234.0 / 255.0,
        g: 182.0 / 255.0,
        b: 120.0 / 255.0,
        a: 1.0,
    };
    pub const SAP: Color = Color {
        r: 102.0 / 255.0,
        g: 92.0 / 255.0,
        b: 159.0 / 255.0,
        a: 1.0,
    };
    pub const SAP_BULLET: Color = Color {
        r: 191.0 / 255.0,
        g: 146.0 / 255.0,
        b: 249.0 / 255.0,
        a: 1.0,
    };
    pub const SAP_BULLET_BACK: Color = Color {
        r: 109.0 / 255.0,
        g: 86.0 / 255.0,
        b: 191.0 / 255.0,
        a: 1.0,
    };
    pub const SUPPRESS: Color = Color {
        r: Self::SAP.r * 1.6,
        g: Self::SAP.g * 1.6,
        b: Self::SAP.b * 1.6,
        a: 1.0,
    };
    pub const REGEN: Color = Color {
        r: 209.0 / 255.0,
        g: 239.0 / 255.0,
        b: 255.0 / 255.0,
        a: 1.0,
    };
    pub const REACTOR_PURPLE: Color = Color {
        r: 191.0 / 255.0,
        g: 146.0 / 255.0,
        b: 249.0 / 255.0,
        a: 1.0,
    };
    pub const REACTOR_PURPLE2: Color = Color {
        r: 138.0 / 255.0,
        g: 115.0 / 255.0,
        b: 198.0 / 255.0,
        a: 1.0,
    };
    pub const SPORE: Color = Color {
        r: 116.0 / 255.0,
        g: 87.0 / 255.0,
        b: 206.0 / 255.0,
        a: 1.0,
    };
    pub const SHIELD: Color = Color {
        r: 255.0 / 255.0,
        g: 211.0 / 255.0,
        b: 127.0 / 255.0,
        a: 0.7,
    };
    pub const BULLET_YELLOW: Color = Color {
        r: 255.0 / 255.0,
        g: 248.0 / 255.0,
        b: 232.0 / 255.0,
        a: 1.0,
    };
    pub const BULLET_YELLOW_BACK: Color = Color {
        r: 249.0 / 255.0,
        g: 194.0 / 255.0,
        b: 122.0 / 255.0,
        a: 1.0,
    };
    pub const DARK_METAL: Color = Color {
        r: 110.0 / 255.0,
        g: 112.0 / 255.0,
        b: 128.0 / 255.0,
        a: 1.0,
    };
    pub const DARKER_METAL: Color = Color {
        r: 86.0 / 255.0,
        g: 86.0 / 255.0,
        b: 102.0 / 255.0,
        a: 1.0,
    };
    pub const DARKEST_METAL: Color = Color {
        r: 56.0 / 255.0,
        g: 57.0 / 255.0,
        b: 63.0 / 255.0,
        a: 1.0,
    };
    pub const MISSILE_YELLOW: Color = Color {
        r: 255.0 / 255.0,
        g: 210.0 / 255.0,
        b: 174.0 / 255.0,
        a: 1.0,
    };
    pub const MISSILE_YELLOW_BACK: Color = Color {
        r: 229.0 / 255.0,
        g: 137.0 / 255.0,
        b: 86.0 / 255.0,
        a: 1.0,
    };
    pub const MELTDOWN_HIT: Color = Color {
        r: 255.0 / 255.0,
        g: 185.0 / 255.0,
        b: 139.0 / 255.0,
        a: 1.0,
    };
    pub const PLASTANIUM_BACK: Color = Color {
        r: 216.0 / 255.0,
        g: 217.0 / 255.0,
        b: 127.0 / 255.0,
        a: 1.0,
    };
    pub const PLASTANIUM_FRONT: Color = Color {
        r: 255.0 / 255.0,
        g: 250.0 / 255.0,
        b: 198.0 / 255.0,
        a: 1.0,
    };
    pub const LIGHT_FLAME: Color = Color {
        r: 255.0 / 255.0,
        g: 221.0 / 255.0,
        b: 85.0 / 255.0,
        a: 1.0,
    };
    pub const DARK_FLAME: Color = Color {
        r: 219.0 / 255.0,
        g: 64.0 / 255.0,
        b: 28.0 / 255.0,
        a: 1.0,
    };
    pub const LIGHT_PYRA_FLAME: Color = Color {
        r: 255.0 / 255.0,
        g: 184.0 / 255.0,
        b: 85.0 / 255.0,
        a: 1.0,
    };
    pub const DARK_PYRA_FLAME: Color = Color {
        r: 219.0 / 255.0,
        g: 102.0 / 255.0,
        b: 28.0 / 255.0,
        a: 1.0,
    };
    pub const TURRET_HEAT: Color = Color {
        r: 171.0 / 255.0,
        g: 52.0 / 255.0,
        b: 0.0 / 255.0,
        a: 1.0,
    };
    pub const LIGHT_ORANGE: Color = Color {
        r: 246.0 / 255.0,
        g: 128.0 / 255.0,
        b: 33.0 / 255.0,
        a: 1.0,
    };
    pub const LIGHTISH_ORANGE: Color = Color {
        r: 248.0 / 255.0,
        g: 173.0 / 255.0,
        b: 66.0 / 255.0,
        a: 1.0,
    };
    pub const LIGHTER_ORANGE: Color = Color {
        r: 246.0 / 255.0,
        g: 224.0 / 255.0,
        b: 150.0 / 255.0,
        a: 1.0,
    };
    pub const LIGHTISH_GRAY: Color = Color {
        r: 162.0 / 255.0,
        g: 162.0 / 255.0,
        b: 162.0 / 255.0,
        a: 1.0,
    };
    pub const DARKISH_GRAY: Color = Color {
        r: 0.3,
        g: 0.3,
        b: 0.3,
        a: 1.0,
    };
    pub const DARKER_GRAY: Color = Color {
        r: 0.2,
        g: 0.2,
        b: 0.2,
        a: 1.0,
    };
    pub const DARKEST_GRAY: Color = Color {
        r: 0.1,
        g: 0.1,
        b: 0.1,
        a: 1.0,
    };
    pub const DARKESTEST_GRAY: Color = Color {
        r: 0.05,
        g: 0.05,
        b: 0.05,
        a: 1.0,
    };
    pub const SHADOW: Color = Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.22,
    };
    pub const AMMO: Color = Color {
        r: 255.0 / 255.0,
        g: 137.0 / 255.0,
        b: 71.0 / 255.0,
        a: 1.0,
    };
    pub const RUBBLE: Color = Color {
        r: 28.0 / 255.0,
        g: 24.0 / 255.0,
        b: 23.0 / 255.0,
        a: 1.0,
    };
    pub const BOOST_TO: Color = Color {
        r: 255.0 / 255.0,
        g: 173.0 / 255.0,
        b: 77.0 / 255.0,
        a: 1.0,
    };
    pub const BOOST_FROM: Color = Color {
        r: 255.0 / 255.0,
        g: 127.0 / 255.0,
        b: 87.0 / 255.0,
        a: 1.0,
    };
    pub const LANCER_LASER: Color = Color {
        r: 169.0 / 255.0,
        g: 216.0 / 255.0,
        b: 255.0 / 255.0,
        a: 1.0,
    };
    pub const STONE_GRAY: Color = Color {
        r: 143.0 / 255.0,
        g: 143.0 / 255.0,
        b: 143.0 / 255.0,
        a: 1.0,
    };
    pub const ENGINE: Color = Color {
        r: 255.0 / 255.0,
        g: 187.0 / 255.0,
        b: 100.0 / 255.0,
        a: 1.0,
    };
    pub const YELLOW_BOLT_FRONT: Color = Color {
        r: 255.0 / 255.0,
        g: 210.0 / 255.0,
        b: 126.0 / 255.0,
        a: 1.0,
    };
    pub const HEALTH: Color = Color {
        r: 255.0 / 255.0,
        g: 52.0 / 255.0,
        b: 28.0 / 255.0,
        a: 1.0,
    };
    pub const HEAL: Color = Color {
        r: 152.0 / 255.0,
        g: 255.0 / 255.0,
        b: 169.0 / 255.0,
        a: 1.0,
    };
    pub const BAR: Color = Color {
        r: 0.4392157,
        g: 0.5019608,
        b: 0.5647059,
        a: 1.0,
    };
    pub const ACCENT: Color = Color {
        r: 255.0 / 255.0,
        g: 211.0 / 255.0,
        b: 127.0 / 255.0,
        a: 1.0,
    };
    pub const STAT: Color = Color {
        r: 255.0 / 255.0,
        g: 211.0 / 255.0,
        b: 127.0 / 255.0,
        a: 1.0,
    };
    pub const NEGATIVE_STAT: Color = Color {
        r: 229.0 / 255.0,
        g: 84.0 / 255.0,
        b: 84.0 / 255.0,
        a: 1.0,
    };
    pub const GRAY: Color = Color {
        r: 69.0 / 255.0,
        g: 69.0 / 255.0,
        b: 69.0 / 255.0,
        a: 1.0,
    };
    pub const METAL_GRAY_DARK: Color = Color {
        r: 110.0 / 255.0,
        g: 112.0 / 255.0,
        b: 128.0 / 255.0,
        a: 1.0,
    };
    pub const ACCENT_BACK: Color = Color {
        r: 212.0 / 255.0,
        g: 129.0 / 255.0,
        b: 107.0 / 255.0,
        a: 1.0,
    };
    pub const PLACE: Color = Color {
        r: 99.0 / 255.0,
        g: 53.0 / 255.0,
        b: 248.0 / 255.0,
        a: 1.0,
    };
    pub const REMOVE: Color = Color {
        r: 229.0 / 255.0,
        g: 84.0 / 255.0,
        b: 84.0 / 255.0,
        a: 1.0,
    };
    pub const NOPLACE: Color = Color {
        r: 255.0 / 255.0,
        g: 166.0 / 255.0,
        b: 151.0 / 255.0,
        a: 1.0,
    };
    pub const REMOVE_BACK: Color = Color {
        r: 167.0 / 255.0,
        g: 62.0 / 255.0,
        b: 62.0 / 255.0,
        a: 1.0,
    };
    pub const PLACE_ROTATE: Color = Self::ACCENT;
    pub const BREAK_INVALID: Color = Color {
        r: 212.0 / 255.0,
        g: 75.0 / 255.0,
        b: 61.0 / 255.0,
        a: 1.0,
    };
    pub const RANGE: Color = Color {
        r: 244.0 / 255.0,
        g: 186.0 / 255.0,
        b: 110.0 / 255.0,
        a: 1.0,
    };
    pub const POWER: Color = Color {
        r: 251.0 / 255.0,
        g: 173.0 / 255.0,
        b: 103.0 / 255.0,
        a: 1.0,
    };
    pub const POWER_BAR: Color = Color {
        r: 236.0 / 255.0,
        g: 123.0 / 255.0,
        b: 76.0 / 255.0,
        a: 1.0,
    };
    pub const POWER_LIGHT: Color = Color {
        r: 251.0 / 255.0,
        g: 211.0 / 255.0,
        b: 103.0 / 255.0,
        a: 1.0,
    };
    pub const PLACING: Color = Self::ACCENT;
    pub const UNIT_FRONT: Color = Color {
        r: 255.0 / 255.0,
        g: 166.0 / 255.0,
        b: 101.0 / 255.0,
        a: 1.0,
    };
    pub const UNIT_BACK: Color = Color {
        r: 208.0 / 255.0,
        g: 107.0 / 255.0,
        b: 83.0 / 255.0,
        a: 1.0,
    };
    pub const LIGHT_TRAIL: Color = Color {
        r: 255.0 / 255.0,
        g: 226.0 / 255.0,
        b: 169.0 / 255.0,
        a: 1.0,
    };
    pub const SURGE: Color = Color {
        r: 243.0 / 255.0,
        g: 233.0 / 255.0,
        b: 121.0 / 255.0,
        a: 1.0,
    };
    pub const PLASTANIUM: Color = Color {
        r: 161.0 / 255.0,
        g: 180.0 / 255.0,
        b: 110.0 / 255.0,
        a: 1.0,
    };
    pub const RED_SPARK: Color = Color {
        r: 251.0 / 255.0,
        g: 185.0 / 255.0,
        b: 127.0 / 255.0,
        a: 1.0,
    };
    pub const ORANGE_SPARK: Color = Color {
        r: 210.0 / 255.0,
        g: 178.0 / 255.0,
        b: 156.0 / 255.0,
        a: 1.0,
    };
    pub const RED_DUST: Color = Color {
        r: 255.0 / 255.0,
        g: 164.0 / 255.0,
        b: 128.0 / 255.0,
        a: 1.0,
    };
    pub const REDDER_DUST: Color = Color {
        r: 255.0 / 255.0,
        g: 123.0 / 255.0,
        b: 105.0 / 255.0,
        a: 1.0,
    };
    pub const PLASTIC_SMOKE: Color = Color {
        r: 241.0 / 255.0,
        g: 228.0 / 255.0,
        b: 121.0 / 255.0,
        a: 1.0,
    };
    pub const ADMIN_CHAT: Color = Color {
        r: 255.0 / 255.0,
        g: 64.0 / 255.0,
        b: 0.0 / 255.0,
        a: 1.0,
    };
    pub const NEOPLASM_OUTLINE: Color = Color {
        r: 46.0 / 255.0,
        g: 25.0 / 255.0,
        b: 29.0 / 255.0,
        a: 1.0,
    };
    pub const NEOPLASM1: Color = Color {
        r: 249.0 / 255.0,
        g: 143.0 / 255.0,
        b: 74.0 / 255.0,
        a: 1.0,
    };
    pub const NEOPLASM_MID: Color = Color {
        r: 224.0 / 255.0,
        g: 84.0 / 255.0,
        b: 56.0 / 255.0,
        a: 1.0,
    };
    pub const NEOPLASM2: Color = Color {
        r: 158.0 / 255.0,
        g: 23.0 / 255.0,
        b: 44.0 / 255.0,
        a: 1.0,
    };
    pub const NEOPLASM_ACID: Color = Color {
        r: 142.0 / 255.0,
        g: 173.0 / 255.0,
        b: 68.0 / 255.0,
        a: 1.0,
    };
    pub const NEOPLASM_ACID_GLOW: Color = Color {
        r: 104.0 / 255.0,
        g: 228.0 / 255.0,
        b: 62.0 / 255.0,
        a: 1.0,
    };
    pub const LOGIC_BLOCKS: Color = Color {
        r: 212.0 / 255.0,
        g: 129.0 / 255.0,
        b: 107.0 / 255.0,
        a: 1.0,
    };
    pub const LOGIC_CONTROL: Color = Color {
        r: 107.0 / 255.0,
        g: 178.0 / 255.0,
        b: 178.0 / 255.0,
        a: 1.0,
    };
    pub const LOGIC_OPERATIONS: Color = Color {
        r: 135.0 / 255.0,
        g: 123.0 / 255.0,
        b: 173.0 / 255.0,
        a: 1.0,
    };
    pub const LOGIC_IO: Color = Color {
        r: 160.0 / 255.0,
        g: 138.0 / 255.0,
        b: 138.0 / 255.0,
        a: 1.0,
    };
    pub const LOGIC_UNITS: Color = Color {
        r: 199.0 / 255.0,
        g: 181.0 / 255.0,
        b: 157.0 / 255.0,
        a: 1.0,
    };
    pub const LOGIC_WORLD: Color = Color {
        r: 107.0 / 255.0,
        g: 132.0 / 255.0,
        b: 212.0 / 255.0,
        a: 1.0,
    };
    pub const BERYL_SHOT: Color = Color {
        r: 177.0 / 255.0,
        g: 221.0 / 255.0,
        b: 126.0 / 255.0,
        a: 1.0,
    };
    pub const TUNGSTEN_SHOT: Color = Color {
        r: 118.0 / 255.0,
        g: 138.0 / 255.0,
        b: 154.0 / 255.0,
        a: 1.0,
    };
    pub const PLASTIC_BURN: Color = Color {
        r: 233.0 / 255.0,
        g: 234.0 / 255.0,
        b: 211.0 / 255.0,
        a: 1.0,
    };
    pub const MUDDY: Color = Color {
        r: 67.0 / 255.0,
        g: 39.0 / 255.0,
        b: 34.0 / 255.0,
        a: 1.0,
    };
    pub const RED_LIGHT: Color = Color {
        r: 254.0 / 255.0,
        g: 179.0 / 255.0,
        b: 128.0 / 255.0,
        a: 1.0,
    };
    pub const SLAG_ORANGE: Color = Color {
        r: 255.0 / 255.0,
        g: 161.0 / 255.0,
        b: 102.0 / 255.0,
        a: 1.0,
    };
    pub const TECH_BLUE: Color = Color {
        r: 140.0 / 255.0,
        g: 169.0 / 255.0,
        b: 232.0 / 255.0,
        a: 1.0,
    };
    pub const VENT: Color = Color {
        r: 107.0 / 255.0,
        g: 78.0 / 255.0,
        b: 78.0 / 255.0,
        a: 1.0,
    };
    pub const VENT2: Color = Color {
        r: 59.0 / 255.0,
        g: 42.0 / 255.0,
        b: 42.0 / 255.0,
        a: 1.0,
    };
    pub const COPPER_AMMO_FRONT: Color = Color {
        r: 234.0 / 255.0,
        g: 193.0 / 255.0,
        b: 168.0 / 255.0,
        a: 1.0,
    };
    pub const COPPER_AMMO_BACK: Color = Color {
        r: 211.0 / 255.0,
        g: 145.0 / 255.0,
        b: 105.0 / 255.0,
        a: 1.0,
    };
    pub const GRAPHITE_AMMO_BACK: Color = Color {
        r: 125.0 / 255.0,
        g: 137.0 / 255.0,
        b: 216.0 / 255.0,
        a: 1.0,
    };
    pub const GRAPHITE_AMMO_FRONT: Color = Color {
        r: 218.0 / 255.0,
        g: 225.0 / 255.0,
        b: 238.0 / 255.0,
        a: 1.0,
    };
    pub const SILICON_AMMO_BACK: Color = Color {
        r: 112.0 / 255.0,
        g: 117.0 / 255.0,
        b: 148.0 / 255.0,
        a: 1.0,
    };
    pub const SILICON_AMMO_FRONT: Color = Color {
        r: 153.0 / 255.0,
        g: 155.0 / 255.0,
        b: 160.0 / 255.0,
        a: 1.0,
    };
    pub const GLASS_AMMO_BACK: Color = Color {
        r: 185.0 / 255.0,
        g: 201.0 / 255.0,
        b: 223.0 / 255.0,
        a: 1.0,
    };
    pub const GLASS_AMMO_FRONT: Color = Color {
        r: 255.0 / 255.0,
        g: 255.0 / 255.0,
        b: 255.0 / 255.0,
        a: 1.0,
    };
    pub const SCRAP_AMMO_FRONT: Color = Color {
        r: 245.0 / 255.0,
        g: 224.0 / 255.0,
        b: 204.0 / 255.0,
        a: 1.0,
    };
    pub const SCRAP_AMMO_BACK: Color = Color {
        r: 216.0 / 255.0,
        g: 136.0 / 255.0,
        b: 126.0 / 255.0,
        a: 1.0,
    };
    pub const SURGE_AMMO_FRONT: Color = Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
    };
    pub const SURGE_AMMO_BACK: Color = Self::SURGE;
    pub const BLAST_AMMO_BACK: Color = Color {
        r: 233.0 / 255.0,
        g: 102.0 / 255.0,
        b: 91.0 / 255.0,
        a: 1.0,
    };
    pub const BLAST_AMMO_FRONT: Color = Color {
        r: 238.0 / 255.0,
        g: 171.0 / 255.0,
        b: 137.0 / 255.0,
        a: 1.0,
    };
    pub const THORIUM_AMMO_BACK: Color = Color {
        r: 245.0 / 255.0,
        g: 149.0 / 255.0,
        b: 190.0 / 255.0,
        a: 1.0,
    };
    pub const THORIUM_AMMO_FRONT: Color = Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
    };
}
