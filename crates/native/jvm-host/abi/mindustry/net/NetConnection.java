// Source: core/src/mindustry/net/NetConnection.java
package mindustry.net;

import mindustry.gen.Player;

/** A receiver for the player's actual Rust connection, not a transport ID. */
public class NetConnection {
    public final String address;
    public String uuid, usid;
    public Player player;
    public boolean mobile, modclient, kicked;
    public boolean hasConnected, hasBegunConnecting, hasDisconnected, determiningAssets, receivingAssets;
    public long connectTime, lastReceivedClientTime;
    public int lastReceivedClientSnapshot;
    public float viewX, viewY, viewWidth, viewHeight;
    private boolean connected;

    public NetConnection(String address) {
        this.address = address;
    }

    public boolean isConnected() { return connected; }
}
