import AppKit
import XCTest

/// An addressed message from the outside (DestinedUITests of HIDE para iPhone e iPad): a contact
/// added from Ocultar becomes the recipient in «Para», the space shrinks, the footer warns that
/// not even the sender reads it again, and the first addressed message creates the identity after
/// the warning. «Para» then follows the contact renamed, given a new code and removed.
///
/// The test keeps its contacts in a file of its own (`ui-test-….json`) and its identity in a
/// Keychain item of its own (`ui-test-…`), never the person's, and removes both when it ends.
@MainActor
final class AddressedUITests: XCTestCase {
    private static let contact = "Destinatário de ensaio", renamed = "Destinatária de ensaio"
    private static let message = "Só para ti — ação, coração"

    private static let fixtures = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent()
        .appendingPathComponent("crates/hide-macos/tests/fixtures/web")

    /// The code, or with `"secretKey"` the secret key, of one of the HIDE web's test identities.
    private static func webCode(_ label: String, _ field: String = "code") throws -> String {
        let index = try JSONSerialization.jsonObject(with: Data(contentsOf: fixtures.appendingPathComponent("index.json")))
        let identities = try XCTUnwrap((index as? [String: Any])?["testIdentities"] as? [String: Any])
        return try XCTUnwrap((identities[label] as? [String: Any])?[field] as? String)
    }

    override func setUp() {
        continueAfterFailure = false
    }

    private func text(in app: XCUIApplication, _ value: String) -> XCUIElement {
        app.staticTexts.matching(NSPredicate(format: "value == %@", value)).firstMatch
    }

    private func text(in app: XCUIApplication, beginningWith start: String) -> XCUIElement {
        app.staticTexts.matching(NSPredicate(format: "value BEGINSWITH %@", start)).firstMatch
    }

    /// Waits until `element` can be clicked: there, on screen and not covered.
    private func waitUntilHittable(_ element: XCUIElement, timeout: TimeInterval = 10) -> Bool {
        let hittable = expectation(for: NSPredicate(format: "exists == true AND hittable == true"), evaluatedWith: element)
        return XCTWaiter.wait(for: [hittable], timeout: timeout) == .completed
    }

    /// Pastes `text` into `field` with ⌘V, as a person brings a code that was shared with them.
    private func paste(_ text: String, into field: XCUIElement) {
        XCTAssertTrue(waitUntilHittable(field), "the field cannot be clicked")
        field.click()
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(text, forType: .string)
        field.typeKey("v", modifierFlags: .command)
        let pasted = NSPredicate(format: "value == %@", text)
        XCTAssertEqual(XCTWaiter.wait(for: [expectation(for: pasted, evaluatedWith: field)], timeout: 5), .completed,
                       "the code pasted is not the code in the field: \(field.value ?? "nil")")
    }

    private func recipient(in app: XCUIApplication) -> String? {
        app.popUpButtons["Para"].value as? String
    }

    private func contactRow(_ name: String, in app: XCUIApplication) -> XCUIElement {
        app.tables.firstMatch.cells.containing(NSPredicate(format: "value == %@", name)).firstMatch
    }

    /// Clicks `element` once it can be clicked.
    private func click(_ element: XCUIElement, file: StaticString = #filePath, line: UInt = #line) {
        XCTAssertTrue(waitUntilHittable(element), "\(element) cannot be clicked", file: file, line: line)
        element.click()
    }

    func testAMessageIsAddressedToAContactAddedFromOcultar() throws {
        let identity = "ui-test-\(UUID().uuidString)", contacts = "ui-test-\(UUID().uuidString)"
        addTeardownBlock { @MainActor in
            // The app removes the test's file and item as it starts; then there is nothing again.
            let app = XCUIApplication.hide(identity: identity, contacts: contacts, forget: true)
            XCTAssertTrue(app.sections.waitForExistence(timeout: 10))
            app.terminate()
        }
        keepClipboard()

        let app = XCUIApplication.hide(identity: identity, contacts: contacts)
        XCTAssertTrue(app.sections.waitForExistence(timeout: 10))
        app.typeKey("1", modifierFlags: .command)
        // 640 × 480 px: 578 bytes for an open message, 320 for an addressed one, as the web counts.
        // Pasted as the cover: the open panel is the slow part of a UI test.
        try putOnClipboard([(.png, Data(contentsOf: Self.fixtures.appendingPathComponent("sem-mensagem.png")))])
        app.typeKey("v", modifierFlags: .command)
        XCTAssertTrue(text(in: app, "Escreva a mensagem a ocultar. Cabem 578 bytes nesta imagem.").waitForExistence(timeout: 30),
                      "the cover never showed its space")
        XCTAssertEqual(recipient(in: app), "Qualquer pessoa")
        XCTAssertTrue(text(in: app, "Qualquer pessoa com a imagem consegue extrair uma mensagem aberta.").exists)

        // «Adicionar contacto…» opens over Ocultar; the image chosen is still there afterwards.
        click(app.buttons["Adicionar contacto…"])
        let sheet = app.sheets.firstMatch
        XCTAssertTrue(sheet.waitForExistence(timeout: 5), "«Adicionar contacto…» shows no sheet")
        paste(try Self.webCode("destinatario"), into: sheet.textFields["codigo-do-contacto"])
        let name = sheet.textFields["nome-do-contacto"]
        XCTAssertTrue(waitUntilHittable(name))
        name.click()
        name.typeText(Self.contact)
        sheet.buttons["Guardar"].click()
        XCTAssertTrue(sheet.waitForNonExistence(timeout: 5), "the sheet did not close")

        // The new contact is the recipient, the space shrinks, and the sender is warned.
        XCTAssertEqual(recipient(in: app), Self.contact)
        let warning = text(in: app, beginningWith: "Só \(Self.contact) consegue extrair")
        XCTAssertTrue(warning.waitForExistence(timeout: 5), "the recipient was not chosen")
        XCTAssertTrue((warning.value as? String ?? "").contains("também não a vai conseguir reler"))
        XCTAssertTrue(text(in: app, "Escreva a mensagem a ocultar. Cabem 320 bytes nesta imagem.").exists)

        let editor = app.textViews["Mensagem"]
        editor.click()
        editor.typeText(Self.message)
        click(app.buttons["Ocultar mensagem"])

        // The first addressed message creates the sender's identity, after the warning.
        let confirm = app.sheets.firstMatch
        XCTAssertTrue(confirm.waitForExistence(timeout: 5), "no identity was asked for")
        XCTAssertTrue(confirm.staticTexts["Criar a sua identidade?"].exists)
        XCTAssertTrue(confirm.staticTexts.matching(NSPredicate(format: "value CONTAINS %@", "pertence a este dispositivo")).firstMatch.exists)
        confirm.buttons["Criar identidade e ocultar"].click()
        XCTAssertTrue(app.buttons["Guardar…"].waitForExistence(timeout: 60), "the result never appeared")
        XCTAssertTrue(text(in: app, "Mensagem oculta").exists)

        // Not even the sender extracts it again.
        click(app.buttons["Copiar"])
        app.typeKey("2", modifierFlags: .command)
        app.typeKey("v", modifierFlags: .command)
        XCTAssertTrue(text(in: app, beginningWith: "Esta mensagem não é para si").waitForExistence(timeout: 30),
                      "the sender read the message back")
        XCTAssertFalse(app.textViews["mensagem-extraida"].exists, "no content may be shown")

        // The image left the app, so «Fechar» starts Ocultar again, for anyone; the contact is
        // in «Para» to be chosen.
        app.typeKey("1", modifierFlags: .command)
        closeResult(in: app)
        XCTAssertEqual(recipient(in: app), "Qualquer pessoa")
        click(app.popUpButtons["Para"])
        click(app.menuItems[Self.contact])
        XCTAssertEqual(recipient(in: app), Self.contact)

        // Contactos shows the identity created, and the contact saved from Ocultar.
        app.typeKey("3", modifierFlags: .command)
        XCTAssertTrue(app.staticTexts["ligacao-do-meu-codigo"].waitForExistence(timeout: 5), "no identity was created")
        let row = contactRow(Self.contact, in: app)
        XCTAssertTrue(row.waitForExistence(timeout: 5), "the contact added from Ocultar is not in Contactos")

        // «Para» follows the contact renamed…
        click(row)
        click(app.buttons["Mudar o nome"])
        let rename = app.sheets.firstMatch
        XCTAssertTrue(rename.waitForExistence(timeout: 5))
        rename.textFields.firstMatch.typeKey("a", modifierFlags: .command)
        rename.textFields.firstMatch.typeText(Self.renamed)
        rename.buttons["Guardar"].click()
        XCTAssertTrue(contactRow(Self.renamed, in: app).waitForExistence(timeout: 5))
        app.typeKey("1", modifierFlags: .command)
        XCTAssertEqual(recipient(in: app), Self.renamed, "«Para» did not follow the new name")
        XCTAssertTrue(text(in: app, beginningWith: "Só \(Self.renamed) consegue extrair").exists)

        // …given a new code…
        app.typeKey("3", modifierFlags: .command)
        click(contactRow(Self.renamed, in: app))
        click(app.buttons["Substituir código"])
        let replace = app.sheets.firstMatch
        XCTAssertTrue(replace.waitForExistence(timeout: 5))
        paste(try Self.webCode("terceira"), into: replace.textFields.firstMatch)
        replace.buttons["Substituir"].click()
        XCTAssertTrue(app.staticTexts[try Self.webCode("terceira")].waitForExistence(timeout: 5), "the code was not replaced")
        app.typeKey("1", modifierFlags: .command)
        XCTAssertEqual(recipient(in: app), Self.renamed, "«Para» did not follow the new code")

        // …and goes back to «Qualquer pessoa» once it is removed.
        app.typeKey("3", modifierFlags: .command)
        click(contactRow(Self.renamed, in: app))
        click(app.buttons["Apagar contacto"])
        click(app.sheets.firstMatch.buttons["Apagar"])
        XCTAssertTrue(contactRow(Self.renamed, in: app).waitForNonExistence(timeout: 5))
        app.typeKey("1", modifierFlags: .command)
        XCTAssertEqual(recipient(in: app), "Qualquer pessoa", "«Para» kept a contact removed")
        XCTAssertTrue(text(in: app, "Qualquer pessoa com a imagem consegue extrair uma mensagem aberta.").exists)
        app.terminate()
    }

    /// «Fechar» on the result (not the window's close button).
    private func closeResult(in app: XCUIApplication) {
        let close = app.buttons.matching(NSPredicate(format: "title == %@", "Fechar")).firstMatch
        XCTAssertTrue(close.waitForExistence(timeout: 5), "the result has «Fechar»")
        close.click()
        XCTAssertTrue(app.popUpButtons["Para"].waitForExistence(timeout: 5))
    }

    /// The HIDE web's addressed image, read on a Mac whose identity is the test recipient's (a
    /// Debug build keeps the test's Keychain item with that key): the text, and who sent it.
    func testAMessageAddressedToThisMacSaysWhoSentItAndTheSenderCanBeSaved() throws {
        let identity = "ui-test-\(UUID().uuidString)", contacts = "ui-test-\(UUID().uuidString)"
        addTeardownBlock { @MainActor in
            let app = XCUIApplication.hide(identity: identity, contacts: contacts, forget: true)
            XCTAssertTrue(app.sections.waitForExistence(timeout: 10))
            app.terminate()
        }
        let app = XCUIApplication.hide(environment: [
            "HIDE_UI_TEST_IDENTITY": identity, "HIDE_UI_TEST_FORGET_IDENTITY": "1",
            "HIDE_UI_TEST_IDENTITY_KEY": try Self.webCode("destinatario", "secretKey"),
            "HIDE_UI_TEST_CONTACTS": contacts, "HIDE_UI_TEST_FORGET_CONTACTS": "1",
        ])
        XCTAssertTrue(app.sections.waitForExistence(timeout: 10))
        app.typeKey("2", modifierFlags: .command)
        try putOnClipboard([(.png, Data(contentsOf: Self.fixtures.appendingPathComponent("destinada.png")))])
        app.typeKey("v", modifierFlags: .command)
        XCTAssertEqual(app.extractedMessage(), "Só para ti — ação, coração 🌿\nsegunda linha")
        let sender = app.staticTexts["remetente"]
        XCTAssertEqual(sender.value as? String, "Remetente desconhecido")

        // «Guardar como contacto» comes with the sender's code, already accepted: only the name is asked.
        click(app.buttons["Guardar como contacto"])
        let sheet = app.sheets.firstMatch
        XCTAssertTrue(sheet.waitForExistence(timeout: 5))
        XCTAssertEqual(sheet.textFields["codigo-do-contacto"].value as? String, try Self.webCode("remetente"))
        let name = sheet.textFields["nome-do-contacto"]
        XCTAssertTrue(name.isEnabled, "the code of the sender is accepted at once")
        click(name)
        name.typeText("Remetente de ensaio")
        sheet.buttons["Guardar"].click()
        XCTAssertTrue(sheet.waitForNonExistence(timeout: 5))
        XCTAssertEqual(sender.value as? String, "De Remetente de ensaio", "the sender saved is named at once")
        XCTAssertFalse(app.buttons["Guardar como contacto"].exists)
        XCTAssertFalse(app.images["Verificado"].exists, "a contact not verified has no seal")

        // Verified in Contactos, the sender carries the seal in Extrair.
        app.typeKey("3", modifierFlags: .command)
        let row = contactRow("Remetente de ensaio", in: app)
        click(row)
        // The contact chosen shows its code; a click that came too early is made again.
        let code = app.staticTexts[try Self.webCode("remetente")]
        if !code.waitForExistence(timeout: 5) { click(row) }
        XCTAssertTrue(code.waitForExistence(timeout: 5), "the contact was not chosen")
        click(app.checkBoxes["Verificado"])
        app.typeKey("2", modifierFlags: .command)
        XCTAssertTrue(app.images["Verificado"].waitForExistence(timeout: 5), "a contact verified carries the seal")
        app.terminate()
    }
}
