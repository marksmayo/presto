import XCTest

/// The Speedrun Bench app's flows (github.com/hubastard/speedrun, bench/app/flows) as Swift UI tests, step for
/// step with the flow files. The app's state (a clean start with its keychain reset, every permission granted) is
/// set up by run.mjs with simctl before each test, as a developer would script it.
final class AppTests: Base {
    let app = XCUIApplication(bundleIdentifier: "dev.speedrun.bench")

    override func setUp() {
        super.setUp()
        app.launch()
    }

    private func id(_ i: String) -> XCUIElement { identifier(app, i) }
    private func t(_ s: String) -> XCUIElement { text(app, s) }

    private func guest() {
        tap(id("onboarding-skip"))
        tap(id("guest"))
        visible(id("tab-home"))
    }

    /// Home, or the notification prompt over it: either means the sign in is done.
    private func home() {
        until("the home screen after the sign in", timeout: 15) { self.id("tab-home").exists || self.id("notify-title").exists }
    }

    private func dismissNotify() {
        if id("notify-title").waitForExistence(timeout: 3) { tap(id("notify-later")) }
    }

    private func signIn(_ phone: String, _ code: String, remember: Bool = false) {
        tap(id("onboarding-skip"))
        type(app, id("phone-input"), phone)
        if remember { tap(id("remember-me")) }
        tap(id("next"))
        visible(id("code-input"))
        type(app, id("code-input"), code)
        home()
        dismissNotify()
        visible(textMatching(app, "Hi, .*"))
    }

    private func addToCart(_ product: String, _ size: String) {
        tap(id("tab-shop"))
        // A tap as the list settles is lost: again when the product did not open.
        for attempt in 0..<3 {
            scrollTo(app, id("product-\(product)"), down: true)
            id("product-\(product)").tap()
            if id("size-\(size)").waitForExistence(timeout: 3) { break }
            XCTAssertLessThan(attempt, 2, "product-\(product) did not open")
        }
        tap(id("size-\(size)"))
        tap(id("add-to-cart"))
        visible(t("Added to cart"))
        tap(id("header-back"))
    }

    func test_sign_in() {
        tap(id("onboarding-skip"))
        XCTAssertFalse(visible(id("next")).isEnabled)
        type(app, id("phone-input"), "5550101234")
        visible(t("(555) 010-1234"))
        until("next enabled") { self.id("next").isEnabled }
        app.typeText(String(repeating: XCUIKeyboardKey.delete.rawValue, count: 4))
        visible(t("(555) 010"))
        app.typeText("1234")
        tap(id("next"))
        visible(t("Sent to (555) 010-1234"))
        type(app, id("code-input"), "111111")
        visible(t("Wrong code, try again"))
        type(app, id("code-input"), "123456")
        home()
        if id("notify-title").exists {
            tap(id("notify-on"))
            let allow = XCUIApplication(bundleIdentifier: "com.apple.springboard").alerts.buttons["Allow"]
            if allow.waitForExistence(timeout: 3) { allow.tap() }
        }
        visible(t("Hi, Alex"))
    }

    func test_onboarding() {
        visible(t("Discover"))
        visible(t("Page 1 of 3"))
        drag(app, from: CGVector(dx: 0.8, dy: 0.5), to: CGVector(dx: 0.2, dy: 0.5), hold: 0.25)
        visible(t("Page 2 of 3"))
        drag(app, from: CGVector(dx: 0.9, dy: 0.5), to: CGVector(dx: 0.1, dy: 0.5), hold: 0.25)
        visible(t("Page 3 of 3"))
        visible(t("Share"))
        drag(app, from: CGVector(dx: 0.2, dy: 0.5), to: CGVector(dx: 0.8, dy: 0.5), hold: 0.25)
        visible(t("Page 2 of 3"))
        drag(app, from: CGVector(dx: 0.2, dy: 0.5), to: CGVector(dx: 0.8, dy: 0.5), hold: 0.25)
        visible(t("Page 1 of 3"))
        scrollTo(app, t("Share"), down: true)
        tap(t("Get started"))
        visible(t("Let's start with your phone number"))
        app.terminate()
        app.launch()
        visible(t("Let's start with your phone number"))
        XCTAssertFalse(t("Discover").exists)
    }

    func test_cart() {
        guest()
        addToCart("5", "S")
        addToCart("9", "XL")
        addToCart("21", "M")
        visible(t("Cart (3)"))
        tap(id("cart-button"))
        visible(t("Trail Cap"))
        visible(t("Classic Sneaker"))
        tap(id("line-plus-0"))
        tap(id("line-plus-0"))
        expectText(id("line-qty-0"), "\u{d7} 3")
        tap(id("line-minus-0"))
        expectText(id("line-qty-0"), "\u{d7} 2")
        visible(id("cart-line-1")).swipeLeft()
        tap(id("remove-1"))
        until("Trail Notebook gone") { !self.t("Trail Notebook").exists }
        until("cart-line-2 gone") { !self.id("cart-line-2").exists }
        visible(textMatching(app, "Total \\$.*"))
    }

    func test_chat() {
        guest()
        tap(id("tab-chats"))
        tap(id("chat-bot"))
        visible(t("Hi! Ask me anything."))
        XCTAssertFalse(visible(id("send")).isEnabled)
        type(app, id("message-input"), "Hello there")
        tap(id("send"))
        visible(t("You said: Hello there"))
        visible(id("message-1")).doubleTap()
        visible(textMatching(app, ".*\u{2764}\u{fe0f} Loved"))
        visible(id("message-2")).press(forDuration: 1.0)
        tap(id("menu-copy"))
        visible(t("Copied"))
        visible(id("message-2")).press(forDuration: 1.0)
        visible(id("menu-delete"))
        app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.1)).tap()
        until("menu closed") { !self.id("menu-delete").exists }
        visible(id("message-2")).press(forDuration: 1.0)
        tap(id("menu-delete"))
        until("message deleted") { !self.t("You said: Hello there").exists }
        // iOS has no paste key: the text is typed.
        tap(id("message-input"))
        app.typeText("Pasted hello")
        tap(id("send"))
        visible(t("You said: Pasted hello"))
        tap(id("quick-Track my order"))
        visible(t("You said: Track my order"))
    }
}
