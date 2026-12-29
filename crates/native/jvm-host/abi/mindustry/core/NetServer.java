// Source: core/src/mindustry/core/NetServer.java
package mindustry.core;

import arc.util.CommandHandler;

/** The handler passed to Mod.registerClientCommands, including native commands. */
public class NetServer {
    public CommandHandler clientCommands;
    public NetServer(CommandHandler handler) { clientCommands = handler; }
}
