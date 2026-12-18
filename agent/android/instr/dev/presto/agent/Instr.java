package dev.presto.agent;

import android.app.Instrumentation;
import android.app.UiAutomation;
import android.os.Bundle;

/**
 * The agent as an instrumentation, started by the host with
 *
 *   am instrument -w -e port P dev.presto.agent/.Instr
 *
 * The agent makes its own token and says it on its ready line (a token in the arguments would
 * show in `ps`); `-e token T` is still used when given.
 *
 * Forked from the zygote like any app, it shares the system's boot image where an app_process
 * the shell starts (Main) maps its own copy of every image: ~40 MB less of the device's memory.
 * It serves what Main serves, through the UiAutomation the system gives an instrumentation.
 * The ready line goes out as instrumentation status (`am` prints a status's "stream" as it is).
 */
public final class Instr extends Instrumentation {
    private Bundle args;

    @Override
    public void onCreate(Bundle arguments) {
        super.onCreate(arguments);
        args = arguments;
        start();
    }

    @Override
    public void onStart() {
        super.onStart();
        try {
            int port = Integer.parseInt(args.getString("port", "0"));
            String token = args.getString("token", "");
            if (port == 0 || (token.length() > 0 && token.length() < 16)) {
                say("usage: instrument -e port <port> [-e token <token>]");
                finish(2, new Bundle());
                return;
            }
            if (token.length() == 0) token = Main.newToken();
            Thread warm = new Thread(new Warm(), "presto-warm");
            warm.start();
            UiAutomation ua = getUiAutomation();
            // Calls the agent makes to the system count as the shell's (injecting input, running
            // `cmd`): from API 29 an instrumentation may take that identity.
            if (android.os.Build.VERSION.SDK_INT >= 29) ua.adoptShellPermissionIdentity();
            Exec.viaUiAutomation(ua);
            Exec.prewarm();
            // An app's call to the clipboard service must name the app.
            Clipboard.PACKAGE = getTargetContext().getPackageName();
            Main.configure(ua);
            warm.join();
            new Server(ua, port, token, this).run();
        } catch (Throwable t) {
            say("error: " + Util.cause(t));
        }
        finish(1, new Bundle());
    }

    /** The ready line, as the host reads it. */
    void ready(String line) {
        say(line);
    }

    private void say(String line) {
        Bundle b = new Bundle();
        b.putString(Instrumentation.REPORT_KEY_STREAMRESULT, line + "\n");
        sendStatus(0, b);
    }

    /** The warm-up Main does on a thread of its own while the UiAutomation connects. */
    private static final class Warm implements Runnable {
        @Override
        public void run() {
            Input.warm();
            Screen.warm();
        }
    }
}
