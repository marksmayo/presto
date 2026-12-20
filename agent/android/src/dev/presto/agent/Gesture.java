package dev.presto.agent;

/**
 * The gesture log's switch, off in every shipped agent: Input calls {@link #log} behind this
 * constant, so javac leaves the call out and nothing of it is in the jar. A build with
 * PRESTO_AGENT_GESTURE_LOG=1 has agent/android/gesturelog's Gesture here instead.
 */
final class Gesture {
    static final boolean LOG = false;

    private Gesture() {}

    static void log(int action, long down, long at, float x, float y, long now) {}
}
