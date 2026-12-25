import XCTest

final class DokkMacUITests: XCTestCase {
    @MainActor
    func testLaunch_galleryEntryPoint_showsGallery() {
        let app = XCUIApplication()
        app.launchArguments = ["--gallery"]
        app.launch()

        XCTAssertTrue(app.staticTexts["Buttons"].waitForExistence(timeout: 10))
    }
}
