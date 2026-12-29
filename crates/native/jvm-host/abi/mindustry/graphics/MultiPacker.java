// Source: core/src/mindustry/graphics/MultiPacker.java
package mindustry.graphics;

import java.util.HashSet;

public class MultiPacker {
    private final HashSet<String> outlined = new HashSet<>();
    public boolean registerOutlined(String name) { return outlined.add(name); }
    public boolean isOutlined(String name) { return outlined.contains(name); }
    public enum PageType {
        main, environment, ui, rubble;
        public static final PageType[] all = values();
    }
}
