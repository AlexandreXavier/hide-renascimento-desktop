import AppKit
import XCTest

/// Contactos from the outside (ContactsUITests of HIDE para iPhone e iPad), with a code the HIDE
/// web generated: saved, refused when repeated, invalid or one's own before a name is asked for,
/// kept after the app is closed, verified, renamed and removed.
///
/// The test keeps its contacts in a file of its own (`ui-test-….json`, beside `contactos.json`) and
/// its identity in a Keychain item of its own (`ui-test-…`), never the person's, and removes both
/// when it ends.
@MainActor
final class ContactsUITests: XCTestCase {
    private static let name = "Rui de ensaio", newName = "Rui Costa de ensaio"

    private static let fixtures = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent()
        .appendingPathComponent("crates/hide-macos/tests/fixtures/web")

    /// The code of one of the HIDE web's test identities.
    private static func webCode(_ label: String) throws -> String {
        let index = try JSONSerialization.jsonObject(with: Data(contentsOf: fixtures.appendingPathComponent("index.json")))
        let identities = try XCTUnwrap((index as? [String: Any])?["testIdentities"] as? [String: Any])
        return try XCTUnwrap((identities[label] as? [String: Any])?["code"] as? String)
    }

    override func setUp() {
        continueAfterFailure = false
    }

    private func openContacts(identity: String, contacts: String, forget: Bool = false) -> XCUIApplication {
        let app = XCUIApplication.hide(identity: identity, contacts: contacts, forget: forget)
        XCTAssertTrue(app.sections.waitForExistence(timeout: 10))
        app.typeKey("3", modifierFlags: .command)
        XCTAssertTrue(app.sections.radioButtons["Contactos"].isChosen)
        return app
    }

    private func row(_ name: String, in app: XCUIApplication) -> XCUIElement {
        app.tables.firstMatch.cells.containing(NSPredicate(format: "value == %@", name)).firstMatch
    }

    /// Waits until `element` can be clicked: there, on screen and not covered.
    private func waitUntilHittable(_ element: XCUIElement, timeout: TimeInterval = 10) -> Bool {
        let hittable = expectation(for: NSPredicate(format: "exists == true AND hittable == true"), evaluatedWith: element)
        return XCTWaiter.wait(for: [hittable], timeout: timeout) == .completed
    }

    /// «Adicionar contacto», with `code` pasted into the code (⌘V), as a person brings a code
    /// that was shared with them.
    private func startAdding(_ code: String, in app: XCUIApplication) -> (code: XCUIElement, name: XCUIElement) {
        let add = app.buttons["Adicionar contacto"]
        XCTAssertTrue(waitUntilHittable(add), "«Adicionar contacto» cannot be clicked")
        add.click()
        let field = app.textFields["codigo-do-contacto"]
        XCTAssertTrue(waitUntilHittable(field), "no field for the code:\n\(app.debugDescription)")
        field.click()
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(code, forType: .string)
        field.typeKey("v", modifierFlags: .command)
        let pasted = NSPredicate(format: "value == %@", code)
        XCTAssertEqual(XCTWaiter.wait(for: [expectation(for: pasted, evaluatedWith: field)], timeout: 5), .completed,
                       "the code pasted is not the code in the field: \(field.value ?? "nil")")
        return (field, app.textFields["nome-do-contacto"])
    }

    private func problem(in app: XCUIApplication) -> String? {
        let problem = app.staticTexts["problema-do-codigo"]
        return problem.waitForExistence(timeout: 5) ? problem.value as? String : nil
    }

    func testAContactIsSavedKeptVerifiedRenamedAndRemoved() throws {
        let identity = "ui-test-\(UUID().uuidString)", contacts = "ui-test-\(UUID().uuidString)"
        addTeardownBlock { @MainActor in
            // The app removes the test's file and item as it starts; then there is nothing again.
            let app = self.openContacts(identity: identity, contacts: contacts, forget: true)
            XCTAssertTrue(app.buttons["Adicionar contacto"].waitForExistence(timeout: 10))
            XCTAssertEqual(app.tables.firstMatch.cells.count, 0, "the test's contacts were not removed")
            app.terminate()
        }

        keepClipboard()
        var app = openContacts(identity: identity, contacts: contacts)
        XCTAssertEqual(app.tables.firstMatch.cells.count, 0, "the test begins with no contacts")
        XCTAssertTrue(app.staticTexts["Guarde o código de uma pessoa para lhe poder destinar mensagens."].exists)

        // Saved from the whole link, as it arrives from the HIDE web. The name is asked for once
        // the code is accepted.
        let code = try Self.webCode("terceira")
        var adding = startAdding("https://app.hideapp.uk/#contacto=\(code)", in: app)
        XCTAssertFalse(app.staticTexts["problema-do-codigo"].exists)
        XCTAssertTrue(adding.name.isEnabled, "the name is asked for once the code is accepted")
        XCTAssertFalse(app.buttons["Guardar"].isEnabled, "no contact without a name")
        XCTAssertTrue(waitUntilHittable(adding.name))
        adding.name.click()
        adding.name.typeText(Self.name)
        app.buttons["Guardar"].click()
        XCTAssertTrue(row(Self.name, in: app).waitForExistence(timeout: 10), "the contact is not in the list")

        // The same code again is refused before the name, and says under which name it is.
        adding = startAdding(code.uppercased(), in: app)
        XCTAssertEqual(problem(in: app), "Este código já está guardado como «\(Self.name)».")
        XCTAssertFalse(adding.name.isEnabled, "no name is asked for a code that cannot be saved")
        app.buttons["Cancelar"].click()

        adding = startAdding("npub1nada", in: app)
        XCTAssertEqual(problem(in: app), "Este código não é válido. Peça à pessoa que o partilhe de novo.")
        XCTAssertFalse(adding.name.isEnabled)
        app.buttons["Cancelar"].click()
        XCTAssertFalse(app.textFields["codigo-do-contacto"].exists, "Cancelar closes «Adicionar contacto»")

        // Still there after the app is closed.
        app.terminate()
        app = openContacts(identity: identity, contacts: contacts)
        XCTAssertTrue(row(Self.name, in: app).waitForExistence(timeout: 10), "the contact did not survive closing the app")
        row(Self.name, in: app).click()
        XCTAssertTrue(app.staticTexts[code].waitForExistence(timeout: 5), "the contact's code is shown")

        // The verification needs an identity; without one it offers to create it, with the warning.
        XCTAssertFalse(app.staticTexts["numero-da-verificacao"].exists, "no number without an identity")
        let create = app.buttons["criar-identidade-para-verificar"]
        XCTAssertTrue(create.waitForExistence(timeout: 5), "the verification offers to create the identity")
        XCTAssertTrue(app.staticTexts.matching(NSPredicate(format: "value CONTAINS %@", "por isso precisa de uma identidade")).firstMatch.exists)
        create.click()
        let number = app.staticTexts["numero-da-verificacao"]
        XCTAssertTrue(number.waitForExistence(timeout: 10), "no verification number")
        let digits = try XCTUnwrap(number.value as? String)
        XCTAssertNotNil(digits.range(of: #"^\d{5}( \d{5}){5}$"#, options: .regularExpression), digits)

        // One's own code is refused too, now that there is one.
        let own = try XCTUnwrap(app.staticTexts["ligacao-do-meu-codigo"].value as? String)
        _ = startAdding(own, in: app)
        XCTAssertEqual(problem(in: app), "Este é o seu próprio código.")
        app.buttons["Cancelar"].click()
        row(Self.name, in: app).click()

        let verified = app.checkBoxes["Verificado"]
        XCTAssertTrue(verified.waitForExistence(timeout: 5))
        XCTAssertEqual(verified.value as? Int, 0)
        verified.click()
        XCTAssertEqual(verified.value as? Int, 1)

        app.buttons["Mudar o nome"].click()
        let sheet = app.sheets.firstMatch
        XCTAssertTrue(sheet.waitForExistence(timeout: 5))
        let field = sheet.textFields.firstMatch
        XCTAssertEqual(field.value as? String, Self.name)
        field.typeKey("a", modifierFlags: .command)
        field.typeText(Self.newName)
        sheet.buttons["Guardar"].click()

        // In the list it carries its new name and the mark, and it is still verified.
        let renamed = row(Self.newName, in: app)
        XCTAssertTrue(renamed.waitForExistence(timeout: 5), "the name did not change")
        XCTAssertTrue(renamed.images["Verificado"].exists, "the list shows the mark")
        XCTAssertFalse(row(Self.name, in: app).exists)
        XCTAssertEqual(app.checkBoxes["Verificado"].value as? Int, 1)

        // Removed only once confirmed.
        app.buttons["Apagar contacto"].click()
        let confirm = app.sheets.firstMatch
        XCTAssertTrue(confirm.waitForExistence(timeout: 5))
        XCTAssertTrue(confirm.staticTexts["Apagar este contacto?"].exists)
        confirm.buttons["Cancelar"].click()
        XCTAssertTrue(renamed.exists, "Cancelar keeps the contact")
        app.buttons["Apagar contacto"].click()
        app.sheets.firstMatch.buttons["Apagar"].click()
        XCTAssertTrue(renamed.waitForNonExistence(timeout: 5), "the contact was not removed")
        XCTAssertFalse(app.checkBoxes["Verificado"].exists, "a removed contact shows nothing")

        app.terminate()
        app = openContacts(identity: identity, contacts: contacts)
        XCTAssertEqual(app.tables.firstMatch.cells.count, 0, "a removed contact no longer exists")
        app.terminate()
    }
}
