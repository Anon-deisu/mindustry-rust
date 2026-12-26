// Source: core/src/mindustry/ai/ItemUnitStance.java
use super::unit_stance::{UnitStance, UnitStances};
use crate::{
    ContentId,
    type_::Item,
    ui::{Bundle, styles::Drawable},
};

#[derive(Clone, Debug)]
pub struct ItemUnitStance {
    pub stance: UnitStance,
    /// ID of the shared live item, not a copy of its localized name or icon.
    pub item: ContentId,
}
impl ItemUnitStance {
    pub fn new(id: ContentId, name: String, item: &Item, mine_auto: &UnitStance) -> Self {
        let mut stance = UnitStance::new(id, name, format!("item-{}", item.name), None, true);
        stance.incompatible_stances.push(mine_auto.id);
        stance
            .incompatible_stances
            .extend_from_slice(&mine_auto.incompatible_stances);
        Self {
            stance,
            item: item.id,
        }
    }

    pub fn get_by_item(stances: &UnitStances, item: Option<ContentId>) -> Option<&Self> {
        stances.get_by_item(item)
    }

    pub fn all(stances: &UnitStances) -> impl ExactSizeIterator<Item = &Self> {
        stances.item_stances()
    }

    pub fn localized(&self, bundle: &Bundle, items: &[Item]) -> String {
        bundle.format("stance.mine", &[&items[self.item as usize].localized_name])
    }

    pub fn get_icon(&self, items: &[Item]) -> Drawable {
        Drawable::Region(
            items[self.item as usize]
                .ui_icon
                .as_ref()
                .expect("Item UI icons are loaded before drawing item stances")
                .clone(),
        )
    }
}
impl std::ops::Deref for ItemUnitStance {
    type Target = UnitStance;
    fn deref(&self) -> &Self::Target {
        &self.stance
    }
}
impl std::ops::DerefMut for ItemUnitStance {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.stance
    }
}
impl std::fmt::Display for ItemUnitStance {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.stance, f)
    }
}
