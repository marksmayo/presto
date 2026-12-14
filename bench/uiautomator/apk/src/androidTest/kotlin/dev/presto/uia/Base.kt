package dev.presto.uia

import android.content.Context
import android.graphics.Rect
import android.view.KeyEvent
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.By
import androidx.test.uiautomator.BySelector
import androidx.test.uiautomator.Direction
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.UiObject2
import androidx.test.uiautomator.Until
import org.junit.Before
import java.util.regex.Pattern

const val WAIT_MS = 10_000L

/**
 * What every scenario's tests share, written with Android's own UiAutomator: a [UiDevice] from the
 * instrumentation, apps started by intents or `am`, each element found by a [BySelector] with a wait,
 * input as UiDevice and UiObject2 send it.
 */
abstract class Base {
    protected val instrumentation = InstrumentationRegistry.getInstrumentation()
    protected val context: Context = instrumentation.context
    protected lateinit var device: UiDevice

    @Before
    fun setUp() {
        device = UiDevice.getInstance(instrumentation)
        // Views Android does not mark important for accessibility (a progress bar) are left out of the tree
        // unless asked for, as the Appium driver does by default.
        val automation = instrumentation.uiAutomation
        automation.serviceInfo = automation.serviceInfo.apply { flags = flags or android.accessibilityservice.AccessibilityServiceInfo.FLAG_INCLUDE_NOT_IMPORTANT_VIEWS }
    }

    // ---- selectors ------------------------------------------------------------------------------

    protected fun text(t: String): BySelector = By.text(t)
    protected fun textMatches(re: String): BySelector = By.text(Pattern.compile(re))

    // ---- finding and waiting ----------------------------------------------------------------------

    protected fun shell(command: String): String = device.executeShellCommand(command)

    /** An element, waited for. */
    protected fun find(selector: BySelector, ms: Long = WAIT_MS): UiObject2 =
        device.wait(Until.findObject(selector), ms) ?: error("not found: $selector; on screen: ${onScreen()}")

    /** What is on screen, for a failure's message: the texts and descriptions of the elements. */
    protected fun onScreen(): String =
        device.findObjects(By.clazz(Pattern.compile(".*"))).mapNotNull { it.text ?: it.contentDescription }.filter { it.isNotBlank() }.take(40).joinToString(" | ")

    /** Whether the element shows within `ms`. */
    protected fun shows(selector: BySelector, ms: Long = WAIT_MS): Boolean = device.wait(Until.hasObject(selector), ms)

    protected fun visible(selector: BySelector, ms: Long = WAIT_MS) {
        check(shows(selector, ms)) { "not visible: $selector; on screen: ${onScreen()}" }
    }

    protected fun hidden(selector: BySelector, ms: Long = 7_000) {
        check(device.wait(Until.gone(selector), ms)) { "still visible: $selector" }
    }

    protected fun exists(selector: BySelector): Boolean = device.hasObject(selector)

    /** A click at the element's middle: UiDevice's, which does not wait for the screen to go idle (this app never does). */
    protected fun UiObject2.tap() = visibleCenter.let { device.click(it.x, it.y) }

    protected fun tap(selector: BySelector) = find(selector).tap()

    protected fun sleep(ms: Long) = Thread.sleep(ms)

    /** An element's state, waited for to be what is wanted (a checkbox ticks a moment after the tap). */
    protected fun expectState(selector: BySelector, name: String, want: Boolean) {
        val end = System.currentTimeMillis() + 3_000
        while (true) {
            val el = find(selector)
            val got = when (name) {
                "enabled" -> el.isEnabled
                "checked" -> el.isChecked
                "selected" -> el.isSelected
                "focused" -> el.isFocused
                else -> error("no state $name")
            }
            if (got == want) return
            check(System.currentTimeMillis() < end) { "$selector: $name is not $want" }
            sleep(150)
        }
    }

    protected fun expectText(selector: BySelector, want: String) {
        val end = System.currentTimeMillis() + 3_000
        while (true) {
            val got = find(selector).text
            if (got == want) return
            check(System.currentTimeMillis() < end) { "$selector: text is \"$got\", not \"$want\"" }
            sleep(150)
        }
    }

    // ---- the device ---------------------------------------------------------------------------------

    /** Starts an app from a clean task, as `launchApp` does, and waits for its window. */
    protected fun start(pkg: String) {
        // As a developer starts an app from a shell: monkey, which needs no package visibility.
        shell("monkey -p $pkg -c android.intent.category.LAUNCHER 1")
        check(device.wait(Until.hasObject(By.pkg(pkg).depth(0)), WAIT_MS)) { "$pkg did not come up" }
    }

    protected fun back() {
        device.pressBack()
    }

    protected fun width() = device.displayWidth
    protected fun height() = device.displayHeight

    /** A finger down at one point and up at another, in `ms`; the swipe's steps are 5 ms each. */
    protected fun drag(x1: Int, y1: Int, x2: Int, y2: Int, ms: Long = 400) {
        device.swipe(x1, y1, x2, y2, (ms / 5).toInt().coerceAtLeast(1))
    }

    /** A tap held for `ms` (150 by default: a gesture handler counts a press only after about 130 ms), as a finger's is. */
    protected fun press(x: Int, y: Int, ms: Long = 150) = device.swipe(x, y, x, y, (ms / 5).toInt())

    /** Two such taps, 40 ms apart: a double tap. */
    protected fun doubleTap(el: UiObject2) {
        val c = el.visibleCenter
        device.click(c.x, c.y)
        sleep(60)
        device.click(c.x, c.y)
    }

    /** Backspace as a finger presses it: the keyboard's own delete key (an injected key code does not reach the app's key counter). */
    protected fun backspace(times: Int = 1) {
        repeat(times) {
            val key = device.findObject(By.pkg("com.google.android.inputmethod.latin").desc(Pattern.compile("(?i)delete|backspace")))
            if (key != null) key.tap() else device.pressKeyCode(KeyEvent.KEYCODE_DEL)
        }
    }

    /** A swipe from the element's middle, a long way (a fraction of the screen) in the direction: a quick drag. */
    protected fun swipeFrom(el: UiObject2, direction: Direction, dist: Double = 0.25, ms: Long = 250) {
        val c = el.visibleCenter
        val dx = (width() * dist).toInt()
        val dy = (height() * dist).toInt()
        val (tx, ty) = when (direction) {
            Direction.LEFT -> (c.x - dx) to c.y
            Direction.RIGHT -> (c.x + dx) to c.y
            Direction.UP -> c.x to (c.y - dy)
            Direction.DOWN -> c.x to (c.y + dy)
        }
        drag(c.x, c.y, tx.coerceIn(1, width() - 1), ty.coerceIn(1, height() - 1), ms)
    }

    /** The keyboard's action key (Done, Go, Search, Send), as a finger presses it; Enter where there is none. */
    protected fun enter() {
        val key = device.findObject(By.pkg("com.google.android.inputmethod.latin").desc(Pattern.compile("(?i)done|go|search|send|enter|next")))
        if (key != null) key.tap() else device.pressEnter()
    }

    /** A tap, again when what it should have opened did not: as Maestro's tapOn does, up to three times. */
    protected fun tapUntil(selector: BySelector, expected: BySelector, ms: Long = 3_000) {
        repeat(3) {
            tap(selector)
            if (shows(expected, ms)) return
        }
        visible(expected)
    }

    /** Digits and letters typed as the key events a keyboard sends, one key at a time. */
    protected fun typeKeys(value: String) {
        for (c in value) {
            val code = when (c) {
                in '0'..'9' -> KeyEvent.KEYCODE_0 + (c - '0')
                in 'a'..'z' -> KeyEvent.KEYCODE_A + (c - 'a')
                else -> error("no key for $c")
            }
            device.pressKeyCode(code)
        }
    }

    /** Text into a field, after a tap on it. */
    protected fun typeInto(selector: BySelector, value: String, keys: Boolean = false) {
        val field = find(selector)
        field.tap()
        // A tap that did not focus the field is made again: the text would go to what has the focus.
        if (!field.isFocused) {
            sleep(300)
            field.tap()
        }
        if (keys) typeKeys(value) else inputText(value)
    }

    /** Typed into what has focus, after what it has, as `adb shell input text` types (a field's text is its hint while it is empty). */
    protected fun inputText(value: String) {
        shell("input text " + value.replace(" ", "%s"))
    }

    protected fun keyboardShown(): Boolean = shell("dumpsys input_method").contains("mInputShown=true")

    /** The keyboard down: Back takes it down. */
    protected fun hideKeyboard() {
        if (keyboardShown()) {
            device.pressBack()
            sleep(300)
        }
    }

    /** Into view by swiping the content the other way, as a finger would; `direction` is the content's. */
    protected fun scrollTo(selector: BySelector, direction: Direction = Direction.DOWN, attempts: Int = 40) {
        val w = width()
        val h = height()
        // A screen just opened may not have drawn its list yet.
        if (shows(selector, 1_500)) return
        for (i in 0 until attempts) {
            if (exists(selector)) return
            when (direction) {
                Direction.DOWN -> drag(w / 2, (h * 0.7).toInt(), w / 2, (h * 0.35).toInt(), 300)
                Direction.UP -> drag(w / 2, (h * 0.35).toInt(), w / 2, (h * 0.7).toInt(), 300)
                Direction.RIGHT -> drag((w * 0.8).toInt(), h / 2, (w * 0.2).toInt(), h / 2, 300)
                Direction.LEFT -> drag((w * 0.2).toInt(), h / 2, (w * 0.8).toInt(), h / 2, 300)
            }
            // A pager snaps to its page after the drag.
            sleep(400)
        }
        visible(selector, 1_000)
    }

    /** The element's frame, once it has stopped moving: a popup slides in and a tap on where it was misses. */
    protected fun still(selector: BySelector): UiObject2 {
        var el = find(selector)
        var was: Rect = el.visibleBounds
        for (i in 0 until 20) {
            sleep(50)
            el = find(selector)
            val now = el.visibleBounds
            if (now == was) break
            was = now
        }
        return el
    }
}
