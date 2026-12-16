package dev.presto.agent;

import java.lang.reflect.InvocationTargetException;

final class Util {
    private Util() {}

    /** Reflection wraps the real error; logs and replies should show that one. */
    static Throwable cause(Throwable t) {
        while (t instanceof InvocationTargetException && t.getCause() != null) t = t.getCause();
        return t;
    }

    /** `argv` as one sh command line: each word in single quotes (a quote in a word is closed, escaped, opened again). */
    static String shellQuote(String[] argv) {
        StringBuilder b = new StringBuilder();
        for (String w : argv) {
            if (b.length() > 0) b.append(' ');
            b.append('\'').append(w.replace("'", "'\\''")).append('\'');
        }
        return b.toString();
    }

    static void sleep(long ms) {
        if (ms <= 0) return;
        try {
            Thread.sleep(ms);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
    }
}
