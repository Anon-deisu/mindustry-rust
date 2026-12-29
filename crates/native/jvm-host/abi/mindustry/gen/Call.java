// Source: core/src/mindustry/core/NetClient.java
// Source: core/src/mindustry/ui/Menus.java
package mindustry.gen;

import java.util.Objects;
import mindustry.net.NetConnection;
import mindustry.rust.Bridge;

public class Call {
    public static void sendMessage(String text) { Bridge.sendMessage(text); }
    public static void sendMessage(String text, String raw, Player sender) {
        Bridge.chat(null, sender, text, raw, false);
    }
    public static void sendMessage(NetConnection con, String text, String raw, Player sender) {
        Bridge.chat(Objects.requireNonNull(con), sender, text, raw, false);
    }

    public static void announce(String text) { Bridge.announce(null, text); }
    public static void announce(NetConnection con, String text) { Bridge.announce(Objects.requireNonNull(con), text); }
    public static void infoMessage(String text) { Bridge.infoMessage(null, text); }
    public static void infoMessage(NetConnection con, String text) {
        Bridge.infoMessage(Objects.requireNonNull(con), text);
    }
    public static void infoToast(String text, float duration) { Bridge.infoToast(null, text, duration); }
    public static void infoToast(NetConnection con, String text, float duration) {
        Bridge.infoToast(Objects.requireNonNull(con), text, duration);
    }
    public static void warningToast(int unicode, String text) { Bridge.warningToast(null, unicode, text); }
    public static void warningToast(NetConnection con, int unicode, String text) {
        Bridge.warningToast(Objects.requireNonNull(con), unicode, text);
    }

    public static void setHudText(String text) { Bridge.hudText(null, text, false); }
    public static void setHudText(NetConnection con, String text) {
        Bridge.hudText(Objects.requireNonNull(con), text, false);
    }
    public static void setHudTextReliable(String text) { Bridge.hudText(null, text, true); }
    public static void setHudTextReliable(NetConnection con, String text) {
        Bridge.hudText(Objects.requireNonNull(con), text, true);
    }
    public static void hideHudText() { Bridge.hideHudText(null); }
    public static void hideHudText(NetConnection con) { Bridge.hideHudText(Objects.requireNonNull(con)); }

    public static void infoPopup(String text, float duration, int align, int top, int left, int bottom, int right) {
        Bridge.infoPopup(null, false, false, text, null, duration, align, top, left, bottom, right);
    }
    public static void infoPopup(NetConnection con, String text, float duration, int align, int top, int left, int bottom, int right) {
        Bridge.infoPopup(Objects.requireNonNull(con), false, false, text, null, duration, align, top, left, bottom, right);
    }
    public static void infoPopup(String text, String id, float duration, int align, int top, int left, int bottom, int right) {
        Bridge.infoPopup(null, false, true, text, id, duration, align, top, left, bottom, right);
    }
    public static void infoPopup(NetConnection con, String text, String id, float duration, int align, int top, int left, int bottom, int right) {
        Bridge.infoPopup(Objects.requireNonNull(con), false, true, text, id, duration, align, top, left, bottom, right);
    }
    public static void infoPopupReliable(String text, float duration, int align, int top, int left, int bottom, int right) {
        Bridge.infoPopup(null, true, false, text, null, duration, align, top, left, bottom, right);
    }
    public static void infoPopupReliable(NetConnection con, String text, float duration, int align, int top, int left, int bottom, int right) {
        Bridge.infoPopup(Objects.requireNonNull(con), true, false, text, null, duration, align, top, left, bottom, right);
    }
    public static void infoPopupReliable(String text, String id, float duration, int align, int top, int left, int bottom, int right) {
        Bridge.infoPopup(null, true, true, text, id, duration, align, top, left, bottom, right);
    }
    public static void infoPopupReliable(NetConnection con, String text, String id, float duration, int align, int top, int left, int bottom, int right) {
        Bridge.infoPopup(Objects.requireNonNull(con), true, true, text, id, duration, align, top, left, bottom, right);
    }
}
