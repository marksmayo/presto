package dev.presto.agent;

import android.accessibilityservice.AccessibilityServiceInfo;
import android.app.Instrumentation;
import android.app.UiAutomation;
import android.os.Bundle;

/**
 * SPIKE: the agent as an instrumentation, forked from the zygote (sharing its boot image and
 * libraries) instead of a standalone app_process. Started with
 *
 *   am instrument -w -e port P -e token T dev.presto.spike/dev.presto.agent.Instr
 *
 * Only for measuring the memory and the start time of that process model.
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
        int port = Integer.parseInt(args.getString("port", "8766"));
        String token = args.getString("token");
        String mode = args.getString("mode", "server");
        if (mode.equals("bare")) {
            // Nothing at all: the floor of an instrumentation process.
            try { Thread.sleep(60000); } catch (InterruptedException e) { }
            finish(1, new Bundle());
            return;
        }
        if (mode.equals("ua")) {
            getUiAutomation();
            try { Thread.sleep(60000); } catch (InterruptedException e) { }
            finish(1, new Bundle());
            return;
        }
        try {
            Input.warm();
            Screen.warm();
            UiAutomation ua = getUiAutomation();
            AccessibilityServiceInfo info = ua.getServiceInfo();
            info.flags |= AccessibilityServiceInfo.FLAG_INCLUDE_NOT_IMPORTANT_VIEWS
                    | AccessibilityServiceInfo.FLAG_REPORT_VIEW_IDS
                    | AccessibilityServiceInfo.FLAG_RETRIEVE_INTERACTIVE_WINDOWS;
            info.eventTypes = Main.EVENT_TYPES;
            ua.setServiceInfo(info);
            new Server(ua, port, token).run();
        } catch (Throwable t) {
            android.util.Log.e("presto-spike", "agent failed: " + Util.cause(t));
        }
        finish(1, new Bundle());
    }
}
