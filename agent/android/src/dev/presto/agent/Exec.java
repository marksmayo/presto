package dev.presto.agent;

import android.app.UiAutomation;
import android.os.ParcelFileDescriptor;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.util.List;

/**
 * Runs a program as the shell user without a round trip through adb. As the shell's own process
 * (Main) it starts the program itself; as an app's instrumentation (Instr) it asks the system to
 * start it as the shell, through the UiAutomation. argv is passed as is: no shell parses it
 * (it is quoted for the one that starts it), so values from a flow cannot add commands.
 */
final class Exec {
    private Exec() {}

    /** Set by an instrumentation: where programs run as the shell are started from. */
    private static UiAutomation viaUa;

    static void viaUiAutomation(UiAutomation ua) {
        viaUa = ua;
    }

    static void run(List<Object> argv, Json.Out o) throws Exception {
        String[] a = new String[argv.size()];
        for (int i = 0; i < a.length; i++) a[i] = String.valueOf(argv.get(i));
        Result r = capture(a);
        o.put("code", r.code).put("out", r.out);
    }

    /** What a program exited with, and what it printed (stderr too). */
    static final class Result {
        int code;
        String out;
    }

    static Result capture(String[] argv) throws Exception {
        byte[] out;
        int code;
        if (viaUa == null) {
            Process p = new ProcessBuilder(argv).redirectErrorStream(true).start();
            p.getOutputStream().close();
            out = readAll(p.getInputStream());
            code = p.waitFor();
        } else {
            Result viaShell = viaShell(argv);
            if (viaShell != null) return viaShell;
            // The exit code comes back as the last line: the system hands back the output only.
            // executeShellCommand splits its string on spaces and runs the program, no shell: so
            // the script is one word for `sh -c`, with no space in it (see Util.shellWords).
            ParcelFileDescriptor fd = viaUa.executeShellCommand("sh -c (" + Util.shellWords(argv) + ")2>&1;echo${IFS}$'\\x01presto-exit:'$?");
            byte[] all = readAll(new ParcelFileDescriptor.AutoCloseInputStream(fd));
            String s = new String(all, StandardCharsets.UTF_8);
            int at = s.lastIndexOf(MARK);
            code = at < 0 ? -1 : Integer.parseInt(s.substring(at + MARK.length()).trim());
            out = (at < 0 ? s : s.substring(0, at)).getBytes(StandardCharsets.UTF_8);
        }
        Result r = new Result();
        r.code = code;
        r.out = new String(out, StandardCharsets.UTF_8);
        return r;
    }

    /** What the script prints before the exit code: $'\x01presto-exit:' in the script. */
    private static final String MARK = "\u0001presto-exit:";

    // One sh the system started as the shell and kept open: a command costs a fork there, not a
    // round trip through the system server that starts a process of its own for each.
    private static OutputStream shellIn;
    private static InputStream shellOut;
    private static boolean noShell;

    /** Opens the long-lived shell ahead of the first command (off the thread that serves requests). */
    static void prewarm() {
        Thread t = new Thread(() -> {
            try {
                synchronized (Exec.class) {
                    if (shellIn == null && !noShell) openShell();
                }
            } catch (Throwable ignored) {
            }
        }, "presto-shell");
        t.setDaemon(true);
        t.start();
    }

    private static void openShell() throws Exception {
        try {
            ParcelFileDescriptor[] p = (ParcelFileDescriptor[]) UiAutomation.class.getMethod("executeShellCommandRw", String.class).invoke(viaUa, "sh");
            shellOut = new ParcelFileDescriptor.AutoCloseInputStream(p[0]);
            shellIn = new ParcelFileDescriptor.AutoCloseOutputStream(p[1]);
        } catch (NoSuchMethodException e) {
            noShell = true;
        }
    }

    private static void closeShell() {
        try {
            if (shellIn != null) shellIn.close();
        } catch (Exception ignored) {
        }
        try {
            if (shellOut != null) shellOut.close();
        } catch (Exception ignored) {
        }
        shellIn = null;
        shellOut = null;
    }

    /** The command run by the open shell (null when there is none to be had: the caller starts its own). */
    private static synchronized Result viaShell(String[] argv) throws Exception {
        for (int attempt = 0; attempt < 2; attempt++) {
            try {
                if (shellIn == null && !noShell) openShell();
                if (shellIn == null) return null;
                shellIn.write((Util.shellLine(argv) + "\n").getBytes(StandardCharsets.UTF_8));
                shellIn.flush();
                ByteArrayOutputStream buf = new ByteArrayOutputStream(1 << 12);
                byte[] chunk = new byte[1 << 14];
                while (true) {
                    int n = shellOut.read(chunk);
                    if (n < 0) throw new java.io.IOException("the shell closed");
                    buf.write(chunk, 0, n);
                    // The exit code is the last thing a command says: MARK, digits, a newline.
                    String all = new String(buf.toByteArray(), StandardCharsets.ISO_8859_1);
                    int at = all.lastIndexOf(MARK);
                    int end = at < 0 ? -1 : all.indexOf('\n', at);
                    if (end < 0) continue;
                    Result r = new Result();
                    r.code = Integer.parseInt(all.substring(at + MARK.length(), end).trim());
                    r.out = new String(buf.toByteArray(), 0, at, StandardCharsets.UTF_8);
                    return r;
                }
            } catch (java.io.IOException e) {
                closeShell();
                if (attempt == 1) throw e;
            }
        }
        return null;
    }

    private static byte[] readAll(InputStream in) throws Exception {
        ByteArrayOutputStream buf = new ByteArrayOutputStream(1 << 16);
        byte[] chunk = new byte[1 << 16];
        int n;
        while ((n = in.read(chunk)) > 0) buf.write(chunk, 0, n);
        return buf.toByteArray();
    }
}
