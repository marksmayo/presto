package dev.presto.agent;

/**
 * The gesture log, for a debug build of the agent (PRESTO_AGENT_GESTURE_LOG=1): one logcat line
 * (tag presto-gesture) for each event Input injects, in place of the shipped no-op Gesture.
 * Each line is the gesture's start (its DOWN's uptime, the same on all of its events), the
 * action, x and y, t (the event's time) and sent (when it was injected), both in ms from that start.
 */
final class Gesture {
    static final boolean LOG = true;

    private Gesture() {}

    static void log(int action, long down, long at, float x, float y, long now) {
        android.util.Log.i("presto-gesture", down + " " + name(action) + " x=" + x + " y=" + y + " t=" + (at - down) + " sent=" + (now - down));
    }

    private static String name(int action) {
        switch (action) {
            case 0: return "DOWN";
            case 1: return "UP";
            case 2: return "MOVE";
            case 3: return "CANCEL";
            default: return "ACTION" + action;
        }
    }
}
