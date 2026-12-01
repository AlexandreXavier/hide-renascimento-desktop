import XCTest

/// «Acerca da HIDE»: the panel of the system, with the version, the copyright and the notices of
/// the third-party code in the app.
@MainActor
final class AboutUITests: XCTestCase {
    /// The notices scripts/notices.sh writes, which the app shows.
    private static let notices = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent()
        .appendingPathComponent("crates/hide-app/notices.txt")

    override func setUp() {
        continueAfterFailure = false
    }

    func testAboutHIDEShowsTheNoticesTheVersionAndTheCopyright() throws {
        let app = XCUIApplication.hide()
        XCTAssertTrue(app.sections.waitForExistence(timeout: 10))
        app.menuBars.menuBarItems["HIDE"].click()
        app.menuBars.menuItems["Acerca da HIDE"].click()

        // A library compiled into the app, by the line of its licence.
        let credits = app.textViews
            .matching(NSPredicate(format: "value CONTAINS %@", "Copyright (c) 2013 Pieter Wuille"))
            .firstMatch
        XCTAssertTrue(credits.waitForExistence(timeout: 10), "«Acerca da HIDE» shows the notices")
        let shown = try XCTUnwrap(credits.value as? String)
        XCTAssertTrue(shown.hasPrefix("Esta app inclui código de terceiros, com estas licenças:\n"),
                      "it says what they are: \(shown.prefix(200))")
        let notices = try String(contentsOf: Self.notices, encoding: .utf8)
        XCTAssertTrue(shown.contains(notices.trimmingCharacters(in: .newlines)), "every notice is there")

        let version = app.staticTexts.matching(NSPredicate(format: "value BEGINSWITH %@", "Versão 1.0")).firstMatch
        XCTAssertTrue(version.exists, "«Acerca da HIDE» shows the version")
        let copyright = app.staticTexts
            .matching(NSPredicate(format: "value == %@", "© 2026 José Alexandre Almeida Xavier"))
            .firstMatch
        XCTAssertTrue(copyright.exists, "«Acerca da HIDE» shows the copyright")

        let screenshot = XCTAttachment(screenshot: app.dialogs.firstMatch.exists ? app.dialogs.firstMatch.screenshot() : app.screenshot())
        screenshot.name = "Acerca da HIDE"
        screenshot.lifetime = .keepAlways
        add(screenshot)
    }
}
