// Source: core/src/mindustry/world/Block.java
use super::{
    blocks::Attributes,
    consumers::{Consumer, ConsumerRef},
    meta::{BlockFlag, BlockGroup},
};
use crate::{
    ContentId, TeamId,
    arc::math::Mathf,
    graphics::{TextureRegion, cache_layer::CacheLayer},
    type_::{Category, ItemStack},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockKind {
    Block,
    Floor,
    OverlayFloor,
    OreBlock,
}

/// Arc EnumSet.size and EnumSet.array are public fields distinct from its
/// private contains() mask. A patch may edit them after initialization.
#[derive(Clone, Debug)]
pub(crate) struct BlockFlagIndices {
    pub size: i32,
    pub array: Vec<BlockFlag>,
}

#[derive(Clone, Debug)]
pub(crate) enum GeneratedIcons {
    Declared(Vec<String>),
    Loaded(Vec<crate::graphics::TextureRegion>),
}

/// Shared block definition. Primitive defaults retain their upstream values.
#[derive(Clone, Debug)]
pub struct Block {
    pub content: crate::ctype::UnlockableContent,
    pub kind: BlockKind,
    pub map_color: crate::arc::graphics::Color,
    pub light_color: crate::arc::graphics::Color,
    pub light_liquid: Option<ContentId>,
    pub outline_color: crate::arc::graphics::Color,
    pub place_sound: String,
    pub break_sound: String,
    /// Sound played when opening this block's configuration UI.
    pub configure_sound: String,
    pub destroy_bullet: Option<ContentId>,
    pub destroy_effect: String,
    pub destroy_sound: String,
    pub destroy_sound_choices: Vec<String>,
    pub break_effect: String,
    pub place_effect: String,
    pub ambient_sound: String,
    /// Stable key of the CacheLayer object, independent of its mutable array id.
    pub cache_layer: i32,
    pub building_cache_layer: crate::graphics::building_cache_layer::BuildingCacheLayer,
    pub subclass: Option<String>,
    pub legacy: Option<super::blocks::legacy::LegacyDefinition>,
    pub switch: Option<Box<super::blocks::logic::SwitchBlock>>,
    pub group: BlockGroup,
    pub flags: Vec<BlockFlag>,
    pub(crate) flag_indices: Option<Box<BlockFlagIndices>>,
    pub category: Category,
    pub build_visibility: super::meta::BuildVisibility,
    pub requirements: Vec<ItemStack>,
    pub research_cost: Option<Vec<ItemStack>>,
    pub research_cost_multipliers: std::collections::BTreeMap<ContentId, f32>,
    pub cons_power: Option<ConsumerRef>,
    pub consume_builder: Vec<ConsumerRef>,
    pub consumers: Vec<ConsumerRef>,
    pub optional_consumers: Vec<ConsumerRef>,
    pub non_optional_consumers: Vec<ConsumerRef>,
    pub update_consumers: Vec<ConsumerRef>,
    pub item_filter: Vec<bool>,
    pub liquid_filter: Vec<bool>,
    pub item_drop: Option<ContentId>,
    pub force_team: Option<TeamId>,
    pub attributes: Attributes,
    pub has_items: bool,
    pub has_liquids: bool,
    pub has_power: bool,
    pub outputs_liquid: bool,
    pub consumes_power: bool,
    pub outputs_power: bool,
    pub connected_power: bool,
    pub conductive_power: bool,
    pub outputs_payload: bool,
    pub accepts_unit_payloads: bool,
    pub accepts_payload: bool,
    pub accepts_items: bool,
    pub always_allow_deposit: bool,
    pub allowed_in_payloads: bool,
    pub deposit_cooldown: f32,
    pub separate_item_capacity: bool,
    pub item_capacity: i32,
    pub liquid_capacity: f32,
    pub liquid_pressure: f32,
    pub output_facing: bool,
    pub no_side_blend: bool,
    pub display_flow: bool,
    pub in_editor: bool,
    pub editor_configurable: bool,
    pub save_config: bool,
    pub last_config: Option<std::rc::Rc<crate::io::type_io::Object>>,
    pub copy_config: bool,
    pub clear_on_double_tap: bool,
    pub update: bool,
    pub destructible: bool,
    pub unloadable: bool,
    pub is_duct: bool,
    pub allow_resupply: bool,
    pub solid: bool,
    pub solidifes: bool,
    pub team_passable: bool,
    pub under_bullets: bool,
    pub rotate: bool,
    pub rotate_draw: bool,
    pub rotate_draw_editor: bool,
    pub visual_rotation_offset: f32,
    pub lock_rotation: bool,
    pub ignore_line_rotation: bool,
    pub invert_flip: bool,
    pub variants: i32,
    pub draw_arrow: bool,
    pub draw_team_overlay: bool,
    pub save_data: bool,
    pub breakable: bool,
    pub unit_move_breakable: bool,
    pub rebuildable: bool,
    pub privileged: bool,
    pub requires_water: bool,
    pub placeable_liquid: bool,
    pub placeable_player: bool,
    pub placeable_on: bool,
    pub insulated: bool,
    pub square_sprite: bool,
    pub absorb_lasers: bool,
    pub enable_draw_status: bool,
    pub draw_disabled: bool,
    pub auto_reset_enabled: bool,
    pub no_update_disabled: bool,
    pub update_in_units: bool,
    pub always_update_in_units: bool,
    pub can_pickup: bool,
    pub deconstruct_drop_all_liquid: bool,
    pub use_color: bool,
    pub player_unmineable: bool,
    pub scaled_health: f32,
    pub health: i32,
    pub armor: f32,
    pub base_explosiveness: f32,
    pub explosiveness_scale: f32,
    pub flammability_scale: f32,
    pub base_shake: f32,
    pub destroy_bullet_same_team: bool,
    pub draw_cracks: bool,
    pub create_rubble: bool,
    pub floating: bool,
    pub size: i32,
    pub offset: f32,
    pub size_offset: i32,
    pub clip_size: f32,
    pub light_clip_size: f32,
    pub place_overlap_range: f32,
    pub crush_damage_multiplier: f32,
    pub crush_fragile: bool,
    pub timers: i32,
    pub timer_dump: i32,
    pub draw_dynamic: bool,
    pub draw_cached: bool,
    pub fills_tile: bool,
    pub force_dark: bool,
    pub always_replace: bool,
    pub replaceable: bool,
    pub priority: f32,
    pub unit_cap_modifier: i32,
    pub configurable: bool,
    pub ignore_resize_config: bool,
    pub commandable: bool,
    pub allow_config_inventory: bool,
    pub diagonal_config_inventory: bool,
    pub selection_rows: i32,
    pub selection_columns: i32,
    pub logic_configurable: bool,
    pub delay_landing_config: bool,
    pub consumes_tap: bool,
    pub draw_liquid_light: bool,
    pub env_required: i32,
    pub env_enabled: i32,
    pub env_disabled: i32,
    pub sync: bool,
    pub conveyor_placement: bool,
    pub allow_diagonal: bool,
    pub swap_diagonal_placement: bool,
    pub allow_rectangle_placement: bool,
    pub schematic_priority: i32,
    pub has_color: bool,
    pub targetable: bool,
    pub attacks: bool,
    pub suppressable: bool,
    pub can_overdrive: bool,
    pub outline_icon: bool,
    pub outline_radius: i32,
    pub outlined_icon: i32,
    pub has_shadow: bool,
    pub custom_shadow: bool,
    pub place_pitch_change: bool,
    pub break_pitch_change: bool,
    pub destroy_sound_volume: f32,
    pub destroy_pitch_min: f32,
    pub destroy_pitch_max: f32,
    pub albedo: f32,
    pub emit_light: bool,
    pub obstructs_light: bool,
    pub light_radius: f32,
    pub fog_radius: i32,
    pub ambient_sound_volume: f32,
    pub build_time: f32,
    pub build_cost_multiplier: f32,
    pub deconstruct_threshold: f32,
    pub instant_deconstruct: bool,
    pub instant_build: bool,
    pub ignore_build_darkness: bool,
    pub research_cost_multiplier: f32,
    pub instant_transfer: bool,
    pub max_consecutive: i32,
    pub quick_rotate: bool,
    pub allow_derelict_repair: bool,
    pub select_scroll: f32,
    pub has_consumers: bool,
    pub(crate) generated_icons: std::cell::RefCell<Option<GeneratedIcons>>,
    pub region_rotated1: i32,
    pub region_rotated2: i32,
    pub region: Option<TextureRegion>,
    pub custom_shadow_region: Option<TextureRegion>,
    pub team_region: Option<TextureRegion>,
    pub team_regions: Option<Vec<Option<TextureRegion>>>,
    pub variant_regions: Option<Vec<Option<TextureRegion>>>,
    pub variant_shadow_regions: Option<Vec<Option<TextureRegion>>>,
    pub dump_time: i32,
}
impl Block {
    /// Block.load overrides use the same atlas and live definition for
    /// startup, mod packing, data patches and editor sprite regeneration.
    pub fn load_block_regions(
        world: &mut crate::core::World,
        reference: &crate::ctype::ContentRef,
        regions: &dyn crate::graphics::draw::RegionSource,
    ) -> Result<(), String> {
        Self::load_tile_regions(world, reference, regions);
        super::draw::Drawer::load_for(world, reference, regions)
    }

    pub fn load_tile_regions(
        world: &mut crate::core::World,
        reference: &crate::ctype::ContentRef,
        regions: &dyn crate::graphics::draw::RegionSource,
    ) {
        use super::blocks::distribution::runtime::LogisticsBlock;
        let block = world.blocks.resolve_mut(reference);
        if !block.is_air() {
            block.load_base_regions(regions);
        }
        world.environment.load(block, regions);
        if let Some(LogisticsBlock::DuctJunction(duct)) =
            world.logistics.definition(reference).as_deref()
        {
            duct.load(block);
        }
    }

    pub(crate) fn indexed_flags(&self) -> (i32, &[BlockFlag]) {
        match &self.flag_indices {
            Some(set) => (set.size, &set.array),
            None => (self.flags.len() as i32, &self.flags),
        }
    }

    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        let mut content =
            crate::ctype::UnlockableContent::new(id, crate::ctype::ContentType::Block, name);
        content.selection_size = 28.0;
        Self {
            content,
            kind: BlockKind::Block,
            map_color: crate::arc::graphics::Color::BLACK,
            light_color: crate::arc::graphics::Color::WHITE,
            light_liquid: None,
            outline_color: crate::arc::graphics::Color::rgba8888(0x404049ff),
            place_sound: "unset".into(),
            break_sound: "unset".into(),
            configure_sound: "click".into(),
            destroy_bullet: None,
            destroy_effect: "dynamicExplosion".into(),
            destroy_sound: "unset".into(),
            destroy_sound_choices: Vec::new(),
            break_effect: "breakBlock".into(),
            place_effect: "placeBlock".into(),
            ambient_sound: "none".into(),
            cache_layer: CacheLayer::NORMAL,
            building_cache_layer: crate::graphics::building_cache_layer::BuildingCacheLayer::Normal,
            subclass: None,
            legacy: None,
            switch: None,
            group: BlockGroup::None,
            flags: Vec::new(),
            flag_indices: None,
            category: Category::Distribution,
            build_visibility: super::meta::BuildVisibility::Hidden,
            requirements: Vec::new(),
            research_cost: None,
            research_cost_multipliers: std::collections::BTreeMap::new(),
            cons_power: None,
            consume_builder: Vec::new(),
            consumers: Vec::new(),
            optional_consumers: Vec::new(),
            non_optional_consumers: Vec::new(),
            update_consumers: Vec::new(),
            item_filter: Vec::new(),
            liquid_filter: Vec::new(),
            item_drop: None,
            force_team: None,
            attributes: Attributes::default(),
            has_items: false,
            has_liquids: false,
            has_power: false,
            outputs_liquid: false,
            consumes_power: true,
            outputs_power: false,
            connected_power: true,
            conductive_power: false,
            outputs_payload: false,
            accepts_unit_payloads: false,
            accepts_payload: false,
            accepts_items: false,
            always_allow_deposit: false,
            allowed_in_payloads: true,
            deposit_cooldown: -1.0,
            separate_item_capacity: false,
            item_capacity: 10,
            liquid_capacity: -1.0,
            liquid_pressure: 1.0,
            output_facing: true,
            no_side_blend: false,
            display_flow: true,
            in_editor: true,
            editor_configurable: false,
            save_config: false,
            last_config: None,
            copy_config: true,
            clear_on_double_tap: false,
            update: false,
            destructible: false,
            unloadable: true,
            is_duct: false,
            allow_resupply: false,
            solid: false,
            solidifes: false,
            team_passable: false,
            under_bullets: false,
            rotate: false,
            rotate_draw: true,
            rotate_draw_editor: true,
            visual_rotation_offset: 0.0,
            lock_rotation: true,
            ignore_line_rotation: false,
            invert_flip: false,
            variants: 0,
            draw_arrow: true,
            draw_team_overlay: true,
            save_data: false,
            breakable: false,
            unit_move_breakable: false,
            rebuildable: true,
            privileged: false,
            requires_water: false,
            placeable_liquid: false,
            placeable_player: true,
            placeable_on: true,
            insulated: false,
            square_sprite: true,
            absorb_lasers: false,
            enable_draw_status: true,
            draw_disabled: true,
            auto_reset_enabled: true,
            no_update_disabled: false,
            update_in_units: true,
            always_update_in_units: false,
            can_pickup: true,
            deconstruct_drop_all_liquid: false,
            use_color: true,
            player_unmineable: false,
            scaled_health: -1.0,
            health: -1,
            armor: 0.0,
            base_explosiveness: 0.0,
            explosiveness_scale: 1.0,
            flammability_scale: 1.0,
            base_shake: 3.0,
            destroy_bullet_same_team: false,
            draw_cracks: true,
            create_rubble: true,
            floating: false,
            size: 1,
            offset: 0.0,
            size_offset: 0,
            clip_size: -1.0,
            light_clip_size: 0.0,
            place_overlap_range: 50.0,
            crush_damage_multiplier: 1.0,
            crush_fragile: false,
            // Block.timerDump is allocated before subclass instance timers.
            timers: 1,
            timer_dump: 0,
            draw_dynamic: true,
            draw_cached: false,
            fills_tile: true,
            force_dark: false,
            always_replace: false,
            replaceable: true,
            priority: 0.0,
            unit_cap_modifier: 0,
            configurable: false,
            ignore_resize_config: false,
            commandable: false,
            allow_config_inventory: true,
            diagonal_config_inventory: false,
            selection_rows: 5,
            selection_columns: 4,
            logic_configurable: false,
            delay_landing_config: false,
            consumes_tap: false,
            draw_liquid_light: true,
            env_required: 0,
            env_enabled: 1,
            env_disabled: 0,
            sync: false,
            conveyor_placement: false,
            allow_diagonal: true,
            swap_diagonal_placement: false,
            allow_rectangle_placement: false,
            schematic_priority: 0,
            has_color: false,
            targetable: true,
            attacks: false,
            suppressable: false,
            can_overdrive: true,
            outline_icon: false,
            outline_radius: 4,
            outlined_icon: -1,
            has_shadow: true,
            custom_shadow: false,
            place_pitch_change: true,
            break_pitch_change: true,
            destroy_sound_volume: 1.0,
            destroy_pitch_min: 1.0,
            destroy_pitch_max: 1.0,
            albedo: 0.0,
            emit_light: false,
            obstructs_light: true,
            light_radius: 60.0,
            fog_radius: -1,
            ambient_sound_volume: 0.05,
            build_time: -1.0,
            build_cost_multiplier: 1.0,
            deconstruct_threshold: 0.0,
            instant_deconstruct: false,
            instant_build: false,
            ignore_build_darkness: false,
            research_cost_multiplier: 1.0,
            instant_transfer: false,
            max_consecutive: 2,
            quick_rotate: true,
            allow_derelict_repair: true,
            select_scroll: 0.0,
            has_consumers: false,
            generated_icons: std::cell::RefCell::new(None),
            region_rotated1: -1,
            region_rotated2: -1,
            region: None,
            custom_shadow_region: None,
            team_region: None,
            team_regions: None,
            variant_regions: None,
            variant_shadow_regions: None,
            dump_time: 5,
        }
    }
    /// A JSON field assignment precedes the desktop atlas. A turret may
    /// already ask for this cache and clear it during the shadow-atlas pass.
    pub(crate) fn declared_icons(
        &self,
        regions: &dyn crate::graphics::draw::RegionSource,
    ) -> Option<Vec<crate::graphics::TextureRegion>> {
        self.generated_icons.borrow().as_ref().map(|icons| match icons {
            GeneratedIcons::Declared(names) => names.iter().map(|key| regions.region(key)).collect(),
            GeneratedIcons::Loaded(icons) => icons.clone(),
        })
    }
    pub fn synthetic(&self) -> bool {
        self.update || self.destructible
    }
    pub fn has_building(&self) -> bool {
        self.destructible || self.update
    }
    pub fn is_accessible(&self) -> bool {
        self.has_items && self.item_capacity > 0
    }
    /// Block.destroySound's RandomSound chooses at playback, after pitch evaluation.
    pub fn destroy_sound(&self, random: &mut crate::arc::math::Rand) -> &str {
        if self.destroy_sound_choices.is_empty() {
            &self.destroy_sound
        } else {
            &self.destroy_sound_choices
                [random.next_int_bound(self.destroy_sound_choices.len() as i32) as usize]
        }
    }
    pub fn next_config(&self) -> Option<std::rc::Rc<crate::io::type_io::Object>> {
        if self.save_config {
            self.last_config.clone()
        } else {
            None
        }
    }
    pub fn consumes_item(&self, item: ContentId) -> bool {
        self.item_filter[item as usize]
    }
    pub fn consumes_liquid(&self, liquid: ContentId) -> bool {
        self.liquid_filter[liquid as usize]
    }
    pub fn add_consumer(&mut self, consumer: Consumer) -> ConsumerRef {
        self.add_consumer_ref(ConsumerRef::new(consumer))
    }
    pub fn add_consumer_ref(&mut self, consumer: ConsumerRef) -> ConsumerRef {
        if consumer.is_power() {
            self.consume_builder.retain(|other| !other.is_power());
            self.cons_power = Some(consumer.clone());
        }
        self.consume_builder.push(consumer.clone());
        consumer
    }
    pub fn has_consumer(&self, consumer: &ConsumerRef) -> bool {
        self.consume_builder
            .iter()
            .any(|other| other.ptr_eq(consumer))
    }
    pub fn find_consumer(
        &self,
        mut predicate: impl FnMut(&Consumer) -> bool,
    ) -> Option<ConsumerRef> {
        let consumers = if self.consumers.is_empty() {
            &self.consume_builder
        } else {
            &self.consumers
        };
        consumers
            .iter()
            .find(|consumer| predicate(&consumer.borrow()))
            .cloned()
    }
    pub fn remove_consumers(&mut self, mut predicate: impl FnMut(&Consumer) -> bool) {
        self.consume_builder
            .retain(|consumer| !predicate(&consumer.borrow()));
        if !self.consume_builder.iter().any(ConsumerRef::is_power) {
            self.cons_power = None;
        }
    }
    pub fn remove_consumer_ref(&mut self, target: &ConsumerRef) {
        assert!(
            self.consumers.is_empty(),
            "You can only remove consumers before init(). After init(), all consumers have already been initialized."
        );
        if let Some(index) = self.consume_builder.iter().position(|c| c.ptr_eq(target)) {
            self.consume_builder.remove(index);
        }
    }
    fn initialize_consumer_arrays(&mut self) {
        self.consumers = self.consume_builder.clone();
        self.optional_consumers = self
            .consume_builder
            .iter()
            .filter(|consumer| consumer.base().optional && !consumer.ignore())
            .cloned()
            .collect();
        self.non_optional_consumers = self
            .consume_builder
            .iter()
            .filter(|consumer| !consumer.base().optional && !consumer.ignore())
            .cloned()
            .collect();
        self.update_consumers = self
            .consume_builder
            .iter()
            .filter(|consumer| consumer.base().update && !consumer.ignore())
            .cloned()
            .collect();
        self.has_consumers = !self.consumers.is_empty();
    }
    pub fn init_consumers(
        &mut self,
        items: &[crate::type_::Item],
        liquids: &[crate::type_::Liquid],
    ) {
        self.initialize_liquid_capacity();
        self.reinitialize_consumers(items, liquids);
    }
    fn initialize_liquid_capacity(&mut self) {
        if self.liquid_capacity < 0.0 {
            let mut amount: f32 = 1.0;
            for consumer in &self.consume_builder {
                match &*consumer.borrow() {
                    Consumer::Liquid(c) => amount = Mathf::max(amount, c.amount * 60.0),
                    Consumer::LandingPadLiquid(c) => {
                        amount = Mathf::max(amount, c.liquid.amount * 60.0)
                    }
                    Consumer::LiquidFilter(c) => amount = Mathf::max(amount, c.amount * 60.0),
                    Consumer::TurretLiquidAmmo(c) => {
                        amount = Mathf::max(amount, c.amount * 60.0)
                    }
                    Consumer::LiquidFlammable(c) => amount = Mathf::max(amount, c.amount * 60.0),
                    Consumer::Coolant(c) => amount = Mathf::max(amount, c.amount * 60.0),
                    Consumer::Liquids(c) => {
                        for stack in c.liquids.borrow().iter() {
                            let stack = stack.borrow();
                            amount = Mathf::max(amount, stack.amount * 60.0);
                        }
                    }
                    _ => {}
                }
            }
            self.liquid_capacity = Mathf::round(10.0 * amount) as f32;
        }
    }
    /// Original Block.init, invoked after all declarations and deferred fields.
    /// The caller supplies whether the real configuration dispatch accepts an
    /// UnlockableContent subtype; the five-class declaration family uses Item
    /// configuration only for Sorter.
    pub fn initialize_content(
        &mut self,
        items: &[crate::type_::Item],
        liquids: &[crate::type_::Liquid],
        unlockable_configuration: bool,
    ) {
        self.init_geometry(|item| items[item as usize].health_scaling);
        self.init_build_time(|item| items[item as usize].cost);
        self.initialize_consumer_arrays();
        self.apply_consumers(items, liquids);
        // Bars in the current runtime are computed from the canonical block
        // and its consumer fields by building_flow_view, not stored callbacks.
        self.set_bar_stats();
        if !self.logic_configurable && unlockable_configuration {
            self.logic_configurable = true;
        }
        if !self.outputs_power
            && self
                .cons_power
                .as_ref()
                .is_some_and(|consumer| consumer.power().buffered)
        {
            crate::arc::util::log::warn!(
                "Consumer using buffered power: {}. Disabling buffered power.",
                self.name
            );
            self.cons_power.as_ref().unwrap().power_mut().buffered = false;
        }
        if matches!(
            self.build_visibility,
            super::meta::BuildVisibility::SandboxOnly
        ) {
            self.hide_details = false;
        }
    }
    /// setBars writes to the current stats, not to the fresh computeStats table.
    pub(crate) fn set_bar_stats(&mut self) {
        use super::meta::{Stat, StatValue};
        let cap = self.unit_cap_modifier;
        if cap != 0 {
            let sign = if cap < 0 { "-" } else { "+" };
            self.stats.add(
                Stat::MAX_UNITS,
                StatValue::Text(format!("{sign}{}", cap.wrapping_abs())),
            );
        }
    }
    /// Original checkContentArrayCapacity is only an array resize, not init.
    pub fn check_content_array_capacity(&mut self, items: usize, liquids: usize) {
        self.item_filter.resize(items, false);
        self.liquid_filter.resize(liquids, false);
    }
    /// The original initialized arrays own membership separately, while every
    /// entry and consPower retain the same objects as consumeBuilder.
    pub fn reinitialize_consumers(
        &mut self,
        items: &[crate::type_::Item],
        liquids: &[crate::type_::Liquid],
    ) {
        self.initialize_consumer_arrays();
        self.cons_power = self
            .consumers
            .iter()
            .find(|consumer| consumer.is_power())
            .cloned();
        if self.outputs_power {
            self.has_power = true;
        }
        self.apply_consumers(items, liquids);
    }
    pub(crate) fn apply_consumers(
        &mut self,
        items: &[crate::type_::Item],
        liquids: &[crate::type_::Liquid],
    ) {
        let content = super::consumers::ConsumerContext { items, liquids };
        self.has_consumers = !self.consumers.is_empty();
        self.item_filter = vec![false; items.len()];
        self.liquid_filter = vec![false; liquids.len()];
        for consumer in self.consumers.clone() {
            consumer.apply(self, content);
        }
    }
    pub fn is_air(&self) -> bool {
        self.id == 0
    }
    pub fn can_be_built(&self) -> bool {
        !matches!(
            self.build_visibility,
            super::meta::BuildVisibility::Hidden | super::meta::BuildVisibility::DebugOnly
        )
    }
    pub fn logic_visible(&self) -> bool {
        !matches!(self.build_visibility, super::meta::BuildVisibility::Hidden)
    }
    pub fn init_build_time(&mut self, mut item_cost: impl FnMut(ContentId) -> f32) {
        if !self.requirements.is_empty() && self.build_time < 0.0 {
            self.build_time = self
                .requirements
                .iter()
                .map(|stack| stack.amount as f32 * item_cost(stack.item))
                .sum();
        }
        if self.build_time < 0.0 {
            self.build_time = 20.0;
        }
        self.build_time *= self.build_cost_multiplier;
    }
    pub fn set_stats(
        &mut self,
        mut localize: impl FnMut(&str) -> String,
        content: super::consumers::ConsumerContext<'_>,
    ) {
        use super::meta::{Stat, StatUnit, StatValue, Stats};
        let mut stats = Stats::default();
        stats.use_categories = true;
        stats.time_period = self.stats.time_period;
        stats.add(
            Stat::SIZE,
            StatValue::Text(format!("{}x{}", self.size, self.size)),
        );
        if self.synthetic() {
            stats.add_value(Stat::HEALTH, self.health as f32);
            if self.armor > 0.0 {
                stats.add_value(Stat::ARMOR, self.armor);
            }
        }
        if self.can_be_built() && !self.requirements.is_empty() {
            stats.add_number(Stat::BUILD_TIME, self.build_time / 60.0, StatUnit::SECONDS);
            stats.add(
                Stat::BUILD_COST,
                StatValue::Items {
                    stacks: self.requirements.clone(),
                    display_name: false,
                    time_period: None,
                },
            );
        }
        if self.instant_transfer {
            stats.add(
                Stat::ITEMS_MOVED,
                StatValue::Text(StatUnit::INSTANT.localized(&mut localize)),
            );
            stats.add_value(Stat::MAX_CONSECUTIVE, self.max_consecutive as f32);
        }
        for consumer in &self.consumers {
            consumer.display(&mut stats, content);
        }
        if self.has_liquids {
            stats.add_number(
                Stat::LIQUID_CAPACITY,
                self.liquid_capacity,
                StatUnit::LIQUID_UNITS,
            );
        }
        if self.has_items {
            if self.item_capacity > 0 {
                stats.add_number(
                    Stat::ITEM_CAPACITY,
                    self.item_capacity as f32,
                    StatUnit::ITEMS,
                );
            } else if self.instant_transfer || self.item_capacity == 0 {
                stats.add(
                    Stat::ITEM_CAPACITY,
                    StatValue::Text(format!(
                        "{}. {}",
                        localize("none"),
                        localize("unabletoclog")
                    )),
                );
            }
        }
        self.stats = stats;
    }
    pub fn is_multiblock(&self) -> bool {
        self.size > 1
    }
    pub fn is_floor(&self) -> bool {
        self.kind != BlockKind::Block
    }
    pub fn is_overlay(&self) -> bool {
        matches!(self.kind, BlockKind::OverlayFloor | BlockKind::OreBlock)
    }
    pub fn is_static(&self) -> bool {
        self.cache_layer == CacheLayer::WALLS
    }
    pub fn is_darkened(&self) -> bool {
        self.solid && ((!self.synthetic() && self.fills_tile) || self.force_dark)
    }
    pub fn supports_env(&self, env: i32) -> bool {
        self.env_enabled & env != 0
            && self.env_disabled & env == 0
            && (self.env_required == 0 || self.env_required & env == self.env_required)
    }
    pub fn is_hidden(
        &self,
        rules: &crate::game::Rules,
        visibility: Option<&super::meta::VisibilityContext>,
        advanced_launch_pad_unlocked: bool,
    ) -> bool {
        !self
            .build_visibility
            .visible(visibility, advanced_launch_pad_unlocked)
            && !rules.revealed_blocks.contains(&self.reference())
    }
    pub fn is_banned(&self, rules: &crate::game::Rules) -> bool {
        rules.is_block_banned(&self.reference())
    }
    pub fn is_visible(
        &self,
        rules: &crate::game::Rules,
        visibility: Option<&super::meta::VisibilityContext>,
        advanced_launch_pad_unlocked: bool,
    ) -> bool {
        !self.is_hidden(rules, visibility, advanced_launch_pad_unlocked)
            && (rules.editor || !rules.hide_banned_blocks || !self.is_banned(rules))
    }
    pub fn is_placeable(
        &self,
        rules: &crate::game::Rules,
        visibility: Option<&super::meta::VisibilityContext>,
        advanced_launch_pad_unlocked: bool,
    ) -> bool {
        self.is_visible(rules, visibility, advanced_launch_pad_unlocked)
            && (!self.is_banned(rules) || rules.editor)
            && self.supports_env(rules.env)
    }
    pub fn environment_buildable(&self, planet: Option<ContentId>, sun: ContentId) -> bool {
        self.is_on_planet(planet, sun)
    }
    pub fn is_over_placement_limit(
        &self,
        team: TeamId,
        rules: &crate::game::Rules,
        campaign: bool,
        placed_count: usize,
    ) -> bool {
        if rules.editor || crate::game::Team::get(team as i32).is_ai(rules, campaign) {
            return false;
        }
        let limit = rules
            .block_limits
            .get(&self.reference())
            .copied()
            .unwrap_or(0);
        limit > 0 && placed_count >= limit as usize
    }
    pub fn can_replace(&self, other: &Self) -> bool {
        if other.always_replace {
            return true;
        }
        if other.privileged {
            return false;
        }
        let same = other.reference() == self.reference();
        other.replaceable
            && (!same || (self.rotate && self.quick_rotate))
            && ((self.group != BlockGroup::None && self.group == other.group) || same)
            && (self.size == other.size
                || (self.size >= other.size
                    && ((self.subclass.is_some() && self.subclass == other.subclass)
                        || self.group.any_replace())))
    }
    /// Size/health initialization; requirement material health multipliers come from the content registry.
    pub fn init_geometry(&mut self, mut item_health_scaling: impl FnMut(ContentId) -> f32) {
        if self.destroy_sound == "unset" {
            if self.size >= 3 {
                self.destroy_sound = "blockExplode3".into();
            } else {
                let level = if self.size >= 2 { 2 } else { 1 };
                self.destroy_sound_choices = vec![
                    format!("blockExplode{level}"),
                    format!("blockExplode{level}Alt"),
                ];
            }
        }
        if self.place_sound == "unset" {
            self.place_sound = format!("blockPlace{}", self.size.clamp(1, 3));
        }
        if self.break_sound == "unset" {
            self.break_sound = format!("blockBreak{}", self.size.clamp(1, 3));
        }
        if self.custom_shadow {
            self.has_shadow = false;
        }
        if self.under_bullets {
            self.priority = -2.0;
        }
        if self.fog_radius > 0 && !self.flags.contains(&BlockFlag::HasFogRadius) {
            self.flags.push(BlockFlag::HasFogRadius);
        }
        if self.sync && !self.flags.contains(&BlockFlag::Synced) {
            self.flags.push(BlockFlag::Synced);
        }
        if self.health == -1 {
            let round = self.scaled_health < 0.0;
            if round {
                let mut scaling = 1.0;
                for stack in &self.requirements {
                    scaling += item_health_scaling(stack.item);
                }
                self.scaled_health = 40.0 * scaling;
            }
            let health = self.size.wrapping_mul(self.size) as f32 * self.scaled_health;
            self.health = if round {
                Mathf::round_int_step(health, 5)
            } else {
                health as i32
            };
        }
        self.clip_size = Mathf::max(self.clip_size, self.size as f32 * super::TILE_SIZE);
        self.light_clip_size = Mathf::max(self.light_clip_size, self.clip_size);
        if self.has_liquids && self.draw_liquid_light {
            self.emit_light = true;
            self.light_clip_size = Mathf::max(self.light_clip_size, self.size as f32 * 30.0 * 2.0);
        }
        self.initialize_liquid_capacity();
        if self.emit_light {
            self.light_clip_size = Mathf::max(self.light_clip_size, self.light_radius * 2.0);
        }
        if self.group == BlockGroup::Transportation || self.category == Category::Distribution {
            self.accepts_items = true;
        }
        self.offset = ((self.size + 1) % 2) as f32 * super::TILE_SIZE / 2.0;
        self.size_offset = -(self.size - 1) / 2;
    }
}
impl std::ops::Deref for Block {
    type Target = crate::ctype::UnlockableContent;
    fn deref(&self) -> &Self::Target {
        &self.content
    }
}
impl std::ops::DerefMut for Block {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.content
    }
}
