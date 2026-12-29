// Source: core/src/mindustry/core/NetServer.java:registerCommands,VoteSession,chatFormatter,invalidHandler
// Source: core/src/mindustry/entities/comp/PlayerComp.java:sendMessage,uuid
// Source: Arc/arc-core/src/arc/util/CommandHandler.java (7445105cd2683daf5b9ac7033ebb07265d3e814d)
// Source: Arc/arc-core/src/arc/util/Timekeeper.java (7445105cd2683daf5b9ac7033ebb07265d3e814d)
//! Client slash commands borrow the server's Administration and canonical Logic.
use super::{
    Net, NetConnectionRef,
    administration::{Administration, ChatDecision},
    arc_net_provider::ConnectionId,
    net::now_millis,
    packets::KickReason,
    rpc::RpcPacket,
    rpc_schema::RpcId,
};
use crate::{
    EntityId,
    arc::{
        settings::Settings,
        util::{
            command_handler::{Command, CommandHandler, CommandResponse, ResponseType},
            strings::parse_int,
        },
    },
    core::Logic,
    entities::{comp::player_comp::Player, entity_pool::EntityHandle},
    game::Team,
    graphics::Pal,
    io::type_io,
};
use std::{
    cell::RefCell,
    collections::HashMap,
    io,
    rc::Rc,
    time::{Duration, Instant},
};

/// Parameters borrow exactly the same server state as ordinary chat/admission.
pub struct ClientCommandContext<'a> {
    pub admins: &'a mut Administration,
    pub net: &'a mut Net,
    pub logic: &'a mut Logic,
    pub player: EntityId,
    pub settings: &'a Settings,
    pub sync_world: &'a mut dyn FnMut(&mut Net, &mut Logic, ConnectionId) -> io::Result<()>,
    pub local_message: &'a mut dyn FnMut(LocalCommandMessage),
}

pub type ClientCommandRunner = Rc<
    RefCell<
        dyn FnMut(&mut ClientCommands, &mut ClientCommandContext<'_>, &[&str]) -> io::Result<()>,
    >,
>;

pub type ChatFormatter = Box<dyn Fn(Option<&Player>, &str) -> String>;
pub type InvalidCommandHandler = Box<
    dyn Fn(
        &Player,
        &CommandResponse<'_, '_, ClientCommandRunner>,
        &CommandHandler<ClientCommandRunner>,
    ) -> Option<String>,
>;

fn format_chat(player: Option<&Player>, message: &str) -> String {
    match player {
        Some(player) => format!("[coral][[{}[coral]]:[white] {message}", player.colored_name()),
        None => message.into(),
    }
}

fn invalid_command(
    _player: &Player,
    response: &CommandResponse<'_, '_, ClientCommandRunner>,
    commands: &CommandHandler<ClientCommandRunner>,
) -> Option<String> {
    match response.response_type {
        ResponseType::UnknownCommand => Some(
            closest(commands, response.run_command.unwrap()).map_or_else(
                || "[scarlet]Unknown command. Check [lightgray]/help[scarlet].".into(),
                |command| {
                    format!(
                        "[scarlet]Unknown command. Did you mean \"[lightgray]{}[]\"?",
                        command.text
                    )
                },
            ),
        ),
        ResponseType::FewArguments | ResponseType::ManyArguments => {
            let command = response.command.unwrap();
            let amount = if response.response_type == ResponseType::FewArguments {
                "few"
            } else {
                "many"
            };
            Some(format!(
                "[scarlet]Too {amount} arguments. Usage:[lightgray] {}[gray] {}",
                command.text, command.param_text
            ))
        }
        ResponseType::NoCommand | ResponseType::Valid => unreachable!(),
    }
}

const COMMANDS: &[(&str, &str, &str)] = &[
    ("help", "[page]", "Lists all commands."),
    (
        "t",
        "<message...>",
        "Send a message only to your teammates.",
    ),
    ("a", "<message...>", "Send a message only to admins."),
    (
        "votekick",
        "[player] [reason...]",
        "Vote to kick a player with a valid reason.",
    ),
    (
        "vote",
        "<y/n/c>",
        "Vote to kick the current player. Admins can cancel the voting with 'c'.",
    ),
    ("sync", "", "Re-synchronize world state."),
];

/// Player.sendMessage on a local player only adds chat text. Call.sendMessage
/// broadcasts also play uiChat; neither path creates a local PlayerChatEvent.
pub struct LocalCommandMessage {
    pub formatted: String,
    pub message: Option<String>,
    pub sender: Option<EntityId>,
    pub play_sound: bool,
}

pub struct VoteSession {
    /// Like VoteSession.target and target.con, these references outlive removal
    /// from Groups.player and do not start referring to a new player with the same ID.
    pub target: EntityHandle,
    pub target_connection: NetConnectionRef,
    pub voted: HashMap<String, i32>,
    pub votes: i32,
    pub deadline: Instant,
}

struct VoteCooldown {
    interval_millis: i64,
    last_time: i64,
}

pub struct ClientCommands {
    pub commands: CommandHandler<ClientCommandRunner>,
    /// The same formatter handles ordinary chat, team chat and admin chat.
    pub chat_formatter: ChatFormatter,
    /// Returning None consumes an invalid command without a private reply.
    pub invalid_handler: InvalidCommandHandler,
    pub currently_kicking: Option<VoteSession>,
    /// Seconds, matching the mutable NetServer source constants.
    pub kick_duration: i32,
    pub vote_duration: f32,
    pub vote_cooldown: i32,
    cooldowns: HashMap<String, VoteCooldown>,
}

impl Default for ClientCommands {
    fn default() -> Self {
        Self::new()
    }
}

impl ClientCommands {
    pub fn new() -> Self {
        let mut commands = CommandHandler::new("/");
        for &(name, params, description) in COMMANDS {
            let runner: ClientCommandRunner = Rc::new(RefCell::new(
                move |commands: &mut ClientCommands,
                      context: &mut ClientCommandContext<'_>,
                      args: &[&str]| commands.execute_builtin(name, context, args),
            ));
            commands
                .register(name, params, description, runner)
                .unwrap();
        }
        Self {
            commands,
            chat_formatter: Box::new(format_chat),
            invalid_handler: Box::new(invalid_command),
            currently_kicking: None,
            kick_duration: 60 * 60,
            vote_duration: 0.5 * 60.0,
            vote_cooldown: 60 * 5,
            cooldowns: HashMap::new(),
        }
    }

    pub fn votes_required(logic: &Logic) -> i32 {
        2 + i32::from(logic.players.iter_group().count() > 4)
    }

    /// Call from the application/server poll, independently of game pause/time.
    /// The original Timer checks again at expiry even if group size changed.
    pub fn update(
        &mut self,
        admins: &mut Administration,
        net: &mut Net,
        logic: &Logic,
        mut local_message: impl FnMut(LocalCommandMessage),
    ) -> io::Result<()> {
        let local_message = &mut local_message;
        if self
            .currently_kicking
            .as_ref()
            .is_some_and(|vote| Instant::now() >= vote.deadline)
            && !self.check_pass(admins, net, logic, local_message)?
        {
            let vote = self.currently_kicking.as_ref().unwrap();
            let message = format!(
                "[lightgray]Vote failed. Not enough votes to kick[orange] {}[lightgray].",
                name_of(logic.players.resolve_handle(&vote.target))
            );
            self.broadcast(net, logic, &message, local_message)?;
            self.currently_kicking = None;
        }
        Ok(())
    }

    /// False means no command prefix. Invalid slash commands are consumed and
    /// answered, and can never fall through to the public chat channel.
    pub fn execute(
        &mut self,
        admins: &mut Administration,
        net: &mut Net,
        logic: &mut Logic,
        player: EntityId,
        message: &str,
        settings: &Settings,
        mut sync_world: impl FnMut(&mut Net, &mut Logic, ConnectionId) -> io::Result<()>,
        mut local_message: impl FnMut(LocalCommandMessage),
    ) -> io::Result<bool> {
        let response = self.commands.parse(message);
        match response.response_type {
            ResponseType::NoCommand => return Ok(false),
            ResponseType::UnknownCommand
            | ResponseType::FewArguments
            | ResponseType::ManyArguments => {
                if let Some(message) =
                    (self.invalid_handler)(logic.players.player(player), &response, &self.commands)
                {
                    self.reply(net, logic, player, &message, &mut local_message)?;
                }
                return Ok(true);
            }
            ResponseType::Valid => {}
        }
        let runner = Rc::clone(&response.command.unwrap().runner);
        let arguments = response.arguments;
        let mut context = ClientCommandContext {
            admins,
            net,
            logic,
            player,
            settings,
            sync_world: &mut sync_world,
            local_message: &mut local_message,
        };
        (runner.borrow_mut())(self, &mut context, &arguments)?;
        Ok(true)
    }

    fn execute_builtin(
        &mut self,
        name: &str,
        context: &mut ClientCommandContext<'_>,
        arguments: &[&str],
    ) -> io::Result<()> {
        let ClientCommandContext {
            admins,
            net,
            logic,
            player,
            settings,
            sync_world,
            local_message,
        } = context;
        let player = *player;
        match name {
            "help" => self.help(net, logic, player, &arguments, local_message)?,
            "t" => self.team_chat(
                admins,
                net,
                logic,
                player,
                arguments[0],
                settings,
                local_message,
            )?,
            "a" => self.admin_chat(net, logic, player, arguments[0], local_message)?,
            "votekick" => self.votekick(
                admins,
                net,
                logic,
                player,
                &arguments,
                settings,
                local_message,
            )?,
            "vote" => self.vote(admins, net, logic, player, arguments[0], local_message)?,
            "sync" => {
                if logic.players.player(player).local {
                    self.reply(
                        net,
                        logic,
                        player,
                        "[scarlet]Re-synchronizing as the host is pointless.",
                        local_message,
                    )?;
                } else {
                    let connection = connection_for(net, player);
                    let uuid = net.connections.get(&connection).unwrap().uuid.clone();
                    let now = now_millis();
                    let info = admins.get_info(&uuid);
                    if now - info.last_sync_time < 1000 * 5 {
                        self.reply(
                            net,
                            logic,
                            player,
                            "[scarlet]You may only /sync every 5 seconds.",
                            local_message,
                        )?;
                    } else {
                        info.last_sync_time = now;
                        net.send_rpc_to(
                            connection,
                            &RpcPacket::new(RpcId::WorldDataBegin, |_| Ok(()))?,
                        )?;
                        sync_world(net, logic, connection)?;
                    }
                }
            }
            _ => unreachable!(),
        }
        Ok(())
    }

    fn help(
        &mut self,
        net: &mut Net,
        logic: &Logic,
        player: EntityId,
        args: &[&str],
        local_message: &mut dyn FnMut(LocalCommandMessage),
    ) -> io::Result<()> {
        let page = if args.is_empty() {
            1
        } else {
            parse_int(args[0], i32::MIN)
        };
        if page == i32::MIN {
            return self.reply(
                net,
                logic,
                player,
                "[scarlet]'page' must be a number.",
                local_message,
            );
        }
        let pages = self.commands.get_command_list().len().div_ceil(6) as i32;
        let page = page - 1;
        if page < 0 || page >= pages {
            return self.reply(net, logic, player, &format!("[scarlet]'page' must be a number between[orange] 1[] and[orange] {pages}[scarlet]."), local_message);
        }
        let mut result = format!(
            "[orange]-- Commands Page[lightgray] {}[gray]/[lightgray]{pages}[orange] --\n\n",
            page + 1
        );
        for command in self
            .commands
            .get_command_list()
            .iter()
            .skip(page as usize * 6)
            .take(6)
        {
            result.push_str(&format!(
                "[orange] /{}[white] {}[lightgray] - {}\n",
                command.text, command.param_text, command.description
            ));
        }
        self.reply(net, logic, player, &result, local_message)
    }

    fn team_chat(
        &mut self,
        admins: &mut Administration,
        net: &mut Net,
        logic: &Logic,
        player: EntityId,
        message: &str,
        settings: &Settings,
        local_message: &mut dyn FnMut(LocalCommandMessage),
    ) -> io::Result<()> {
        let actor = logic.players.player(player);
        let uuid = player_uuid(net, player);
        let now = now_millis();
        let message = match admins.filter_message_for_player(
            player,
            &uuid,
            message,
            actor.local,
            actor.admin,
            now,
            settings,
        ) {
            ChatDecision::Allowed(message) => message,
            ChatDecision::Filtered => return Ok(()),
            ChatDecision::Suppressed { message, kick } => {
                self.reply(net, logic, player, &message, local_message)?;
                if let Some((reason, duration)) = kick {
                    let id = connection_for(net, player);
                    let (kicked, uuid, address) = {
                        let connection = net.connections.get(&id).unwrap();
                        (connection.kicked, connection.uuid.clone(), connection.address.clone())
                    };
                    if !kicked {
                        if duration > 0 {
                            admins.handle_kicked(&uuid, &address, duration, now);
                        }
                        net.kick_message(id, &reason)?;
                        admins.save();
                    }
                }
                return Ok(());
            }
        };
        let formatted = format!(
            "[#{}]<T> {}",
            Team::get(i32::from(actor.team)).color,
            (self.chat_formatter)(Some(actor), &message)
        );
        for recipient in logic
            .players
            .iter_group()
            .filter(|recipient| recipient.team == actor.team)
        {
            self.send_player(
                net,
                logic,
                recipient.id,
                &formatted,
                Some(&message),
                Some(player),
                local_message,
            )?;
        }
        Ok(())
    }

    fn admin_chat(
        &mut self,
        net: &mut Net,
        logic: &Logic,
        player: EntityId,
        message: &str,
        local_message: &mut dyn FnMut(LocalCommandMessage),
    ) -> io::Result<()> {
        let actor = logic.players.player(player);
        if !actor.admin {
            return self.reply(
                net,
                logic,
                player,
                "[scarlet]You must be an admin to use this command.",
                local_message,
            );
        }
        let formatted = format!(
            "[#{}]<A> {}",
            Pal::ADMIN_CHAT,
            (self.chat_formatter)(Some(actor), message)
        );
        for recipient in logic
            .players
            .iter_group()
            .filter(|recipient| recipient.admin)
        {
            self.send_player(
                net,
                logic,
                recipient.id,
                &formatted,
                Some(message),
                Some(player),
                local_message,
            )?;
        }
        Ok(())
    }

    fn votekick(
        &mut self,
        admins: &mut Administration,
        net: &mut Net,
        logic: &Logic,
        player: EntityId,
        args: &[&str],
        settings: &Settings,
        local_message: &mut dyn FnMut(LocalCommandMessage),
    ) -> io::Result<()> {
        if !settings.get_bool_or("enableVotekick", true) {
            return self.reply(
                net,
                logic,
                player,
                "[scarlet]Vote-kick is disabled on this server.",
                local_message,
            );
        }
        if logic.players.iter_group().count() < 3 {
            return self.reply(
                net,
                logic,
                player,
                "[scarlet]At least 3 players are needed to start a votekick.",
                local_message,
            );
        }
        let actor = logic.players.player(player);
        if actor.local {
            return self.reply(
                net,
                logic,
                player,
                "[scarlet]Just kick them yourself if you're the host.",
                local_message,
            );
        }
        if self.currently_kicking.is_some() {
            return self.reply(
                net,
                logic,
                player,
                "[scarlet]A vote is already in progress.",
                local_message,
            );
        }
        if args.is_empty() {
            let mut message = String::from("[orange]Players to kick: \n");
            for target in logic.players.iter_group().filter(|target| {
                !target.admin
                    && !target.reference.ptr_eq(&actor.reference)
                    && net
                        .connections
                        .values()
                        .any(|connection| connection.player == Some(target.id))
            }) {
                message.push_str(&format!(
                    "[lightgray] {}[accent] (#{})\n",
                    name_of(target),
                    target.id
                ));
            }
            return self.reply(net, logic, player, &message, local_message);
        }
        if args.len() == 1 {
            return self.reply(net, logic, player, "[orange]You need a valid reason to kick the player. Add a reason after the player name.", local_message);
        }
        let id = args[0].strip_prefix('#').map(|id| parse_int(id, i32::MIN));
        let target = if let Some(id) = id.filter(|&id| id != i32::MIN) {
            logic
                .players
                .iter_group()
                .find(|target| target.id == id)
        } else {
            logic
                .players
                .iter_group()
                .find(|target| equals_ignore_case(target.name.as_deref().unwrap(), args[0]))
        };
        let Some(target) = target else {
            return self.reply(
                net,
                logic,
                player,
                &format!("[scarlet]No player [orange]'{}'[scarlet] found.", args[0]),
                local_message,
            );
        };
        if target.reference.ptr_eq(&actor.reference) {
            return self.reply(
                net,
                logic,
                player,
                "[scarlet]You can't vote to kick yourself.",
                local_message,
            );
        }
        if target.admin {
            return self.reply(
                net,
                logic,
                player,
                "[scarlet]Did you really expect to be able to kick an admin?",
                local_message,
            );
        }
        if target.local {
            return self.reply(
                net,
                logic,
                player,
                "[scarlet]Local players cannot be kicked.",
                local_message,
            );
        }
        if target.team != actor.team {
            return self.reply(
                net,
                logic,
                player,
                "[scarlet]Only players on your team can be kicked.",
                local_message,
            );
        }
        let uuid = player_uuid(net, player).to_owned();
        let cooldown = self.cooldowns.entry(uuid.clone()).or_insert(VoteCooldown {
            interval_millis: i64::from(self.vote_cooldown) * 1000,
            last_time: 0,
        });
        // Timekeeper.get uses strictly greater, not greater-or-equal.
        if now_millis() - cooldown.last_time <= cooldown.interval_millis {
            return self.reply(
                net,
                logic,
                player,
                &format!(
                    "[scarlet]You must wait {} minutes between votekicks.",
                    self.vote_cooldown / 60
                ),
                local_message,
            );
        }
        let delay_millis = (self.vote_duration * 1000.0) as i64;
        let now = Instant::now();
        let deadline = if delay_millis < 0 {
            now - Duration::from_millis(delay_millis.unsigned_abs())
        } else {
            now + Duration::from_millis(delay_millis as u64)
        };
        let mut session = VoteSession {
            target: target.reference.clone(),
            target_connection: net.connections.reference(connection_for(net, target.id)),
            voted: HashMap::new(),
            votes: 0,
            deadline,
        };
        let message = record_vote(&mut session, admins, net, logic, player, 1);
        self.broadcast(net, logic, &message, local_message)?;
        self.check_pass_values(
            admins,
            net,
            logic,
            &session.target,
            &session.target_connection,
            session.votes,
            local_message,
        )?;
        self.broadcast(
            net,
            logic,
            &format!("[lightgray]Reason:[orange] {}[lightgray].", args[1]),
            local_message,
        )?;
        self.cooldowns.get_mut(&uuid).unwrap().last_time = now_millis();
        self.currently_kicking = Some(session);
        Ok(())
    }

    fn vote(
        &mut self,
        admins: &mut Administration,
        net: &mut Net,
        logic: &Logic,
        player: EntityId,
        argument: &str,
        local_message: &mut dyn FnMut(LocalCommandMessage),
    ) -> io::Result<()> {
        let Some(vote) = self.currently_kicking.as_ref() else {
            return self.reply(
                net,
                logic,
                player,
                "[scarlet]Nobody is being voted on.",
                local_message,
            );
        };
        let actor = logic.players.player(player);
        if actor.admin && argument.eq_ignore_ascii_case("c") {
            self.broadcast(
                net,
                logic,
                &format!(
                    "[lightgray]Vote canceled by admin[orange] {}[lightgray].",
                    name_of(actor)
                ),
                local_message,
            )?;
            self.currently_kicking = None;
            return Ok(());
        }
        if actor.local {
            return self.reply(
                net,
                logic,
                player,
                "[scarlet]Local players can't vote. Kick the player yourself instead.",
                local_message,
            );
        }
        let argument = argument.to_lowercase();
        let sign = match argument.as_str() {
            "y" | "yes" => 1,
            "n" | "no" => -1,
            _ => 0,
        };
        let uuid = player_uuid(net, player);
        let ip = &admins.get_info(&uuid).last_ip;
        if vote.voted.get(&uuid).copied().unwrap_or(2) == sign
            || vote.voted.get(ip).copied().unwrap_or(2) == sign
        {
            return self.reply(
                net,
                logic,
                player,
                &format!("[scarlet]You've already voted {argument}. Sit down."),
                local_message,
            );
        }
        if vote.target.ptr_eq(&actor.reference) {
            return self.reply(
                net,
                logic,
                player,
                "[scarlet]You can't vote on your own trial.",
                local_message,
            );
        }
        if logic.players.resolve_handle(&vote.target).team != actor.team {
            return self.reply(
                net,
                logic,
                player,
                "[scarlet]You can't vote for other teams.",
                local_message,
            );
        }
        if sign == 0 {
            return self.reply(
                net,
                logic,
                player,
                "[scarlet]Vote either 'y' (yes) or 'n' (no).",
                local_message,
            );
        }
        self.cast_vote(admins, net, logic, player, sign, local_message)
    }

    fn cast_vote(
        &mut self,
        admins: &mut Administration,
        net: &mut Net,
        logic: &Logic,
        player: EntityId,
        sign: i32,
        local_message: &mut dyn FnMut(LocalCommandMessage),
    ) -> io::Result<()> {
        let message = record_vote(
            self.currently_kicking.as_mut().unwrap(),
            admins,
            net,
            logic,
            player,
            sign,
        );
        self.broadcast(net, logic, &message, local_message)?;
        self.check_pass(admins, net, logic, local_message)?;
        Ok(())
    }

    fn check_pass(
        &mut self,
        admins: &mut Administration,
        net: &mut Net,
        logic: &Logic,
        local_message: &mut dyn FnMut(LocalCommandMessage),
    ) -> io::Result<bool> {
        let vote = self.currently_kicking.as_ref().unwrap();
        let target = vote.target.clone();
        let session = vote.target_connection.clone();
        self.check_pass_values(admins, net, logic, &target, &session, vote.votes, local_message)
    }

    fn check_pass_values(
        &mut self,
        admins: &mut Administration,
        net: &mut Net,
        logic: &Logic,
        target: &EntityHandle,
        target_connection: &NetConnectionRef,
        votes: i32,
        local_message: &mut dyn FnMut(LocalCommandMessage),
    ) -> io::Result<bool> {
        if votes < Self::votes_required(logic) {
            return Ok(false);
        }
        let message = format!(
            "[orange]Vote passed.[scarlet] {}[orange] will be banned from the server for {} minutes.",
            name_of(logic.players.resolve_handle(target)),
            self.kick_duration / 60
        );
        self.broadcast(net, logic, &message, local_message)?;
        let connections = logic
            .players
            .iter_group()
            .filter(|player| player_uuid(net, player.id) == target_connection.borrow().uuid)
            .map(|player| connection_for(net, player.id))
            .collect::<Vec<_>>();
        for id in connections {
            let (kicked, uuid, address) = {
                let connection = net.connections.get(&id).unwrap();
                (connection.kicked, connection.uuid.clone(), connection.address.clone())
            };
            if !kicked {
                if self.kick_duration > 0 {
                    admins.handle_kicked(
                        &uuid,
                        &address,
                        i64::from(self.kick_duration) * 1000,
                        now_millis(),
                    );
                }
                net.kick(id, KickReason::Vote)?;
                admins.save();
            }
        }
        self.currently_kicking = None;
        Ok(true)
    }

    fn reply(
        &mut self,
        net: &mut Net,
        logic: &Logic,
        player: EntityId,
        text: &str,
        local_message: &mut dyn FnMut(LocalCommandMessage),
    ) -> io::Result<()> {
        self.send_player(net, logic, player, text, None, None, local_message)
    }

    fn send_player(
        &mut self,
        net: &mut Net,
        logic: &Logic,
        player: EntityId,
        text: &str,
        unformatted: Option<&str>,
        sender: Option<EntityId>,
        local_message: &mut dyn FnMut(LocalCommandMessage),
    ) -> io::Result<()> {
        if logic.players.player(player).local {
            local_message(LocalCommandMessage {
                formatted: text.into(),
                message: None,
                sender: None,
                play_sound: false,
            });
            Ok(())
        } else {
            let id = connection_for(net, player);
            super::call::send_player_chat(net, id, text, unformatted, sender)
        }
    }

    fn broadcast(
        &mut self,
        net: &mut Net,
        _logic: &Logic,
        text: &str,
        local_message: &mut dyn FnMut(LocalCommandMessage),
    ) -> io::Result<()> {
        net.generated_call(
            RpcId::SendMessage,
            || {
                local_message(LocalCommandMessage {
                    formatted: text.into(),
                    message: None,
                    sender: None,
                    play_sound: true,
                });
                Ok(())
            },
            || {
                RpcPacket::new(RpcId::SendMessage, |out| {
                    type_io::write_string(out, Some(text))
                })
            },
        )
    }
}

fn record_vote(
    vote: &mut VoteSession,
    admins: &mut Administration,
    net: &Net,
    logic: &Logic,
    player: EntityId,
    sign: i32,
) -> String {
    let uuid = player_uuid(net, player);
    let ip = &admins.get_info(&uuid).last_ip;
    let last =
        vote.voted.get(&uuid).copied().unwrap_or(0) | vote.voted.get(ip).copied().unwrap_or(0);
    vote.votes -= last;
    vote.votes += sign;
    vote.voted.insert(uuid, sign);
    vote.voted.insert(ip.clone(), sign);
    format!(
        "[lightgray]{}[lightgray] has voted on kicking[orange] {}[lightgray].[accent] ({}/{})\n[lightgray]Type[orange] /vote <y/n>[] to agree.",
        name_of(logic.players.player(player)),
        name_of(logic.players.resolve_handle(&vote.target)),
        vote.votes,
        ClientCommands::votes_required(logic)
    )
}

fn name_of(player: &Player) -> &str {
    player.name.as_deref().unwrap_or("null")
}

fn player_uuid(net: &Net, player: EntityId) -> String {
    net.connections
        .values()
        .find(|connection| connection.player == Some(player))
        .map_or_else(|| "[LOCAL]".into(), |connection| connection.uuid.clone())
}

fn connection_for(net: &Net, player: EntityId) -> ConnectionId {
    net.connections
        .values()
        .find(|connection| connection.player == Some(player))
        .unwrap()
        .id
}

fn closest<'a, R>(handler: &'a CommandHandler<R>, name: &str) -> Option<&'a Command<R>> {
    let mut closest = None;
    let mut distance = 0;
    for command in handler.get_command_list() {
        let next = levenshtein(&command.text, name);
        if next < 3 && (closest.is_none() || next < distance) {
            distance = next;
            closest = Some(command);
        }
    }
    closest
}

// Strings.levenshtein measures Java UTF-16 code units, not Unicode scalar values.
fn levenshtein(left: &str, right: &str) -> usize {
    let right = right.encode_utf16().collect::<Vec<_>>();
    let mut row = (0..=right.len()).collect::<Vec<_>>();
    for (i, left) in left.encode_utf16().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, &right) in right.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = (diagonal + usize::from(left != right))
                .min(above + 1)
                .min(row[j] + 1);
            diagonal = above;
        }
    }
    row[right.len()]
}

fn equals_ignore_case(left: &str, right: &str) -> bool {
    // Java equalsIgnoreCase compares case mappings without expanding characters.
    let fold = |value: char| {
        let mut upper = value.to_uppercase();
        let first = upper.next().unwrap();
        let upper = if upper.next().is_none() { first } else { value };
        // Character.toLowerCase U+0130 is 'i', while Rust's full string
        // mapping additionally emits a combining dot.
        upper.to_lowercase().next().unwrap()
    };
    left.encode_utf16().count() == right.encode_utf16().count()
        && left.chars().map(fold).eq(right.chars().map(fold))
}
