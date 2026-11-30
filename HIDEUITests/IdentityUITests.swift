import CoreImage
import XCTest

/// The identity from the outside, in the real Keychain: created once in Contactos, shown as the
/// link to the HIDE web and as its QR, and still the same after the app is closed and opened again.
///
/// The test keeps its identity in an item of its own (`ui-test-…`), never the person's
/// (`uk.hideapp.hide.identidade` / `v1`), and removes it when it ends.
@MainActor
final class IdentityUITests: XCTestCase {
    override func setUp() {
        continueAfterFailure = false
    }

    private func openMyCode(identity account: String, forget: Bool = false) -> XCUIApplication {
        let app = XCUIApplication.hide(identity: account, forget: forget)
        XCTAssertTrue(app.sections.waitForExistence(timeout: 10))
        app.typeKey("3", modifierFlags: .command)
        XCTAssertTrue(app.sections.radioButtons["Contactos"].isChosen)
        return app
    }

    private func linkShown(in app: XCUIApplication) -> String? {
        let link = app.staticTexts["ligacao-do-meu-codigo"]
        return link.waitForExistence(timeout: 10) ? link.value as? String : nil
    }

    func testTheIdentityIsCreatedOnceAndSurvivesClosingTheApp() throws {
        let account = "ui-test-\(UUID().uuidString)"
        addTeardownBlock { @MainActor in
            // The app removes the test's item as it starts; then there is no identity again.
            let app = self.openMyCode(identity: account, forget: true)
            XCTAssertTrue(app.buttons["Criar identidade"].waitForExistence(timeout: 10),
                          "the test's identity was not removed")
            app.terminate()
        }

        let app = openMyCode(identity: account)
        let create = app.buttons["Criar identidade"]
        XCTAssertTrue(create.waitForExistence(timeout: 10), "a Mac with no identity offers to create one")
        let warning = NSPredicate(format: "value CONTAINS %@", "pertence a este dispositivo")
        XCTAssertTrue(app.staticTexts.matching(warning).firstMatch.exists,
                      "the warning must be read before creating")
        XCTAssertFalse(app.staticTexts["ligacao-do-meu-codigo"].exists, "no code before the identity exists")
        create.click()

        let link = try XCTUnwrap(linkShown(in: app), "no code is shown")
        XCTAssertTrue(link.hasPrefix("https://app.hideapp.uk/#contacto=npub1"), link)
        XCTAssertEqual(link.count, "https://app.hideapp.uk/#contacto=".count + 63)
        XCTAssertFalse(create.exists, "an identity that exists cannot be created again")
        XCTAssertTrue(app.buttons["Partilhar ligação"].exists)
        XCTAssertTrue(app.buttons["Copiar ligação"].exists)

        // The QR on screen, read as a camera would read it, says the same as the link.
        let qr = app.images["O meu código em QR"]
        XCTAssertTrue(qr.exists, "the QR is shown")
        let screen = try XCTUnwrap(CIImage(data: app.windows.firstMatch.screenshot().pngRepresentation))
        let detector = try XCTUnwrap(CIDetector(ofType: CIDetectorTypeQRCode, context: nil,
                                                options: [CIDetectorAccuracy: CIDetectorAccuracyHigh]))
        let read = detector.features(in: screen).compactMap { ($0 as? CIQRCodeFeature)?.messageString }
        XCTAssertEqual(read, [link])

        app.terminate()
        let reopened = openMyCode(identity: account)
        XCTAssertEqual(linkShown(in: reopened), link, "the identity changed after closing the app")
        XCTAssertFalse(reopened.buttons["Criar identidade"].exists, "an identity that exists cannot be created again")
        reopened.terminate()
    }
}
