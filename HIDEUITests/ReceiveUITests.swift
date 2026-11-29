import AppKit
import XCTest

/// An image that reaches Extrair from outside the window: pasted with ⌘V, opened with «Abrir com»,
/// dropped on the Dock icon and dragged from Finder. «Abrir com» and the Dock reach the app as the
/// same event, the one NSWorkspace sends here when it opens a file with the built HIDE.app. That
/// way Launch Services only hands HIDE the PNG and JPEG it declares; an image of another type is
/// explained when it is dragged or pasted.
///
/// The clipboard is put back as it was after each test.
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
        try copy([(.tiff, Self.converted("aberta.png")), (.png, png)])
        let app = openExtract()
        app.typeKey("v", modifierFlags: .command)
        XCTAssertEqual(app.extractedMessage(), Self.openMessage)
    }

    func testAJPEGOnTheClipboardGivesItsMessage() throws {
        try copy([(.tiff, Self.converted("aberta-recomprimida.jpg")), (NSPasteboard.PasteboardType("public.jpeg"), Self.data("aberta-recomprimida.jpg"))])
        let app = openExtract()
        app.menuBars.menuBarItems["Editar"].click()
        app.menuBars.menuItems["Colar"].click()
        XCTAssertEqual(app.extractedMessage(), "Sobrevive ao JPEG — ação 🌿")
    }

    /// Finder copies a file as the file and its icon.
    func testAFileCopiedInFinderIsReadAsTheFileNotItsIcon() throws {
        let file = Self.fixtures.appendingPathComponent("aberta.png")
        try copy([(.fileURL, Data(file.absoluteString.utf8)), (.tiff, Self.converted("sem-mensagem.png"))])
        let app = openExtract()
        app.typeKey("v", modifierFlags: .command)
        XCTAssertEqual(app.extractedMessage(), Self.openMessage)
    }

    func testAnImageThatIsNeitherPNGNorJPEGIsExplainedAsSuch() throws {
        try copy([(.tiff, Self.converted("aberta.png"))])
        let app = openExtract()
        app.typeKey("v", modifierFlags: .command)
        assertExplained(Self.notPNGOrJPEG, in: app)
    }

    /// The message's text can be selected, and ⌘V still takes the next image.
    func testPastingWhileTheMessageIsSelectedReplacesIt() throws {
        try copy([(.png, Self.data("aberta.png"))])
        let app = openExtract()
        app.typeKey("v", modifierFlags: .command)
        XCTAssertEqual(app.extractedMessage(), Self.openMessage)
        app.textViews["mensagem-extraida"].click()
        app.typeKey("a", modifierFlags: .command)

        try copy([(.png, Self.data("sem-mensagem.png"))])
        app.typeKey("v", modifierFlags: .command)
        assertExplained(Self.noMessage, in: app)
        XCTAssertFalse(app.textViews["mensagem-extraida"].exists, "the earlier message is gone")
    }

    // MARK: «Abrir com» and the Dock

    func testAnImageOpenedWithHIDEWhileItIsOpenGoesToExtrair() async throws {
        let app = XCUIApplication.hide()
        XCTAssertTrue(app.sections.waitForExistence(timeout: 10))
        XCTAssertTrue(app.sections.radioButtons["Ocultar"].isChosen)

        try await Self.openWithHIDE(Self.fixtures.appendingPathComponent("aberta.png"))
        XCTAssertEqual(app.extractedMessage(), Self.openMessage)
        XCTAssertTrue(app.sections.radioButtons["Extrair"].isChosen)
    }

    func testAnImageOpenedWithHIDEWhileItIsClosedOpensInExtrair() async throws {
        let app = XCUIApplication()
        app.terminate()
        XCTAssertTrue(app.wait(for: .notRunning, timeout: 10), "HIDE is closed")
        try await Self.openWithHIDE(Self.fixtures.appendingPathComponent("aberta-recomprimida.jpg"))
        XCTAssertTrue(app.wait(for: .runningForeground, timeout: 20), "HIDE opened")
        XCTAssertTrue(app.sections.waitForExistence(timeout: 10))
        XCTAssertEqual(app.extractedMessage(), "Sobrevive ao JPEG — ação 🌿")
        // By position: launched by the system, HIDE speaks the Mac's language.
        XCTAssertTrue(app.sections.radioButtons.element(boundBy: 1).isChosen, "Extrair is shown")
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

        try await Self.openWithHIDE(Self.fixtures.appendingPathComponent("aberta.png"))
        XCTAssertEqual(app.extractedMessage(), Self.openMessage)
        try copy([(.png, Self.data("sem-mensagem.png"))])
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

    /// Drags `file` from a Finder window of its folder onto HIDE's window. The folder holds only
    /// this test's files, so Finder answers quickly.
    private func drag(_ file: URL, fromFinderInto app: XCUIApplication) {
        let drop = app.windows.firstMatch
        XCTAssertTrue(drop.waitForExistence(timeout: 10))
        NSWorkspace.shared.open(file.deletingLastPathComponent())
        let finder = XCUIApplication(bundleIdentifier: "com.apple.finder")
        let window = finder.windows[file.deletingLastPathComponent().lastPathComponent]
        XCTAssertTrue(window.waitForExistence(timeout: 10), "Finder shows the folder")
        addTeardownBlock { @MainActor in
            if window.exists { window.typeKey("w", modifierFlags: .command) }
        }
        // The file's name: a text field in list and column view, a text in icon view.
        let names = [file.lastPathComponent, file.deletingPathExtension().lastPathComponent]
        let named = NSPredicate(format: "value IN %@ OR title IN %@", names, names)
        let inList = window.textFields.matching(named).firstMatch
        let icon = inList.waitForExistence(timeout: 10) ? inList : window.staticTexts.matching(named).firstMatch
        XCTAssertTrue(icon.waitForExistence(timeout: 10), "Finder shows \(file.lastPathComponent)")

        // Dropped where Finder's window does not cover HIDE's.
        let target = Self.uncovered(drop.frame, by: window.frame)
        let to = drop.coordinate(withNormalizedOffset: .zero)
            .withOffset(CGVector(dx: target.x - drop.frame.minX, dy: target.y - drop.frame.minY))
        icon.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
            .press(forDuration: 1, thenDragTo: to)
    }

    /// Puts on the clipboard one item with the data of each type, as the app it came from would.
    private func copy(_ contents: [(NSPasteboard.PasteboardType, Data)]) throws {
        keepClipboard()
        let item = NSPasteboardItem()
        for (type, data) in contents {
            item.setData(data, forType: type)
        }
        let pasteboard = NSPasteboard.general
        pasteboard.clearContents()
        XCTAssertTrue(pasteboard.writeObjects([item]))
    }

    private var clipboardKept = false

    /// Puts the person's clipboard back after the test.
    private func keepClipboard() {
        guard !clipboardKept else { return }
        clipboardKept = true
        let kept: [[String: Data]] = (NSPasteboard.general.pasteboardItems ?? []).map { item in
            var data: [String: Data] = [:]
            for type in item.types {
                data[type.rawValue] = item.data(forType: type)
            }
            return data
        }
        addTeardownBlock { @MainActor in
            let pasteboard = NSPasteboard.general
            pasteboard.clearContents()
            pasteboard.writeObjects(kept.map { contents in
                let item = NSPasteboardItem()
                for (type, data) in contents {
                    item.setData(data, forType: NSPasteboard.PasteboardType(type))
                }
                return item
            })
        }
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

    /// What «Abrir com → HIDE» and dropping on the Dock icon do: open the file with HIDE. HIDE
    /// opens in Portuguese if it was closed.
    private static func openWithHIDE(_ file: URL) async throws {
        let configuration = NSWorkspace.OpenConfiguration()
        configuration.arguments = ["-AppleLanguages", "(pt-PT)", "-AppleLocale", "pt_PT"]
        configuration.activates = true
        _ = try await NSWorkspace.shared.open(
            [file], withApplicationAt: builtApp, configuration: configuration)
    }

    /// A point of `frame` that `cover` does not hide, in screen coordinates as XCUITest gives them.
    private static func uncovered(_ frame: CGRect, by cover: CGRect) -> CGPoint {
        let inset = frame.insetBy(dx: 40, dy: 80)
        let candidates = [
            CGPoint(x: inset.midX, y: inset.midY),
            CGPoint(x: inset.minX, y: inset.midY), CGPoint(x: inset.maxX, y: inset.midY),
            CGPoint(x: inset.minX, y: inset.maxY), CGPoint(x: inset.maxX, y: inset.maxY),
            CGPoint(x: inset.midX, y: inset.maxY), CGPoint(x: inset.minX, y: inset.minY),
            CGPoint(x: inset.maxX, y: inset.minY),
        ]
        return candidates.first { !cover.contains($0) } ?? CGPoint(x: inset.midX, y: inset.midY)
    }
}
