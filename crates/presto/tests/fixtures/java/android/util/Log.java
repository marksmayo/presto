package android.util;

/** Stands in for the framework's Log on the host: prints what the agent logs. */
public final class Log {
    public static int i(String tag, String msg) {
        System.out.println(tag + ": " + msg);
        return 0;
    }
}
