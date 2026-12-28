package dev.presto.agent;

import android.content.ClipData;
import android.os.IBinder;
import java.lang.reflect.Method;

/**
 * The device clipboard, through the clipboard service as the shell package. Its methods'
 * parameters change between Android versions, so they are filled by type: the clip, the
 * calling package, then nulls for further strings and 0 (user 0, the default device) for ints.
 */
final class Clipboard {
    /** The package the service is told the call is from: the shell's, or an instrumentation's own app. */
    static String PACKAGE = "com.android.shell";

    private final Object service;

    Clipboard() throws Exception {
        service = service("clipboard", "android.content.IClipboard");
    }

    /** The system service `name`, by its interface. */
    static Object service(String name, String type) throws Exception {
        IBinder binder = (IBinder) Class.forName("android.os.ServiceManager").getMethod("getService", String.class).invoke(null, name);
        return Class.forName(type + "$Stub").getMethod("asInterface", IBinder.class).invoke(null, binder);
    }

    void set(String text) throws Exception {
        call(service, "setPrimaryClip", ClipData.class, ClipData.newPlainText("presto", text), PACKAGE);
    }

    String get() throws Exception {
        ClipData clip = (ClipData) call(service, "getPrimaryClip", null, null, PACKAGE);
        if (clip == null || clip.getItemCount() == 0) return "";
        CharSequence t = clip.getItemAt(0).getText();
        return t == null ? "" : t.toString();
    }

    /** Calls a service's method: `value` where it takes a `type`, `strings` in order, else null or 0. */
    static Object call(Object service, String name, Class<?> type, Object value, String... strings) throws Exception {
        for (Method m : service.getClass().getMethods()) {
            if (!m.getName().equals(name)) continue;
            Class<?>[] types = m.getParameterTypes();
            Object[] args = new Object[types.length];
            int given = 0;
            for (int i = 0; i < types.length; i++) {
                if (types[i] == type) {
                    args[i] = value;
                } else if (types[i] == String.class) {
                    if (given < strings.length) args[i] = strings[given++];
                } else if (types[i] == int.class) {
                    args[i] = 0;
                }
            }
            return m.invoke(service, args);
        }
        throw new NoSuchMethodException(name);
    }
}
