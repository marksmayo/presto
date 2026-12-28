package dev.presto.agent;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.List;

/**
 * Runs a program as the shell user, the agent's own uid, without a round trip through adb.
 * argv is passed as is: no shell parses it, so values from a flow cannot add commands.
 */
final class Exec {
    private Exec() {}

    static void run(List<Object> argv, Json.Out o) throws Exception {
        String[] a = new String[argv.size()];
        for (int i = 0; i < a.length; i++) a[i] = String.valueOf(argv.get(i));
        ByteArrayOutputStream out = new ByteArrayOutputStream(1 << 16);
        int code = capture(out, a);
        o.put("code", code).put("out", out.toString(StandardCharsets.UTF_8.name()));
    }

    /** Runs `argv` to its end: its output, errors among it, in `buf`; returns its exit code. */
    static int capture(ByteArrayOutputStream buf, String... argv) throws Exception {
        Process p = new ProcessBuilder(argv).redirectErrorStream(true).start();
        p.getOutputStream().close();
        InputStream in = p.getInputStream();
        byte[] chunk = new byte[1 << 16];
        int n;
        while ((n = in.read(chunk)) > 0) buf.write(chunk, 0, n);
        return p.waitFor();
    }
}
