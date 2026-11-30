import AppKit
import XCTest

/// An image that reaches Extrair from outside the window: pasted with ⌘V, opened with «Abrir com»,
/// dropped on the Dock icon and dragged from Finder. «Abrir com» and the Dock reach the app as the
/// same event, the one NSWorkspace sends here when it opens a file with the built HIDE.app. That
/// way Launch Services only hands HIDE the PNG and JPEG it declares; an image of another type is
/// explained when it is dragged or pasted. A closed HIDE is opened with the file by XCTest, which
/// keeps the test's environment: the runner is sandboxed, and the system drops the environment of
/// what it opens.
///
/// The clipboard is put back as it was after each test (UITestSupport.swift).
@MainActor
final class ReceiveUITests: XCTestCase {
    private static let fixtures = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent()
        .appendingPathComponent("crates/hide-macos/tests/fixtures/web")

    private static let openMessage = "Mensagem aberta — ação, coração 🌿\nsegunda linha"
    private static let noMessage = "Não foi encontrada nenhuma mensagem nesta imagem."
    private static let notPNGOrJPEG = "Escolha uma imagem PNG ou JPEG."

    /// This test's own folder, for the files it makes.
    private var folder: URL!

    override func setUpWithError() throws {
        continueAfterFailure = false
        folder = FileManager.default.temporaryDirectory.appendingPathComponent("ReceiveUITests-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    }

    override func tearDownWithError() throws {
        try? FileManager.default.removeItem(at: folder)
    }

    // MARK: Colar

    func testThePNGOnTheClipboardIsReadRatherThanTheConvertedImage() throws {
        let png = try Self.data("aberta.png")
        try putOnClipboard([(.tiff, Self.converted("aberta.png")), (.png, png)])
        let app = openExtract()
        app.typeKey("v", modifierFlags: .command)
        XCTAssertEqual(app.extractedMessage(), Self.openMessage)
    }

    func testAJPEGOnTheClipboardGivesItsMessage() throws {
        try putOnClipboard([(.tiff, Self.converted("aberta-recomprimida.jpg")), (NSPasteboard.PasteboardType("public.jpeg"), Self.data("aberta-recomprimida.jpg"))])
        let app = openExtract()
        app.menuBars.menuBarItems["Editar"].click()
        app.menuBars.menuItems["Colar"].click()
        XCTAssertEqual(app.extractedMessage(), "Sobrevive ao JPEG — ação 🌿")
    }

    /// Finder copies a file as the file and its icon.
    func testAFileCopiedInFinderIsReadAsTheFileNotItsIcon() throws {
        let file = Self.fixtures.appendingPathComponent("aberta.png")
        try putOnClipboard([(.fileURL, Data(file.absoluteString.utf8)), (.tiff, Self.converted("sem-mensagem.png"))])
        let app = openExtract()
        app.typeKey("v", modifierFlags: .command)
        XCTAssertEqual(app.extractedMessage(), Self.openMessage)
    }

    func testAnImageThatIsNeitherPNGNorJPEGIsExplainedAsSuch() throws {
        try putOnClipboard([(.tiff, Self.converted("aberta.png"))])
        let app = openExtract()
        app.typeKey("v", modifierFlags: .command)
        assertExplained(Self.notPNGOrJPEG, in: app)
    }

    /// The message's text can be selected, and ⌘V still takes the next image.
    func testPastingWhileTheMessageIsSelectedReplacesIt() throws {
        try putOnClipboard([(.png, Self.data("aberta.png"))])
        let app = openExtract()
        app.typeKey("v", modifierFlags: .command)
        XCTAssertEqual(app.extractedMessage(), Self.openMessage)
        app.textViews["mensagem-extraida"].click()
        app.typeKey("a", modifierFlags: .command)

        try putOnClipboard([(.png, Self.data("sem-mensagem.png"))])
        app.typeKey("v", modifierFlags: .command)
        assertExplained(Self.noMessage, in: app)
        XCTAssertFalse(app.textViews["mensagem-extraida"].exists, "the earlier message is gone")
    }

    /// Contactos takes no image: ⌘V brings it to Extrair, which extracts it.
    func testAnImagePastedInContactosGoesToExtrair() throws {
        try putOnClipboard([(.png, Self.data("aberta.png"))])
        let app = XCUIApplication.hide()
        XCTAssertTrue(app.sections.waitForExistence(timeout: 10))
        app.typeKey("3", modifierFlags: .command)
        XCTAssertTrue(app.sections.radioButtons["Contactos"].isChosen)

        app.typeKey("v", modifierFlags: .command)
        XCTAssertEqual(app.extractedMessage(), Self.openMessage)
        XCTAssertTrue(app.sections.radioButtons["Extrair"].isChosen)
    }

    // MARK: «Abrir com» and the Dock

    func testAnImageOpenedWithHIDEWhileItIsOpenGoesToExtrair() async throws {
        let app = XCUIApplication.hide()
        XCTAssertTrue(app.sections.waitForExistence(timeout: 10))
        XCTAssertTrue(app.sections.radioButtons["Ocultar"].isChosen)

        try await Self.openWithHIDE(Self.fixtures.appendingPathComponent("aberta.png"), running: app)
        XCTAssertEqual(app.extractedMessage(), Self.openMessage)
        XCTAssertTrue(app.sections.radioButtons["Extrair"].isChosen)
    }

    func testAnImageOpenedWithHIDEWhileItIsClosedOpensInExtrair() throws {
        guard #available(macOS 13.3, *) else {
            throw XCTSkip("XCTest opens an app with a file from macOS 13.3 on")
        }
        let app = XCUIApplication.hide()
        app.terminate()
        XCTAssertTrue(app.wait(for: .notRunning, timeout: 10), "HIDE is closed")
        app.open(Self.fixtures.appendingPathComponent("aberta-recomprimida.jpg"))
        XCTAssertTrue(app.wait(for: .runningForeground, timeout: 20), "HIDE opened")
        XCTAssertTrue(app.sections.waitForExistence(timeout: 10))
        XCTAssertEqual(app.extractedMessage(), "Sobrevive ao JPEG — ação 🌿")
        XCTAssertTrue(app.sections.radioButtons["Extrair"].isChosen)
        app.terminate()
    }

    /// An image that arrives in Extrair leaves the message being written in Ocultar as it was.
    func testOcultarKeepsWhatItHadWhenAnImageArrivesInExtrair() async throws {
        let app = XCUIApplication.hide()
        XCTAssertTrue(app.sections.waitForExistence(timeout: 10))
        app.choose(file: Self.fixtures.appendingPathComponent("aberta-capacidade-cheia.png"))
        let chooseACover = app.staticTexts.matching(NSPredicate(format: "value == %@", "Escolha a imagem que vai levar a mensagem."))
        XCTAssertTrue(chooseACover.firstMatch.waitForNonExistence(timeout: 30), "the cover opened")
        let editor = app.textViews["Mensagem"]
        XCTAssertTrue(editor.waitForExistence(timeout: 10))
        editor.click()
        editor.typeText("Ainda por ocultar")

        try await Self.openWithHIDE(Self.fixtures.appendingPathComponent("aberta.png"), running: app)
        XCTAssertEqual(app.extractedMessage(), Self.openMessage)
        try putOnClipboard([(.png, Self.data("sem-mensagem.png"))])
        app.typeKey("v", modifierFlags: .command)
        assertExplained(Self.noMessage, in: app)

        app.typeKey("1", modifierFlags: .command)
        XCTAssertEqual(editor.value as? String, "Ainda por ocultar", "the message being written")
        XCTAssertFalse(chooseACover.firstMatch.exists, "the cover is still there")
    }

    // MARK: Arrastar

    func testAnImageDraggedFromFinderGivesItsMessage() throws {
        let app = openExtract()
        let file = folder.appendingPathComponent("aberta.png")
        try FileManager.default.copyItem(at: Self.fixtures.appendingPathComponent("aberta.png"), to: file)
        drag(file, fromFinderInto: app)
        XCTAssertEqual(app.extractedMessage(), Self.openMessage)
    }

    func testAnImageThatIsNeitherPNGNorJPEGDraggedFromFinderIsExplained() throws {
        let app = openExtract()
        let file = folder.appendingPathComponent("aberta.tiff")
        try Self.converted("aberta.png").write(to: file)
        drag(file, fromFinderInto: app)
        assertExplained(Self.notPNGOrJPEG, in: app)
    }

    // MARK: Support

    /// HIDE on Extrair.
    private func openExtract() -> XCUIApplication {
        let app = XCUIApplication.hide()
        XCTAssertTrue(app.sections.waitForExistence(timeout: 10))
        app.typeKey("2", modifierFlags: .command)
        XCTAssertTrue(app.sections.radioButtons["Extrair"].isChosen)
        return app
    }

    private func assertExplained(_ text: String, in app: XCUIApplication, file: StaticString = #filePath, line: UInt = #line) {
        let shown = app.staticTexts.matching(NSPredicate(format: "value == %@", text)).firstMatch
        guard !shown.waitForExistence(timeout: 10) else { return }
        let onScreen = app.staticTexts.allElementsBoundByIndex.compactMap { $0.value as? String }
        XCTFail("the window never explained «\(text)»; it shows \(onScreen)", file: file, line: line)
    }

    private static func data(_ fixture: String) throws -> Data {
        try Data(contentsOf: fixtures.appendingPathComponent(fixture))
    }

    /// The image as another app converts it when it copies it: a TIFF.
    private static func converted(_ fixture: String) throws -> Data {
        let image = try XCTUnwrap(NSImage(contentsOf: fixtures.appendingPathComponent(fixture)))
        return try XCTUnwrap(image.tiffRepresentation)
    }

    /// The HIDE.app built with these tests, beside the test runner, so the open event goes to
    /// this build and no other HIDE on the Mac.
    private static var builtApp: URL {
        // …/Products/<configuration>/HIDEUITests-Runner.app/Contents/PlugIns/HIDEUITests.xctest
        var products = Bundle(for: ReceiveUITests.self).bundleURL
        for _ in 0..<4 {
            products.deleteLastPathComponent()
        }
        return products.appendingPathComponent("HIDE.app")
    }

    /// What «Abrir com → HIDE» and dropping on the Dock icon do: open the file with HIDE, here
    /// the instance `running`. Only with it open: a HIDE the system started for the file would
    /// not have the UI tests' contacts and identity, and would read the person's.
    private static func openWithHIDE(_ file: URL, running app: XCUIApplication) async throws {
        guard app.state != .notRunning else {
            return XCTFail("HIDE is closed: opening the file would start it with the person's own data")
        }
        let configuration = NSWorkspace.OpenConfiguration()
        configuration.activates = true
        _ = try await NSWorkspace.shared.open(
            [file], withApplicationAt: builtApp, configuration: configuration)
    }
}
