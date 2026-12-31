import XCTest

final class DokkMacUITests: XCTestCase {
    @MainActor
    func testLaunch_signedOut_showsSignIn() {
        let app = XCUIApplication()
        app.launch()

        XCTAssertTrue(app.staticTexts["Dokk"].waitForExistence(timeout: 10))
    }
}
