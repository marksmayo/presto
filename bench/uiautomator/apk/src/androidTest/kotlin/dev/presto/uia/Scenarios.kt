package dev.presto.uia

import android.content.Context
import android.content.Intent
import android.graphics.Rect
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.By
import androidx.test.uiautomator.BySelector
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.UiObject2
import androidx.test.uiautomator.Until
import org.junit.Before
import org.junit.Test
import java.util.regex.Pattern

/**
 * The Android benchmark's Settings scenarios (the .yaml files of bench/flows) as the instrumentation tests
 * Android's own documentation shows for UiAutomator: a [UiDevice] from the instrumentation, the app
 * started by an intent, each element found by a [BySelector] with a wait, step for step with its
 * flow file. One test per scenario, run on its own through `am instrument -e class ...#name`.
 */
class Scenarios {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val context: Context = instrumentation.context
    private lateinit var device: UiDevice

    @Before
    fun setUp() {
        device = UiDevice.getInstance(instrumentation)
    }

    // ---- what every scenario does -------------------------------------------------------------

    /** Starts the app from a clean task, as `launchApp` does, and waits for its window. */
    private fun launch(pkg: String) {
        val intent = context.packageManager.getLaunchIntentForPackage(pkg) ?: error("no launcher for $pkg")
        intent.addFlags(Intent.FLAG_ACTIVITY_CLEAR_TASK or Intent.FLAG_ACTIVITY_NEW_TASK)
        context.startActivity(intent)
        check(device.wait(Until.hasObject(By.pkg(pkg).depth(0)), WAIT_MS)) { "$pkg did not come up" }
    }

    /** An element, waited for. */
    private fun find(selector: BySelector): UiObject2 =
        device.wait(Until.findObject(selector), WAIT_MS) ?: error("not found: $selector")

    private fun text(t: String): BySelector = By.text(t)

    private fun tap(selector: BySelector) = find(selector).click()

    private fun visible(selector: BySelector) {
        find(selector)
    }

    private fun notVisible(selector: BySelector) {
        check(device.findObject(selector) == null) { "on screen: $selector" }
    }

    private fun back() {
        device.pressBack()
        device.waitForIdle()
    }

    /** Scrolls the first scrollable down or up until the element shows. */
    private fun scrollTo(selector: BySelector, down: Boolean) {
        val end = System.currentTimeMillis() + WAIT_MS * 3
        while (device.findObject(selector) == null) {
            check(System.currentTimeMillis() < end) { "not found after scrolling: $selector" }
            val list = device.findObject(By.scrollable(true)) ?: error("nothing scrolls")
            list.setGestureMargin(device.displayWidth / 5)
            list.scroll(if (down) androidx.test.uiautomator.Direction.DOWN else androidx.test.uiautomator.Direction.UP, 0.8f)
        }
    }

    // ---- Settings (com.android.settings) -------------------------------------------------------

    @Test
    fun launch() {
        launch(SETTINGS)
        visible(text("Network & internet"))
    }

    @Test
    fun navigate() {
        launch(SETTINGS)
        for ((screen, check) in listOf("Network & internet" to "Internet", "Connected devices" to "Pair new device", "Apps" to "Recently opened apps")) {
            tap(text(screen))
            visible(text(check))
            back()
        }
        visible(text("Notifications"))
    }

    @Test
    fun scroll() {
        launch(SETTINGS)
        scrollTo(text("About emulated device"), down = true)
        tap(text("About emulated device"))
        visible(text("Device name"))
        back()
        scrollTo(text("Network & internet"), down = false)
    }

    @Test
    fun input() {
        launch(SETTINGS)
        tap(text("Search Settings"))
        val field = find(By.focused(true))
        field.text = "brightness level"
        field.text = ""
        field.text = "dark theme"
        device.pressBack() // the keyboard
        back()
    }

    @Test
    fun assertions() {
        launch(SETTINGS)
        for (t in listOf("Network & internet", "Connected devices", "Apps", "Notifications", "Sound & vibration", "Display & touch", "Search Settings")) {
            visible(text(t))
        }
        visible(By.res(SETTINGS, "search_bar_title"))
        visible(By.text(Pattern.compile("Mobile.*hotspot")))
        // No relative selectors in UiAutomator: the two elements' frames are compared.
        val apps: Rect = find(text("Apps")).visibleBounds
        val devices: Rect = find(text("Connected devices")).visibleBounds
        check(apps.top >= devices.bottom) { "Apps is not below Connected devices" }
        notVisible(text("This text is not on screen"))
        for (t in listOf("Network & internet", "Connected devices", "Apps", "Notifications")) visible(text(t))
    }

    @Test
    fun taps() {
        launch(SETTINGS)
        repeat(5) {
            tap(text("Network & internet"))
            visible(text("Internet"))
            back()
        }
    }

    @Test
    fun trivial() {
        device.pressHome()
    }

    private companion object {
        const val SETTINGS = "com.android.settings"
        const val WAIT_MS = 10_000L
    }
}
