import AppKit
import CoreGraphics
import ImageIO
import UniformTypeIdentifiers
import XCTest

/// Ocultar from the outside: a photo chosen in a file with ⌘O, a message typed in, and the result,
/// which only appears once the image written was checked. Then «Guardar…» (⌘S), and what closing
/// the result does before and after the image has left the app (HideUITests and StartOverUITests
/// of HIDE para iPhone e iPad).
@MainActor
final class HideUITests: XCTestCase {
    static let message = "Olá do Mac — ação, coração"

    /// Where this test's files go: the cover it makes and the image it saves.
    private var folder: URL!

    override func setUpWithError() throws {
        continueAfterFailure = false
        folder = FileManager.default.temporaryDirectory.appendingPathComponent("hide-ui-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    }

    override func tearDownWithError() throws {
        try? FileManager.default.removeItem(at: folder)
    }

    func testAMessageIsHiddenInAnImageChosenFromAFile() throws {
        let app = XCUIApplication.hide()
        XCTAssertTrue(app.sections.waitForExistence(timeout: 10))
        app.typeKey("1", modifierFlags: .command)

        // A photo larger than 1280 px is reduced, and the section says from what size.
        app.choose(file: try photo(width: 2000, height: 1500))
        XCTAssertTrue(text(in: app, "1280 × 960 px").waitForExistence(timeout: 30), "the cover never opened")
        XCTAssertTrue(text(in: app, "Reduzida de 2000 × 1500 px").exists)

        let hide = app.buttons["Ocultar mensagem"]
        XCTAssertFalse(hide.isEnabled, "an empty message must not be hidden")
        XCTAssertTrue(text(in: app, "Escreva a mensagem a ocultar. Cabem 2378 bytes nesta imagem.").exists)

        write(Self.message, in: app)
        let bytes = Self.message.utf8.count
        XCTAssertTrue(text(in: app, "\(bytes) de 2378 bytes").waitForExistence(timeout: 5),
                      "the space used does not count \(bytes) bytes of UTF-8")
        XCTAssertTrue(hide.isEnabled)

        hide.click()
        XCTAssertTrue(app.buttons["Guardar…"].waitForExistence(timeout: 60), "the result never appeared")
        XCTAssertTrue(text(in: app, "Mensagem oculta").exists)
        XCTAssertTrue(app.staticTexts.matching(NSPredicate(format: "value BEGINSWITH %@", "1280 × 960 px. Envie-a como fotografia")).firstMatch.exists)
        XCTAssertTrue(app.images["Imagem com a mensagem oculta"].exists)
        XCTAssertFalse(app.buttons["Nova mensagem"].exists, "nothing has left the app yet")
    }

    func testNovaMensagemAfterSavingStartsFromNothing() throws {
        let app = try hideAMessage()

        let saved = save(in: app)
        XCTAssertEqual(saved.lastPathComponent, "imagem.png")
        let png = try Data(contentsOf: saved)
        XCTAssertEqual(Array(png.prefix(8)), [137, 80, 78, 71, 13, 10, 26, 10], "a PNG")

        let again = app.buttons["Nova mensagem"]
        XCTAssertTrue(again.waitForExistence(timeout: 10), "«Nova mensagem» did not appear after saving")
        again.click()
        assertOcultarIsEmpty(app)
    }

    func testClosingBeforeTheImageLeavesKeepsTheMessageAndAfterwardsStartsOver() throws {
        let app = try hideAMessage()

        // Closed without saving: still the work in progress.
        closeResult(in: app)
        let editor = app.textViews["Mensagem"]
        XCTAssertTrue(editor.waitForExistence(timeout: 10))
        XCTAssertEqual(editor.value as? String, Self.message)
        XCTAssertTrue(text(in: app, "1280 × 960 px").exists, "the cover was dropped")

        // Hidden again and saved: now closing is a new message.
        app.buttons["Ocultar mensagem"].click()
        XCTAssertTrue(app.buttons["Guardar…"].waitForExistence(timeout: 60), "the result never appeared")
        _ = save(in: app)
        XCTAssertTrue(app.buttons["Nova mensagem"].waitForExistence(timeout: 10))
        closeResult(in: app)
        assertOcultarIsEmpty(app)
    }

    // MARK: - The cover dragged or pasted

    /// ⌘V while the message is written: an image alone on the clipboard is the cover, and the
    /// message stays as it was (the rule is in crates/hide-app/tests/received.rs).
    func testAnImagePastedWhileTheMessageIsWrittenIsTheCover() throws {
        let app = XCUIApplication.hide()
        XCTAssertTrue(app.sections.waitForExistence(timeout: 10))
        app.typeKey("1", modifierFlags: .command)
        write(Self.message, in: app)

        try putOnClipboard([(.png, Data(contentsOf: try photo(width: 2000, height: 1500)))])
        app.typeKey("v", modifierFlags: .command)
        XCTAssertTrue(text(in: app, "1280 × 960 px").waitForExistence(timeout: 30), "the pasted image is not the cover")
        XCTAssertEqual(app.textViews["Mensagem"].value as? String, Self.message, "the message is as it was")
    }

    /// Words on the clipboard go into the message being written, even beside an image.
    func testWordsPastedWhileTheMessageIsWrittenGoIntoIt() throws {
        let app = XCUIApplication.hide()
        XCTAssertTrue(app.sections.waitForExistence(timeout: 10))
        app.typeKey("1", modifierFlags: .command)
        write("Olá ", in: app)

        let image = try Data(contentsOf: try photo(width: 400, height: 300))
        try putOnClipboard([(.string, Data("do Mac".utf8)), (.png, image)])
        app.typeKey("v", modifierFlags: .command)
        XCTAssertEqual(app.textViews["Mensagem"].value as? String, "Olá do Mac")
        XCTAssertTrue(text(in: app, "Escolha a imagem que vai levar a mensagem.").exists, "the words became the cover")
    }

    func testAnImageDraggedFromFinderIsTheCover() throws {
        let app = XCUIApplication.hide()
        XCTAssertTrue(app.sections.waitForExistence(timeout: 10))
        app.typeKey("1", modifierFlags: .command)
        drag(try photo(width: 2000, height: 1500), fromFinderInto: app)
        XCTAssertTrue(text(in: app, "1280 × 960 px").waitForExistence(timeout: 30), "the dragged image is not the cover")
        XCTAssertTrue(text(in: app, "Reduzida de 2000 × 1500 px").exists)
    }

    // MARK: - The result dragged out, copied and shared

    /// Dragged to Finder, the result is the PNG itself, and it has left the app: then «Nova
    /// mensagem» starts from nothing.
    func testTheResultDraggedToFinderIsThePNGAndThenStartsOver() throws {
        let app = try hideAMessage()
        XCTAssertFalse(app.buttons["Nova mensagem"].exists)

        let destination = folder.appendingPathComponent("Destino")
        try FileManager.default.createDirectory(at: destination, withIntermediateDirectories: true)
        let finder = finderWindow(of: destination)
        let result = app.images["Imagem com a mensagem oculta"]
        XCTAssertTrue(result.exists)
        // From a part of the image Finder does not cover, to a part of Finder's window that HIDE's
        // does not cover: XCUITest brings HIDE forward to press on it.
        let hide = app.windows.firstMatch.frame
        point(of: result, uncoveredBy: finder.frame, inset: CGSize(width: 20, height: 20))
            .press(forDuration: 1, thenDragTo: point(of: finder, uncoveredBy: hide))

        let file = destination.appendingPathComponent("imagem.png")
        let written = expectation(for: NSPredicate { _, _ in FileManager.default.fileExists(atPath: file.path) }, evaluatedWith: nil)
        wait(for: [written], timeout: 10)
        let again = app.buttons["Nova mensagem"]
        XCTAssertTrue(again.waitForExistence(timeout: 10), "dragging the image out did not count as it leaving")

        // The same PNG as «Copiar» gives.
        keepClipboard()
        app.buttons["Copiar"].click()
        let copied = try XCTUnwrap(NSPasteboard.general.data(forType: .png), "«Copiar» put no PNG")
        XCTAssertEqual(try Data(contentsOf: file), copied, "Finder got another image")

        again.click()
        assertOcultarIsEmpty(app)
    }

    func testCopiarPutsThePNGOnTheClipboardAndClosingThenStartsOver() throws {
        let app = try hideAMessage()
        keepClipboard()
        NSPasteboard.general.clearContents()

        app.buttons["Copiar"].click()
        let png = try XCTUnwrap(NSPasteboard.general.data(forType: .png), "«Copiar» put no PNG")
        XCTAssertEqual(Array(png.prefix(8)), [137, 80, 78, 71, 13, 10, 26, 10], "a PNG")
        XCTAssertNil(NSPasteboard.general.string(forType: .string), "no text of the app beside it")
        XCTAssertTrue(app.buttons["Nova mensagem"].waitForExistence(timeout: 10), "copying did not count as it leaving")

        closeResult(in: app)
        assertOcultarIsEmpty(app)
    }

    /// Editar → Copiar (⌘C) on the result does what «Copiar» does, and counts as it leaving.
    func testCommandCCopiesTheResultAsThePNG() throws {
        let app = try hideAMessage()
        keepClipboard()
        NSPasteboard.general.clearContents()

        app.typeKey("c", modifierFlags: .command)
        let png = try XCTUnwrap(NSPasteboard.general.data(forType: .png), "⌘C put no PNG")
        XCTAssertEqual(Array(png.prefix(8)), [137, 80, 78, 71, 13, 10, 26, 10], "a PNG")
        XCTAssertNil(NSPasteboard.general.string(forType: .string), "no text of the app beside it")
        XCTAssertTrue(app.buttons["Nova mensagem"].waitForExistence(timeout: 10), "⌘C did not count as it leaving")

        // The menu item, the same way.
        NSPasteboard.general.clearContents()
        app.menuBars.menuBarItems["Editar"].click()
        let copy = app.menuBars.menuItems["Copiar"]
        XCTAssertTrue(copy.isEnabled, "Editar → Copiar is there for the result")
        copy.click()
        XCTAssertEqual(NSPasteboard.general.data(forType: .png), png, "Editar → Copiar put another image")
    }

    /// Partilhar offers the services; dismissing them sends nothing, so the result has not left
    /// and «Fechar» keeps the message. A real delivery needs a person at AirDrop or Mail: what a
    /// service says when it shared is tested in crates/hide-app/tests/sharing.rs.
    func testPartilharDismissedHasNotSentTheImage() throws {
        let app = try hideAMessage()
        app.buttons["Partilhar"].click()
        // The services, in a popover under the button.
        let airdrop = app.popovers.buttons["AirDrop"]
        XCTAssertTrue(airdrop.waitForExistence(timeout: 10), "Partilhar offers no services")
        app.typeKey(.escape, modifierFlags: [])
        XCTAssertTrue(airdrop.waitForNonExistence(timeout: 10), "the services stay open")
        XCTAssertFalse(app.buttons["Nova mensagem"].exists, "nothing was sent")

        closeResult(in: app)
        let editor = app.textViews["Mensagem"]
        XCTAssertTrue(editor.waitForExistence(timeout: 10))
        XCTAssertEqual(editor.value as? String, Self.message)
    }

    // MARK: - Steps

    /// Ocultar with a cover from a file and the message, up to the result.
    private func hideAMessage() throws -> XCUIApplication {
        let app = XCUIApplication.hide()
        XCTAssertTrue(app.sections.waitForExistence(timeout: 10))
        app.typeKey("1", modifierFlags: .command)
        app.choose(file: try photo(width: 2000, height: 1500))
        XCTAssertTrue(text(in: app, "1280 × 960 px").waitForExistence(timeout: 30), "the cover never opened")
        write(Self.message, in: app)
        app.buttons["Ocultar mensagem"].click()
        XCTAssertTrue(app.buttons["Guardar…"].waitForExistence(timeout: 60), "the result never appeared")
        return app
    }

    private func write(_ message: String, in app: XCUIApplication) {
        let editor = app.textViews["Mensagem"]
        XCTAssertTrue(editor.waitForExistence(timeout: 10))
        editor.click()
        editor.typeText(message)
        XCTAssertEqual(editor.value as? String, message, "the editor holds what was typed")
    }

    /// Ficheiro → Guardar… (⌘S) into this test's folder, keeping the name the panel proposes.
    private func save(in app: XCUIApplication) -> URL {
        app.typeKey("s", modifierFlags: .command)
        let panel = app.sheets.firstMatch.exists ? app.sheets.firstMatch : app.dialogs.firstMatch
        XCTAssertTrue(panel.waitForExistence(timeout: 10), "the save panel appears")
        let name = panel.textFields.firstMatch
        // The panel shows «imagem» when the system hides extensions; the file is «imagem.png».
        let proposed = (name.value as? String) ?? ""
        XCTAssertTrue(["imagem", "imagem.png"].contains(proposed), "the name says nothing about what the image carries: \(proposed)")
        // ⌘⇧G asks for a folder, in a field that has the keyboard as soon as it appears.
        app.typeKey("g", modifierFlags: [.command, .shift])
        // A text field in recent macOS, a combo box in older ones.
        let asked = panel.textFields["PathTextField"].waitForExistence(timeout: 10) || panel.comboBoxes.firstMatch.exists
        XCTAssertTrue(asked, "the panel asks for a folder")
        app.typeKey("a", modifierFlags: .command)
        app.typeText(folder.path + "\r")
        app.typeKey(.return, modifierFlags: [])
        XCTAssertTrue(panel.waitForNonExistence(timeout: 10), "the save panel closes")
        let file = folder.appendingPathComponent("imagem.png")
        let written = expectation(for: NSPredicate { _, _ in FileManager.default.fileExists(atPath: file.path) }, evaluatedWith: nil)
        wait(for: [written], timeout: 10)
        return file
    }

    /// «Fechar» on the result (not the window's close button).
    private func closeResult(in app: XCUIApplication) {
        let close = app.buttons.matching(NSPredicate(format: "title == %@", "Fechar")).firstMatch
        XCTAssertTrue(close.exists, "the result has «Fechar»")
        close.click()
    }

    /// Ocultar as the app opens: no cover, no message, anyone as the recipient.
    private func assertOcultarIsEmpty(_ app: XCUIApplication, file: StaticString = #filePath, line: UInt = #line) {
        XCTAssertTrue(text(in: app, "Escolha a imagem que vai levar a mensagem.").waitForExistence(timeout: 10), "the cover is still there", file: file, line: line)
        let editor = app.textViews["Mensagem"]
        XCTAssertTrue(editor.exists, file: file, line: line)
        XCTAssertEqual((editor.value as? String) ?? "", "", "the message is still there", file: file, line: line)
        XCTAssertFalse(app.images["Imagem de cobertura"].exists, "the cover is still shown", file: file, line: line)
        let recipient = app.popUpButtons["Para"]
        XCTAssertEqual(recipient.value as? String, "Qualquer pessoa", "the recipient", file: file, line: line)
    }

    private func text(in app: XCUIApplication, _ value: String) -> XCUIElement {
        app.staticTexts.matching(NSPredicate(format: "value == %@", value)).firstMatch
    }

    /// Something like a photo, as a PNG in this test's folder: smooth colour with soft shapes.
    private func photo(width: Int, height: Int) throws -> URL {
        let context = try XCTUnwrap(CGContext(
            data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: 0,
            space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue
        ))
        let colours = [CGColor(red: 0.45, green: 0.62, blue: 0.80, alpha: 1), CGColor(red: 0.85, green: 0.70, blue: 0.45, alpha: 1), CGColor(red: 0.30, green: 0.45, blue: 0.35, alpha: 1)]
        let gradient = try XCTUnwrap(CGGradient(colorsSpace: nil, colors: colours as CFArray, locations: [0, 0.55, 1]))
        context.drawLinearGradient(gradient, start: .zero, end: CGPoint(x: width, y: height), options: [])
        for index in 0..<9 {
            let side = Double(min(width, height)) * (0.18 + 0.05 * Double(index % 4))
            let x = Double(width) * Double((index * 37) % 100) / 100, y = Double(height) * Double((index * 61) % 100) / 100
            context.setFillColor(CGColor(red: 0.2 + 0.08 * Double(index), green: 0.75 - 0.06 * Double(index), blue: 0.5, alpha: 0.35))
            context.fillEllipse(in: CGRect(x: x - side / 2, y: y - side / 2, width: side, height: side))
        }
        let file = folder.appendingPathComponent("fotografia-\(width)x\(height).png")
        let destination = try XCTUnwrap(CGImageDestinationCreateWithURL(file as CFURL, UTType.png.identifier as CFString, 1, nil))
        CGImageDestinationAddImage(destination, try XCTUnwrap(context.makeImage()), nil)
        XCTAssertTrue(CGImageDestinationFinalize(destination))
        return file
    }
}
