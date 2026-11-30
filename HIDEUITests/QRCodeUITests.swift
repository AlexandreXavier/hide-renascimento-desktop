import AppKit
import CoreImage
import CoreImage.CIFilterBuiltins
import XCTest

/// The QR of another person's code, read in an image in «Adicionar contacto», pasted or chosen,
/// in Contactos and in the sheet of Ocultar. The QR is drawn by Core Image, as «O meu código» of
/// HIDE para iPhone e iPad draws it.
///
/// The test keeps its contacts in a file of its own (`ui-test-….json`) and its identity in a
/// Keychain item of its own (`ui-test-…`, never created here), never the person's, and removes the
/// file when it ends. The clipboard is put back as it was.
@MainActor
final class QRCodeUITests: XCTestCase {
    /// The example code of NIP-19.
    private static let link = "https://app.hideapp.uk/#contacto=npub10elfcs4fr0l0r8af98jlmgdh9c8tcxjvz9qkw038js35mp4dma8qzvjptg"
    private static let name = "Contacto do QR"
    private static let noQR = "Não foi encontrado nenhum QR nesta imagem."
    private static let noCode = "Este QR não tem um código HIDE. Use o QR de «O meu código», na app ou na HIDE web."

    private static let fixtures = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent()
        .appendingPathComponent("crates/hide-macos/tests/fixtures/web")

    /// This test's own folder, for the files it makes.
    private var folder: URL!

    override func setUpWithError() throws {
        continueAfterFailure = false
        folder = FileManager.default.temporaryDirectory.appendingPathComponent("QRCodeUITests-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    }

    override func tearDownWithError() throws {
        try? FileManager.default.removeItem(at: folder)
    }

    /// HIDE with contacts and an identity of the test's own, removed when it ends.
    private func app() -> XCUIApplication {
        let identity = "ui-test-\(UUID().uuidString)", contacts = "ui-test-\(UUID().uuidString)"
        addTeardownBlock { @MainActor in
            let app = XCUIApplication.hide(identity: identity, contacts: contacts, forget: true)
            XCTAssertTrue(app.sections.waitForExistence(timeout: 10))
            app.terminate()
        }
        return XCUIApplication.hide(identity: identity, contacts: contacts)
    }

    /// A PNG of the QR of `text`, eight pixels a module, in a white margin.
    private static func qr(_ text: String) throws -> Data {
        let filter = CIFilter.qrCodeGenerator()
        filter.message = Data(text.utf8)
        filter.correctionLevel = "M"
        let code = try XCTUnwrap(filter.outputImage).transformed(by: CGAffineTransform(scaleX: 8, y: 8))
        let margin = code.extent.insetBy(dx: -32, dy: -32)
        let image = code.composited(over: CIImage(color: .white).cropped(to: margin))
        let drawn = try XCTUnwrap(CIContext().createCGImage(image, from: margin))
        return try XCTUnwrap(NSBitmapImageRep(cgImage: drawn).representation(using: .png, properties: [:]))
    }

    /// Pastes `png`, as a screenshot copied to the clipboard.
    private func paste(_ png: Data, into app: XCUIApplication) throws {
        try putOnClipboard([(.png, png)])
        app.typeKey("v", modifierFlags: .command)
    }

    private func waitForValue(_ value: String, of element: XCUIElement, _ message: String,
                              file: StaticString = #filePath, line: UInt = #line) {
        let shown = expectation(for: NSPredicate(format: "exists == true AND value == %@", value), evaluatedWith: element)
        XCTAssertEqual(XCTWaiter.wait(for: [shown], timeout: 15), .completed,
                       "\(message): it shows \(element.exists ? String(describing: element.value) : "nothing")",
                       file: file, line: line)
    }

    /// Waits until `element` can be clicked: there, on screen and not covered.
    private func click(_ element: XCUIElement, file: StaticString = #filePath, line: UInt = #line) {
        let hittable = expectation(for: NSPredicate(format: "exists == true AND hittable == true"), evaluatedWith: element)
        XCTAssertEqual(XCTWaiter.wait(for: [hittable], timeout: 10), .completed,
                       "\(element) cannot be clicked", file: file, line: line)
        element.click()
    }

    func testAQRIsReadInAnImage() throws {
        keepClipboard()
        let app = app()
        XCTAssertTrue(app.sections.waitForExistence(timeout: 10))
        app.typeKey("3", modifierFlags: .command)
        click(app.buttons["Adicionar contacto"])
        let code = app.textFields["codigo-do-contacto"]
        let name = app.textFields["nome-do-contacto"]
        let problem = app.staticTexts["problema-do-codigo"]
        XCTAssertTrue(code.waitForExistence(timeout: 5))

        // An image with no QR, and a QR with no code, are explained; ⌘V in the code field takes them.
        click(code)
        try paste(Data(contentsOf: Self.fixtures.appendingPathComponent("sem-mensagem.png")), into: app)
        waitForValue(Self.noQR, of: problem, "an image with no QR was not explained")
        XCTAssertFalse(name.isEnabled)
        try paste(Self.qr("https://www.hideapp.uk/"), into: app)
        waitForValue(Self.noCode, of: problem, "a QR without a code was not explained")
        XCTAssertEqual(code.value as? String, "", "no code came from them")
        XCTAssertFalse(name.isEnabled)

        // A QR with a code, pasted with Editar → Colar: the code goes in, and only the name is asked.
        try putOnClipboard([(.png, Self.qr(Self.link))])
        app.menuBars.menuBarItems["Editar"].click()
        app.menuBars.menuItems["Colar"].click()
        waitForValue(Self.link, of: code, "the QR pasted was not read")
        XCTAssertTrue(problem.waitForNonExistence(timeout: 5))
        XCTAssertTrue(name.isEnabled)
        XCTAssertFalse(app.buttons["Guardar"].isEnabled, "no contact without a name")

        // In the name field, an image is still read for its QR, and words are still words.
        click(name)
        try paste(Data(contentsOf: Self.fixtures.appendingPathComponent("sem-mensagem.png")), into: app)
        waitForValue(Self.noQR, of: problem, "an image pasted in the name was not read")
        XCTAssertEqual(code.value as? String, Self.link, "the code is kept")
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(Self.name, forType: .string)
        app.typeKey("v", modifierFlags: .command)
        waitForValue(Self.name, of: name, "words were not pasted into the name")
        click(app.buttons["Guardar"])
        let row = app.tables.firstMatch.cells.containing(NSPredicate(format: "value == %@", Self.name)).firstMatch
        XCTAssertTrue(row.waitForExistence(timeout: 10), "the contact was not saved")

        // Chosen as a file, with the button; the code saved is refused with its name.
        click(app.buttons["Adicionar contacto"])
        let file = folder.appendingPathComponent("qr.png")
        try Self.qr(Self.link).write(to: file)
        app.choose(file: file, with: app.buttons["Ler QR de uma imagem…"])
        waitForValue(Self.link, of: code, "the QR of the file chosen was not read")
        waitForValue("Este código já está guardado como «\(Self.name)».", of: problem, "the code saved was not refused")
        XCTAssertFalse(name.isEnabled)

        // With neither field being typed in, ⌘V still reads the image here rather than in Extrair.
        app.tables.firstMatch.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.9)).click()
        try paste(Self.qr("https://www.hideapp.uk/"), into: app)
        waitForValue(Self.noCode, of: problem, "the image pasted outside the fields was not read")
        XCTAssertTrue(app.sections.radioButtons["Contactos"].isChosen)

        // Once «Adicionar contacto» is closed, an image pasted in Contactos goes to Extrair again.
        click(app.buttons["Cancelar"])
        try paste(Data(contentsOf: Self.fixtures.appendingPathComponent("aberta.png")), into: app)
        XCTAssertEqual(app.extractedMessage(), "Mensagem aberta — ação, coração 🌿\nsegunda linha")
        app.terminate()
    }

    /// «Adicionar contacto…» of Ocultar reads the QR too, and Ocultar keeps its cover.
    func testAQRIsReadInTheSheetOfOcultar() throws {
        keepClipboard()
        let app = app()
        XCTAssertTrue(app.sections.waitForExistence(timeout: 10))
        try paste(Data(contentsOf: Self.fixtures.appendingPathComponent("sem-mensagem.png")), into: app)
        let size = app.staticTexts.matching(NSPredicate(format: "value == %@", "640 × 480 px")).firstMatch
        XCTAssertTrue(size.waitForExistence(timeout: 30), "the cover never opened")

        click(app.buttons["Adicionar contacto…"])
        let sheet = app.sheets.firstMatch
        XCTAssertTrue(sheet.waitForExistence(timeout: 5))
        try paste(Self.qr(Self.link), into: app)
        waitForValue(Self.link, of: sheet.textFields["codigo-do-contacto"], "the QR pasted in the sheet was not read")
        XCTAssertTrue(sheet.textFields["nome-do-contacto"].isEnabled)
        click(sheet.buttons["Cancelar"])
        XCTAssertTrue(sheet.waitForNonExistence(timeout: 5))
        XCTAssertTrue(size.exists, "the cover is still there")
        app.terminate()
    }
}
