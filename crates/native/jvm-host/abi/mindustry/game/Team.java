// Source: core/src/mindustry/game/Team.java
package mindustry.game;

import arc.graphics.Color;

/** The native team table supplies all names, palettes and flags before mod loading. */
public class Team implements Comparable<Team> {
    public static final Team[] all = new Team[256], baseTeams = new Team[6];
    static {
        for (int i = 0; i < all.length; i++) all[i] = new Team(i);
        System.arraycopy(all, 0, baseTeams, 0, baseTeams.length);
    }
    public static final Team derelict = all[0], sharded = all[1], crux = all[2],
        malis = all[3], green = all[4], blue = all[5], neoplastic = all[6];
    public final int id;
    public final Color color = new Color();
    public final Color[] palette = {new Color(), new Color(), new Color()};
    public final int[] palettei = new int[3];
    public String name, emoji;
    public boolean ignoreUnitCap, hasPalette;
    private Team(int id) { this.id = id; }
    public static Team get(int id) { return all[id & 255]; }
    @Override public int compareTo(Team other) { return Integer.compare(id, other.id); }
    @Override public String toString() { return name; }
    private void bind(String name, String emoji, float[] channels, boolean ignoreCap, boolean hasPalette) {
        this.name = name;
        this.emoji = emoji;
        this.ignoreUnitCap = ignoreCap;
        this.hasPalette = hasPalette;
        color.set(channels[0], channels[1], channels[2], channels[3]);
        for (int n = 0; n < palette.length; n++) {
            int i = 4 + n * 4;
            palette[n].set(channels[i], channels[i+1], channels[i+2], channels[i+3]);
            palettei[n] = palette[n].rgba();
        }
    }
}
