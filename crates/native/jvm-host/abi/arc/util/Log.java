// Source: Arc/arc-core/src/arc/util/Log.java
package arc.util;

import java.io.PrintWriter;
import java.io.StringWriter;
import java.util.Arrays;
import mindustry.rust.Bridge;

public class Log {
    public enum LogLevel { debug, info, warn, err, none }
    public static LogLevel level = LogLevel.info;

    private static String asString(Object value) {
        if (value == null || !value.getClass().isArray()) return String.valueOf(value);
        String wrapped = Arrays.deepToString(new Object[]{value});
        return wrapped.substring(1, wrapped.length() - 1);
    }
    public static void log(LogLevel severity, String text, Object... arguments) {
        if (level.ordinal() > severity.ordinal()) return;
        String[] args = new String[arguments.length];
        for (int i = 0; i < args.length; i++) args[i] = asString(arguments[i]);
        Bridge.log(severity.name(), text, args);
    }
    public static void debug(String text, Object... args) { log(LogLevel.debug, text, args); }
    public static void debug(Object value) { debug(String.valueOf(value), new Object[0]); }
    public static void info(String text, Object... args) { log(LogLevel.info, text, args); }
    public static void info(Object value) { info(String.valueOf(value), new Object[0]); }
    public static void infoTag(String tag, String text) { info("[" + tag + "] " + text); }
    public static void warn(String text, Object... args) { log(LogLevel.warn, text, args); }
    public static void err(String text, Object... args) { log(LogLevel.err, text, args); }
    public static void errTag(String tag, String text) { err("[" + tag + "] " + text); }
    public static void err(Throwable error) {
        StringWriter trace = new StringWriter();
        error.printStackTrace(new PrintWriter(trace));
        err(trace.toString());
    }
    public static void err(String text, Throwable error) {
        StringWriter trace = new StringWriter();
        error.printStackTrace(new PrintWriter(trace));
        err(text + ": " + trace);
    }
}
