// Source: core/src/mindustry/game/MapObjectives.java
use super::{GameStats, objective_markers::ObjectiveMarker};
use crate::{
    ContentId, TeamId,
    ctype::{ContentKey, ContentRef, ContentType, ContentValue},
};
use std::{
    cell::{Ref, RefCell, RefMut},
    collections::{HashMap, HashSet},
    fmt,
    hash::{Hash, Hasher},
    rc::{Rc, Weak},
    sync::atomic::{AtomicU64, Ordering},
};

#[derive(Clone, Debug)]
pub enum MapObjectiveKind {
    Research {
        content: ContentValue,
    },
    Produce {
        content: ContentValue,
    },
    Item {
        item: ContentId,
        amount: i32,
    },
    CoreItem {
        item: ContentId,
        amount: i32,
    },
    BuildCount {
        block: ContentRef,
        count: i32,
    },
    UnitCount {
        unit: ContentId,
        count: i32,
    },
    DestroyUnits {
        count: i32,
    },
    Timer {
        text: Option<String>,
        duration: f32,
        countup: f32,
    },
    DestroyBlock {
        x: i32,
        y: i32,
        team: TeamId,
        block: ContentRef,
    },
    DestroyBlocks {
        positions: Vec<(i32, i32)>,
        team: TeamId,
        block: ContentRef,
    },
    DestroyCore,
    CommandMode,
    Flag {
        flag: String,
        text: Option<String>,
    },
}
impl MapObjectiveKind {
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Research { .. } => "Research",
            Self::Produce { .. } => "Produce",
            Self::Item { .. } => "Item",
            Self::CoreItem { .. } => "CoreItem",
            Self::BuildCount { .. } => "BuildCount",
            Self::UnitCount { .. } => "UnitCount",
            Self::DestroyUnits { .. } => "DestroyUnits",
            Self::Timer { .. } => "Timer",
            Self::DestroyBlock { .. } => "DestroyBlock",
            Self::DestroyBlocks { .. } => "DestroyBlocks",
            Self::DestroyCore => "DestroyCore",
            Self::CommandMode => "CommandMode",
            Self::Flag { .. } => "Flag",
        }
    }
    pub fn update(&mut self, context: &impl MapObjectiveUpdateContext, delta: f32) -> bool {
        match self {
            Self::Research { content } | Self::Produce { content } => context.unlocked(content),
            Self::Item { item, amount } => context.core_items(*item) >= *amount,
            Self::CoreItem { item, amount } => {
                context
                    .stats()
                    .core_item_count
                    .get(item)
                    .copied()
                    .unwrap_or(0)
                    >= *amount
            }
            Self::BuildCount { block, count } => context.stats().get_placed(block) >= *count,
            Self::UnitCount { unit, count } => context.unit_count(*unit) >= *count,
            Self::DestroyUnits { count } => context.stats().enemy_units_destroyed >= *count,
            Self::Timer {
                duration, countup, ..
            } => {
                *countup += delta;
                *countup >= *duration * context.timer_multiplier()
            }
            Self::DestroyBlock { x, y, team, block } => {
                context.building_at(*x, *y) != Some((*team, block.clone()))
            }
            Self::DestroyBlocks {
                positions,
                team,
                block,
            } => positions
                .iter()
                .all(|&(x, y)| context.building_at(x, y) != Some((*team, block.clone()))),
            Self::DestroyCore => context.wave_core_count() == 0,
            Self::CommandMode => context.headless() || context.selected_commanded_unit(),
            Self::Flag { flag, .. } => context.flags().contains(flag),
        }
    }
    pub fn reset(&mut self) {
        if let Self::Timer { countup, .. } = self {
            *countup = 0.0;
        }
    }
    pub fn text(&mut self, context: &impl MapObjectiveContext) -> Option<String> {
        let format_content = |key: &str, content: &ContentValue, prefix: Vec<String>| {
            let mut args = prefix;
            args.push(format!("{} ", context.content_emoji(content)));
            args.push(context.content_localized_name(content));
            context.format(key, &args)
        };
        Some(match self {
            Self::Research { content } => format_content("objective.research", content, vec![]),
            Self::Produce { content } => format_content("objective.produce", content, vec![]),
            Self::Item { item, amount } => format_content(
                "objective.item",
                &ContentValue::Other(ContentKey {
                    content_type: ContentType::Item,
                    id: *item,
                }),
                vec![context.core_items(*item).to_string(), amount.to_string()],
            ),
            Self::CoreItem { item, amount } => format_content(
                "objective.coreitem",
                &ContentValue::Other(ContentKey {
                    content_type: ContentType::Item,
                    id: *item,
                }),
                vec![
                    context
                        .stats()
                        .core_item_count
                        .get(item)
                        .copied()
                        .unwrap_or(0)
                        .to_string(),
                    amount.to_string(),
                ],
            ),
            Self::BuildCount { block, count } => format_content(
                "objective.build",
                &ContentValue::Block(block.clone()),
                vec![
                    count
                        .wrapping_sub(context.stats().get_placed(block))
                        .to_string(),
                ],
            ),
            Self::UnitCount { unit, count } => format_content(
                "objective.buildunit",
                &ContentValue::Other(ContentKey {
                    content_type: ContentType::Unit,
                    id: *unit,
                }),
                vec![count.wrapping_sub(context.unit_count(*unit)).to_string()],
            ),
            Self::DestroyUnits { count } => context.format(
                "objective.destroyunits",
                &[count
                    .wrapping_sub(context.stats().enemy_units_destroyed)
                    .to_string()],
            ),
            Self::Timer {
                text,
                duration,
                countup,
            } => {
                let template = text.as_mut()?;
                let seconds = ((*duration * context.timer_multiplier() - *countup) / 60.0) as i32;
                let minutes = seconds / 60;
                let seconds = seconds % 60;
                let time = if minutes > 0 {
                    format!("{minutes}:{}{seconds}", if seconds < 10 { "0" } else { "" })
                } else {
                    seconds.to_string()
                };
                if let Some(key) = template.strip_prefix('@') {
                    if let Some(localized) = context.map_locale(key) {
                        // MapLocales.getFormatted replaces '@', not bundle's brace formatter.
                        return Some(localized.replacen('@', &time, 1));
                    }
                    context.format(
                        if key == "objective.enemyescelating" {
                            "objective.enemyescalating"
                        } else {
                            key
                        },
                        &[time],
                    )
                } else {
                    match context.format_raw(template, &[time]) {
                        Ok(text) => text,
                        Err(_) => {
                            template.clear();
                            return None;
                        }
                    }
                }
            }
            Self::DestroyBlock { block, .. } => format_content(
                "objective.destroyblock",
                &ContentValue::Block(block.clone()),
                vec![],
            ),
            Self::DestroyBlocks {
                positions,
                team,
                block,
            } => {
                let progress = positions
                    .iter()
                    .filter(|&&(x, y)| context.building_at(x, y) != Some((*team, block.clone())))
                    .count();
                format_content(
                    "objective.destroyblocks",
                    &ContentValue::Block(block.clone()),
                    vec![progress.to_string(), positions.len().to_string()],
                )
            }
            Self::DestroyCore => context.format("objective.destroycore", &[]),
            Self::CommandMode => context.format("objective.command", &[]),
            Self::Flag { text, .. } => {
                let text = text.as_ref()?;
                if let Some(key) = text.strip_prefix('@') {
                    context
                        .map_locale(key)
                        .map(str::to_owned)
                        .unwrap_or_else(|| context.format(key, &[]))
                } else {
                    text.clone()
                }
            }
        })
    }
}

#[derive(Debug)]
pub struct MapObjective {
    pub kind: MapObjectiveKind,
    pub hidden: bool,
    pub details: Option<String>,
    pub completion_logic_code: Option<String>,
    pub flags_added: Vec<String>,
    pub flags_removed: Vec<String>,
    pub markers: Vec<ObjectiveMarker>,
    pub parents: Vec<ObjectiveRef>,
    /// Temporary links built by MapObjective.child, consumed by flatten.
    children: Vec<ObjectiveRef>,
    pub editor_x: i32,
    pub editor_y: i32,
    completed: bool,
    dep_finished: bool,
}
impl MapObjective {
    pub fn new(kind: MapObjectiveKind) -> Self {
        Self {
            kind,
            hidden: false,
            details: None,
            completion_logic_code: None,
            flags_added: Vec::new(),
            flags_removed: Vec::new(),
            markers: Vec::new(),
            parents: Vec::with_capacity(2),
            children: Vec::with_capacity(2),
            editor_x: -999,
            editor_y: -999,
            completed: false,
            dep_finished: false,
        }
    }
    pub fn is_completed(&self) -> bool {
        self.completed
    }
    pub fn set_completed_from_save(&mut self, value: bool) {
        self.completed = value;
    }
    pub fn type_name_key(&self) -> String {
        format!("objective.{}.name", self.kind.type_name().to_lowercase())
    }
}

/// A reference to the one original MapObjective body. Editor sequences and the
/// executor have independent membership but share these object references.
#[derive(Clone)]
pub struct ObjectiveRef(Rc<ObjectiveNode>);

struct ObjectiveNode {
    object_id: u64,
    body: RefCell<MapObjective>,
}

static NEXT_OBJECTIVE_OBJECT: AtomicU64 = AtomicU64::new(0);
thread_local! {
    // Weak bookkeeping only. This list is not an additional owner of a body.
    static OBJECTIVE_OBJECTS: RefCell<Vec<Weak<ObjectiveNode>>> = const { RefCell::new(Vec::new()) };
}

impl ObjectiveRef {
    pub fn new(objective: MapObjective) -> Self {
        let node = Rc::new(ObjectiveNode {
            object_id: NEXT_OBJECTIVE_OBJECT.fetch_add(1, Ordering::Relaxed),
            body: RefCell::new(objective),
        });
        OBJECTIVE_OBJECTS.with(|objects| objects.borrow_mut().push(Rc::downgrade(&node)));
        Self(node)
    }
    pub fn object_id(&self) -> u64 {
        self.0.object_id
    }
    pub fn borrow(&self) -> Ref<'_, MapObjective> {
        self.0.body.borrow()
    }
    pub fn borrow_mut(&self) -> RefMut<'_, MapObjective> {
        self.0.body.borrow_mut()
    }
    pub fn child(self, child: ObjectiveRef) -> Self {
        child.borrow_mut().parents.push(self.clone());
        self.borrow_mut().children.push(child);
        self
    }
    pub fn parent(self, parent: ObjectiveRef) -> Self {
        self.borrow_mut().parents.push(parent);
        self
    }
    pub fn details(self, details: Option<String>) -> Self {
        self.borrow_mut().details = details;
        self
    }
    pub fn flags_added(self, flags: Vec<String>) -> Self {
        self.borrow_mut().flags_added = flags;
        self
    }
    pub fn flags_removed(self, flags: Vec<String>) -> Self {
        self.borrow_mut().flags_removed = flags;
        self
    }
    pub fn markers(self, markers: Vec<ObjectiveMarker>) -> Self {
        self.borrow_mut().markers = markers;
        self
    }
    pub fn dependency_finished(&self) -> bool {
        {
            let objective = self.borrow();
            if objective.dep_finished {
                return true;
            }
            if objective.parents.iter().any(|parent| !parent.borrow().completed) {
                return false;
            }
        }
        self.borrow_mut().dep_finished = true;
        true
    }
    pub fn qualified(&self) -> bool {
        let completed = self.borrow().completed;
        !completed && self.dependency_finished()
    }
}
impl fmt::Debug for ObjectiveRef {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output
            .debug_tuple("ObjectiveRef")
            .field(&self.object_id())
            .finish()
    }
}
impl PartialEq for ObjectiveRef {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}
impl Eq for ObjectiveRef {}
impl Hash for ObjectiveRef {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.object_id().hash(state);
    }
}

/// Collect unreachable parent/child cycles at a scene/frame boundary.
/// All objective borrows must have ended before this call. Membership, dialog
/// queries and callback captures root their original objects by owning handles.
pub fn collect_map_objectives() {
    let objects = OBJECTIVE_OBJECTS.with(|objects| {
        objects
            .borrow()
            .iter()
            .filter_map(Weak::upgrade)
            .collect::<Vec<_>>()
    });
    let indices = objects
        .iter()
        .enumerate()
        .map(|(index, object)| (object.object_id, index))
        .collect::<HashMap<_, _>>();
    let mut incoming = vec![0usize; objects.len()];
    let edges = objects
        .iter()
        .map(|object| {
            let body = object.body.borrow();
            body.parents
                .iter()
                .chain(&body.children)
                .map(|linked| {
                    let index = indices[&linked.object_id()];
                    incoming[index] += 1;
                    index
                })
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    let mut reachable = vec![false; objects.len()];
    let mut pending = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        // Exactly one temporary Rc belongs to this collection pass.
        if Rc::strong_count(object) > incoming[index] + 1 {
            reachable[index] = true;
            pending.push(index);
        }
    }
    while let Some(index) = pending.pop() {
        for &linked in &edges[index] {
            if !reachable[linked] {
                reachable[linked] = true;
                pending.push(linked);
            }
        }
    }
    for (index, object) in objects.iter().enumerate() {
        if !reachable[index] {
            let mut body = object.body.borrow_mut();
            body.parents.clear();
            body.children.clear();
        }
    }
    drop(objects);
    OBJECTIVE_OBJECTS.with(|objects| {
        objects
            .borrow_mut()
            .retain(|object| object.strong_count() != 0)
    });
}

/// The original Seq object. Capturing this handle keeps that same membership
/// container even when Rules is later assigned another MapObjectives executor.
#[derive(Clone, Debug, Default)]
pub struct ObjectiveMembership(Rc<RefCell<Vec<ObjectiveRef>>>);
impl ObjectiveMembership {
    pub fn new(all: Vec<ObjectiveRef>) -> Self {
        Self(Rc::new(RefCell::new(all)))
    }
    pub fn all(&self) -> Ref<'_, [ObjectiveRef]> {
        Ref::map(self.0.borrow(), Vec::as_slice)
    }
    pub fn len(&self) -> usize {
        self.0.borrow().len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.borrow().is_empty()
    }
    pub fn get_ref(&self, index: i32) -> Option<ObjectiveRef> {
        self.0.borrow().get(index as usize).cloned()
    }
    pub fn set_all(&self, all: Vec<ObjectiveRef>) {
        *self.0.borrow_mut() = all;
    }
    pub fn add_ref(&self, objective: ObjectiveRef) -> usize {
        let mut all = self.0.borrow_mut();
        let index = all.len();
        all.push(objective);
        index
    }
    pub fn clear(&self) {
        self.0.borrow_mut().clear();
    }
    pub fn index_of(&self, reference: &ObjectiveRef) -> Option<usize> {
        self.0.borrow().iter().position(|entry| entry == reference)
    }
}

#[derive(Debug, Default)]
pub struct MapObjectives {
    membership: ObjectiveMembership,
}
// Rules.copy uses the JSON object-copy boundary. Keep that existing deep-copy
// meaning for Rules' derived Clone; an editor copies membership explicitly with
// all().to_vec(), which clones ObjectiveRef handles rather than these bodies.
impl Clone for MapObjectives {
    fn clone(&self) -> Self {
        let original = self.all();
        let all = original
            .iter()
            .map(|reference| {
                let source = reference.borrow();
                ObjectiveRef::new(MapObjective {
                    kind: source.kind.clone(),
                    hidden: source.hidden,
                    details: source.details.clone(),
                    completion_logic_code: source.completion_logic_code.clone(),
                    flags_added: source.flags_added.clone(),
                    flags_removed: source.flags_removed.clone(),
                    markers: source.markers.clone(),
                    parents: Vec::new(),
                    children: Vec::new(),
                    editor_x: source.editor_x,
                    editor_y: source.editor_y,
                    completed: source.completed,
                    dep_finished: false,
                })
            })
            .collect::<Vec<_>>();
        for (index, source) in original.iter().enumerate() {
            let parents = source
                .borrow()
                .parents
                .iter()
                .filter_map(|parent| {
                    original
                        .iter()
                        .position(|entry| entry == parent)
                        .map(|parent_index| all[parent_index].clone())
                })
                .collect();
            all[index].borrow_mut().parents = parents;
        }
        Self::from_refs(all)
    }
}

impl MapObjectives {
    pub fn new(all: Vec<MapObjective>) -> Self {
        Self::from_refs(all.into_iter().map(ObjectiveRef::new).collect())
    }
    pub fn from_refs(all: Vec<ObjectiveRef>) -> Self {
        Self::from_membership(ObjectiveMembership::new(all))
    }
    pub fn from_membership(membership: ObjectiveMembership) -> Self {
        Self { membership }
    }
    pub fn membership(&self) -> ObjectiveMembership {
        self.membership.clone()
    }
    pub fn all(&self) -> Ref<'_, [ObjectiveRef]> {
        self.membership.all()
    }
    pub fn bind_texture_buildings(&self, world: &crate::core::World) {
        for objective in self.all().iter() {
            for marker in &mut objective.borrow_mut().markers {
                marker.bind_texture_building(world);
            }
        }
    }
    pub fn into_all(self) -> Vec<ObjectiveRef> {
        // Return a separate Seq of references, not a drain of a captured Seq.
        let all = self.all().to_vec();
        all
    }
    /// MapObjectivesDialog.hidden applies to its captured original Seq handle.
    pub fn set_all(&mut self, all: Vec<ObjectiveRef>) {
        self.membership.set_all(all);
    }
    pub fn get_ref(&self, index: i32) -> Option<ObjectiveRef> {
        self.membership.get_ref(index)
    }
    pub fn get(&self, index: i32) -> Option<ObjectiveRef> {
        self.get_ref(index)
    }
    pub fn get_mut(&mut self, index: i32) -> Option<ObjectiveRef> {
        self.get_ref(index)
    }
    pub fn add(&mut self, objective: MapObjective) -> usize {
        self.add_ref(ObjectiveRef::new(objective))
    }
    pub fn add_ref(&mut self, objective: ObjectiveRef) -> usize {
        for child in &objective.borrow().children {
            self.add_ref(child.clone());
        }
        objective.borrow_mut().children.clear();
        self.membership.add_ref(objective)
    }
    pub fn clear(&mut self) {
        self.membership.clear();
    }
    pub fn qualified(&self, index: usize) -> bool {
        self.membership.get_ref(index as i32).unwrap().qualified()
    }
    /// Seq.each consults the current length and qualification at each step.
    /// A completion callback can change either before the next item is visited.
    pub fn running_refs(&self) -> impl Iterator<Item = (usize, ObjectiveRef)> + '_ {
        let mut cursor = 0;
        std::iter::from_fn(move || loop {
            let index = cursor;
            let reference = self.membership.get_ref(index as i32)?;
            cursor += 1;
            if reference.qualified() {
                return Some((index, reference));
            }
        })
    }
    pub fn any(&self) -> bool {
        // Seq.count visits every objective, including qualification's cached flag.
        self.running_refs().count() > 0
    }
    pub fn running(&self) -> Vec<usize> {
        self.running_refs().map(|(index, _)| index).collect()
    }
    pub fn update(
        &mut self,
        context: &mut impl MapObjectiveUpdateContext,
        delta: f32,
        client: bool,
    ) -> std::io::Result<()> {
        for (_, reference) in self.running_refs() {
            let complete = reference.borrow_mut().kind.update(context, delta);
            if complete && !client {
                let index = self
                    .membership
                    .index_of(&reference)
                    .map_or(-1, |index| index as i32);
                context.complete_objective(index)?;
            }
        }
        Ok(())
    }
    pub fn complete(
        &mut self,
        index: i32,
        context: &mut impl MapObjectiveUpdateContext,
    ) -> std::io::Result<()> {
        context.complete_objective(index)
    }
}

pub trait MapObjectiveUpdateContext {
    fn unlocked(&self, content: &ContentValue) -> bool;
    fn core_items(&self, item: ContentId) -> i32;
    fn stats(&self) -> &GameStats;
    fn unit_count(&self, unit: ContentId) -> i32;
    fn timer_multiplier(&self) -> f32;
    fn building_at(&self, x: i32, y: i32) -> Option<(TeamId, ContentRef)>;
    fn wave_core_count(&self) -> usize;
    fn headless(&self) -> bool;
    fn selected_commanded_unit(&self) -> bool;
    fn flags(&self) -> &HashSet<String>;
    fn complete_objective(&mut self, index: i32) -> std::io::Result<()>;
}

pub trait MapObjectiveContext {
    fn core_items(&self, item: ContentId) -> i32;
    fn stats(&self) -> &GameStats;
    fn unit_count(&self, unit: ContentId) -> i32;
    fn timer_multiplier(&self) -> f32;
    fn building_at(&self, x: i32, y: i32) -> Option<(TeamId, ContentRef)>;
    fn content_emoji(&self, content: &ContentValue) -> &str;
    fn content_localized_name(&self, content: &ContentValue) -> String;
    fn map_locale(&self, key: &str) -> Option<&str>;
    fn format(&self, key: &str, args: &[String]) -> String;
    fn format_raw(&self, template: &str, args: &[String]) -> Result<String, String>;
}
