package dev.presto.uia

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.view.KeyEvent
import androidx.test.uiautomator.By
import androidx.test.uiautomator.BySelector
import androidx.test.uiautomator.Configurator
import androidx.test.uiautomator.Direction
import org.junit.Test

/**
 * The Speedrun Bench app's flows (github.com/hubastard/speedrun, bench/app/flows) as UiAutomator
 * instrumentation tests, step for step with the flow files. What Maestro does in one command
 * (launchApp with clearState, permissions) is `pm clear`, `pm grant` and `am start`, as a developer
 * would script it.
 */
class AppScenarios : Base() {
    private fun id(v: String): BySelector = By.res(v)

    /** launchApp: the app stopped, its data cleared when asked (clearState), every permission granted, then opened. */
    private fun launchApp(clear: Boolean = false) {
        // The app never stops animating: UiAutomator's waits for an idle screen, before each lookup and after
        // each click, would run out every time, and a toast or a loading bar of 2 s would be gone by the
        // next step: both switched off, as its documentation advises for such an app.
        Configurator.getInstance().apply {
            waitForIdleTimeout = 0
            actionAcknowledgmentTimeout = 0
        }
        shell("am force-stop $APP")
        if (clear) {
            shell("pm clear $APP")
            for (p in PERMISSIONS) shell("pm grant $APP $p")
        }
        shell("am start -n $APP/.MainActivity")
        check(device.wait(androidx.test.uiautomator.Until.hasObject(By.pkg(APP).depth(0)), WAIT_MS)) { "$APP did not come up" }
    }

    private fun guest() {
        launchApp(clear = true)
        tap(id("onboarding-skip"))
        tap(id("guest"))
        visible(id("tab-home"))
    }

    /** Home, or the notification prompt over it: either means the sign in is done. */
    private fun home() {
        val end = System.currentTimeMillis() + 15_000
        while (!exists(id("tab-home")) && !exists(id("notify-title"))) {
            check(System.currentTimeMillis() < end) { "no home screen after the sign in" }
            sleep(200)
        }
    }

    private fun dismissNotify() {
        if (shows(id("notify-title"), WAIT_MS)) still(id("notify-later")).tap()
    }

    private fun signIn(phone: String, code: String, remember: Boolean) {
        launchApp(clear = true)
        tap(id("onboarding-skip"))
        typeInto(id("phone-input"), phone, keys = true)
        if (remember) tap(id("remember-me"))
        tap(id("next"))
        visible(id("code-input"))
        typeInto(id("code-input"), code, keys = true)
        home()
        dismissNotify()
        visible(textMatches("Hi, .*"))
    }

    private fun addToCart(product: String, size: String) {
        tap(id("tab-shop"))
        // A tap as the list settles is lost: again when the product did not open, as Maestro's tapOn.
        var i = 0
        while (true) {
            scrollTo(id("product-$product"))
            tap(id("product-$product"))
            if (shows(id("size-$size"), 3_000)) break
            check(++i < 3) { "product-$product did not open" }
        }
        tap(id("size-$size"))
        tap(id("add-to-cart"))
        visible(text("Added to cart"))
        tap(id("header-back"))
    }

    // ---- the flows -------------------------------------------------------------------------------------

    @Test
    fun sign_in() {
        launchApp(clear = true)
        tap(id("onboarding-skip"))
        expectState(id("next"), "enabled", false)
        typeInto(id("phone-input"), "5550101234", keys = true)
        visible(text("(555) 010-1234"))
        expectState(id("next"), "enabled", true)
        backspace(4)
        visible(text("(555) 010"))
        typeInto(id("phone-input"), "1234", keys = true)
        tap(id("next"))
        visible(text("Sent to (555) 010-1234"))
        typeInto(id("code-input"), "111111", keys = true)
        visible(text("Wrong code, try again"), 5_000)
        typeInto(id("code-input"), "123456", keys = true)
        home()
        if (exists(id("notify-title"))) tap(id("notify-on"))
        visible(text("Hi, Alex"))
    }

    @Test
    fun onboarding() {
        launchApp(clear = true)
        visible(text("Discover"))
        visible(text("Page 1 of 3"))
        val w = width()
        val y = height() / 2
        fun across(from: Double, to: Double) = drag((w * from).toInt(), y, (w * to).toInt(), y, 250)
        across(0.8, 0.2)
        visible(text("Page 2 of 3"))
        across(0.9, 0.1)
        visible(text("Page 3 of 3"))
        visible(text("Share"))
        scrollTo(text("Discover"), Direction.LEFT)
        visible(text("Page 1 of 3"))
        scrollTo(text("Share"), Direction.RIGHT)
        visible(text("Page 3 of 3"))
        tap(text("Get started"))
        visible(text("Let's start with your phone number"))
        launchApp()
        visible(text("Let's start with your phone number"))
        hidden(text("Discover"), 1_000)
    }

    @Test
    fun cart() {
        guest()
        addToCart("5", "S")
        addToCart("9", "XL")
        addToCart("21", "M")
        visible(text("Cart (3)"))
        tapUntil(id("cart-button"), text("Trail Cap"))
        visible(text("Classic Sneaker"))
        tap(id("line-plus-0"))
        tap(id("line-plus-0"))
        expectText(id("line-qty-0"), "× 3")
        tap(id("line-minus-0"))
        expectText(id("line-qty-0"), "× 2")
        swipeFrom(find(id("cart-line-1")), Direction.LEFT, 0.4)
        tap(id("remove-1"))
        hidden(text("Trail Notebook"))
        hidden(id("cart-line-2"))
        visible(textMatches("Total \\$.*"))
    }

    @Test
    fun chat() {
        guest()
        tap(id("tab-chats"))
        tap(id("chat-bot"))
        visible(text("Hi! Ask me anything."))
        expectState(id("send"), "enabled", false)
        typeInto(id("message-input"), "Hello there")
        tap(id("send"))
        visible(text("You said: Hello there"))
        doubleTap(find(id("message-1")))
        visible(textMatches(".*❤️ Loved"))
        find(id("message-2")).longClick()
        tap(id("menu-copy"))
        visible(text("Copied"))
        find(id("message-2")).longClick()
        visible(id("menu-delete"))
        press(width() / 2, (height() * 0.1).toInt())
        hidden(id("menu-delete"))
        find(id("message-2")).longClick()
        tap(id("menu-delete"))
        hidden(text("You said: Hello there"))
        // setClipboard, then a paste into the field with Android's paste key.
        instrumentation.runOnMainSync {
            (context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager)
                .setPrimaryClip(ClipData.newPlainText("text", "Pasted hello"))
        }
        tap(id("message-input"))
        device.pressKeyCode(KeyEvent.KEYCODE_PASTE)
        tap(id("send"))
        visible(text("You said: Pasted hello"))
        tap(id("quick-Track my order"))
        visible(text("You said: Track my order"))
    }

    // ---- more flows --------------------------------------------------------------------------------

    /** Text into what has focus, after what it has. */
    private fun typeFocused(value: String) {
        find(By.focused(true))
        inputText(value)
    }

    private fun lab(screen: String) {
        tap(id("tab-lab"))
        tap(id("lab-$screen"))
    }

    /** Opens a scene from the list; a tap as the list slides back in is lost, so again when nothing opened. */
    private fun openScene(name: String) {
        repeat(3) {
            scrollTo(id("scene-$name"))
            tap(id("scene-$name"))
            if (shows(id("lab-tap"), 3_000)) return
        }
        error("scene-$name did not open")
    }

    private fun scene(name: String) {
        openScene(name)
        // The layout shift's banner comes after 1 s and pushes the Tap button down: taps after it.
        if (name == "shift") {
            visible(id("shift-banner"))
            still(id("lab-tap"))
        }
        repeat(3) { tap(id("lab-tap")) }
        visible(text("Taps: 3"))
        tap(id("header-back"))
        hidden(id("lab-tap"))
    }

    @Test
    fun animations() {
        guest()
        lab("animations")
        for (name in listOf("still", "reanimated", "native-driver", "js-driver", "lottie", "spinner", "ticker", "counter", "marquee", "shimmer", "carousel", "progress")) scene(name)
    }

    @Test
    fun remember_me() {
        signIn("5550109999", "123456", remember = true)
        // clearState: the app's data gone, then opened again.
        shell("am force-stop $APP")
        shell("pm clear $APP")
        shell("am start -n $APP/.MainActivity")
        check(device.wait(androidx.test.uiautomator.Until.hasObject(By.pkg(APP).depth(0)), WAIT_MS)) { "$APP did not come up" }
        tap(id("onboarding-skip"))
        visible(text("Let's start with your phone number"))
        launchApp(clear = true)
        tap(id("onboarding-skip"))
        visible(text("Let's start with your phone number"))
    }

    @Test
    fun feed() {
        signIn("5550101234", "123456", remember = false)
        visible(textMatches("Post 1: .*"))
        visible(id("announcement"))
        visible(id("promo-banner"), 5_000)
        tap(id("like-1"))
        visible(textMatches("Liked \u00b7 .*"))
        // A double tap as the list settles is not always taken as one: again, while the post is not liked.
        var likes = 0
        do {
            scrollTo(id("photo-2"))
            doubleTap(find(id("photo-2")))
            sleep(400)
            scrollTo(id("like-2"))
        } while (!find(id("like-2")).isSelected && ++likes < 3)
        expectState(id("like-2"), "selected", true)
        // The first page has 20 posts: the next ones load at the end of the list.
        scrollTo(textMatches("Post 30: .*"), attempts = 80)
        scrollTo(id("like-30"))
        tap(id("like-30"))
        expectState(id("like-30"), "selected", true)
        scrollTo(id("like-1"), Direction.UP, attempts = 80)
        // Pull to refresh, until it does.
        var i = 0
        while (i++ < 3 && !exists(textMatches("Refreshed \\d+\u00d7"))) swipeFrom(find(id("like-1")), Direction.DOWN, 0.4)
        visible(textMatches("Refreshed \\d+\u00d7"), 5_000)
        drag(width() / 2, (height() * 0.7).toInt(), width() / 2, (height() * 0.35).toInt(), 300)
    }

    @Test
    fun profile() {
        signIn("5550101234", "123456", remember = false)
        tap(id("tab-profile"))
        expectText(id("profile-name"), "Alex")
        tap(id("edit-profile"))
        // eraseText, then the new name.
        find(id("profile-name-input")).text = ""
        typeInto(id("profile-name-input"), "Jordan")
        typeInto(id("profile-email-input"), "jordan")
        tap(id("bio-input"))
        visible(text("Enter a valid email"))
        typeFocused("Runner and coffee lover.")
        typeInto(id("profile-email-input"), "@example.com")
        hideKeyboard()
        tap(id("units-imperial"))
        expectState(id("units-imperial"), "checked", true)
        expectState(id("units-metric"), "checked", false)
        tap(id("public-profile"))
        expectState(id("public-profile"), "checked", true)
        tap(id("save-profile"))
        visible(text("Profile saved"))
        expectText(id("profile-name"), "Jordan")
        tap(id("edit-profile"))
        visible(text("Saved: Imperial, public, jordan@example.com"))
        tap(id("header-back"))
        tap(id("settings"))
        expectState(id("switch-push"), "checked", true)
        tap(id("switch-push"))
        expectState(id("switch-push"), "checked", false)
        tap(id("switch-emails"))
        expectState(id("switch-emails"), "checked", true)
        tap(id("clear-cache"))
        tap(textMatches("Clear|CLEAR"))
        visible(text("Cache cleared"))
        scrollTo(id("version"))
        visible(text("Version 1.0.0"))
        tap(id("header-back"))
        tap(id("security"))
        // The screen loads under an overlay that takes the taps for 1.5 s from when it opens; its spinner
        // stays in the tree, faded out, so there is nothing to wait for but the time.
        visible(text("Create a PIN"))
        sleep(1_500)
        fun keys(k: String) {
            for (c in k) tap(id(if (c == '<') "key-del" else "key-$c"))
        }
        keys("1234")
        visible(text("Confirm your PIN"))
        keys("1235")
        visible(text("PINs don't match"))
        keys("4<1234")
        visible(text("Confirm your PIN"))
        keys("1234")
        visible(text("PIN set"))
        tap(id("sign-out"))
        tap(textMatches("Yes, sign out|YES, SIGN OUT"))
        visible(text("Let's start with your phone number"))
    }

    private fun closeScene() {
        tap(id("header-back"))
        hidden(id("lab-tap"))
    }

    /** A press held for `ms` on the element's middle: a swipe in place of that many 5 ms steps. */
    private fun hold(el: androidx.test.uiautomator.UiObject2, ms: Long) {
        val c = el.visibleCenter
        device.swipe(c.x, c.y, c.x, c.y, (ms / 5).toInt())
    }

    @Test
    fun gestures() {
        guest()
        lab("gestures")
        for ((n, dir) in listOf(1 to Direction.LEFT, 2 to Direction.RIGHT, 3 to Direction.UP, 4 to Direction.DOWN)) {
            swipeFrom(find(id("swipe-pad")), dir, 0.25)
            visible(text("Last swipe: ${dir.name} ($n)"))
        }
        val pad = find(id("tap-pad")).visibleBounds
        device.click((pad.left + pad.width() * 0.15).toInt(), (pad.top + pad.height() * 0.2).toInt())
        visible(text("Tapped top left"))
        device.click((pad.left + pad.width() * 0.85).toInt(), (pad.top + pad.height() * 0.8).toInt())
        visible(text("Tapped bottom right"))
        doubleTap(find(id("double-tap-target")))
        visible(text("Single: 0 \u00b7 Double: 1"))
        tap(id("double-tap-target"))
        visible(text("Single: 1 \u00b7 Double: 1"))
        // Held a second, as Maestro's longPressOn.
        hold(find(id("long-press-target")), 1_000)
        visible(text("Long presses: 1"))
    }

    @Test
    fun timing() {
        guest()
        lab("animations")
        scene("confetti")
        scrollTo(id("scene-delayed"))
        tap(id("scene-delayed"))
        visible(id("lab-tap"))
        expectState(id("lab-tap"), "enabled", false)
        val end = System.currentTimeMillis() + 5_000
        while (!find(id("lab-tap")).isEnabled) {
            check(System.currentTimeMillis() < end) { "lab-tap never turned on" }
            sleep(100)
        }
        tap(id("lab-tap"))
        visible(text("Taps: 1"))
        closeScene()
        scene("shift")
        openScene("busy")
        tap(id("lab-tap"))
        visible(text("Taps: 1"))
        tap(id("lab-tap"))
        visible(text("Taps: 2"))
    }

    @Test
    fun drag() {
        guest()
        lab("drag")
        // From the handle across the track: the handle is drawn at the track's start until it is first dragged.
        val track = still(id("slider-track")).visibleBounds
        val y = track.centerY()
        drag(track.left + track.height() / 2, y, (track.left + track.width() * 0.95).toInt(), y, 400)
        visible(textMatches("Volume: (7\\d|8\\d|9\\d|100)"))
        swipeFrom(find(id("drag-card")), Direction.DOWN, 0.3)
        visible(text("Dropped in the zone"))
        // Cards along a row: scrolled the other way across the row until Card 25 shows.
        val row = find(text("Card 1")).visibleCenter.y
        var i = 0
        while (!exists(text("Card 25")) && i++ < 40) {
            drag((width() * 0.8).toInt(), row, (width() * 0.2).toInt(), row, 300)
            sleep(400)
        }
        visible(text("Card 25"))
        tap(id("open-long-list"))
        scrollTo(text("Row 120"), attempts = 120)
        tap(text("Row 120"))
        visible(text("Picked row 120"))
        scrollTo(text("Row 3"), Direction.UP, attempts = 120)
        tap(text("Row 3"))
        visible(text("Picked row 3"))
    }

    private fun <T> pick(a: List<T>): T = a.random()
    private fun letters(n: Int): String = (1..n).map { ('a'..'z').random() }.joinToString("")

    private fun dismissOrderPopups() {
        if (shows(id("rate-title"), 7_000)) still(id("rate-later")).tap()
        if (shows(id("badge-title"), 7_000)) still(id("badge-close")).tap()
        if (shows(id("survey-title"), 7_000)) {
            still(id("nps-9")).tap()
            visible(text("Your score: 9"))
            tap(id("nps-submit"))
        }
    }

    private fun checkout(order: String) {
        tap(id("checkout"))
        for ((f, v) in listOf("name-input" to "Alex Rivera", "email-input" to "alex@example.com", "street-input" to "1 Main Street", "city-input" to "Montreal", "postal-input" to "H2X 1Y4")) typeInto(id(f), v)
        // The keyboard covers the sticky footer.
        hideKeyboard()
        tap(id("place-order"))
        visible(text("Order #$order"))
    }

    @Test
    fun native() {
        guest()
        lab("native")
        tap(text("Add"))
        tap(text("Add"))
        tap(id("native-add"))
        visible(text("Count: 3"))
        tap(text("Details"))
        visible(id("native-details"))
        tap(text("Details"))
        hidden(id("native-details"))
        repeat(2) {
            tap(text("Load"))
            if (!shows(id("native-bar"), 5_000)) println("native-bar missing; progress views: " + device.executeShellCommand("dumpsys activity top").lines().filter { it.contains("Progress", ignoreCase = true) }.take(6))
            visible(id("native-bar"), 1_000)
            hidden(id("native-bar"), 10_000)
        }
        visible(text("Loads finished: 2"))
        tap(text("Card"))
        tap(text("Card button"))
        visible(text("Card taps: 1"))
        // A loading overlay takes the taps for 1.5 s: the tap after it waits for it to go.
        tap(text("Lock"))
        shows(id("native-overlay"), 1_000)
        hidden(id("native-overlay"), 5_000)
        tap(text("Add"))
        visible(text("Count: 4"))
        tap(text("List"))
        scrollTo(text("Item 80"))
        tap(text("Item 80"))
        visible(text("Picked: Item 80"))
    }

    @Test
    fun popups() {
        guest()
        tap(id("tab-lab"))
        tap(id("lab-popups-first"))
        dismissOrderPopups()
        hidden(id("badge-title"), 1_000)
        tap(id("lab-popups-second"))
        dismissOrderPopups()
        hidden(id("survey-title"), 1_000)
        visible(id("lab-device"))
        // Checks for popups that do not show share one wait (7 s, as Maestro's), not 7 s each.
        val from = System.currentTimeMillis()
        fun left() = maxOf(0L, 7_000 - (System.currentTimeMillis() - from))
        if (shows(text("Try Pro free for a month"), left())) tap(text("Not now"))
        repeat(2) { if (shows(id("notify-title"), left())) still(id("notify-later")).tap() }
        check(System.currentTimeMillis() - from < 12_000) { "the popup checks took 12 s or more" }
    }

    @Test
    fun shop_checkout() {
        signIn("5550101234", "123456", remember = false)
        tap(id("tab-shop"))
        typeInto(id("search-input"), "sneaker")
        enter()
        visible(text("Searched for \"sneaker\""))
        visible(text("6 products"), 5_000)
        tap(text("City Sneaker"))
        expectText(id("product-name"), "City Sneaker")
        expectState(id("add-to-cart"), "enabled", false)
        tap(id("size-M"))
        expectState(id("size-M"), "selected", true)
        tap(id("color-Blue"))
        expectState(id("color-Blue"), "checked", true)
        repeat(2) {
            tap(id("qty-plus"))
            sleep(300)
        }
        visible(text("Qty 3"))
        scrollTo(id("gift-wrap"))
        tap(id("gift-wrap"))
        expectState(id("gift-wrap"), "checked", true)
        tap(id("add-to-cart"))
        // The confirmation is a toast that may be gone before it is looked for; the cart count stays.
        shows(text("Added to cart"), 1_500)
        visible(text("Cart (3)"))
        tapUntil(id("go-to-cart"), text("Size M \u00b7 Blue \u00b7 Gift wrap"))
        typeInto(id("promo-input"), "SAVE10")
        // The promo service fails now and then: again, up to twice more.
        var attempt = 0
        while (true) {
            tap(id("apply-promo"))
            if (shows(id("promo-applied"), 2_000)) break
            check(attempt++ < 2) { "the promo never applied" }
        }
        hideKeyboard()
        tap(id("checkout"))
        typeInto(id("name-input"), pick(listOf("Ava Martin", "Noah Tremblay", "Mia Roy")))
        typeInto(id("email-input"), "alex@")
        tap(id("street-input"))
        visible(text("Enter a valid email"))
        typeFocused("1 Main Street")
        typeInto(id("email-input"), "example.com")
        typeInto(id("city-input"), pick(listOf("Laval", "Ottawa", "Toronto")))
        typeInto(id("postal-input"), "H2X 1Y4")
        hideKeyboard()
        tap(id("ship-express"))
        tap(id("place-order"))
        visible(id("order-confirmed"))
        expectText(id("order-number"), "Order #10001")
        tap(id("done"))
        dismissOrderPopups()
        addToCart("31", "L")
        tap(id("cart-button"))
        checkout("10002")
        tap(id("done"))
        dismissOrderPopups()
        tap(id("tab-profile"))
        expectText(id("profile-orders"), "2")
    }

    @Test
    fun inputs() {
        guest()
        lab("inputs")
        visible(text("Keyboard: hidden"))
        typeInto(id("note-input"), "Buy milk")
        hideKeyboard()
        visible(text("Keyboard: hidden"))
        // The note survives a stop, and a kill.
        repeat(2) {
            launchApp()
            lab("inputs")
            visible(text("Buy milk"))
        }
        typeInto(id("key-input"), "hello")
        enter()
        visible(text("Submitted: hello"))
        tap(id("key-input"))
        backspace(2)
        visible(text("Backspaces: 2"))
        backspace()
        enter()
        visible(text("Submitted: he"))
        // copyTextFrom, pasteText: the text read, then typed.
        typeInto(id("paste-input"), find(id("copy-source")).text)
        visible(text("Pasted the code"))
        hideKeyboard()
        // inputRandom...: values of each kind, made here.
        val values = linkedMapOf(
            "rand-text" to letters(8),
            "rand-number" to (10_000 + (0 until 90_000).random()).toString(),
            "rand-email" to "${letters(6)}@example.com",
            "rand-name" to pick(listOf("Ava Martin", "Noah Tremblay", "Mia Roy")),
            "rand-city" to pick(listOf("Laval", "Ottawa", "Toronto")),
            "rand-country" to pick(listOf("Canada", "France", "Japan")),
            "rand-color" to pick(listOf("teal", "maroon", "olive")),
        )
        for ((f, v) in values) {
            scrollTo(id(f))
            typeInto(id(f), v)
            hideKeyboard()
        }
        scrollTo(id("rand-check"))
        visible(textMatches("text \\d+ chars \u00b7 number digits \u00b7 email valid \u00b7 name \\d+ words \u00b7 city set \u00b7 country set \u00b7 color set"))
        scrollTo(id("catch-back"))
        tap(id("catch-back"))
        back()
        visible(text("Back presses: 1"))
        tap(id("catch-back"))
        back()
        hidden(id("back-presses"))
        launchApp(clear = true)
        visible(text("Discover"))
    }

    /** The number after a prefix in an element's text ("Photos: 3"). */
    private fun count(field: String, prefix: String): Int = find(id(field)).text.removePrefix(prefix).trim().toInt()

    @Test
    fun appearance() {
        guest()
        fun dark(on: Boolean) = shell("cmd uimode night ${if (on) "yes" else "no"}")
        dark(false)
        // (There is no screen recording in UiAutomator: a developer would run screenrecord from a shell; not done here.)
        lab("device")
        visible(text("Appearance: light"))
        dark(true)
        visible(text("Appearance: dark"), 5_000)
        dark(false)
        visible(text("Appearance: light"), 5_000)
        tap(id("header-back"))
        tap(id("tab-profile"))
        tap(id("settings"))
        device.takeScreenshot(java.io.File(context.cacheDir, "settings.png"))
        scrollTo(id("version"))
        find(id("version"))
    }

    @Test
    fun deep_links() {
        guest()
        fun open(url: String) {
            shell("am start -a android.intent.action.VIEW -d $url -p $APP")
        }
        open("speedrunbench://product/7")
        expectText(id("product-name"), "Trail Bottle")
        open("speedrunbench://lab/gestures")
        visible(text("Last swipe: none (0)"))
        open("speedrunbench://cart")
        visible(text("Your cart is empty"))
    }

    @Test
    fun device() {
        launchApp(clear = true)
        // Launch arguments: the app's extras.
        shell("am force-stop $APP")
        shell("am start -n $APP/.MainActivity --es greeting hello --es mode bench")
        check(device.wait(androidx.test.uiautomator.Until.hasObject(By.pkg(APP).depth(0)), WAIT_MS)) { "$APP did not come up" }
        tap(id("onboarding-skip"))
        tap(id("guest"))
        lab("device")
        visible(text("Arguments: greeting=hello, mode=bench"))
        visible(text("Launches: 1"))
        // The GPS and network test providers, set from a shell as an adb script would.
        fun locate(lat: Double, lon: Double) {
            shell("appops set com.android.shell android:mock_location allow")
            for (p in listOf("gps", "network")) {
                shell("cmd location providers remove-test-provider $p") // the last run's mock stays until removed
                shell("cmd location providers add-test-provider $p")
                shell("cmd location providers set-test-provider-enabled $p true")
                shell("cmd location providers set-test-provider-location $p --location $lat,$lon")
            }
        }
        locate(45.5017, -73.5673)
        visible(text("Location: 45.5017, -73.5673"))
        // No travel: the route's end.
        locate(45.5088, -73.554)
        var i = 0
        while (i++ < 3 && !shows(text("Location: 45.5088, -73.5540"), 7_000)) locate(45.5088, -73.554)
        visible(text("Location: 45.5088, -73.5540"), 1_000)
        fun camera(allow: Boolean) = shell("pm ${if (allow) "grant" else "revoke"} $APP android.permission.CAMERA")
        camera(false)
        launchApp()
        lab("device")
        visible(textMatches("Camera: (denied|undetermined)"))
        camera(true)
        launchApp()
        lab("device")
        visible(text("Camera: granted"))
        if (exists(id("allow-photos"))) {
            tap(id("allow-photos"))
            tap(textMatches("Allow Full Access|Allow Access to All Photos|Allow all|Allow"))
        }
        // The system's permission dialog for the photos, when it comes: Allow.
        if (shows(text("Allow"), 3_000)) tap(text("Allow"))
        visible(textMatches("Photos: \\d+"))
        // addMedia: the photo pushed to the gallery and shown to the media scanner (run.mjs pushes it).
        tap(id("refresh-device"))
        visible(textMatches("Photos: [1-9]\\d*"), 5_000)
        val resumed = count("resumed", "Back in the foreground: ")
        device.pressHome()
        shell("am start -n $APP/.MainActivity")
        visible(text("Back in the foreground: ${resumed + 1}"))
        val launches = count("launches", "Launches: ")
        launchApp()
        lab("device")
        expectText(id("launches"), "Launches: ${launches + 1}")
        device.setOrientationLeft()
        visible(text("Orientation: landscape"), 5_000)
        device.setOrientationNatural()
        visible(text("Orientation: portrait"), 5_000)
        device.unfreezeRotation()
        shell("cmd connectivity airplane-mode enable")
        visible(text("Network: offline"))
        shell("cmd connectivity airplane-mode disable")
        visible(text("Network: online"), 15_000)
    }

    @Test
    fun scripting() {
        // The flow's scripting, as test code: its env, an output object, a script's values back.
        val greeting = "Hello"
        val output = mutableMapOf<String, Any>("started" to true)
        guest()
        check(output["started"] == true) { "onFlowStart did not run" }
        val plan = "Pro"
        output["plan"] = plan
        output["greeting"] = greeting + ", " + plan.lowercase()
        println("picked ${output["plan"]}")
        check(output["plan"] == "Pro" && output["greeting"] == "Hello, pro") { "the script handed back the wrong values" }
        lab("selectors")
        var taps = 0
        visible(text("Item"))
        sleep(500)
        repeat(3) {
            device.findObjects(text("Item"))[taps].tap()
            taps++
        }
        visible(text("Picked item 3"))
        check(taps == 3) { "repeat ran the wrong number of times" }
        var chooses = 0
        while (!exists(text("Chose ${output["plan"]}"))) {
            check(chooses++ < 5) { "Chose ${output["plan"]} never showed" }
            choose("plan-${plan.lowercase()}").tap()
        }
        if (greeting == "Hello") tap(id("open-button"))
        visible(text("Open was tapped"))
        expectState(id("hide-me"), "checked", false)
        var tries = 0
        for (attempt in 0 until 3) {
            tries++
            if (tries >= 2) break
        }
        check(tries == 2) { "retry ran the wrong number of times" }
        hidden(text("Nothing like this"), 1_000)
    }

    /** The "Choose" button inside a plan's card (Maestro's childOf). */
    private fun choose(card: String): androidx.test.uiautomator.UiObject2 =
        checkNotNull(find(id(card)).findObject(text("Choose"))) { "no Choose in $card" }

    @Test
    fun selectors() {
        guest()
        lab("selectors")
        fun chooses() = device.findObjects(text("Choose"))
        visible(text("Choose"))
        sleep(500)
        chooses()[1].tap()
        visible(text("Chose Plus"))
        visible(textMatches("(C)(h)(o)(s)(e) (P)(l)(u)(s)(.)?(.)?"))
        // One of 4001 texts.
        val texts = (0 until 4000).map { "Plan $it" } + "Chose Plus"
        visible(textMatches(texts.joinToString("|") { java.util.regex.Pattern.quote(it) }))
        // No relative selectors: compared by the elements' frames. "Choose" below "$10".
        val ten = find(text("$10")).visibleBounds
        chooses().filter { it.visibleBounds.top >= ten.bottom }.minByOrNull { it.visibleBounds.top }!!.tap()
        visible(text("Chose Pro"))
        choose("plan-basic").tap()
        visible(text("Chose Basic"))
        // "Basic" left of the first "Choose".
        val first = chooses()[0].visibleBounds
        val basic = find(text("Basic")).visibleBounds
        check(basic.right <= first.left) { "Basic is not left of the first Choose" }
        // An element with a "Choose" child, the third.
        check(device.findObjects(By.hasChild(text("Choose"))).size >= 3) { "no third element with a Choose child" }
        // One with both "Plus" and "$10" in it.
        val plus = find(id("plan-plus"))
        for (t in listOf("Plus", "$10")) checkNotNull(plus.findObject(text(t))) { "plan-plus has no $t" }
        device.findObjects(text("Item"))[3].tap()
        visible(text("Picked item 4"))
        // "Item" above the index result: the first of them.
        val result = find(id("index-result")).visibleBounds
        device.findObjects(text("Item")).first { it.visibleBounds.bottom <= result.top }.tap()
        visible(text("Picked item 1"))
        // "Open" below "States".
        val states = find(text("States")).visibleBounds
        device.findObjects(text("Open")).first { it.visibleBounds.top >= states.bottom }.tap()
        visible(text("Open was tapped"))
        expectState(id("locked"), "enabled", false)
        // A tap on it, disabled as it is: at its centre.
        val locked = find(id("locked")).visibleCenter
        device.click(locked.x, locked.y)
        hidden(text("Locked was tapped"), 1_000)
        expectState(id("period-Week"), "selected", true)
        expectState(id("period-Day"), "selected", false)
        // The period right of Week: the nearest.
        val week = find(id("period-Week")).visibleBounds
        val right = listOf("Day", "Week", "Month", "Year")
            .filter { exists(id("period-$it")) }
            .map { it to find(id("period-$it")).visibleBounds }
            .filter { it.second.left >= week.right }
            .minByOrNull { it.second.left }!!
        tap(id("period-${right.first}"))
        expectState(id("period-Month"), "selected", true)
        visible(text("Showing: Month"))
        expectState(id("notify-me"), "checked", true)
        expectState(id("hide-me"), "checked", false)
        tap(id("hide-me"))
        expectState(id("hide-me"), "checked", true)
        scrollTo(id("focus-field"), Direction.UP)
        tap(id("focus-field"))
        expectState(id("focus-field"), "focused", true)
        hideKeyboard()
        scrollTo(id("slow-button"))
        tap(id("slow-button"))
        visible(text("Slow button: done"), 5_000)
        // An optional tap on what is not there.
        if (exists(text("Not on this screen"))) tap(text("Not on this screen"))
        visible(id("box-square"))
    }

    private companion object {
        const val APP = "dev.speedrun.bench"
        // What the app asks for: Maestro's launch grants all of them.
        val PERMISSIONS = listOf(
            "android.permission.CAMERA",
            "android.permission.ACCESS_FINE_LOCATION",
            "android.permission.ACCESS_COARSE_LOCATION",
            "android.permission.POST_NOTIFICATIONS",
            "android.permission.READ_MEDIA_IMAGES",
            "android.permission.RECORD_AUDIO",
        )
    }
}
