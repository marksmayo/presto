package dev.presto.agent;

/** Logs a swipe's events through the gesture log, for the host's tests. */
public final class GestureCheck {
    public static void main(String[] args) {
        // DOWN, two MOVEs, UP, a CANCEL: event times 0, 16, 24, 130 and 140 ms after the gesture's start at 5000.
        Gesture.log(0, 5000, 5000, 100f, 900.5f, 5002);
        Gesture.log(2, 5000, 5016, 80f, 900.5f, 5017);
        Gesture.log(2, 5000, 5024, 60f, 900.5f, 5026);
        Gesture.log(1, 5000, 5130, 40f, 900.5f, 5131);
        Gesture.log(3, 5000, 5140, 40f, 900.5f, 5141);
    }
}
