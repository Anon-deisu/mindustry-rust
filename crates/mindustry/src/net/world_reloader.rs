// Source: core/src/mindustry/net/WorldReloader.java
use crate::{
    EntityId,
    core::{Logic, net_server::NetServer},
    net::{Net, rpc::RpcPacket, rpc_schema::RpcId},
};
use std::io::{self, Write};

#[derive(Default)]
pub struct WorldReloader {
    players: Vec<EntityId>,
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
        net: &mut Net,
        logic: &mut Logic,
        reset: impl FnOnce(&mut Net, &mut Logic) -> io::Result<()>,
    ) -> io::Result<()> {
        if !self.begin_pre_reset(net, logic)? {
            return Ok(());
        }
        reset(net, logic)?;
        self.begin_post_reset(net)
    }
    pub fn begin_pre_reset(&mut self, net: &mut Net, logic: &mut Logic) -> io::Result<bool> {
        if self.began {
            return Ok(false);
        }
        self.was_server = net.server();
        if self.was_server {
            self.players = logic
                .players
                .iter_group()
                .filter(|player| !player.local)
                .map(|player| player.id)
                .collect();
            for &id in &self.players {
                logic
                    .players
                    .player_mut(id)
                    .set_unit(None, &mut logic.world, &mut logic.units, &logic.state.rules.borrow())
                    .map_err(|error| io::Error::other(error.to_string()))?;
            }
        } else {
            if net.client() {
                net.close_server()?;
                net.disconnect()?;
            }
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
            for &id in &self.players {
                let Some((connection, kicked)) = net
                    .connections
                    .values()
                    .find(|connection| connection.player == Some(id))
                    .map(|connection| (connection.id, connection.kicked))
                else {
                    continue;
                };
                let player = logic.players.player_mut(id);
                let admin = player.admin;
                player
                    .reset(&mut logic.world, &mut logic.units, &logic.state.rules.borrow())
                    .map_err(|error| io::Error::other(error.to_string()))?;
                player.admin = admin;
                if logic.state.rules.borrow().pvp {
                    let team = server.assign_team_with_players(logic, Some(id), &self.players)?;
                    logic.players.player_mut(id).team = team;
                }
                // A vote can pass earlier in this queue drain. Its transport is
                // closed before the dedicated server processes the leave event.
                if server.headless && kicked {
                    continue;
                }
                server.send_world_and_assets(net, logic, connection, |logic, player, output| {
                    write_world(logic, player, output)
                })?;
            }
        }
        Ok(())
    }
}
