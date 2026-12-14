package dev.presto.uia

import androidx.test.uiautomator.By
import androidx.test.uiautomator.BySelector
import androidx.test.uiautomator.Configurator
import androidx.test.uiautomator.Direction
import androidx.test.uiautomator.UiObject2
import androidx.test.uiautomator.Until
import org.junit.Test

/**
 * Tester Army's mobile benchmark (github.com/tester-army/e2e, apps/mobile-benchmark) as UiAutomator
 * instrumentation tests, step for step with the bench's flows (bench/tam-flows): each flow starts the
 * app fresh and opens its scenario from the home list (its row's test id is the scenario's name).
 */
class TamScenarios : Base() {
    private fun id(v: String): BySelector = By.res(v)

    /** launchApp with clearState, then the scenario's row: the app stopped, its data cleared, every permission granted. */
    private fun open(name: String) {
        Configurator.getInstance().apply {
            waitForIdleTimeout = 0
            actionAcknowledgmentTimeout = 0
        }
        shell("am force-stop $APP")
        shell("pm clear $APP")
        for (p in PERMISSIONS) shell("pm grant $APP $p")
        start(APP)
        tap(id(name))
    }

    /** The EditText that is the n-th on the screen: fields with no label or id of their own, in order. */
    private fun field(i: Int): UiObject2 {
        val end = System.currentTimeMillis() + WAIT_MS
        while (true) {
            val all = device.findObjects(By.clazz("android.widget.EditText"))
            if (all.size > i) return all[i]
            check(System.currentTimeMillis() < end) { "no field $i" }
            sleep(100)
        }
    }

    /** Typed into: a tap on it, then its text set. */
    private fun type(selector: BySelector, value: String) {
        val f = find(selector)
        f.tap()
        f.text = value
    }

    private fun typeField(i: Int, value: String) {
        val f = field(i)
        f.tap()
        f.text = value
    }

    /** A press held for `ms` on the element's middle (a swipe in place of that many 5 ms steps). */
    private fun hold(el: UiObject2, ms: Long) {
        val c = el.visibleCenter
        device.swipe(c.x, c.y, c.x, c.y, (ms / 5).toInt())
    }

    /** A tap at a fraction of the screen's size, where a shape with no label is. */
    private fun tapAt(fx: Double, fy: Double) = device.click((width() * fx).toInt(), (height() * fy).toInt())

    /** Into view down the screen's list, as far as it takes. */
    private fun into(selector: BySelector): BySelector {
        scrollTo(selector, Direction.DOWN, attempts = 200)
        still(selector)
        return selector
    }

    // ---- the flows -------------------------------------------------------------------------------------

    @Test
    fun login_form() {
        open("Login Form")
        type(id("email-input"), "tester@tester.army")
        type(id("password-input"), "benchmark123")
        hideKeyboard()
        tap(id("login-button"))
        expectText(id("success-message"), "Logged in successfully")
        tap(id("logout-button"))
        find(id("login-button"))
    }

    @Test
    fun infinite_scroll_list() {
        open("Infinite Scroll List")
        tap(into(id("item-137")))
        find(text("Found item 137"))
    }

    @Test
    fun modal_flow() {
        open("Modal Flow")
        tap(id("open-modal-button"))
        tapUntil(id("continue-button"), textMatches("(?i)confirm"))
        // The native alert's button, which Android spells in capitals.
        tap(textMatches("(?i)confirm"))
        find(text("Flow completed"))
    }

    @Test
    fun bottom_tabs() {
        open("Bottom Tabs")
        find(id("home-tab-content"))
        tap(id("tab-actions"))
        tap(id("complete-action-button"))
        find(text("Action completed"))
    }

    @Test
    fun text_input_variations() {
        open("Text Input Variations")
        type(id("username-input"), "tester")
        type(id("pin-input"), "1234")
        type(id("notes-input"), "Notes long enough to count")
        hideKeyboard()
        tap(id("submit-button"))
        find(text("Form submitted"))
    }

    @Test
    fun gestures() {
        open("Gestures")
        hold(find(id("long-press-target")), 1_200)
        find(text("Step 2 of 3"))
        // A swipe the app counts: the whole width of the target, quickly.
        find(id("swipe-target")).swipe(Direction.LEFT, 1.0f, 5_000)
        find(text("Step 3 of 3"))
        doubleTap(find(id("double-tap-target")))
        find(text("All gestures completed"))
    }

    @Test
    fun async_states() {
        open("Async States")
        find(text("Pull down to refresh and reveal your reward"))
        // Pull to refresh, again until the reward shows.
        var i = 0
        while (i++ < 5 && !exists(id("claim-button"))) find(id("reward-scroll")).swipe(Direction.DOWN, 0.8f)
        tap(id("claim-button"))
        find(text("Reward claimed"))
    }

    @Test
    fun debounced_search() {
        open("Debounced Search")
        type(id("search-input"), "benchmark target")
        hideKeyboard()
        tapUntil(id("result-Benchmark Target"), text("Selected Benchmark Target"))
    }

    @Test
    fun huge_virtualized_list() {
        open("Huge Virtualized List")
        find(text("Row 0001"))
        tap(into(id("row-512")))
        find(text("Found Row 0512"))
    }

    @Test
    fun sticky_chrome_target() {
        open("Sticky Chrome Target")
        tap(id("continue-button"))
        find(text("Accept the terms at the bottom first"))
        into(id("accept-terms"))
        // In the tree is not in the clear: the checkbox can sit under the sticky footer, which takes
        // a tap at its centre. A short drag more while the footer covers any of it.
        val footer = find(id("continue-button")).visibleBounds
        for (i in 0 until 10) {
            val box = find(id("accept-terms")).visibleBounds
            if (box.bottom <= footer.top) break
            drag(width() / 2, (height() * 0.6).toInt(), width() / 2, (height() * 0.5).toInt(), 300)
        }
        tap(into(id("accept-terms")))
        find(text("Terms accepted ✓"))
        tap(id("continue-button"))
        expectText(id("success-message"), "Terms accepted")
    }

    @Test
    fun permission_prompt() {
        open("Permission Prompt")
        tap(id("request-permission"))
        // The system dialog, when the app has to ask: whichever shows first.
        val either = find(textMatches("While using the app|Microphone enabled"))
        if (either.text != "Microphone enabled") tap(text("While using the app"))
        find(text("Microphone enabled"))
    }

    @Test
    fun product_catalog() {
        open("Product Catalog")
        tap(id("product-trail-mix-500"))
        tap(id("quantity-increase"))
        expectText(id("quantity-value"), "2")
        tap(id("add-to-cart"))
        tap(id("open-cart"))
        find(text("Order ready: 2 × Trail Mix 500 g"))
    }

    @Test
    fun error_recovery() {
        open("Error Recovery")
        find(id("error-banner"))
        tap(id("retry-button"))
        tap(id("delete-draft"))
        tap(id("confirm-delete"))
        find(text("Draft deleted"))
    }

    @Test
    fun choice_controls() {
        open("Choice Controls")
        for (t in listOf("size-medium", "topping-cheese", "topping-olives", "rush-delivery", "place-order")) tap(id(t))
        find(text("Order placed: Medium with Cheese, Olives (rush)"))
    }

    @Test
    fun sequential_onboarding() {
        open("Sequential Onboarding")
        type(id("email-input"), "jane@example.com")
        hideKeyboard()
        tap(id("continue-button"))
        type(id("first-name-input"), "Jane")
        hideKeyboard()
        type(into(id("last-name-input")), "Merchant")
        hideKeyboard()
        tapUntil(id("continue-button"), id("phone-input"))
        type(id("phone-input"), "0612435678")
        hideKeyboard()
        tap(id("continue-button"))
        find(text("Onboarding complete"))
        for (t in listOf("jane@example.com", "Jane Merchant", "0612435678")) find(text(t))
    }

    @Test
    fun broken_accessibility() {
        open("Broken Accessibility")
        find(text("Tap the green circle to continue"))
        // The shapes carry no label: the green circle by where it is on screen.
        tapAt(0.587, 0.58)
        typeField(0, "7291")
        tap(text("→"))
        find(text("Access granted"))
    }

    @Test
    fun vision_only() {
        open("Vision Only")
        find(text("Progress: 0/3"))
        // The shapes have no labels: square, circle and diamond by where they are.
        for (fx in listOf(0.694, 0.306, 0.5)) tapAt(fx, 0.6075)
        find(text("Sequence complete"))
    }

    @Test
    fun flattened_registration_form() {
        open("Flattened Registration Form")
        // The fields have no label or id of their own: in order, under their captions.
        for ((i, v) in listOf("Jane", "Merchant", "jane@example.com", "benchmark123").withIndex()) typeField(i, v)
        hideKeyboard()
        tap(text("CREATE ACCOUNT"))
        find(text("Account created"))
    }

    @Test
    fun flattened_login() {
        open("Flattened Login")
        typeField(0, "tester@tester.army")
        typeField(1, "benchmark123")
        hideKeyboard()
        tap(text("SIGN IN"))
        find(text("Logged in successfully"))
    }

    @Test
    fun webview_accessibility() {
        open("WebView Accessibility")
        // The page renders after the native screen; its coupon code is read from it.
        val code = find(id("coupon")).contentDescription
        type(id("coupon-input"), code ?: "TA-BENCH-50")
        hideKeyboard()
        tap(id("terms"))
        tap(id("apply"))
        find(text("Coupon applied"))
    }

    @Test
    fun photo_picker() {
        // The receipt is on the device already: run.mjs pushed it and had the media scanner see it,
        // as the host side of this scenario.
        open("Photo Picker")
        tap(id("choose-photo"))
        // The system photo picker, newest first.
        tap(By.descStartsWith("Photo taken on"))
        check(find(id("success-message")).text.startsWith("Receipt attached: ")) { "no receipt attached" }
    }

    @Test
    fun control_inventory() {
        open("Control Inventory")
        // One exercise per verb, a tab of controls at a time, each checked by its status line.
        val name = find(id("name-input"))
        name.tap()
        name.text = ""
        name.text = "Grace Hopper"
        hideKeyboard()
        expectText(id("name-echo"), "name: Grace Hopper")
        tap(id("tab-toggles"))
        tap(id("wifi-switch"))
        expectText(id("wifi-status"), "wifi: on")
        tap(id("newsletter-checkbox"))
        expectText(id("newsletter-status"), "newsletter: on")
        tap(id("size-large"))
        expectText(id("size-status"), "size: Large")
        find(into(id("delayed-button")))
        find(id("delayed-button").enabled(true))
        tap(id("delayed-button"))
        expectText(id("delayed-status"), "delayed: pressed")
        tap(id("tab-gestures"))
        find(id("long-press-target")).longClick()
        expectText(id("gesture-status"), "gesture: long press")
        doubleTap(find(id("double-tap-target")))
        check(Regex("^2 taps").containsMatchIn(find(id("tap-count")).text)) { "not 2 taps" }
        tap(into(id("tap-pad")))
        check(Regex("^pad: (?!none)").containsMatchIn(find(id("pad-status")).text)) { "pad: none" }
        // Leftward, as bench/tam-flows: on iOS 26 a rightward pan is the full-width back swipe.
        find(into(id("swipe-pad"))).swipe(Direction.LEFT, 0.8f)
        check(Regex("^swipe: .* to ").containsMatchIn(find(id("swipe-status")).text)) { "no swipe" }
    }

    private companion object {
        const val APP = "dev.e2e.benchmark"
        val PERMISSIONS = listOf(
            "android.permission.CAMERA",
            "android.permission.RECORD_AUDIO",
            "android.permission.ACCESS_FINE_LOCATION",
            "android.permission.POST_NOTIFICATIONS",
            "android.permission.READ_MEDIA_IMAGES",
        )
    }
}
