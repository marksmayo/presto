package dev.presto.uia

import android.graphics.Rect
import androidx.test.uiautomator.By
import androidx.test.uiautomator.Direction
import org.junit.Test

/**
 * The Android benchmark's Settings scenarios (the .yaml files of bench/flows) as the instrumentation
 * tests Android's own documentation shows for UiAutomator, step for step with each flow file. One
 * test per scenario, run on its own through `am instrument -e class ...#name`.
 */
class Scenarios : Base() {
    private fun scrollInto(selector: androidx.test.uiautomator.BySelector, down: Boolean) {
        val end = System.currentTimeMillis() + WAIT_MS * 3
        while (device.findObject(selector) == null) {
            check(System.currentTimeMillis() < end) { "not found after scrolling: $selector" }
            val list = device.findObject(By.scrollable(true)) ?: error("nothing scrolls")
            list.setGestureMargin(device.displayWidth / 5)
            list.scroll(if (down) Direction.DOWN else Direction.UP, 0.8f)
        }
    }

    @Test
    fun launch() {
        start(SETTINGS)
        visible(text("Network & internet"))
    }

    @Test
    fun navigate() {
        start(SETTINGS)
        for ((screen, check) in listOf("Network & internet" to "Internet", "Connected devices" to "Pair new device", "Apps" to "Recently opened apps")) {
            tap(text(screen))
            visible(text(check))
            back()
        }
        visible(text("Notifications"))
    }

    @Test
    fun scroll() {
        start(SETTINGS)
        scrollInto(text("About emulated device"), down = true)
        tap(text("About emulated device"))
        visible(text("Device name"))
        back()
        scrollInto(text("Network & internet"), down = false)
    }

    @Test
    fun input() {
        start(SETTINGS)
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
        start(SETTINGS)
        for (t in listOf("Network & internet", "Connected devices", "Apps", "Notifications", "Sound & vibration", "Display & touch", "Search Settings")) {
            visible(text(t))
        }
        visible(By.res(SETTINGS, "search_bar_title"))
        visible(textMatches("Mobile.*hotspot"))
        // No relative selectors in UiAutomator: the two elements' frames are compared.
        val apps: Rect = find(text("Apps")).visibleBounds
        val devices: Rect = find(text("Connected devices")).visibleBounds
        check(apps.top >= devices.bottom) { "Apps is not below Connected devices" }
        check(!exists(text("This text is not on screen"))) { "\"This text is not on screen\" is on screen" }
        for (t in listOf("Network & internet", "Connected devices", "Apps", "Notifications")) visible(text(t))
    }

    @Test
    fun taps() {
        start(SETTINGS)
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
    }
}
