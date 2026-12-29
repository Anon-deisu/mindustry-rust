// Source: core/src/mindustry/entities/comp/PlayerComp.java
package mindustry.gen;

import arc.graphics.Color;
import mindustry.game.Team;
import mindustry.net.NetConnection;
import mindustry.rust.Bridge;

/** Rust maintains one receiver per allocation, separate from the mutable network id. */
public class Player {
    public int id, selectedRotation;
    public String name, locale, lastText, pingText;
    public NetConnection con;
    public Team team;
    public Unit unit;
    public boolean admin, typing, shooting, boosting;
    public float x, y, mouseX, mouseY;
    public float deathTimer, textFadeTime, pingTime, pingX, pingY;
    public Color color = new Color();
    private String plainName, coloredName;
    private boolean local, added, dead, builder, displayAmmo;
    public String name() { return name; }
    public String plainName() { return plainName; }
    public String coloredName() { return coloredName; }
    public String locale() { return locale; }
    public Color color() { return color; }
    public int id() { return id; }
    public int selectedRotation() { return selectedRotation; }
    public boolean admin() { return admin; }
    public boolean isLocal() { return local; }
    public boolean isAdded() { return added; }
    public boolean isValidController() { return added; }
    public boolean isLogicControllable() { return false; }
    public boolean isRemote() { return false; }
    public float clipSize() { return Float.MAX_VALUE; }
    public Team team() { return team; }
    public Unit unit() { return unit; }
    public NetConnection con() { return con; }
    public boolean dead() { return dead; }
    public boolean isBuilder() { return builder; }
    public boolean displayAmmo() { return displayAmmo; }
    public String ip() { return con == null ? "localhost" : con.address; }
    public String uuid() { return con == null ? "[LOCAL]" : con.uuid; }
    public String usid() { return con == null ? "[LOCAL]" : con.usid; }
    public boolean typing() { return typing; }
    public boolean shooting() { return shooting; }
    public boolean boosting() { return boosting; }
    public float x() { return x; }
    public float y() { return y; }
    public float getX() { return x; }
    public float getY() { return y; }
    public float mouseX() { return mouseX; }
    public float mouseY() { return mouseY; }
    public float deathTimer() { return deathTimer; }
    public String lastText() { return lastText; }
    public float textFadeTime() { return textFadeTime; }
    public boolean isPinging() { return pingTime > 0f; }
    public float pingTime() { return pingTime; }
    public float pingX() { return pingX; }
    public float pingY() { return pingY; }
    public String pingText() { return pingText; }
    public void sendMessage(String text) { sendMessage(text, null, null); }
    public void sendMessage(String text, Player from) { sendMessage(text, from, null); }
    public void sendMessage(String text, Player from, String raw) {
        Bridge.chat(this, from, text, raw, false);
    }
    public void sendUnformatted(String raw) { sendUnformatted(null, raw); }
    public void sendUnformatted(Player from, String raw) {
        Bridge.chat(this, from, raw, null, true);
    }
}
