// Source: server/src/mindustry/server/ServerControl.java
package mindustry.server;

import arc.files.Fi;
import arc.util.CommandHandler;
import mindustry.Vars;

/** Published after server command registration and before the first Mod.init. */
public class ServerControl {
    public static ServerControl instance;
    public final CommandHandler handler;
    public final Fi logFolder = Vars.dataDirectory.child("logs");
    public ServerControl(CommandHandler handler) { this.handler = handler; }
}
