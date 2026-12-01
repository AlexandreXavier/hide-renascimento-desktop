import XCTest

/// The Ajuda menu: HIDE para Mac's support page, which the system opens in the person's browser.
///
/// No test opens that browser: a Debug build launched with a UI test's identity (`ui-test-…`), as
/// every launch here is, announces the address in a distributed notification named for that
/// identity instead of opening it.
@MainActor
final class HelpUITests: XCTestCase {
    override func setUp() {
        continueAfterFailure = false
    }

    func testAjudaOpensTheSupportPageForTheMacInTheBrowser() {
        let identity = "ui-test-\(UUID().uuidString)"
        let app = XCUIApplication.hide(environment: ["HIDE_UI_TEST_IDENTITY": identity])
        XCTAssertTrue(app.sections.waitForExistence(timeout: 10))
        var opened: [String] = []
        let asked = expectation(description: "the app asks for a page to be opened")
        let center = DistributedNotificationCenter.default()
        let observer = center.addObserver(
            forName: Notification.Name("uk.hideapp.hide.opened-link.\(identity)"), object: nil, queue: .main
        ) { notification in
            let address = notification.object as? String ?? ""
            MainActor.assumeIsolated {
                opened.append(address)
                asked.fulfill()
            }
        }
        addTeardownBlock { center.removeObserver(observer) }

        app.menuBars.menuBarItems["Ajuda"].click()
        app.menuBars.menuItems["Ajuda da HIDE"].click()

        wait(for: [asked], timeout: 10)
        XCTAssertEqual(opened, ["https://www.hideapp.uk/support/mac"])
    }
}
