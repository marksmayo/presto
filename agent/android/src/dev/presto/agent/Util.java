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

    /**
     * `argv` as one sh word with no space in it (the system splits a command on spaces and runs
     * no shell): each word's bytes as $'\xHH' escapes, the words apart by ${IFS}.
     */
    static String shellWords(String[] argv) {
        StringBuilder b = new StringBuilder();
        for (String w : argv) {
            if (b.length() > 0) b.append("${IFS}");
            b.append("$'");
            for (byte x : w.getBytes(java.nio.charset.StandardCharsets.UTF_8)) {
                b.append("\\x").append(Character.forDigit((x >> 4) & 15, 16)).append(Character.forDigit(x & 15, 16));
            }
            b.append('\'');
        }
        return b.toString();
    }

    /** One line for a long-lived sh: `argv` in a subshell with no stdin, stderr joined, then the exit code. */
    static String shellLine(String[] argv) {
        return "(" + shellQuote(argv) + ") </dev/null 2>&1; printf '\\001presto-exit:%d\\n' $?";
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
