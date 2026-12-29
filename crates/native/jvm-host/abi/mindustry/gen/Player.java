// Source: core/src/mindustry/entities/comp/PlayerComp.java
package mindustry.gen;

import mindustry.rust.Bridge;

/** Rust maintains one receiver per allocation, separate from the mutable network id. */
public class Player {
    public int id;
    public String name;
    public boolean admin;
    public float x, y;
    public String name() { return name; }
    public int id() { return id; }
    public boolean admin() { return admin; }
    public float x() { return x; }
    public float y() { return y; }
    public void sendMessage(String text) { Bridge.sendMessage(this, text); }
}
