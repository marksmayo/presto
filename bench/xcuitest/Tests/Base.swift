import XCTest

/// What every scenario shares, written with Apple's own XCUITest: an XCUIApplication per app by bundle id,
/// each element found by a predicate on its label or identifier with a wait, input as the framework sends it.
class Base: XCTestCase {
    static let wait: TimeInterval = 10

    override func setUp() {
        continueAfterFailure = false
    }

    /// Elements of any type whose label is exactly `text`.
    func label(_ app: XCUIApplication, _ text: String) -> XCUIElement {
        app.descendants(matching: .any).matching(NSPredicate(format: "label == %@", text)).firstMatch
    }

    func labels(_ app: XCUIApplication, _ text: String) -> XCUIElementQuery {
        app.descendants(matching: .any).matching(NSPredicate(format: "label == %@", text))
    }

    func identifier(_ app: XCUIApplication, _ id: String) -> XCUIElement {
        app.descendants(matching: .any).matching(identifier: id).firstMatch
    }

    @discardableResult
    func visible(_ element: XCUIElement, _ what: String = "", file: StaticString = #filePath, line: UInt = #line) -> XCUIElement {
        XCTAssertTrue(element.waitForExistence(timeout: Base.wait), "not visible: \(what.isEmpty ? element.debugDescription : what)", file: file, line: line)
        return element
    }

    func tap(_ element: XCUIElement) {
        visible(element).tap()
    }

    /// A finger down at one point and up at another, as fractions of the app's window.
    func drag(_ app: XCUIApplication, from: CGVector, to: CGVector, hold: TimeInterval = 0.05) {
        app.coordinate(withNormalizedOffset: from).press(forDuration: hold, thenDragTo: app.coordinate(withNormalizedOffset: to))
    }

    /// The edge swipe back: from the screen's left edge across.
    func edgeBack(_ app: XCUIApplication) {
        drag(app, from: CGVector(dx: 0.01, dy: 0.5), to: CGVector(dx: 0.8, dy: 0.5))
    }

    /// Scrolls the content until the element shows, a screenful at a time.
    func scrollTo(_ app: XCUIApplication, _ element: XCUIElement, down: Bool, attempts: Int = 20) {
        for _ in 0..<attempts {
            if element.exists && element.isHittable { return }
            if down { app.swipeUp() } else { app.swipeDown() }
        }
        XCTAssertTrue(element.waitForExistence(timeout: 2), "not found after scrolling: \(element)")
    }
}

extension Base {
    /// A text of an element, its label or its value.
    func text(_ app: XCUIApplication, _ t: String) -> XCUIElement {
        app.descendants(matching: .any).matching(NSPredicate(format: "label == %@ OR value == %@", t, t)).firstMatch
    }

    func textMatching(_ app: XCUIApplication, _ regex: String) -> XCUIElement {
        app.descendants(matching: .any).matching(NSPredicate(format: "label MATCHES %@ OR value MATCHES %@", regex, regex)).firstMatch
    }

    /// Typed into: a tap on it, then the text.
    func type(_ app: XCUIApplication, _ field: XCUIElement, _ value: String) {
        tap(field)
        app.typeText(value)
    }

    /// The keyboard down: its Done or Return key, else a tap on the screen's title, away from the field.
    func hideKeyboard(_ app: XCUIApplication) {
        guard app.keyboards.count > 0 else { return }
        for key in ["Done", "Return", "return"] where app.keyboards.buttons[key].exists {
            app.keyboards.buttons[key].tap()
            return
        }
        app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.08)).tap()
    }

    /// Waits for `check` to hold, a text read changing as the app says.
    func until(_ what: String, timeout: TimeInterval = Base.wait, file: StaticString = #filePath, line: UInt = #line, _ check: () -> Bool) {
        let end = Date().addingTimeInterval(timeout)
        while !check() {
            if Date() > end { XCTFail("not so in \(timeout) s: \(what)", file: file, line: line); return }
            Thread.sleep(forTimeInterval: 0.1)
        }
    }

    func expectText(_ element: XCUIElement, _ want: String, file: StaticString = #filePath, line: UInt = #line) {
        visible(element)
        until("text is \(want)", file: file, line: line) { (element.label == want) || ((element.value as? String) == want) }
    }
}
