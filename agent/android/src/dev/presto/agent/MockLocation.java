package dev.presto.agent;

import android.location.Location;
import android.os.Build;
import android.os.IBinder;
import android.os.SystemClock;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.lang.reflect.Constructor;
import java.lang.reflect.Method;
import java.util.Locale;

/**
 * setLocation's test-provider location, sent again every {@link #EVERY_MS} until the next one
 * or the host leaving. Sent once, it reached only the requests already made: an app that began
 * watching a moment later (a fresh emulator's location service still starting) waited for a
 * fix that never came. speedrun's agent re-sends too.
 *
 * Android 11 has no `cmd location providers`: there the location service is called itself, as
 * the shell package.
 */
final class MockLocation implements Runnable {
    static final long EVERY_MS = 2000;
    private static final String[] PROVIDERS = {"gps", "network"};

    private Thread timer;
    /** The location the timer re-sends ("lat,lon"). */
    private volatile String at;
    /** The mock_location op granted and the test providers added, for this host. */
    private boolean ready;
    /** The location service, where `cmd location` has no `providers` (before API 31); else null. */
    private Object service;

    synchronized void set(double lat, double lon) throws Exception {
        stop();
        if (!ready) {
            run(false, "appops", "set", "com.android.shell", "android:mock_location", "allow");
            if (Build.VERSION.SDK_INT < 31) {
                IBinder binder = (IBinder) Class.forName("android.os.ServiceManager").getMethod("getService", String.class).invoke(null, "location");
                service = Class.forName("android.location.ILocationManager$Stub").getMethod("asInterface", IBinder.class).invoke(null, binder);
            }
            for (String p : PROVIDERS) {
                if (service != null) {
                    Constructor<?> c = Class.forName("com.android.internal.location.ProviderProperties").getConstructors()[0];
                    // Needs nothing and costs nothing; low power, fine accuracy.
                    Object properties = c.newInstance(false, false, false, false, true, true, true, 1, 1);
                    call("addTestProvider", p, properties.getClass(), properties);
                    call("setTestProviderEnabled", p, boolean.class, true);
                    continue;
                }
                run(false, "cmd", "location", "providers", "add-test-provider", p);
                run(false, "cmd", "location", "providers", "set-test-provider-enabled", p, "true");
            }
            ready = true;
        }
        at = String.format(Locale.ROOT, "%.7f,%.7f", lat, lon);
        send(at, true);
        // MockLocation is the timer's body itself: a lambda would be a class of its own in the dex.
        Thread t = new Thread(this, "presto-location");
        t.setDaemon(true);
        t.start();
        timer = t;
    }

    @Override
    public void run() {
        while (true) {
            try {
                Thread.sleep(EVERY_MS);
                send(at, false);
            } catch (InterruptedException e) {
                return;
            } catch (Exception ignored) {
                // the next round tries again
            }
        }
    }

    /** Stops re-sending; the next host sets the providers up again. */
    synchronized void reset() {
        stop();
        ready = false;
    }

    private void stop() {
        if (timer != null) {
            timer.interrupt();
            timer = null;
        }
    }

    private void send(String at, boolean check) throws Exception {
        for (String p : PROVIDERS) {
            if (service != null) {
                String[] ll = at.split(",");
                Location l = new Location(p);
                l.setLatitude(Double.parseDouble(ll[0]));
                l.setLongitude(Double.parseDouble(ll[1]));
                l.setAccuracy(100);
                l.setTime(System.currentTimeMillis());
                l.setElapsedRealtimeNanos(SystemClock.elapsedRealtimeNanos());
                call("setTestProviderLocation", p, Location.class, l);
                continue;
            }
            run(check, "cmd", "location", "providers", "set-test-provider-location", p, "--location", at);
        }
    }

    /** A test provider call of Android 11's location service. */
    private void call(String name, String provider, Class<?> type, Object value) throws Exception {
        for (Method m : service.getClass().getMethods()) {
            if (!m.getName().equals(name)) continue;
            Class<?>[] types = m.getParameterTypes();
            Object[] args = new Object[types.length];
            // By type, as the clipboard's: the provider, the calling package, then nulls.
            int strings = 0;
            for (int i = 0; i < types.length; i++) {
                if (types[i] == type) {
                    args[i] = value;
                } else if (types[i] == String.class) {
                    args[i] = strings == 0 ? provider : strings == 1 ? "com.android.shell" : null;
                    strings++;
                }
            }
            m.invoke(service, args);
            return;
        }
        throw new NoSuchMethodException("ILocationManager." + name);
    }

    /** Runs a program as the shell user; `check`: failing with its output when it fails. */
    private static void run(boolean check, String... argv) throws Exception {
        Process p = new ProcessBuilder(argv).redirectErrorStream(true).start();
        p.getOutputStream().close();
        ByteArrayOutputStream buf = new ByteArrayOutputStream();
        InputStream in = p.getInputStream();
        byte[] chunk = new byte[4096];
        int n;
        while ((n = in.read(chunk)) > 0) buf.write(chunk, 0, n);
        int code = p.waitFor();
        if (check && code != 0) {
            throw new IllegalStateException(String.join(" ", argv) + " failed (" + code + "): "
                    + buf.toString(StandardCharsets.UTF_8.name()).trim());
        }
    }
}
