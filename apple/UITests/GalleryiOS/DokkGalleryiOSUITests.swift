import XCTest

final class DokkGalleryiOSUITests: XCTestCase {
    @MainActor
    func testLaunch_showsGallery() {
        let app = XCUIApplication()
        app.launch()

        XCTAssertTrue(app.staticTexts["Buttons"].waitForExistence(timeout: 10))
    }
}
