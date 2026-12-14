import XCTest

/// The iOS benchmark's Settings scenarios (the .yaml files of bench/flows-ios) as Swift UI tests, step for
/// step with each flow file. One test per scenario, run on its own through `xcodebuild -only-testing`.
final class SettingsTests: Base {
    let settings = XCUIApplication(bundleIdentifier: "com.apple.Preferences")

    override func setUp() {
        super.setUp()
        settings.launch()
    }

    func test_launch() {
        visible(label(settings, "General"))
    }

    func test_navigate() {
        tap(label(settings, "General"))
        visible(label(settings, "About"))
        edgeBack(settings)
        tap(label(settings, "Accessibility"))
        tap(label(settings, "Display & Text Size"))
        visible(label(settings, "Bold Text"))
        edgeBack(settings)
        edgeBack(settings)
        visible(label(settings, "General"))
    }

    func test_scroll() {
        scrollTo(settings, label(settings, "Privacy & Security"), down: true)
        tap(label(settings, "Privacy & Security"))
        visible(label(settings, "Location Services"))
        edgeBack(settings)
        scrollTo(settings, label(settings, "General"), down: false)
    }

    func test_input() {
        // The second "Search": iOS 26's search field, at the bottom.
        let fields = labels(settings, "Search")
        XCTAssertTrue(fields.element(boundBy: 1).waitForExistence(timeout: Base.wait), "no second Search")
        fields.element(boundBy: 1).tap()
        settings.typeText("brightness level")
        settings.typeText(String(repeating: XCUIKeyboardKey.delete.rawValue, count: 20))
        settings.typeText("dark mode")
        for key in ["Done", "Return", "return", "search", "Search"] where settings.keyboards.buttons[key].exists {
            settings.keyboards.buttons[key].tap()
            break
        }
    }

    func test_assertions() {
        for t in ["General", "Accessibility", "Camera", "Search", "StandBy", "Screen Time"] { visible(label(settings, t)) }
        visible(identifier(settings, "com.apple.settings.general"))
        visible(settings.descendants(matching: .any).matching(NSPredicate(format: "label MATCHES %@", "Apple Intelligence.*")).firstMatch)
        // No relative selectors in XCUITest: an Accessibility whose frame is below General's.
        let general = identifier(settings, "com.apple.settings.general").frame
        let below = labels(settings, "Accessibility").allElementsBoundByIndex.contains { $0.frame.minY >= general.maxY }
        XCTAssertTrue(below, "Accessibility is not below General")
        XCTAssertFalse(label(settings, "This text is not on screen").exists)
        for t in ["General", "Accessibility", "Camera", "Search"] { visible(label(settings, t)) }
    }

    func test_taps() {
        for _ in 0..<5 {
            tap(label(settings, "General"))
            visible(label(settings, "About"))
            edgeBack(settings)
        }
    }

    func test_trivial() {
        XCUIDevice.shared.press(.home)
    }
}
