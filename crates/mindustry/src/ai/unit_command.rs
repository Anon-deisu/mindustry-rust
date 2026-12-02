// Source: core/src/mindustry/ai/UnitCommand.java
use crate::{
    ContentId,
    content::{ContentRegistry, DuplicateContentName},
    ctype::{ContentType, MappableContent},
    entities::units::unit_controller::UnitControllerKind,
    input::Binding,
    type_::ControllerFactory,
    ui::{Bundle, fonts::icon_code, styles::Drawable},
};

/// A selectable behavior for an RTS-controlled unit. `None` requests the unit's
/// default controller, exactly as the original command controller function does.
#[derive(Clone, Debug)]
pub struct UnitCommand {
    pub mappable: MappableContent,
    pub icon: String,
    pub controller: Option<ControllerFactory>,
    pub switch_to_move: bool,
    pub draw_target: bool,
    pub reset_target: bool,
    pub snap_to_building: bool,
    pub exact_arrival: bool,
    pub refresh_on_select: bool,
    pub keybind: Option<Binding>,
    pub extra_stances: Vec<ContentId>,
}

impl UnitCommand {
    pub const MOVE: ContentId = 0;
    pub const REPAIR: ContentId = 1;
    pub const REBUILD: ContentId = 2;
    pub const ASSIST: ContentId = 3;
    pub const MINE: ContentId = 4;
    pub const ENTER_PAYLOAD: ContentId = 5;
    pub const LOAD_UNITS: ContentId = 6;
    pub const LOAD_BLOCKS: ContentId = 7;
    pub const UNLOAD_PAYLOAD: ContentId = 8;
    pub const LOOP_PAYLOAD: ContentId = 9;

    pub fn new(
        id: ContentId,
        name: impl Into<String>,
        icon: impl Into<String>,
        keybind: Option<Binding>,
        controller: Option<ControllerFactory>,
    ) -> Self {
        Self {
            mappable: MappableContent::new(id, ContentType::UnitCommand, name),
            icon: icon.into(),
            controller,
            switch_to_move: true,
            draw_target: false,
            reset_target: true,
            snap_to_building: false,
            exact_arrival: false,
            refresh_on_select: false,
            keybind,
            extra_stances: Vec::new(),
        }
    }

    pub fn register(
        registry: &mut ContentRegistry,
        name: &str,
        icon: &str,
        keybind: Option<Binding>,
        controller: Option<ControllerFactory>,
    ) -> Result<Self, DuplicateContentName> {
        let name = registry.transform_name(name);
        let id = registry.register(ContentType::UnitCommand, &name)?;
        Ok(Self::new(id, name, icon, keybind, controller))
    }

    pub fn localized<'a>(&self, bundle: &'a Bundle) -> &'a str {
        bundle
            .get(&format!("command.{}", self.name))
            .expect("Unit command localization is present in the bundle")
    }

    pub fn get_icon(&self) -> Drawable {
        Drawable::Glyph(self.get_emoji())
    }

    pub fn get_emoji(&self) -> char {
        // Icon.icons and Iconc.codes both use the cancel icon for unknown names.
        icon_code(&self.icon).unwrap_or('\u{e815}')
    }

    pub const fn get_content_type(&self) -> ContentType {
        ContentType::UnitCommand
    }

    /// Selects the canonical controller identity without substituting another
    /// behavior for factories whose runtime implementation is still in progress.
    pub fn controller_kind(&self) -> Option<UnitControllerKind> {
        self.controller.map(UnitControllerKind::from_factory)
    }

    pub fn load_all(
        registry: &mut ContentRegistry,
    ) -> Result<Vec<UnitCommand>, DuplicateContentName> {
        let definitions = [
            ("move", "right", Binding::UnitCommandMove, None),
            (
                "repair",
                "modeSurvival",
                Binding::UnitCommandRepair,
                Some(ControllerFactory::Repair),
            ),
            (
                "rebuild",
                "hammer",
                Binding::UnitCommandRebuild,
                Some(ControllerFactory::Builder {
                    always_flee: false,
                    flee_range: 370.0,
                    only_assist: false,
                }),
            ),
            (
                "assist",
                "players",
                Binding::UnitCommandAssist,
                Some(ControllerFactory::Builder {
                    always_flee: false,
                    flee_range: 370.0,
                    only_assist: true,
                }),
            ),
            (
                "mine",
                "production",
                Binding::UnitCommandMine,
                Some(ControllerFactory::Miner),
            ),
            (
                "enterPayload",
                "downOpen",
                Binding::UnitCommandEnterPayload,
                None,
            ),
            ("loadUnits", "upload", Binding::UnitCommandLoadUnits, None),
            ("loadBlocks", "up", Binding::UnitCommandLoadBlocks, None),
            (
                "unloadPayload",
                "download",
                Binding::UnitCommandUnloadPayload,
                None,
            ),
            (
                "loopPayload",
                "resize",
                Binding::UnitCommandLoopPayload,
                None,
            ),
        ];
        let mut commands = Vec::with_capacity(definitions.len());
        for (name, icon, keybind, controller) in definitions {
            commands.push(Self::register(
                registry,
                name,
                icon,
                Some(keybind),
                controller,
            )?);
        }
        commands[Self::MOVE as usize].draw_target = true;
        commands[Self::MOVE as usize].reset_target = false;
        commands[Self::MINE as usize].refresh_on_select = true;
        for id in [
            Self::ENTER_PAYLOAD,
            Self::LOAD_UNITS,
            Self::LOAD_BLOCKS,
            Self::UNLOAD_PAYLOAD,
            Self::LOOP_PAYLOAD,
        ] {
            let command = &mut commands[id as usize];
            command.switch_to_move = false;
            command.draw_target = true;
            command.reset_target = false;
        }
        commands[Self::ENTER_PAYLOAD as usize].snap_to_building = true;
        commands[Self::LOAD_BLOCKS as usize].exact_arrival = true;
        Ok(commands)
    }
}

impl std::ops::Deref for UnitCommand {
    type Target = MappableContent;
    fn deref(&self) -> &Self::Target {
        &self.mappable
    }
}
impl std::ops::DerefMut for UnitCommand {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.mappable
    }
}
impl std::fmt::Display for UnitCommand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "UnitCommand:{}", self.name)
    }
}
