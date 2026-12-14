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
