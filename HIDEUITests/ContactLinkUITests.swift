import AppKit
import XCTest

/// A contact link opened from outside the app (ContactLinkUITests of HIDE para iPhone e iPad):
/// Contactos opens with the link in «Adicionar contacto» and asks only for a name, a second link
/// takes the first one's place, and a link with no valid code is explained.
///
/// A click on a universal link needs the system to have fetched the association file for this
/// build, which no test can ask for. Two paths bring a link here instead:
/// - while the app is open, as a universal link arrives, a browsing activity given to its
///   delegate (`receiveUniversalLink`, a Debug build's);
/// - closed, as a URL XCTest opens the app with, which the system delivers to it as it starts,
///   with the test's own arguments and environment (`XCUIApplication.open`, macOS 13.3).
///
/// Each test keeps its contacts in a file of its own (`ui-test-….json`) and its identity in a
/// Keychain item of its own (`ui-test-…`, never created here), never the person's, and removes the
/// file when it ends.
@MainActor
final class ContactLinkUITests: XCTestCase {
    /// The example code of NIP-19, which none of the HIDE web's test identities uses.
    private static let link = "https://app.hideapp.uk/#contacto=npub10elfcs4fr0l0r8af98jlmgdh9c8tcxjvz9qkw038js35mp4dma8qzvjptg"
    private static let brokenLink = "https://app.hideapp.uk/#contacto=npub1nada"
    private static let name = "Contacto da ligação"
    private static let draft = "Ainda a escrever"
    private static let notValid = "Este código não é válido. Peça à pessoa que o partilhe de novo."

    private static let fixtures = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent()
        .appendingPathComponent("crates/hide-macos/tests/fixtures/web")

    override func setUp() {
        continueAfterFailure = false
    }

    /// HIDE with contacts and an identity of the test's own, removed when it ends, taking the
    /// universal links the test gives it.
    private func app() -> XCUIApplication {
        let identity = "ui-test-\(UUID().uuidString)", contacts = "ui-test-\(UUID().uuidString)"
        addTeardownBlock { @MainActor in
            // The app removes the test's file and item as it starts; then there is nothing again.
            let app = XCUIApplication.hide(identity: identity, contacts: contacts, forget: true)
            XCTAssertTrue(app.sections.waitForExistence(timeout: 10))
            app.terminate()
        }
        return XCUIApplication.hide(environment: [
            "HIDE_UI_TEST_IDENTITY": identity, "HIDE_UI_TEST_CONTACTS": contacts,
            "HIDE_UI_TEST_UNIVERSAL_LINKS": "1",
        ])
    }

    private func codeField(in app: XCUIApplication) -> XCUIElement {
        app.textFields["codigo-do-contacto"]
    }

    private func waitForValue(_ value: String, of element: XCUIElement, _ message: String,
                              file: StaticString = #filePath, line: UInt = #line) {
        let shown = expectation(for: NSPredicate(format: "exists == true AND value == %@", value), evaluatedWith: element)
        XCTAssertEqual(XCTWaiter.wait(for: [shown], timeout: 10), .completed,
                       "\(message): it shows \(element.exists ? String(describing: element.value) : "nothing")",
                       file: file, line: line)
    }

    func testAUniversalLinkOpensContactosWithTheCodeAndKeepsWhatOcultarHad() throws {
        keepClipboard()
        let app = app()
        XCTAssertTrue(app.sections.waitForExistence(timeout: 10))

        // Half-way through Ocultar: a cover open and a message being written.
        try putOnClipboard([(.png, Data(contentsOf: Self.fixtures.appendingPathComponent("sem-mensagem.png")))])
        app.typeKey("v", modifierFlags: .command)
        let size = app.staticTexts.matching(NSPredicate(format: "value == %@", "640 × 480 px")).firstMatch
        XCTAssertTrue(size.waitForExistence(timeout: 30), "the cover never opened")
        let editor = app.textViews["Mensagem"]
        editor.click()
        editor.typeText(Self.draft)

        try app.receiveUniversalLink(Self.link)
        let code = codeField(in: app)
        waitForValue(Self.link, of: code, "the link did not open «Adicionar contacto»")
        XCTAssertTrue(app.sections.radioButtons["Contactos"].isChosen)
        XCTAssertFalse(app.staticTexts["problema-do-codigo"].exists, "a valid code was refused")
        let name = app.textFields["nome-do-contacto"]
        XCTAssertTrue(name.isEnabled, "only the name is asked")
        XCTAssertFalse(app.buttons["Guardar"].isEnabled, "no contact without a name")
        // The name has the keyboard.
        app.typeText("Nome por acabar")
        waitForValue("Nome por acabar", of: name, "the name does not have the keyboard")

        // A second link takes the first one's place, name and all.
        try app.receiveUniversalLink(Self.brokenLink)
        waitForValue(Self.brokenLink, of: code, "the second link did not replace the first")
        XCTAssertEqual(app.textFields.matching(identifier: "codigo-do-contacto").count, 1, "one «Adicionar contacto»")
        waitForValue(Self.notValid, of: app.staticTexts["problema-do-codigo"], "the broken code was not explained")
        XCTAssertFalse(name.isEnabled)

        try app.receiveUniversalLink(Self.link)
        waitForValue(Self.link, of: code, "the third link did not replace the second")
        XCTAssertTrue(app.staticTexts["problema-do-codigo"].waitForNonExistence(timeout: 5))
        XCTAssertEqual(name.value as? String, "", "the name typed for another link is gone")
        app.typeText(Self.name)
        app.buttons["Guardar"].click()
        let row = app.tables.firstMatch.cells.containing(NSPredicate(format: "value == %@", Self.name)).firstMatch
        XCTAssertTrue(row.waitForExistence(timeout: 10), "the contact was not saved")

        // Back in Ocultar, the cover and the message are where they were.
        app.typeKey("1", modifierFlags: .command)
        XCTAssertEqual(editor.value as? String, Self.draft, "the message being written")
        XCTAssertTrue(size.exists, "the cover is still there")
        app.terminate()
    }

    /// With the app open on Extrair, whose message stays.
    func testALinkWithoutAValidCodeIsExplained() throws {
        let app = app()
        XCTAssertTrue(app.sections.waitForExistence(timeout: 10))
        app.typeKey("2", modifierFlags: .command)
        try putOnClipboard([(.png, Data(contentsOf: Self.fixtures.appendingPathComponent("aberta.png")))])
        app.typeKey("v", modifierFlags: .command)
        let message = "Mensagem aberta — ação, coração 🌿\nsegunda linha"
        XCTAssertEqual(app.extractedMessage(), message)

        try app.receiveUniversalLink(Self.brokenLink)
        waitForValue(Self.brokenLink, of: codeField(in: app), "the link did not open «Adicionar contacto»")
        XCTAssertTrue(app.sections.radioButtons["Contactos"].isChosen)
        waitForValue(Self.notValid, of: app.staticTexts["problema-do-codigo"], "an invalid code was not explained")
        XCTAssertFalse(app.textFields["nome-do-contacto"].isEnabled, "no name is asked for a code that cannot be saved")
        XCTAssertFalse(app.buttons["Guardar"].isEnabled)
        app.buttons["Cancelar"].click()
        XCTAssertTrue(codeField(in: app).waitForNonExistence(timeout: 5), "Cancelar closes «Adicionar contacto»")

        app.typeKey("2", modifierFlags: .command)
        XCTAssertEqual(app.extractedMessage(), message, "Extrair keeps its message")
        app.terminate()
    }

    /// The link comes before the app has finished opening, and still reaches Contactos.
    func testALinkOpensTheAppWhenItIsClosed() throws {
        guard #available(macOS 13.3, *) else {
            throw XCTSkip("XCTest opens an app with a URL from macOS 13.3 on")
        }
        let app = app()
        app.terminate()
        XCTAssertTrue(app.wait(for: .notRunning, timeout: 10), "HIDE is closed")

        app.open(try XCTUnwrap(URL(string: Self.link)))
        XCTAssertTrue(app.wait(for: .runningForeground, timeout: 20), "HIDE opened")
        waitForValue(Self.link, of: codeField(in: app), "the link did not open «Adicionar contacto»")
        XCTAssertTrue(app.sections.radioButtons["Contactos"].isChosen)
        XCTAssertTrue(app.textFields["nome-do-contacto"].isEnabled, "only the name is asked")
        // The test's own contacts: none yet, whatever the person has.
        XCTAssertEqual(app.tables.firstMatch.cells.count, 0, "the app started with other contacts")
        app.terminate()
    }
}
