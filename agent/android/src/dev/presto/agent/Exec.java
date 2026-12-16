package dev.presto.agent;

import android.app.UiAutomation;
import android.os.ParcelFileDescriptor;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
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
            // The exit code comes back as the last line: the system hands back the output only.
            // executeShellCommand splits its string on spaces and runs the program, no shell: so
            // the script travels as one word (base64, with $IFS for the spaces) to `sh -c`.
            String script = "{ " + Util.shellQuote(argv) + "; } 2>&1; echo \"" + MARK + "$?\"";
            String b64 = java.util.Base64.getEncoder().encodeToString(script.getBytes(StandardCharsets.UTF_8));
            ParcelFileDescriptor fd = viaUa.executeShellCommand("sh -c eval${IFS}\"$(echo${IFS}" + b64 + "|base64${IFS}-d)\"");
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

    private static final String MARK = "\u0001presto-exit:";

    private static byte[] readAll(InputStream in) throws Exception {
        ByteArrayOutputStream buf = new ByteArrayOutputStream(1 << 16);
        byte[] chunk = new byte[1 << 16];
        int n;
        while ((n = in.read(chunk)) > 0) buf.write(chunk, 0, n);
        return buf.toByteArray();
    }
}
