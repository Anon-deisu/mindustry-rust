// Source: core/src/mindustry/mod/ContentParser.java (BulletType and MassDriverBolt)
// Source: core/src/mindustry/mod/DataPatcher.java (created / assignValue)
use crate::{
    ContentId, content::{ContentRegistry, bullets::Bullets}, ctype::ContentType,
    entities::{CombatWorld, UnitWorld, bullet::*},
    io::json_reader::Jval,
    modding::{
        block_class_map::CLASSES, content_parser::read_field, declared_assets::DeclaredReadAssets,
        patch_fields::{Field, PatchObject, array, builtin_bullet, payload_content, resource_ref, string},
    },
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Phase { Mod, Map, Patch }

/// A field may be borrowed from combat.bullet_types itself. Assign the indices
/// in constructor order, then move the actual bodies into that same vector once
/// the receiver borrow ends. No temporary BulletType is registered.
pub(crate) struct BulletReads {
    phase: Phase,
    special: Option<Bullets>,
    next: usize,
    bodies: Vec<(usize, BulletDefinition)>,
    init: Vec<usize>,
}

impl BulletReads {
    pub(crate) fn new(combat: &CombatWorld, phase: Phase) -> Self {
        Self {
            phase, special: combat.special_bullets, next: combat.bullet_types.len(),
            bodies: Vec::new(), init: Vec::new(),
        }
    }

    pub(crate) fn publish(mut self, combat: &mut CombatWorld, registry: &mut ContentRegistry) -> Vec<usize> {
        // Nested readFields finishes children before the parent, whereas
        // Content.handleContent ran when the parent constructor was entered.
        self.bodies.sort_by_key(|(id, _)| *id);
        registry.bind_bullets(self.bodies.into_iter().map(|(_, body)| combat.allocate_definition(body)));
        self.init
    }
}

pub(crate) fn initialize(
    ids: &[usize], combat: &mut CombatWorld, units: Option<&UnitWorld>, registry: &ContentRegistry,
) -> Result<(), String> {
    let needs_unit_range = ids.iter().any(|&id| {
        let bullet = &combat.bullet_types[id];
        bullet.spawn_unit.is_some() || bullet.despawn_unit.is_some()
    });
    if !ids.is_empty() && units.is_none() {
        return Err("BulletType range requires the canonical UnitWorld".into());
    }
    for &id in ids {
        combat.initialize_definition(id, |reference| {
            let unit = units.unwrap().resolve_unit_type(reference);
            unit.lifetime * unit.speed
        }, registry);
    }
    Ok(())
}

impl Field<'_> {
    pub(crate) fn bullet_field(&self) -> bool {
        matches!(self,
            Self::MassDriverBoltRef(_) | Self::Content(_, ContentType::Bullet)
            | Self::OptionalContent(_, ContentType::Bullet) | Self::ContentVec(_, ContentType::Bullet)
            | Self::ResourceBulletMap(..) | Self::ResourceBulletEntry(..) | Self::UnlockableBulletMap(_)
            | Self::UnlockableBulletEntry(..) | Self::ContentMapEntry(_, _, ContentType::Bullet))
    }
}

impl DeclaredReadAssets<'_> {
    pub(crate) fn assign_bullet(
        &mut self, field: Field<'_>, value: &Jval, registry: &ContentRegistry, warnings: &mut Vec<String>,
    ) -> Result<(), String> {
        match field {
            Field::MassDriverBoltRef(slot) => *slot = self.read_bullet(value, true, registry, warnings)?,
            Field::Content(slot, ContentType::Bullet) => *slot = self.read_bullet(value, false, registry, warnings)?,
            Field::OptionalContent(slot, ContentType::Bullet) =>
                *slot = if matches!(value, Jval::Null) { None } else {
                    Some(self.read_bullet(value, false, registry, warnings)?)
                },
            Field::ContentVec(slots, ContentType::Bullet) =>
                *slots = self.read_bullet_array(array(value)?, registry, warnings)?,
            Field::ResourceBulletMap(map, kind) => {
                let Jval::Object(fields) = value else { return Err("Expected ammoTypes object".into()) };
                let mut entries = Vec::new();
                for (name, child) in fields {
                    let key = resource_ref(&Jval::String(name.clone()), kind, registry)?;
                    let id = self.read_bullet(child, false, registry, warnings)?;
                    insert(&mut entries, key, id);
                }
                *map = entries;
            }
            Field::UnlockableBulletMap(map) => {
                let Jval::Object(fields) = value else { return Err("Expected ammoTypes object".into()) };
                let mut entries = Vec::new();
                for (name, child) in fields {
                    let key = payload_content(name, registry)?;
                    let id = self.read_bullet(child, false, registry, warnings)?;
                    insert(&mut entries, key, id);
                }
                *map = entries;
            }
            Field::ResourceBulletEntry(map, key) => self.patch_entry(map, key, value, registry, warnings)?,
            Field::UnlockableBulletEntry(map, key) => self.patch_entry(map, key, value, registry, warnings)?,
            Field::ContentMapEntry(map, key, ContentType::Bullet) => self.patch_entry(map, key, value, registry, warnings)?,
            _ => unreachable!("bullet_field dispatch"),
        }
        Ok(())
    }

    fn patch_entry<K: PartialEq>(
        &mut self, map: &mut Vec<(K, ContentId)>, key: K, value: &Jval,
        registry: &ContentRegistry, warnings: &mut Vec<String>,
    ) -> Result<(), String> {
        if matches!(value, Jval::String(name) if name == "-") {
            if let Some(index) = map.iter().position(|entry| entry.0 == key) {
                map.remove(index);
            }
        } else {
            insert(map, key, self.read_bullet(value, false, registry, warnings)?);
        }
        Ok(())
    }

    pub(crate) fn read_bullet_array(
        &mut self, values: &[Jval], registry: &ContentRegistry, warnings: &mut Vec<String>,
    ) -> Result<Vec<ContentId>, String> {
        values.iter().map(|child| self.read_bullet(child, false, registry, warnings)).collect()
    }

    fn read_bullet(
        &mut self, value: &Jval, mass_driver: bool, registry: &ContentRegistry, warnings: &mut Vec<String>,
    ) -> Result<ContentId, String> {
        let (phase, special, mut id) = {
            let reads = self.bullets.as_ref().ok_or("Bullet fields require the live CombatWorld")?;
            (reads.phase, reads.special, reads.next)
        };
        let multi_array = !mass_driver && matches!(value, Jval::Array(_));
        let mut body = match (mass_driver, value) {
            (true, _) => BulletDefinition::MassDriver(MassDriverBolt::new(registry)),
            (false, Jval::String(name)) => return builtin_bullet(name, special),
            (false, Jval::Array(values)) => {
                // The Java varargs constructor runs after its argument array.
                let children = self.read_bullet_array(values, registry, warnings)?;
                BulletDefinition::Multi(MultiBulletType::new(children, registry))
            }
            (false, _) => construct(value, phase == Phase::Mod, registry, warnings)?,
        };
        if multi_array {
            // Constructor argument bullets precede their MultiBulletType owner.
            let reads = self.bullets.as_mut().unwrap();
            id = reads.next;
            reads.next += 1;
            reads.bodies.push((id, body));
            reads.init.push(id);
            return Ok(id as ContentId);
        }

        // BulletType() registers itself before readFields constructs children.
        // MultiBulletType(BulletType[]) above registers after its arguments.
        {
            let reads = self.bullets.as_mut().unwrap();
            id = reads.next;
            reads.next += 1;
        }
        let result = self.read_bullet_fields(&mut body, value, mass_driver, registry, warnings);
        {
            let reads = self.bullets.as_mut().unwrap();
            reads.bodies.push((id, body));
        }
        result?;
        // MassDriverBolt.classParser also returns a Content object to listeners.
        self.bullets.as_mut().unwrap().init.push(id);
        Ok(id as ContentId)
    }

    fn read_bullet_fields(
        &mut self, body: &mut BulletDefinition, value: &Jval, mass_driver: bool,
        registry: &ContentRegistry, warnings: &mut Vec<String>,
    ) -> Result<(), String> {
        let Jval::Object(fields) = value else { return Err("Expected a bullet object".into()) };
        let mut remove_type = !mass_driver;
        for (name, value) in fields {
            if remove_type && name.eq_ignore_ascii_case("type") {
                remove_type = false;
                continue;
            }
            // MassDriverBolt has a fixed class; its reader does not strip type.
            if name.eq_ignore_ascii_case("research") { continue; }
            let field = match body.field(&name.replace(' ', "_")) {
                Ok(field) => field,
                Err(error) if error.starts_with("Unknown or not-yet-mapped BulletType field") => {
                    warnings.push(error);
                    continue;
                }
                Err(error) => return Err(error),
            };
            read_field(field, value, registry, self, warnings)?;
        }
        Ok(())
    }
}

fn insert<K: PartialEq>(map: &mut Vec<(K, ContentId)>, key: K, id: ContentId) {
    if let Some(entry) = map.iter_mut().find(|entry| entry.0 == key) {
        entry.1 = id;
    } else {
        map.push((key, id));
    }
}

fn construct(
    value: &Jval, allow_class_resolution: bool, registry: &ContentRegistry, warnings: &mut Vec<String>,
) -> Result<BulletDefinition, String> {
    let raw = if let Jval::Object(fields) = value {
        fields.iter().find(|(k, _)| k.eq_ignore_ascii_case("type")).map(|(_, v)| v)
    } else { None };
    let name = match raw {
        Some(value @ (Jval::String(_) | Jval::Number(_) | Jval::Bool(_))) => string(value)?,
        _ => "basic".to_owned(),
    };
    let mut chars = name.chars();
    let capitalized = match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    };
    let alternate = format!("{capitalized}BulletType");
    let class = CLASSES.iter().find(|(simple, _)| *simple == alternate)
        .or_else(|| CLASSES.iter().find(|(simple, _)| *simple == capitalized))
        .or_else(|| allow_class_resolution.then(|| CLASSES.iter().find(|(_, qualified)| *qualified == name)).flatten());
    let simple = match class {
        Some((simple, _)) => *simple,
        None => {
            warnings.push(format!("No type '{name}' found, defaulting to type 'BasicBulletType'"));
            "BasicBulletType"
        }
    };
    macro_rules! constructors {
        ($($ty:ident),+ $(,)?) => {
            match simple {
                $(stringify!($ty) => Ok($ty::with_defaults(registry).into()),)+
                _ => Err(format!("Class '{simple}' is not a BulletType")),
            }
        };
    }
    constructors!(
        BulletType, BasicBulletType, BombBulletType, MissileBulletType, LaserBoltBulletType,
        ArtilleryBulletType, FireBulletType, SpaceLiquidBulletType, LightningBulletType,
        LaserBulletType, LiquidBulletType, FlakBulletType, EmptyBulletType, ExplosionBulletType,
        ShrapnelBulletType, ContinuousBulletType, ContinuousLaserBulletType, ContinuousFlameBulletType,
        RailBulletType, InterceptorBulletType, PointBulletType, PointLaserBulletType, MultiBulletType,
        SapBulletType, EmpBulletType, MassDriverBolt,
    )
}
