// Source: core/src/mindustry/net/WorldReloader.java
// Source: core/src/mindustry/net/Net.java:reset
// Source: core/src/mindustry/entities/comp/PlayerComp.java:clearUnit
use crate::{
    EntityId,
    core::{Logic, net_server::NetServer, runtime_context::RuntimeServices},
    entities::entity_pool::EntityHandle,
    net::{Net, rpc::RpcPacket, rpc_schema::RpcId},
};
use std::io::{self, Write};

#[derive(Default)]
pub struct WorldReloader {
    players: Vec<EntityHandle>,
    was_server: bool,
    began: bool,
}
impl WorldReloader {
    pub fn new() -> Self {
        Self::default()
    }
    /// `reset` is the application's real Logic.reset + native asset unload. Player
    /// identities stay in PlayerWorld across Groups.clear, exactly like Java refs.
    pub fn begin(
        &mut self,
        logic: &mut Logic,
        services: &mut RuntimeServices<'_>,
        reset: impl FnOnce(&mut Logic, &mut RuntimeServices<'_>) -> io::Result<()>,
    ) -> io::Result<()> {
        if !self.begin_pre_reset_with_services(logic, services)? {
            return Ok(());
        }
        reset(logic, services)?;
        self.begin_post_reset(services.net)
    }
    pub fn begin_pre_reset_with_services(
        &mut self,
        logic: &mut Logic,
        services: &mut RuntimeServices<'_>,
    ) -> io::Result<bool> {
        if self.began {
            return Ok(false);
        }
        self.was_server = services.net.server();
        if self.was_server {
            self.players.clear();
            logic.with_frame(services, |world, units, _, frame| {
                let mut index = 0;
                // Groups.player iterates the live Seq. A UnitChangeEvent listener
                // can alter membership before the next slot is visited.
                while index < frame.players.player_group.size() {
                    let player = frame.players.player_group.handle_at(index);
                    index += 1;
                    if frame.players.resolve_handle(&player).local {
                        continue;
                    }
                    self.players.push(player.clone());
                    frame.set_player_unit(world, units, &player, None)?;
                }
                Ok(())
            })?;
        } else if services.net.client() {
            services.net.close_server()?;
            services
                .net_client
                .as_mut()
                .unwrap()
                .disconnect_no_reset(services.net)?;
        }
        Ok(true)
    }
    pub fn begin_post_reset(&mut self, net: &mut Net) -> io::Result<()> {
        if self.was_server && net.transmits(RpcId::WorldDataBegin) {
            net.send_rpc(&RpcPacket::new(RpcId::WorldDataBegin, |_| Ok(()))?)?;
        }
        self.began = true;
        Ok(())
    }
    pub fn end(
        &mut self,
        net: &mut Net,
        server: &mut NetServer,
        logic: &mut Logic,
        mut write_world: impl FnMut(&mut Logic, EntityId, &mut dyn Write) -> io::Result<()>,
    ) -> io::Result<()> {
        if self.was_server {
            for reference in &self.players {
                let id = reference.id();
                let Some(connection) = net
                    .connections
                    .values()
                    .find(|connection| connection.player == Some(id))
                    .map(|connection| connection.id)
                else {
                    continue;
                };
                let player = logic.players.resolve_handle_mut(reference);
                let admin = player.admin;
                player
                    .reset(&mut logic.world, &mut logic.units, &logic.state.rules)
                    .map_err(|error| io::Error::other(error.to_string()))?;
                player.admin = admin;
                if logic.state.rules.pvp {
                    let players = self
                        .players
                        .iter()
                        .map(EntityHandle::id)
                        .collect::<Vec<_>>();
                    let team = server.assign_team_with_players(logic, Some(id), &players)?;
                    logic.players.resolve_handle_mut(reference).set_team(
                        team,
                        &mut logic.world,
                        &mut logic.units,
                    );
                }
                server.send_world_and_assets(net, logic, connection, |logic, player, output| {
                    write_world(logic, player, output)
                })?;
            }
        }
        Ok(())
    }
}
