// Source: core/src/mindustry/core/NetClient.java
package mindustry.gen;

import mindustry.rust.Bridge;

public class Call {
    public static void sendMessage(String text) { Bridge.sendMessage(null, text); }
}
