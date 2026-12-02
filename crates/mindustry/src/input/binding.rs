// Source: core/src/mindustry/input/Binding.java
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Key {
    A,
    AltLeft,
    B,
    Back,
    C,
    Comma,
    ControlLeft,
    D,
    Down,
    E,
    Enter,
    Escape,
    F,
    F1,
    F11,
    F12,
    F5,
    F6,
    F8,
    G,
    H,
    J,
    Left,
    LeftBracket,
    M,
    MouseBack,
    MouseForward,
    MouseLeft,
    MouseMiddle,
    MouseRight,
    N,
    Num0,
    Num1,
    Num2,
    Num3,
    Num4,
    Num5,
    Num6,
    Num7,
    Num8,
    Num9,
    P,
    Period,
    Q,
    R,
    Right,
    RightBracket,
    S,
    Scroll,
    ShiftLeft,
    Space,
    T,
    Tab,
    Unset,
    Up,
    V,
    W,
    X,
    Z,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BindingValue {
    Key(Key),
    Axis(Key, Key),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Binding {
    MoveX,
    MoveY,
    MouseMove,
    Pan,
    Boost,
    Respawn,
    Control,
    Select,
    Deselect,
    BreakBlock,
    PickupCargo,
    DropCargo,
    ClearBuilding,
    PauseBuilding,
    Rotate,
    RotatePlaced,
    DiagonalPlacement,
    Pick,
    Ping,
    RebuildSelect,
    SchematicSelect,
    SchematicFlipX,
    SchematicFlipY,
    SchematicMenu,
    CommandMode,
    CommandQueue,
    CreateControlGroup,
    SelectAllUnits,
    SelectAllUnitFactories,
    SelectAllUnitTransport,
    SelectAcrossScreen,
    CancelOrders,
    UnitStanceHoldFire,
    UnitStancePursueTarget,
    UnitStancePatrol,
    UnitStanceRam,
    UnitStanceBoost,
    UnitStanceHoldPosition,
    UnitCommandMove,
    UnitCommandRepair,
    UnitCommandRebuild,
    UnitCommandAssist,
    UnitCommandMine,
    UnitCommandEnterPayload,
    UnitCommandLoadUnits,
    UnitCommandLoadBlocks,
    UnitCommandUnloadPayload,
    UnitCommandLoopPayload,
    CategoryPrev,
    CategoryNext,
    BlockSelectLeft,
    BlockSelectRight,
    BlockSelectUp,
    BlockSelectDown,
    BlockSelect01,
    BlockSelect02,
    BlockSelect03,
    BlockSelect04,
    BlockSelect05,
    BlockSelect06,
    BlockSelect07,
    BlockSelect08,
    BlockSelect09,
    BlockSelect10,
    Zoom,
    DetachCamera,
    TeleportCursor,
    Menu,
    Fullscreen,
    Pause,
    SkipWave,
    Minimap,
    Research,
    PlanetMap,
    BlockInfo,
    ToggleMenus,
    Screenshot,
    TogglePowerLines,
    ToggleBlockStatus,
    PlayerList,
    Chat,
    ChatHistoryPrev,
    ChatHistoryNext,
    ChatScroll,
    ChatMode,
    Console,
    DebugHitboxes,
    PerformanceMetrics,
}
impl Binding {
    pub const ALL: [Self; 88] = [
        Self::MoveX,
        Self::MoveY,
        Self::MouseMove,
        Self::Pan,
        Self::Boost,
        Self::Respawn,
        Self::Control,
        Self::Select,
        Self::Deselect,
        Self::BreakBlock,
        Self::PickupCargo,
        Self::DropCargo,
        Self::ClearBuilding,
        Self::PauseBuilding,
        Self::Rotate,
        Self::RotatePlaced,
        Self::DiagonalPlacement,
        Self::Pick,
        Self::Ping,
        Self::RebuildSelect,
        Self::SchematicSelect,
        Self::SchematicFlipX,
        Self::SchematicFlipY,
        Self::SchematicMenu,
        Self::CommandMode,
        Self::CommandQueue,
        Self::CreateControlGroup,
        Self::SelectAllUnits,
        Self::SelectAllUnitFactories,
        Self::SelectAllUnitTransport,
        Self::SelectAcrossScreen,
        Self::CancelOrders,
        Self::UnitStanceHoldFire,
        Self::UnitStancePursueTarget,
        Self::UnitStancePatrol,
        Self::UnitStanceRam,
        Self::UnitStanceBoost,
        Self::UnitStanceHoldPosition,
        Self::UnitCommandMove,
        Self::UnitCommandRepair,
        Self::UnitCommandRebuild,
        Self::UnitCommandAssist,
        Self::UnitCommandMine,
        Self::UnitCommandEnterPayload,
        Self::UnitCommandLoadUnits,
        Self::UnitCommandLoadBlocks,
        Self::UnitCommandUnloadPayload,
        Self::UnitCommandLoopPayload,
        Self::CategoryPrev,
        Self::CategoryNext,
        Self::BlockSelectLeft,
        Self::BlockSelectRight,
        Self::BlockSelectUp,
        Self::BlockSelectDown,
        Self::BlockSelect01,
        Self::BlockSelect02,
        Self::BlockSelect03,
        Self::BlockSelect04,
        Self::BlockSelect05,
        Self::BlockSelect06,
        Self::BlockSelect07,
        Self::BlockSelect08,
        Self::BlockSelect09,
        Self::BlockSelect10,
        Self::Zoom,
        Self::DetachCamera,
        Self::TeleportCursor,
        Self::Menu,
        Self::Fullscreen,
        Self::Pause,
        Self::SkipWave,
        Self::Minimap,
        Self::Research,
        Self::PlanetMap,
        Self::BlockInfo,
        Self::ToggleMenus,
        Self::Screenshot,
        Self::TogglePowerLines,
        Self::ToggleBlockStatus,
        Self::PlayerList,
        Self::Chat,
        Self::ChatHistoryPrev,
        Self::ChatHistoryNext,
        Self::ChatScroll,
        Self::ChatMode,
        Self::Console,
        Self::DebugHitboxes,
        Self::PerformanceMetrics,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::MoveX => "move_x",
            Self::MoveY => "move_y",
            Self::MouseMove => "mouse_move",
            Self::Pan => "pan",
            Self::Boost => "boost",
            Self::Respawn => "respawn",
            Self::Control => "control",
            Self::Select => "select",
            Self::Deselect => "deselect",
            Self::BreakBlock => "break_block",
            Self::PickupCargo => "pickupCargo",
            Self::DropCargo => "dropCargo",
            Self::ClearBuilding => "clear_building",
            Self::PauseBuilding => "pause_building",
            Self::Rotate => "rotate",
            Self::RotatePlaced => "rotateplaced",
            Self::DiagonalPlacement => "diagonal_placement",
            Self::Pick => "pick",
            Self::Ping => "ping",
            Self::RebuildSelect => "rebuild_select",
            Self::SchematicSelect => "schematic_select",
            Self::SchematicFlipX => "schematic_flip_x",
            Self::SchematicFlipY => "schematic_flip_y",
            Self::SchematicMenu => "schematic_menu",
            Self::CommandMode => "command_mode",
            Self::CommandQueue => "command_queue",
            Self::CreateControlGroup => "create_control_group",
            Self::SelectAllUnits => "select_all_units",
            Self::SelectAllUnitFactories => "select_all_unit_factories",
            Self::SelectAllUnitTransport => "select_all_unit_transport",
            Self::SelectAcrossScreen => "select_across_screen",
            Self::CancelOrders => "cancel_orders",
            Self::UnitStanceHoldFire => "unit_stance_hold_fire",
            Self::UnitStancePursueTarget => "unit_stance_pursue_target",
            Self::UnitStancePatrol => "unit_stance_patrol",
            Self::UnitStanceRam => "unit_stance_ram",
            Self::UnitStanceBoost => "unit_stance_boost",
            Self::UnitStanceHoldPosition => "unit_stance_hold_position",
            Self::UnitCommandMove => "unit_command_move",
            Self::UnitCommandRepair => "unit_command_repair",
            Self::UnitCommandRebuild => "unit_command_rebuild",
            Self::UnitCommandAssist => "unit_command_assist",
            Self::UnitCommandMine => "unit_command_mine",
            Self::UnitCommandEnterPayload => "unit_command_enter_payload",
            Self::UnitCommandLoadUnits => "unit_command_load_units",
            Self::UnitCommandLoadBlocks => "unit_command_load_blocks",
            Self::UnitCommandUnloadPayload => "unit_command_unload_payload",
            Self::UnitCommandLoopPayload => "unit_command_loop_payload",
            Self::CategoryPrev => "category_prev",
            Self::CategoryNext => "category_next",
            Self::BlockSelectLeft => "block_select_left",
            Self::BlockSelectRight => "block_select_right",
            Self::BlockSelectUp => "block_select_up",
            Self::BlockSelectDown => "block_select_down",
            Self::BlockSelect01 => "block_select_01",
            Self::BlockSelect02 => "block_select_02",
            Self::BlockSelect03 => "block_select_03",
            Self::BlockSelect04 => "block_select_04",
            Self::BlockSelect05 => "block_select_05",
            Self::BlockSelect06 => "block_select_06",
            Self::BlockSelect07 => "block_select_07",
            Self::BlockSelect08 => "block_select_08",
            Self::BlockSelect09 => "block_select_09",
            Self::BlockSelect10 => "block_select_10",
            Self::Zoom => "zoom",
            Self::DetachCamera => "detach_camera",
            Self::TeleportCursor => "teleport_cursor",
            Self::Menu => "menu",
            Self::Fullscreen => "fullscreen",
            Self::Pause => "pause",
            Self::SkipWave => "skip_wave",
            Self::Minimap => "minimap",
            Self::Research => "research",
            Self::PlanetMap => "planet_map",
            Self::BlockInfo => "block_info",
            Self::ToggleMenus => "toggle_menus",
            Self::Screenshot => "screenshot",
            Self::TogglePowerLines => "toggle_power_lines",
            Self::ToggleBlockStatus => "toggle_block_status",
            Self::PlayerList => "player_list",
            Self::Chat => "chat",
            Self::ChatHistoryPrev => "chat_history_prev",
            Self::ChatHistoryNext => "chat_history_next",
            Self::ChatScroll => "chat_scroll",
            Self::ChatMode => "chat_mode",
            Self::Console => "console",
            Self::DebugHitboxes => "debug_hitboxes",
            Self::PerformanceMetrics => "performance_metrics",
        }
    }
    pub fn category(self) -> Option<&'static str> {
        match self {
            Self::MoveX => Some("general"),
            Self::CommandMode => Some("command"),
            Self::CategoryPrev => Some("blocks"),
            Self::Zoom => Some("view"),
            Self::PlayerList => Some("multiplayer"),
            _ => None,
        }
    }
    pub fn default_value(self, android: bool) -> BindingValue {
        match self {
            Self::MoveX => BindingValue::Axis(Key::A, Key::D),
            Self::MoveY => BindingValue::Axis(Key::S, Key::W),
            Self::MouseMove => BindingValue::Key(Key::MouseBack),
            Self::Pan => BindingValue::Key(Key::MouseForward),
            Self::Boost => BindingValue::Key(Key::ShiftLeft),
            Self::Respawn => BindingValue::Key(Key::V),
            Self::Control => BindingValue::Key(Key::ControlLeft),
            Self::Select => BindingValue::Key(Key::MouseLeft),
            Self::Deselect => BindingValue::Key(Key::MouseRight),
            Self::BreakBlock => BindingValue::Key(Key::MouseRight),
            Self::PickupCargo => BindingValue::Key(Key::LeftBracket),
            Self::DropCargo => BindingValue::Key(Key::RightBracket),
            Self::ClearBuilding => BindingValue::Key(Key::Q),
            Self::PauseBuilding => BindingValue::Key(Key::E),
            Self::Rotate => BindingValue::Key(Key::Scroll),
            Self::RotatePlaced => BindingValue::Key(Key::R),
            Self::DiagonalPlacement => BindingValue::Key(Key::ControlLeft),
            Self::Pick => BindingValue::Key(Key::MouseMiddle),
            Self::Ping => BindingValue::Key(Key::P),
            Self::RebuildSelect => BindingValue::Key(Key::B),
            Self::SchematicSelect => BindingValue::Key(Key::F),
            Self::SchematicFlipX => BindingValue::Key(Key::Z),
            Self::SchematicFlipY => BindingValue::Key(Key::X),
            Self::SchematicMenu => BindingValue::Key(Key::T),
            Self::CommandMode => BindingValue::Key(Key::ShiftLeft),
            Self::CommandQueue => BindingValue::Key(Key::MouseMiddle),
            Self::CreateControlGroup => BindingValue::Key(Key::ControlLeft),
            Self::SelectAllUnits => BindingValue::Key(Key::G),
            Self::SelectAllUnitFactories => BindingValue::Key(Key::H),
            Self::SelectAllUnitTransport => BindingValue::Key(Key::Unset),
            Self::SelectAcrossScreen => BindingValue::Key(Key::AltLeft),
            Self::CancelOrders => BindingValue::Key(Key::Unset),
            Self::UnitStanceHoldFire => BindingValue::Key(Key::Unset),
            Self::UnitStancePursueTarget => BindingValue::Key(Key::Unset),
            Self::UnitStancePatrol => BindingValue::Key(Key::Unset),
            Self::UnitStanceRam => BindingValue::Key(Key::Unset),
            Self::UnitStanceBoost => BindingValue::Key(Key::Unset),
            Self::UnitStanceHoldPosition => BindingValue::Key(Key::Unset),
            Self::UnitCommandMove => BindingValue::Key(Key::Unset),
            Self::UnitCommandRepair => BindingValue::Key(Key::Unset),
            Self::UnitCommandRebuild => BindingValue::Key(Key::Unset),
            Self::UnitCommandAssist => BindingValue::Key(Key::Unset),
            Self::UnitCommandMine => BindingValue::Key(Key::Unset),
            Self::UnitCommandEnterPayload => BindingValue::Key(Key::Unset),
            Self::UnitCommandLoadUnits => BindingValue::Key(Key::Unset),
            Self::UnitCommandLoadBlocks => BindingValue::Key(Key::Unset),
            Self::UnitCommandUnloadPayload => BindingValue::Key(Key::Unset),
            Self::UnitCommandLoopPayload => BindingValue::Key(Key::Unset),
            Self::CategoryPrev => BindingValue::Key(Key::Comma),
            Self::CategoryNext => BindingValue::Key(Key::Period),
            Self::BlockSelectLeft => BindingValue::Key(Key::Left),
            Self::BlockSelectRight => BindingValue::Key(Key::Right),
            Self::BlockSelectUp => BindingValue::Key(Key::Up),
            Self::BlockSelectDown => BindingValue::Key(Key::Down),
            Self::BlockSelect01 => BindingValue::Key(Key::Num1),
            Self::BlockSelect02 => BindingValue::Key(Key::Num2),
            Self::BlockSelect03 => BindingValue::Key(Key::Num3),
            Self::BlockSelect04 => BindingValue::Key(Key::Num4),
            Self::BlockSelect05 => BindingValue::Key(Key::Num5),
            Self::BlockSelect06 => BindingValue::Key(Key::Num6),
            Self::BlockSelect07 => BindingValue::Key(Key::Num7),
            Self::BlockSelect08 => BindingValue::Key(Key::Num8),
            Self::BlockSelect09 => BindingValue::Key(Key::Num9),
            Self::BlockSelect10 => BindingValue::Key(Key::Num0),
            Self::Zoom => BindingValue::Key(Key::Scroll),
            Self::DetachCamera => BindingValue::Key(Key::Unset),
            Self::TeleportCursor => BindingValue::Key(Key::Unset),
            Self::Menu => BindingValue::Key(if android { Key::Back } else { Key::Escape }),
            Self::Fullscreen => BindingValue::Key(Key::F11),
            Self::Pause => BindingValue::Key(Key::Space),
            Self::SkipWave => BindingValue::Key(Key::Unset),
            Self::Minimap => BindingValue::Key(Key::M),
            Self::Research => BindingValue::Key(Key::J),
            Self::PlanetMap => BindingValue::Key(Key::N),
            Self::BlockInfo => BindingValue::Key(Key::F1),
            Self::ToggleMenus => BindingValue::Key(Key::C),
            Self::Screenshot => BindingValue::Key(Key::F12),
            Self::TogglePowerLines => BindingValue::Key(Key::F5),
            Self::ToggleBlockStatus => BindingValue::Key(Key::F6),
            Self::PlayerList => BindingValue::Key(Key::Tab),
            Self::Chat => BindingValue::Key(Key::Enter),
            Self::ChatHistoryPrev => BindingValue::Key(Key::Up),
            Self::ChatHistoryNext => BindingValue::Key(Key::Down),
            Self::ChatScroll => BindingValue::Key(Key::Scroll),
            Self::ChatMode => BindingValue::Key(Key::Tab),
            Self::Console => BindingValue::Key(Key::F8),
            Self::DebugHitboxes => BindingValue::Key(Key::Unset),
            Self::PerformanceMetrics => BindingValue::Key(Key::Unset),
        }
    }
}

pub struct KeyBindings {
    values: HashMap<Binding, BindingValue>,
    android: bool,
}
impl KeyBindings {
    pub fn new(android: bool) -> Self {
        Self {
            values: Binding::ALL
                .into_iter()
                .map(|binding| (binding, binding.default_value(android)))
                .collect(),
            android,
        }
    }
    pub fn get(&self, binding: Binding) -> BindingValue {
        self.values[&binding]
    }
    pub fn set(&mut self, binding: Binding, value: BindingValue) {
        self.values.insert(binding, value);
    }
    pub fn reset(&mut self, binding: Binding) {
        self.set(binding, binding.default_value(self.android));
    }
    pub fn reset_all(&mut self) {
        for binding in Binding::ALL {
            self.reset(binding);
        }
    }
    pub fn is_default(&self, binding: Binding) -> bool {
        self.get(binding) == binding.default_value(self.android)
    }
}
impl Default for KeyBindings {
    fn default() -> Self {
        Self::new(false)
    }
}

#[derive(Default)]
pub struct InputState {
    pub pointer: [f32; 2],
    pub scroll: f32,
    held: HashSet<Key>,
    tapped: HashSet<Key>,
    released: HashSet<Key>,
}
impl InputState {
    pub fn key_down(&mut self, key: Key) {
        if self.held.insert(key) {
            self.tapped.insert(key);
        }
    }
    pub fn key_up(&mut self, key: Key) {
        self.held.remove(&key);
        self.released.insert(key);
    }
    pub fn pressed(&self, key: Key) -> bool {
        key != Key::Unset && self.held.contains(&key)
    }
    pub fn tapped(&self, key: Key) -> bool {
        key != Key::Unset && self.tapped.contains(&key)
    }
    pub fn released(&self, key: Key) -> bool {
        key != Key::Unset && self.released.contains(&key)
    }
    pub fn axis(&self, bindings: &KeyBindings, binding: Binding) -> f32 {
        match bindings.get(binding) {
            BindingValue::Key(Key::Scroll) => self.scroll,
            BindingValue::Key(key) => self.pressed(key) as u8 as f32,
            BindingValue::Axis(min, max) => {
                self.pressed(max) as i32 as f32 - self.pressed(min) as i32 as f32
            }
        }
    }
    pub fn down(&self, bindings: &KeyBindings, binding: Binding) -> bool {
        match bindings.get(binding) {
            BindingValue::Key(key) => self.pressed(key),
            BindingValue::Axis(min, max) => self.pressed(min) || self.pressed(max),
        }
    }
    pub fn tap(&self, bindings: &KeyBindings, binding: Binding) -> bool {
        match bindings.get(binding) {
            BindingValue::Key(key) => self.tapped(key),
            BindingValue::Axis(min, max) => self.tapped(min) || self.tapped(max),
        }
    }
    pub fn end_frame(&mut self) {
        self.tapped.clear();
        self.released.clear();
        self.scroll = 0.0;
    }
    pub fn release_all(&mut self) {
        self.released.extend(self.held.drain());
    }
}
