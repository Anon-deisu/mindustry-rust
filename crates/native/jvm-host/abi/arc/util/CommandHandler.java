// Source: Arc/arc-core/src/arc/util/CommandHandler.java
package arc.util;

import arc.func.Cons;
import arc.struct.Seq;
import java.util.LinkedHashMap;
import mindustry.rust.Bridge;

/** ABI view only. The native handler parses and executes all incoming lines. */
public class CommandHandler {
    public String prefix;
    private final boolean client;
    private final LinkedHashMap<String, Command> entries = new LinkedHashMap<>();

    public CommandHandler(String prefix) {
        this.prefix = prefix;
        client = prefix.equals("/");
    }

    public void setPrefix(String prefix) {
        this.prefix = prefix;
        Bridge.prefix(client, prefix);
    }
    public String getPrefix() { return prefix; }

    /** Refresh text and signatures from the native registry, not from a static list. */
    public void seed(String[] metadata) {
        entries.clear();
        for (int i = 0; i < metadata.length; i += 3) {
            entries.put(metadata[i], new Command(metadata[i], metadata[i + 1], metadata[i + 2]));
        }
    }

    public Seq<Command> getCommandList() {
        return new Seq<>(entries.values().toArray(new Command[0]));
    }
    public void removeCommand(String text) {
        if (entries.remove(text) != null) Bridge.remove(client, text);
    }
    public <T> Command register(String text, String description, CommandRunner<T> runner) {
        return register(text, "", description, runner);
    }
    public <T> Command register(String text, String params, String description, CommandRunner<T> runner) {
        Command command = new Command(text, params, description);
        Bridge.register(client, text, params, description, runner);
        entries.remove(text);
        entries.put(text, command);
        return command;
    }
    public Command register(String text, String description, Cons<String[]> runner) {
        return register(text, "", description, runner);
    }
    public Command register(String text, String params, String description, Cons<String[]> runner) {
        return register(text, params, description, (args, parameter) -> runner.get(args));
    }

    public interface CommandRunner<T> {
        void accept(String[] args, T parameter);
    }

    public static class Command {
        public final String text, paramText, description;
        public final CommandParam[] params;
        private Command(String text, String paramText, String description) {
            this.text = text;
            this.paramText = paramText;
            this.description = description;
            String[] tokens = paramText.isEmpty() ? new String[0] : paramText.split(" ");
            params = new CommandParam[tokens.length];
            for (int i = 0; i < tokens.length; i++) {
                String token = tokens[i];
                boolean variadic = token.endsWith("...>") || token.endsWith("...]");
                String name = token.substring(1, token.length() - (variadic ? 4 : 1));
                params[i] = new CommandParam(name, token.startsWith("["), variadic);
            }
        }
    }

    public static class CommandParam {
        public final String name;
        public final boolean optional, variadic;
        public CommandParam(String name, boolean optional, boolean variadic) {
            this.name = name;
            this.optional = optional;
            this.variadic = variadic;
        }
    }
}
