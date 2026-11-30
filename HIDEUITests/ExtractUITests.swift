import XCTest

/// Extrair from the outside: an image written by the HIDE web is chosen with ⌘O, and the window
/// must show what the web hid. The images are the engine's fixtures, read from this checkout, so
/// these tests run on this Mac only.
@MainActor
final class ExtractUITests: XCTestCase {
    private static let fixtures = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent()
        .appendingPathComponent("crates/hide-macos/tests/fixtures/web")

    override func setUp() {
        continueAfterFailure = false
    }

    /// Opens Extrair, chooses `image` in the open panel with ⌘O and waits for what it gives.
    private func extract(_ image: String) -> XCUIApplication {
        let app = XCUIApplication.hide()
        XCTAssertTrue(app.sections.waitForExistence(timeout: 10))
        app.typeKey("2", modifierFlags: .command)
        app.choose(file: Self.fixtures.appendingPathComponent(image))
        return app
    }

    private func assertExplained(_ text: String, in app: XCUIApplication, file: StaticString = #filePath, line: UInt = #line) {
        let shown = app.staticTexts.matching(NSPredicate(format: "value == %@", text)).firstMatch
        guard !shown.waitForExistence(timeout: 10) else { return }
        let onScreen = app.staticTexts.allElementsBoundByIndex.compactMap { $0.value as? String }
        XCTFail("the window never explained «\(text)»; it shows \(onScreen)", file: file, line: line)
    }

    func testAnOpenMessageFromTheWebIsShownExactly() {
        let app = extract("aberta.png")
        XCTAssertEqual(app.extractedMessage(), "Mensagem aberta — ação, coração 🌿\nsegunda linha")
        XCTAssertTrue(app.buttons["Copiar"].exists)
        XCTAssertTrue(app.buttons["Partilhar texto"].exists)
    }

    func testAnImageReencodedAsJPEGStillGivesItsMessage() {
        let app = extract("aberta-recomprimida.jpg")
        XCTAssertEqual(app.extractedMessage(), "Sobrevive ao JPEG — ação 🌿")
    }

    func testAnImageWithNoMessageSaysSo() {
        let app = extract("sem-mensagem.png")
        assertExplained("Não foi encontrada nenhuma mensagem nesta imagem.", in: app)
        XCTAssertFalse(app.buttons["Copiar"].exists, "there is nothing to copy")
    }

    func testAPasswordProtectedImageExplainsWhereItOpens() {
        let app = extract("palavra-passe-dct-v1.png")
        assertExplained("Esta imagem está protegida por palavra-passe e só se abre na interface histórica da HIDE web.", in: app)
    }

    /// Addressed to one of the web's test identities; the app here has the UI tests' identity,
    /// which is none.
    func testAMessageAddressedToSomeoneElseSaysItIsNotForYou() {
        let app = extract("destinada.png")
        let shown = app.staticTexts.matching(NSPredicate(format: "value BEGINSWITH %@", "Esta mensagem não é para si")).firstMatch
        XCTAssertTrue(shown.waitForExistence(timeout: 10), "the window never said the message is not for you")
        XCTAssertTrue((shown.value as? String ?? "").contains("identidade nova"), "the lost identity must be explained")
        XCTAssertFalse(app.textViews["mensagem-extraida"].exists, "no content may be shown")
        XCTAssertFalse(app.buttons["Copiar"].exists, "there is nothing to copy")
        XCTAssertFalse(app.staticTexts["remetente"].exists, "nobody is named")
    }

    func testANewImageReplacesTheOneBefore() {
        let app = extract("aberta.png")
        XCTAssertNotNil(app.extractedMessage())
        app.choose(file: Self.fixtures.appendingPathComponent("sem-mensagem.png"))
        assertExplained("Não foi encontrada nenhuma mensagem nesta imagem.", in: app)
        XCTAssertFalse(app.textViews["mensagem-extraida"].exists, "the earlier message is gone")
    }
}
