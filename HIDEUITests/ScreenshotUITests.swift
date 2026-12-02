import AppKit
import XCTest

/// The Mac App Store screenshots: the app walked through as a person would, with a capture of its
/// window at each screen the product page shows. It runs only from `scripts/screenshots/make.sh`,
/// which passes `SCREENSHOT_LANGUAGE` (`en` or `es`, the app's own languages; as `TEST_RUNNER_…` to
/// xcodebuild), takes the captures from the test results and composes each on a canvas of
/// 2880 × 1800 pixels; any other run skips it.
///
/// The test runner is sandboxed and cannot write where the script wants the PNGs, so each capture
/// is an attachment of the test, named `NN-screen`, which the script exports from the results.
///
/// The app is the UI tests' own: an identity in a Keychain item of the test's and contacts in a
/// file of the test's, both removed when it ends, so the person's are never read nor written.
/// The window is 1280 × 800 points with its title bar and toolbar (`HIDE_UI_TEST_WINDOW`), the 16:10
/// of the canvas, and fits this Mac's 1920 × 1080 screen.
@MainActor
final class ScreenshotUITests: XCTestCase {
    private static let environment = ProcessInfo.processInfo.environment
    private var language: String { Self.environment["SCREENSHOT_LANGUAGE"] ?? "" }

    /// The people and the messages of the screenshots, in each language.
    private struct Script {
        let contacts: [String]
        let message: String
        let openMessage: String
    }

    private static let scripts: [String: Script] = [
        "en": Script(
            contacts: ["Anna", "Tom", "Grace"],
            message: "Dinner at ours on Friday at 8. The door code is 4071.",
            openMessage: "The key is under the third stone by the gate. See you at 6!"),
        "es": Script(
            contacts: ["Lucía", "Javier", "Marta"],
            message: "Cena en casa el viernes a las 9. El código del portal es 4071.",
            openMessage: "La llave está bajo la tercera piedra, junto a la verja. ¡Nos vemos a las 6!"),
    ]

    private static let fixtures = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent()
        .appendingPathComponent("crates/hide-macos/tests/fixtures/web")

    /// Where this test's cover photo is: the mountains of the HIDE web, as on the iPhone's.
    private static let photo = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent()
        .appendingPathComponent("scripts/screenshots/serra.jpg")

    private var folder: URL!
    private var app: XCUIApplication!

    override func setUpWithError() throws {
        guard Self.environment["SCREENSHOT_LANGUAGE"] != nil else {
            throw XCTSkip("The Mac App Store screenshots run only from scripts/screenshots/make.sh")
        }
        continueAfterFailure = false
        folder = FileManager.default.temporaryDirectory.appendingPathComponent("hide-screenshots-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    }

    override func tearDownWithError() throws {
        if let folder { try? FileManager.default.removeItem(at: folder) }
    }

    /// A text of the app in the language of the screenshots, from its Portuguese key.
    private lazy var catalogue: [String: Any] = {
        let file = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
            .appendingPathComponent("HIDE/Localizable.xcstrings")
        let json = (try? JSONSerialization.jsonObject(with: Data(contentsOf: file))) as? [String: Any]
        return json?["strings"] as? [String: Any] ?? [:]
    }()

    private func t(_ key: String) -> String {
        let entry = (catalogue[key] as? [String: Any])?["localizations"] as? [String: Any]
        let unit = (entry?[language] as? [String: Any])?["stringUnit"] as? [String: Any]
        return unit?["value"] as? String ?? key
    }

    /// The window as it is now, kept with the test results as `NN-name`.
    private func shoot(_ number: Int, _ name: String) {
        // Let the animations settle before the picture.
        Thread.sleep(forTimeInterval: 1.5)
        let window = app.windows.firstMatch
        XCTAssertEqual(window.frame.width, 1280, accuracy: 2, "the window is not the size of the screenshots")
        let screenshot = window.screenshot()
        let attachment = XCTAttachment(data: screenshot.pngRepresentation, uniformTypeIdentifier: "public.png")
        attachment.name = String(format: "%02d-%@", number, name)
        attachment.lifetime = .keepAlways
        add(attachment)
    }

    private func waitUntilHittable(_ element: XCUIElement, timeout: TimeInterval = 10) -> Bool {
        let hittable = expectation(for: NSPredicate(format: "exists == true AND hittable == true"), evaluatedWith: element)
        return XCTWaiter.wait(for: [hittable], timeout: timeout) == .completed
    }

    private func click(_ element: XCUIElement, file: StaticString = #filePath, line: UInt = #line) {
        XCTAssertTrue(waitUntilHittable(element), "\(element) cannot be clicked", file: file, line: line)
        element.click()
    }

    private func row(_ name: String) -> XCUIElement {
        app.tables.firstMatch.cells.containing(NSPredicate(format: "value == %@", name)).firstMatch
    }

    /// «Adicionar contacto» with the `code` of one of the HIDE web's test identities, pasted as a
    /// person brings a code that was shared with them, and a `name`.
    private func add(contact name: String, code: String) {
        click(app.buttons[t("Adicionar contacto")])
        let field = app.textFields["codigo-do-contacto"]
        XCTAssertTrue(waitUntilHittable(field), "no field for the code:\n\(app.debugDescription)")
        click(field)
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(code, forType: .string)
        field.typeKey("v", modifierFlags: .command)
        let nameField = app.textFields["nome-do-contacto"]
        click(nameField)
        nameField.typeText(name)
        click(app.buttons[t("Guardar")])
        XCTAssertTrue(row(name).waitForExistence(timeout: 10), "\(name) was not saved")
    }

    private func webCode(_ label: String) throws -> String {
        let index = try JSONSerialization.jsonObject(with: Data(contentsOf: Self.fixtures.appendingPathComponent("index.json")))
        let identities = try XCTUnwrap((index as? [String: Any])?["testIdentities"] as? [String: Any])
        return try XCTUnwrap((identities[label] as? [String: Any])?["code"] as? String)
    }

    func testTheMacAppStoreScreenshots() throws {
        let script = try XCTUnwrap(Self.scripts[language], "no script for \(language)")
        let identity = "ui-test-\(UUID().uuidString)", contacts = "ui-test-\(UUID().uuidString)"
        let environment = [
            "HIDE_UI_TEST_IDENTITY": identity, "HIDE_UI_TEST_FORGET_IDENTITY": "1",
            "HIDE_UI_TEST_CONTACTS": contacts, "HIDE_UI_TEST_FORGET_CONTACTS": "1",
            "HIDE_UI_TEST_WINDOW": "1280x720",
        ]
        addTeardownBlock { @MainActor in
            // The app removes the test's item and file as it starts; then there is nothing again.
            let again = XCUIApplication.hide(in: self.language, environment: environment)
            XCTAssertTrue(again.sections.waitForExistence(timeout: 10))
            again.terminate()
        }
        keepClipboard()
        app = XCUIApplication.hide(in: language, environment: environment)
        XCTAssertTrue(app.sections.waitForExistence(timeout: 10))

        // Contactos: the identity made as a person would, three contacts from the HIDE web's test
        // identities, and the first two compared and verified.
        app.typeKey("3", modifierFlags: .command)
        click(app.buttons[t("Criar identidade")])
        XCTAssertTrue(app.staticTexts["ligacao-do-meu-codigo"].waitForExistence(timeout: 10), "no identity was created")
        for (name, identity) in zip(script.contacts, ["destinatario", "remetente", "terceira"]) {
            add(contact: name, code: try webCode(identity))
        }
        for name in script.contacts.prefix(2).reversed() {
            click(row(name))
            let verified = app.checkBoxes[t("Verificado")]
            XCTAssertTrue(verified.waitForExistence(timeout: 10))
            click(verified)
            XCTAssertEqual(verified.value as? Int, 1, "\(name) was not verified")
        }
        XCTAssertTrue(app.staticTexts["numero-da-verificacao"].waitForExistence(timeout: 10))
        shoot(4, "contacts")

        // Ocultar: the mountains as the cover, a message for the first contact.
        app.typeKey("1", modifierFlags: .command)
        try putOnClipboard([(NSPasteboard.PasteboardType("public.jpeg"), Data(contentsOf: Self.photo))])
        app.typeKey("v", modifierFlags: .command)
        let size = app.staticTexts.matching(NSPredicate(format: "value ENDSWITH %@", " px")).firstMatch
        XCTAssertTrue(size.waitForExistence(timeout: 60), "the cover never opened")
        click(app.popUpButtons[t("Para")])
        click(app.menuItems[script.contacts[0]])
        let editor = app.textViews[t("Mensagem")]
        click(editor)
        editor.typeText(script.message)
        XCTAssertEqual(editor.value as? String, script.message)
        shoot(1, "hide")

        click(app.buttons[t("Ocultar mensagem")])
        XCTAssertTrue(app.buttons[t("Guardar…")].waitForExistence(timeout: 120), "the result never appeared")
        shoot(2, "hidden")

        // Extrair: an open message made the same way, saved as a person would send it, and chosen.
        // The result has not left the app, so «Fechar» keeps the cover.
        let close = app.buttons.matching(NSPredicate(format: "title == %@", t("Fechar"))).firstMatch
        click(close)
        click(app.popUpButtons[t("Para")])
        click(app.menuItems[t("Qualquer pessoa")])
        click(editor)
        app.typeKey("a", modifierFlags: .command)
        editor.typeText(script.openMessage)
        click(app.buttons[t("Ocultar mensagem")])
        XCTAssertTrue(app.buttons[t("Guardar…")].waitForExistence(timeout: 120), "the open message never appeared")
        let saved = saveWithCommandS(in: app, to: folder, expecting: t("imagem"))
        app.typeKey("2", modifierFlags: .command)
        app.choose(file: saved)
        XCTAssertEqual(app.extractedMessage(timeout: 30), script.openMessage, "the message was not revealed")
        shoot(3, "reveal")
        app.terminate()
    }
}
