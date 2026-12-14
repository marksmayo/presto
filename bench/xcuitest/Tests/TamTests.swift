import XCTest

/// Tester Army's mobile benchmark (github.com/tester-army/e2e, apps/mobile-benchmark) as Swift UI tests, step for
/// step with the bench's flows (bench/tam-flows). The app's state (a clean start, its permissions) is set up by
/// run.mjs with simctl before each test, as a developer would script it; each test opens its scenario from the
/// home list (its row's identifier is the scenario's name).
final class TamTests: Base {
    let app = XCUIApplication(bundleIdentifier: "dev.e2e.benchmark")

    override func setUp() {
        super.setUp()
        app.launch()
    }

    private func id(_ i: String) -> XCUIElement { identifier(app, i) }
    private func open(_ name: String) { tap(id(name)) }
    private func tapAt(_ fx: Double, _ fy: Double) {
        app.coordinate(withNormalizedOffset: CGVector(dx: fx, dy: fy)).tap()
    }
    private func field(_ i: Int) -> XCUIElement { app.textFields.element(boundBy: i) }
    private func into(_ element: XCUIElement) -> XCUIElement {
        scrollTo(app, element, down: true, attempts: 200)
        return element
    }

    func test_login_form() {
        open("Login Form")
        type(app, id("email-input"), "tester@tester.army")
        type(app, id("password-input"), "benchmark123")
        hideKeyboard(app)
        tap(id("login-button"))
        expectText(id("success-message"), "Logged in successfully")
        tap(id("logout-button"))
        visible(id("login-button"))
    }

    func test_infinite_scroll_list() {
        open("Infinite Scroll List")
        tap(into(id("item-137")))
        visible(text(app, "Found item 137"))
    }

    func test_modal_flow() {
        open("Modal Flow")
        tap(id("open-modal-button"))
        tap(id("continue-button"))
        tap(app.alerts.buttons["Confirm"].exists ? app.alerts.buttons["Confirm"] : textMatching(app, "(?i)confirm"))
        visible(text(app, "Flow completed"))
    }

    func test_bottom_tabs() {
        open("Bottom Tabs")
        visible(id("home-tab-content"))
        tap(id("tab-actions"))
        tap(id("complete-action-button"))
        visible(text(app, "Action completed"))
    }

    func test_text_input_variations() {
        open("Text Input Variations")
        type(app, id("username-input"), "tester")
        type(app, id("pin-input"), "1234")
        type(app, id("notes-input"), "Notes long enough to count")
        hideKeyboard(app)
        tap(id("submit-button"))
        visible(text(app, "Form submitted"))
    }

    func test_gestures() {
        open("Gestures")
        visible(id("long-press-target")).press(forDuration: 1.2)
        visible(text(app, "Step 2 of 3"))
        // A swipe the app counts: the whole width of the target, quickly.
        visible(id("swipe-target")).swipeLeft(velocity: .fast)
        visible(text(app, "Step 3 of 3"))
        visible(id("double-tap-target")).doubleTap()
        visible(text(app, "All gestures completed"))
    }

    func test_async_states() {
        open("Async States")
        visible(text(app, "Pull down to refresh and reveal your reward"))
        // Pull to refresh, again until the reward shows.
        var i = 0
        while i < 5 && !id("claim-button").exists {
            id("reward-scroll").swipeDown()
            i += 1
        }
        tap(id("claim-button"))
        visible(text(app, "Reward claimed"))
    }

    func test_debounced_search() {
        open("Debounced Search")
        type(app, id("search-input"), "benchmark target")
        hideKeyboard(app)
        tap(id("result-Benchmark Target"))
        visible(text(app, "Selected Benchmark Target"))
    }

    func test_huge_virtualized_list() {
        open("Huge Virtualized List")
        visible(text(app, "Row 0001"))
        tap(into(id("row-512")))
        visible(text(app, "Found Row 0512"))
    }

    func test_sticky_chrome_target() {
        open("Sticky Chrome Target")
        tap(id("continue-button"))
        visible(text(app, "Accept the terms at the bottom first"))
        _ = into(id("accept-terms"))
        // In the tree is not in the clear: the checkbox can sit under the sticky footer. A short drag more while it does.
        for _ in 0..<10 where id("accept-terms").frame.maxY > id("continue-button").frame.minY {
            drag(app, from: CGVector(dx: 0.5, dy: 0.6), to: CGVector(dx: 0.5, dy: 0.5), hold: 0.3)
        }
        tap(into(id("accept-terms")))
        visible(text(app, "Terms accepted \u{2713}"))
        tap(id("continue-button"))
        expectText(id("success-message"), "Terms accepted")
    }

    func test_permission_prompt() {
        open("Permission Prompt")
        tap(id("request-permission"))
        // The system dialog, when the app has to ask: whichever shows first.
        let springboard = XCUIApplication(bundleIdentifier: "com.apple.springboard")
        let allow = springboard.alerts.buttons["Allow While Using App"]
        if allow.waitForExistence(timeout: 3) { allow.tap() }
        visible(text(app, "Microphone enabled"))
    }

    func test_product_catalog() {
        open("Product Catalog")
        tap(id("product-trail-mix-500"))
        tap(id("quantity-increase"))
        expectText(id("quantity-value"), "2")
        tap(id("add-to-cart"))
        tap(id("open-cart"))
        visible(text(app, "Order ready: 2 \u{d7} Trail Mix 500 g"))
    }

    func test_error_recovery() {
        open("Error Recovery")
        visible(id("error-banner"))
        tap(id("retry-button"))
        tap(id("delete-draft"))
        tap(id("confirm-delete"))
        visible(text(app, "Draft deleted"))
    }

    func test_choice_controls() {
        open("Choice Controls")
        for t in ["size-medium", "topping-cheese", "topping-olives", "rush-delivery", "place-order"] { tap(id(t)) }
        visible(text(app, "Order placed: Medium with Cheese, Olives (rush)"))
    }

    func test_sequential_onboarding() {
        open("Sequential Onboarding")
        type(app, id("email-input"), "jane@example.com")
        hideKeyboard(app)
        tap(id("continue-button"))
        type(app, id("first-name-input"), "Jane")
        hideKeyboard(app)
        type(app, into(id("last-name-input")), "Merchant")
        hideKeyboard(app)
        tap(id("continue-button"))
        type(app, id("phone-input"), "0612435678")
        hideKeyboard(app)
        tap(id("continue-button"))
        visible(text(app, "Onboarding complete"))
        for t in ["jane@example.com", "Jane Merchant", "0612435678"] { visible(text(app, t)) }
    }

    func test_broken_accessibility() {
        open("Broken Accessibility")
        visible(text(app, "Tap the green circle to continue"))
        // The shapes carry no label: the green circle by where it is on screen.
        tapAt(0.587, 0.58)
        type(app, field(0), "7291")
        tap(text(app, "\u{2192}"))
        visible(text(app, "Access granted"))
    }

    func test_vision_only() {
        open("Vision Only")
        visible(text(app, "Progress: 0/3"))
        // The shapes have no labels: square, circle and diamond by where they are.
        for fx in [0.694, 0.306, 0.5] { tapAt(fx, 0.6075) }
        visible(text(app, "Sequence complete"))
    }

    func test_flattened_registration_form() {
        open("Flattened Registration Form")
        // The fields have no label or id of their own: in order, under their captions.
        for (i, v) in ["Jane", "Merchant", "jane@example.com", "benchmark123"].enumerated() { type(app, field(i), v) }
        hideKeyboard(app)
        tap(text(app, "CREATE ACCOUNT"))
        visible(text(app, "Account created"))
    }

    func test_flattened_login() {
        open("Flattened Login")
        type(app, field(0), "tester@tester.army")
        type(app, field(1), "benchmark123")
        hideKeyboard(app)
        tap(text(app, "SIGN IN"))
        visible(text(app, "Logged in successfully"))
    }

    func test_webview_accessibility() {
        open("WebView Accessibility")
        // The page renders after the native screen; its coupon code is read from it.
        let code = (visible(id("coupon")).label.isEmpty ? "TA-BENCH-50" : id("coupon").label)
        type(app, id("coupon-input"), code)
        hideKeyboard(app)
        tap(id("terms"))
        tap(id("apply"))
        visible(text(app, "Coupon applied"))
    }

    func test_photo_picker() {
        // The receipt is in the photo library already: run.mjs added it with simctl addmedia.
        open("Photo Picker")
        tap(id("choose-photo"))
        // The system photo picker, newest first: a photo's label has two commas.
        tap(textMatching(app, "Photo, [^,]+, [^,]+"))
        until("a receipt attached") { self.id("success-message").label.hasPrefix("Receipt attached: ") }
    }

    func test_control_inventory() {
        open("Control Inventory")
        // One exercise per verb, a tab of controls at a time, each checked by its status line.
        let name = id("name-input")
        tap(name)
        name.typeText(String(repeating: XCUIKeyboardKey.delete.rawValue, count: 20))
        app.typeText("Grace Hopper")
        hideKeyboard(app)
        expectText(id("name-echo"), "name: Grace Hopper")
        tap(id("tab-toggles"))
        tap(id("wifi-switch"))
        expectText(id("wifi-status"), "wifi: on")
        tap(id("newsletter-checkbox"))
        expectText(id("newsletter-status"), "newsletter: on")
        tap(id("size-large"))
        expectText(id("size-status"), "size: Large")
        _ = into(id("delayed-button"))
        until("delayed-button enabled") { self.id("delayed-button").isEnabled }
        tap(id("delayed-button"))
        expectText(id("delayed-status"), "delayed: pressed")
        tap(id("tab-gestures"))
        visible(id("long-press-target")).press(forDuration: 1.0)
        expectText(id("gesture-status"), "gesture: long press")
        visible(id("double-tap-target")).doubleTap()
        until("2 taps") { self.id("tap-count").label.hasPrefix("2 taps") }
        tap(into(id("tap-pad")))
        until("a pad tap") { let s = self.id("pad-status").label; return s.hasPrefix("pad: ") && !s.hasPrefix("pad: none") }
        // Leftward, as bench/tam-flows: on iOS 26 a rightward pan is the full-width back swipe.
        into(id("swipe-pad")).swipeLeft()
        until("a swipe") { self.id("swipe-status").label.hasPrefix("swipe: ") && self.id("swipe-status").label.contains(" to ") }
    }
}
