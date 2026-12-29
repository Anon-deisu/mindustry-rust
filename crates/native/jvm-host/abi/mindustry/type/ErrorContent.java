// Source: core/src/mindustry/type/ErrorContent.java
package mindustry.type;
import mindustry.ctype.*;

public class ErrorContent extends Content {
    private ErrorContent(short id) { this.id = id; }
    @Override public ContentType getContentType() { return ContentType.error; }
}
