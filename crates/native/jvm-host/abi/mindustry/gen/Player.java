// Source: core/src/mindustry/entities/comp/PlayerComp.java
package mindustry.gen;

import arc.graphics.Color;
import mindustry.rust.Bridge;

/** Rust maintains one receiver per allocation, separate from the mutable network id. */
public class Player {
    public int id, selectedRotation;
    public String name, locale;
    public boolean admin, typing, shooting, boosting;
    public float x, y, mouseX, mouseY;
    public Color color = new Color();
    private String plainName, coloredName;
    private boolean local, added;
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
    public boolean typing() { return typing; }
    public boolean shooting() { return shooting; }
    public boolean boosting() { return boosting; }
    public float x() { return x; }
    public float y() { return y; }
    public float getX() { return x; }
    public float getY() { return y; }
    public float mouseX() { return mouseX; }
    public float mouseY() { return mouseY; }
    public void sendMessage(String text) { Bridge.sendMessage(this, text); }
}
