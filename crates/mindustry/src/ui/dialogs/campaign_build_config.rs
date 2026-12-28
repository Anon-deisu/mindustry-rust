// Source: core/src/mindustry/world/blocks/campaign/LaunchPad.java (buildConfiguration, display)
// Source: core/src/mindustry/world/blocks/campaign/LandingPad.java (buildConfiguration, display)
// Source: core/src/mindustry/world/blocks/campaign/Accelerator.java (buildConfiguration)
use super::research_dialog::CampaignView;
use crate::{
    ContentId,
    arc::settings::Settings,
    content::{ContentRegistry, Planets},
    core::Logic,
    type_::SectorId,
};
use std::io;

#[derive(Clone, Debug, PartialEq)]
pub enum CampaignBuildConfigCommand {
    ConfigureAccelerator,
    ChooseLaunchDestination {
        source: SectorId,
    },
    AcceleratorLaunch {
        source: SectorId,
        candidates: Vec<ContentId>,
    },
    RedirectExports,
}
#[derive(Clone, Debug, PartialEq)]
pub struct CampaignBuildAction {
    pub label: String,
    pub icon: Option<&'static str>,
    pub enabled: bool,
    pub command: CampaignBuildConfigCommand,
}

pub fn accelerator_configuration(
    config: &crate::world::blocks::campaign::accelerator::Accelerator,
    build: &crate::world::blocks::campaign::accelerator::AcceleratorBuild,
    building: &crate::world::Building,
    view: &CampaignView<'_>,
) -> Option<CampaignBuildConfigCommand> {
    accelerator_command(
        build.can_launch(
            config,
            &view.logic.world,
            building,
            &view.logic.state,
            view.logic.network_client,
        ),
        config.launch_candidates.as_deref(),
        view,
    )
}

pub fn landing_pad_configuration(
    build: &crate::world::blocks::campaign::landing_pad::LandingPadBuild,
    building: &crate::world::Building,
    view: &CampaignView<'_>,
) -> Vec<CampaignBuildAction> {
    landing_pad_actions(
        build.config,
        crate::world::blocks::campaign::landing_pad::LandingPadBuild::is_fake(
            building,
            &view.logic.state,
        ),
        view,
    )
}

/// Source LaunchPadBuild has a single image button and no controls on a client.
pub fn launch_pad_actions(view: &CampaignView<'_>) -> Vec<CampaignBuildAction> {
    if !view.logic.state.is_campaign() || view.logic.network_client {
        return Vec::new();
    }
    vec![CampaignBuildAction {
        label: String::new(),
        icon: Some("upOpen"),
        enabled: true,
        command: CampaignBuildConfigCommand::ChooseLaunchDestination {
            source: view.logic.state.rules.sector.unwrap(),
        },
    }]
}

/// `item` and `fake` are read from the canonical LandingPadBuild, not retained by this UI provider.
pub fn landing_pad_actions(
    item: Option<ContentId>,
    fake: bool,
    view: &CampaignView<'_>,
) -> Vec<CampaignBuildAction> {
    if view.logic.network_client || fake {
        return Vec::new();
    }
    let enabled = view.logic.state.is_campaign()
        && item.is_some_and(|item| {
            let destination = view.logic.state.rules.sector.unwrap();
            view.planets.all[destination.planet as usize]
                .sectors
                .iter()
                .any(|sector| {
                    sector.key != destination
                        && sector.has_base(&view.logic.state)
                        && sector.info.has_export(item)
                        && sector.info.destination != Some(destination)
                })
        });
    vec![CampaignBuildAction {
        label: view.bundle.resolve("@sectors.redirect").to_owned(),
        icon: Some("downOpen"),
        enabled,
        command: CampaignBuildConfigCommand::RedirectExports,
    }]
}

/// Accelerator's configuration opens the planet selector immediately; it does not build a button.
/// The runtime owns `can_launch` (consumers, battery graph, progress, validity, and launching state).
pub fn accelerator_command(
    can_launch: bool,
    launch_candidates: Option<&[ContentId]>,
    view: &CampaignView<'_>,
) -> Option<CampaignBuildConfigCommand> {
    if !can_launch {
        return None;
    }
    let source = view.logic.state.rules.sector.unwrap();
    Some(CampaignBuildConfigCommand::AcceleratorLaunch {
        source,
        candidates: launch_candidates
            .unwrap_or(&view.planets.all[source.planet as usize].launch_candidates)
            .to_vec(),
    })
}

fn refresh_imports(destination: SectorId, logic: &Logic, planets: &mut Planets) {
    let sectors = &mut planets.all[destination.planet as usize].sectors;
    let (before, after) = sectors.split_at_mut(destination.id as usize);
    let (target, after) = after.split_first_mut().unwrap();
    let sources = before
        .iter()
        .chain(after.iter())
        .filter(|sector| {
            sector.has_base(&logic.state)
                && sector.info.destination == Some(destination)
                && sector.info.any_exports()
        })
        .map(|sector| &sector.info);
    target
        .info
        .refresh_import_rates(logic.world.item_count, sources);
}

/// Source LaunchPad's selector callback updates the current sector and invalidates the old receiver.
pub fn set_launch_destination(other: SectorId, logic: &Logic, planets: &mut Planets) {
    if !logic.state.is_campaign() {
        return;
    }
    let current = logic.state.rules.sector.unwrap();
    if other.planet != current.planet {
        return;
    }
    let info = &mut planets.all[current.planet as usize].sectors[current.id as usize].info;
    let previous = info.destination;
    info.destination = Some(other);
    if let Some(previous) = previous {
        refresh_imports(previous, logic, planets);
    }
}

/// Source LandingPad reroutes every eligible exporter and persists each edited sector metadata.
pub fn redirect_exports(
    item: ContentId,
    logic: &Logic,
    planets: &mut Planets,
    settings: &mut Settings,
    registry: &ContentRegistry,
) -> io::Result<()> {
    if !logic.state.is_campaign() {
        return Ok(());
    }
    let destination = logic.state.rules.sector.unwrap();
    let planet = &mut planets.all[destination.planet as usize];
    for sector in &mut planet.sectors {
        if sector.has_base(&logic.state)
            && sector.key != destination
            && sector.info.has_export(item)
            && sector.info.destination != Some(destination)
        {
            sector.info.destination = Some(destination);
            sector.save_info(
                &planet.unlockable.mappable.name,
                settings,
                registry,
                &logic.world.blocks,
            )?;
        }
    }
    refresh_imports(destination, logic, planets);
    Ok(())
}

fn display_sector(building_team: crate::TeamId, view: &CampaignView<'_>) -> Option<SectorId> {
    if view.logic.network_client || building_team != view.logic.player_team {
        return None;
    }
    view.logic.state.rules.sector
}

pub fn launch_pad_display(building_team: crate::TeamId, view: &CampaignView<'_>) -> Option<String> {
    let current = display_sector(building_team, view)?;
    let destination = view
        .sector(current)
        .info
        .destination
        .map(|key| view.sector(key))
        .filter(|sector| sector.has_base(&view.logic.state));
    let label = if let Some(sector) = destination {
        let name = sector.name(
            &view.planets.all[sector.planet as usize],
            sector.preset.map(|id| &view.presets.all[id as usize]),
        );
        format!("[accent]{name}")
    } else {
        view.bundle.resolve("@sectors.nonelaunch").to_owned()
    };
    Some(view.bundle.format("launch.destination", &[&label]))
}

pub fn landing_pad_display(
    item: Option<ContentId>,
    fake: bool,
    building_team: crate::TeamId,
    view: &CampaignView<'_>,
    icons: &crate::ui::fonts::ContentIcons,
) -> Option<String> {
    let current = display_sector(building_team, view)?;
    if fake {
        return None;
    }
    let planet = &view.planets.all[current.planet as usize];
    if planet.campaign_rules.legacy_launch_pads {
        return Some(view.bundle.resolve("@landingpad.legacy.disabled").into());
    }
    let item = item?;
    let mut sources = 0;
    let mut per_second = 0.0;
    for sector in &planet.sectors {
        if sector.key == current
            || !sector.has_base(&view.logic.state)
            || sector.info.destination != Some(current)
        {
            continue;
        }
        let Some(export) = sector
            .info
            .export
            .get(&item)
            .filter(|export| export.mean > 0.0)
        else {
            continue;
        };
        sources += 1;
        per_second += export.mean;
    }
    let source_text = if sources == 0 {
        view.bundle.resolve("@none").into()
    } else {
        sources.to_string()
    };
    let mut result = view.bundle.format("landing.sources", &[&source_text]);
    if per_second > 0.0 {
        result.push('\n');
        result.push_str(&view.bundle.format(
            "landing.import",
            &[
                icons.unicode_str(&view.logic.world.items[item as usize].name),
                &((per_second * 60.0) as i32).to_string(),
            ],
        ));
    }
    Some(result)
}
