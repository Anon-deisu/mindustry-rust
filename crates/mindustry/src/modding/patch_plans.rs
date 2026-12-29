// Source: core/src/mindustry/mod/DataPatcher.java
// Source: core/src/mindustry/world/blocks/units/UnitFactory.java
// Source: core/src/mindustry/world/blocks/units/Reconstructor.java
// Source: core/src/mindustry/world/blocks/units/UnitAssembler.java
// Source: core/src/mindustry/type/PayloadStack.java
use super::{
    block_content::units::{assembler_plan, factory_plan, payload_stack, upgrade},
    data_patcher::PatchTarget,
    patch_fields::{Field, RequirementMember, Stored, array, index, payload_content, string},
};
use crate::{
    ContentId,
    content::ContentRegistry,
    ctype::{ContentKey, ContentType},
    io::json_reader::Jval,
    type_::{ItemStack, LiquidStack, PayloadStack},
    world::{
        blocks::{
            payloads::PayloadContent,
            units::{AssemblerUnitPlan, UnitPlan},
        },
        consumers::{
            RequirementArray, RequirementRef, empty_item_requirements, empty_liquid_requirements,
        },
    },
};

pub(crate) enum PlanField<'a> {
    Factories(&'a mut Vec<UnitPlan>),
    Factory(&'a mut UnitPlan),
    Assemblers(&'a mut Vec<AssemblerUnitPlan>),
    Assembler(&'a mut AssemblerUnitPlan),
    Upgrades(&'a mut Vec<[ContentId; 2]>),
    Upgrade(&'a mut [ContentId; 2]),
    ItemReq(&'a mut RequirementArray<ItemStack>),
    LiquidReq(&'a mut RequirementArray<LiquidStack>),
    Payloads(&'a mut RequirementArray<PayloadStack>),
    PayloadEntry(&'a mut RequirementArray<PayloadStack>, usize),
    PayloadField(RequirementRef<PayloadStack>, RequirementMember),
}

#[derive(Clone)]
pub(crate) enum PlanSnapshot {
    Factories(Vec<UnitPlan>),
    Factory(UnitPlan),
    Assemblers(Vec<AssemblerUnitPlan>),
    Assembler(AssemblerUnitPlan),
    Upgrades(Vec<[ContentId; 2]>),
    Upgrade([ContentId; 2]),
    Payloads(RequirementArray<PayloadStack>),
    PayloadEntry(
        RequirementArray<PayloadStack>,
        usize,
        RequirementRef<PayloadStack>,
    ),
    PayloadItem(RequirementRef<PayloadStack>, PayloadContent),
    PayloadAmount(RequirementRef<PayloadStack>, i32),
}

impl PlanSnapshot {
    // Keep the actual Seq entry and stack even if the entire plan is
    // replaced later. Dynamic consumers may still hold these objects.
    pub(super) fn restore_payload_receiver(&self) -> bool {
        match self {
            Self::PayloadEntry(seq, i, stack) => seq.borrow_mut()[*i] = stack.clone(),
            Self::PayloadItem(stack, item) => stack.borrow_mut().item = item.clone(),
            Self::PayloadAmount(stack, amount) => stack.borrow_mut().amount = *amount,
            _ => return false,
        }
        true
    }
}

fn read_many<T>(
    values: &[Jval],
    registry: &ContentRegistry,
    read: fn(&Jval, &ContentRegistry) -> Result<T, String>,
) -> Result<Vec<T>, String> {
    values.iter().map(|v| read(v, registry)).collect()
}

impl<'a> PlanField<'a> {
    pub(super) fn nested(&self) -> bool {
        !matches!(self, Self::PayloadField(..))
    }

    pub(super) fn content_target(&self) -> Option<PatchTarget> {
        let Self::PayloadField(stack, RequirementMember::Content) = self else {
            return None;
        };
        Some(match &stack.borrow().item {
            PayloadContent::Block(block) => PatchTarget::Block(block.clone()),
            PayloadContent::Unit(id) => PatchTarget::Other(ContentKey {
                content_type: ContentType::Unit,
                id: *id,
            }),
            PayloadContent::Other(key) => PatchTarget::Other(*key),
        })
    }

    pub(super) fn child(self, name: &str, registry: &ContentRegistry) -> Result<Field<'a>, String> {
        Ok(match self {
            Self::Factories(plans) => {
                let i = index(name, plans.len())?;
                Field::Plans(Self::Factory(&mut plans[i]))
            }
            Self::Assemblers(plans) => {
                let i = index(name, plans.len())?;
                Field::Plans(Self::Assembler(&mut plans[i]))
            }
            Self::Upgrades(upgrades) => {
                let i = index(name, upgrades.len())?;
                Field::Plans(Self::Upgrade(&mut upgrades[i]))
            }
            Self::Upgrade(pair) => {
                let i = index(name, pair.len())?;
                Field::Content(&mut pair[i], ContentType::Unit)
            }
            Self::Factory(plan) => match name {
                "unit" => Field::Content(&mut plan.unit, ContentType::Unit),
                "time" => Field::F32(&mut plan.time),
                "requirements" => Field::RequiredItems(&mut plan.requirements),
                _ => return Err(format!("Unknown UnitPlan field '{name}'")),
            },
            Self::Assembler(plan) => match name {
                "unit" => Field::Content(&mut plan.unit, ContentType::Unit),
                "time" => Field::F32(&mut plan.time),
                "requirements" => Field::Plans(Self::Payloads(&mut plan.requirements)),
                "itemReq" => Field::Plans(Self::ItemReq(&mut plan.item_req)),
                "liquidReq" => Field::Plans(Self::LiquidReq(&mut plan.liquid_req)),
                _ => return Err(format!("Unknown AssemblerUnitPlan field '{name}'")),
            },
            Self::ItemReq(items) => return Field::RequiredItems(items).child(name, registry),
            Self::LiquidReq(liquids) => {
                return Field::RequiredLiquids(liquids).child(name, registry);
            }
            Self::Payloads(seq) => {
                let i = index(name, seq.len())?;
                Field::Plans(Self::PayloadEntry(seq, i))
            }
            Self::PayloadEntry(seq, i) => {
                let member = match name {
                    "item" => RequirementMember::Content,
                    "amount" => RequirementMember::Amount,
                    _ => return Err(format!("Unknown PayloadStack field '{name}'")),
                };
                Field::Plans(Self::PayloadField(seq.borrow()[i].clone(), member))
            }
            Self::PayloadField(..) => return Err(format!("Cannot resolve '{name}' on a scalar")),
        })
    }

    // The original '+' and index setters save a shallow copy of the parent
    // sequence. Direct assignment to the parent instead retains the old object.
    pub(super) fn requirement_parent_snapshot(&self) -> Option<Stored> {
        Some(match self {
            Self::Assemblers(plans) => {
                // Rust stores plans by value. A subsequent requirements.+
                // mutates a Seq in place, so the earlier plans.+ resetter
                // must not reintroduce that appended payload on unapply.
                let mut previous = (**plans).clone();
                for plan in &mut previous {
                    let entries = plan.requirements.borrow().clone();
                    plan.requirements = RequirementArray::from_refs(entries);
                }
                Stored::Plans(PlanSnapshot::Assemblers(previous))
            }
            Self::ItemReq(items) => {
                Stored::RequiredItems(RequirementArray::from_refs(items.borrow().clone()))
            }
            Self::LiquidReq(liquids) => {
                Stored::RequiredLiquids(RequirementArray::from_refs(liquids.borrow().clone()))
            }
            Self::Payloads(seq) => Stored::Plans(PlanSnapshot::Payloads(
                RequirementArray::from_refs(seq.borrow().clone()),
            )),
            _ => return None,
        })
    }

    pub(super) fn snapshot(&self) -> Stored {
        use PlanSnapshot as S;
        Stored::Plans(match self {
            Self::Factories(v) => S::Factories((**v).clone()),
            Self::Factory(v) => S::Factory((**v).clone()),
            Self::Assemblers(v) => S::Assemblers((**v).clone()),
            Self::Assembler(v) => S::Assembler((**v).clone()),
            Self::Upgrades(v) => S::Upgrades((**v).clone()),
            Self::Upgrade(v) => S::Upgrade(**v),
            Self::ItemReq(v) => return Stored::RequiredItems((**v).clone()),
            Self::LiquidReq(v) => return Stored::RequiredLiquids((**v).clone()),
            Self::Payloads(v) => S::Payloads((**v).clone()),
            Self::PayloadEntry(seq, i) => {
                S::PayloadEntry((**seq).clone(), *i, seq.borrow()[*i].clone())
            }
            Self::PayloadField(stack, RequirementMember::Content) => {
                S::PayloadItem(stack.clone(), stack.borrow().item.clone())
            }
            Self::PayloadField(stack, RequirementMember::Amount) => {
                S::PayloadAmount(stack.clone(), stack.borrow().amount)
            }
        })
    }

    pub(super) fn restore(self, previous: Stored) -> Result<(), String> {
        use PlanSnapshot as S;
        match (self, previous) {
            (Self::Factories(v), Stored::Plans(S::Factories(p))) => *v = p,
            (Self::Factory(v), Stored::Plans(S::Factory(p))) => *v = p,
            (Self::Assemblers(v), Stored::Plans(S::Assemblers(p))) => *v = p,
            (Self::Assembler(v), Stored::Plans(S::Assembler(p))) => *v = p,
            (Self::Upgrades(v), Stored::Plans(S::Upgrades(p))) => *v = p,
            (Self::Upgrade(v), Stored::Plans(S::Upgrade(p))) => *v = p,
            (Self::ItemReq(v), Stored::RequiredItems(p)) => *v = p,
            (Self::LiquidReq(v), Stored::RequiredLiquids(p)) => *v = p,
            (Self::Payloads(v), Stored::Plans(S::Payloads(p))) => *v = p,
            _ => return Err("Reset record does not match the unit plan field".into()),
        }
        Ok(())
    }

    pub(super) fn assign(self, value: &Jval, registry: &ContentRegistry) -> Result<(), String> {
        match self {
            Self::Factories(v) => *v = read_many(array(value)?, registry, factory_plan)?,
            Self::Factory(v) => *v = factory_plan(value, registry)?,
            Self::Assemblers(v) => *v = read_many(array(value)?, registry, assembler_plan)?,
            Self::Assembler(v) => *v = assembler_plan(value, registry)?,
            Self::Upgrades(v) => *v = read_many(array(value)?, registry, upgrade)?,
            Self::Upgrade(v) => *v = upgrade(value, registry)?,
            Self::ItemReq(v) if matches!(value, Jval::Null) => *v = empty_item_requirements(),
            Self::LiquidReq(v) if matches!(value, Jval::Null) => *v = empty_liquid_requirements(),
            Self::ItemReq(v) => Field::RequiredItems(v).assign(value, registry)?,
            Self::LiquidReq(v) => Field::RequiredLiquids(v).assign(value, registry)?,
            Self::Payloads(v) => {
                *v = match value {
                    Jval::Null => RequirementArray::new(Vec::new()),
                    _ => RequirementArray::new(read_many(array(value)?, registry, payload_stack)?),
                };
            }
            Self::PayloadEntry(seq, i) => {
                seq.borrow_mut()[i] = RequirementRef::new(payload_stack(value, registry)?);
            }
            Self::PayloadField(stack, RequirementMember::Content) => {
                stack.borrow_mut().item = payload_content(&string(value)?, registry)?;
            }
            Self::PayloadField(stack, RequirementMember::Amount) => {
                Field::I32(&mut stack.borrow_mut().amount).assign(value, registry)?;
            }
        }
        Ok(())
    }

    pub(super) fn append(
        self,
        value: &Jval,
        values: &[Jval],
        registry: &ContentRegistry,
    ) -> Result<(), String> {
        match self {
            Self::Factories(v) => v.extend(read_many(values, registry, factory_plan)?),
            Self::Assemblers(v) => v.extend(read_many(values, registry, assembler_plan)?),
            Self::Upgrades(v) => v.extend(read_many(values, registry, upgrade)?),
            Self::ItemReq(v) => Field::RequiredItems(v).append(value, registry)?,
            Self::LiquidReq(v) => Field::RequiredLiquids(v).append(value, registry)?,
            Self::Payloads(v) => {
                // Unlike ItemStack[] and LiquidStack[], this is a mutable Seq.
                let added = read_many(values, registry, payload_stack)?;
                v.borrow_mut()
                    .extend(added.into_iter().map(RequirementRef::new));
            }
            _ => return Err("Unit plan field is not a sequence".into()),
        }
        Ok(())
    }
}
