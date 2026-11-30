import AppKit
import CoreGraphics
import ImageIO
import UniformTypeIdentifiers
import XCTest

extension XCUIApplication {
    /// The contacts file of the UI tests that do not keep contacts: never written, so they never
    /// read the person's `contactos.json`.
    nonisolated static let noContacts = "ui-test-sem-contactos"
    /// The Keychain item of the UI tests that do not keep an identity: never created, so they
    /// never read the person's identity, and an addressed message is not for them.
    nonisolated static let noIdentity = "ui-test-sem-identidade"

    /// HIDE launched as on a Mac in `language`, the app's own ("pt-PT", "en", "es") or another,
    /// with `environment` added to its environment. The language is pinned for this launch only,
    /// whatever the Mac's own is. Its contacts are those of `noContacts` and its identity that of
    /// `noIdentity` unless `environment` names others.
    @MainActor
    static func hide(in language: String = "pt-PT", environment: [String: String] = [:]) -> XCUIApplication {
        let app = XCUIApplication()
        let locales = ["pt-PT": "pt_PT", "en": "en_GB", "es": "es_ES", "es-MX": "es_MX", "fr": "fr_FR"]
        let locale = locales[language] ?? language
        app.launchArguments += ["-AppleLanguages", "(\(language))", "-AppleLocale", locale]
        app.launchEnvironment["HIDE_UI_TEST_CONTACTS"] = noContacts
        app.launchEnvironment["HIDE_UI_TEST_IDENTITY"] = noIdentity
        app.launchEnvironment.merge(environment) { _, new in new }
        app.launch()
        return app
    }

    /// HIDE launched with a Keychain item of the test's own for the identity, `ui-test-…`, so the
    /// person's identity is never created nor removed (a Debug build only); with `forget`, the app
    /// removes that item as it starts. With `contacts`, the same for the contacts: a file of the
    /// test's own, `<contacts>.json` beside `contactos.json`.
    @MainActor
    static func hide(identity account: String, contacts: String? = nil, forget: Bool = false) -> XCUIApplication {
        var environment = ["HIDE_UI_TEST_IDENTITY": account]
        if forget { environment["HIDE_UI_TEST_FORGET_IDENTITY"] = "1" }
        if let contacts {
            environment["HIDE_UI_TEST_CONTACTS"] = contacts
            if forget { environment["HIDE_UI_TEST_FORGET_CONTACTS"] = "1" }
        }
        return hide(environment: environment)
    }

    /// Delivers `link` to this running instance as a universal link arrives: the test runner is
    /// sandboxed, and the system opens no https link with an app for it, nor can a test have a
    /// click on one reach this build. A Debug build launched with `HIDE_UI_TEST_UNIVERSAL_LINKS=1`
    /// takes it from a distributed notification named for its UI test identity, which no other
    /// instance listens to, and hands it to its delegate as a browsing activity. Nothing is
    /// launched.
    @MainActor
    func receiveUniversalLink(_ link: String) throws {
        XCTAssertEqual(launchEnvironment["HIDE_UI_TEST_UNIVERSAL_LINKS"], "1", "this instance takes no links")
        XCTAssertNotEqual(state, .notRunning, "HIDE is closed")
        let identity = try XCTUnwrap(launchEnvironment["HIDE_UI_TEST_IDENTITY"])
        DistributedNotificationCenter.default().postNotificationName(
            Notification.Name("uk.hideapp.hide.universal-link.\(identity)"), object: link, userInfo: nil,
            deliverImmediately: true)
    }

    /// The segmented control of the toolbar that chooses the section.
    @MainActor
    var sections: XCUIElement {
        radioGroups["seccoes"]
    }

    /// Chooses `file` with Ficheiro → Abrir… (⌘O), or the button given: in the open panel, ⌘⇧G
    /// takes the path.
    @MainActor
    func choose(file: URL, with button: XCUIElement? = nil) {
        if let button {
            button.click()
        } else {
            typeKey("o", modifierFlags: .command)
        }
        let panel = sheets.firstMatch.exists ? sheets.firstMatch : dialogs.firstMatch
        XCTAssertTrue(panel.waitForExistence(timeout: 10), "the open panel appears")
        typeKey("g", modifierFlags: [.command, .shift])
        let path = panel.comboBoxes.firstMatch.exists ? panel.comboBoxes.firstMatch : panel.textFields.firstMatch
        XCTAssertTrue(path.waitForExistence(timeout: 10), "the panel asks for a path")
        path.typeText(file.path + "\r")
        typeKey(.return, modifierFlags: [])
        XCTAssertTrue(panel.waitForNonExistence(timeout: 10), "the open panel closes")
    }

    /// The text of the message Extrair shows, once it is there.
    @MainActor
    func extractedMessage(timeout: TimeInterval = 10) -> String? {
        let message = textViews["mensagem-extraida"]
        guard message.waitForExistence(timeout: timeout) else { return nil }
        return message.value as? String
    }
}

extension XCUIElement {
    /// A segment of the sections control is chosen when its value is 1.
    @MainActor
    var isChosen: Bool {
        (value as? Int) == 1 || (value as? NSNumber)?.intValue == 1 || isSelected
    }
}

extension XCTestCase {
    /// Something like a photo, as a PNG in `folder`: smooth colour with soft shapes.
    @MainActor
    func makePhoto(width: Int, height: Int, in folder: URL) throws -> URL {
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

    /// Saves with ⌘S into `folder`, keeping the name the panel proposes, which must be `name`
    /// (with or without «.png»), and gives the file written.
    @MainActor
    func saveWithCommandS(in app: XCUIApplication, to folder: URL, expecting name: String) -> URL {
        app.typeKey("s", modifierFlags: .command)
        let panel = app.sheets.firstMatch.exists ? app.sheets.firstMatch : app.dialogs.firstMatch
        XCTAssertTrue(panel.waitForExistence(timeout: 10), "the save panel appears")
        // The panel shows «imagem» when the system hides extensions; the file is «imagem.png».
        let proposed = (panel.textFields.firstMatch.value as? String) ?? ""
        XCTAssertTrue([name, "\(name).png"].contains(proposed),
                      "the name says nothing about what the image carries, in the language of the app: \(proposed)")
        // ⌘⇧G asks for a folder, in a field that has the keyboard as soon as it appears.
        app.typeKey("g", modifierFlags: [.command, .shift])
        // A text field in recent macOS, a combo box in older ones.
        let asked = panel.textFields["PathTextField"].waitForExistence(timeout: 10) || panel.comboBoxes.firstMatch.exists
        XCTAssertTrue(asked, "the panel asks for a folder")
        app.typeKey("a", modifierFlags: .command)
        app.typeText(folder.path + "\r")
        app.typeKey(.return, modifierFlags: [])
        XCTAssertTrue(panel.waitForNonExistence(timeout: 10), "the save panel closes")
        let file = folder.appendingPathComponent("\(name).png")
        let written = expectation(for: NSPredicate { _, _ in FileManager.default.fileExists(atPath: file.path) }, evaluatedWith: nil)
        wait(for: [written], timeout: 10)
        return file
    }

    /// Puts on the clipboard one item with the data of each type, as the app it came from would.
    /// The person's clipboard is put back after the test.
    @MainActor
    func putOnClipboard(_ contents: [(NSPasteboard.PasteboardType, Data)]) throws {
        keepClipboard()
        let item = NSPasteboardItem()
        for (type, data) in contents {
            item.setData(data, forType: type)
        }
        let pasteboard = NSPasteboard.general
        pasteboard.clearContents()
        XCTAssertTrue(pasteboard.writeObjects([item]))
    }

    /// Puts the clipboard back after the test as it is now. Teardown blocks run last in, first
    /// out, so the clipboard from before the test is the one that stays.
    @MainActor
    func keepClipboard() {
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

    /// A Finder window of `folder`, closed after the test. The folder holds only the test's
    /// files, so Finder answers quickly.
    @MainActor
    func finderWindow(of folder: URL) -> XCUIElement {
        NSWorkspace.shared.open(folder)
        let finder = XCUIApplication(bundleIdentifier: "com.apple.finder")
        let window = finder.windows[folder.lastPathComponent]
        XCTAssertTrue(window.waitForExistence(timeout: 10), "Finder shows the folder")
        addTeardownBlock { @MainActor in
            if window.exists { window.typeKey("w", modifierFlags: .command) }
        }
        return window
    }

    /// Drags `file` from a Finder window of its folder onto HIDE's window.
    @MainActor
    func drag(_ file: URL, fromFinderInto app: XCUIApplication) {
        let drop = app.windows.firstMatch
        XCTAssertTrue(drop.waitForExistence(timeout: 10))
        let window = finderWindow(of: file.deletingLastPathComponent())
        // The file's name: a text field in list and column view, a text in icon view.
        let names = [file.lastPathComponent, file.deletingPathExtension().lastPathComponent]
        let named = NSPredicate(format: "value IN %@ OR title IN %@", names, names)
        let inList = window.textFields.matching(named).firstMatch
        let icon = inList.waitForExistence(timeout: 10) ? inList : window.staticTexts.matching(named).firstMatch
        XCTAssertTrue(icon.waitForExistence(timeout: 10), "Finder shows \(file.lastPathComponent)")

        // Dropped where Finder's window does not cover HIDE's.
        icon.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
            .press(forDuration: 1, thenDragTo: point(of: drop, uncoveredBy: window.frame))
    }

    /// A point of `element`, away from its edges by `inset`, that `cover` does not hide.
    @MainActor
    func point(of element: XCUIElement, uncoveredBy cover: CGRect, inset: CGSize = CGSize(width: 40, height: 80)) -> XCUICoordinate {
        let frame = element.frame
        let target = Self.uncovered(frame, by: cover, inset: inset)
        return element.coordinate(withNormalizedOffset: .zero)
            .withOffset(CGVector(dx: target.x - frame.minX, dy: target.y - frame.minY))
    }

    /// A point of `frame` that `cover` does not hide, in screen coordinates as XCUITest gives them.
    static func uncovered(_ frame: CGRect, by cover: CGRect, inset: CGSize) -> CGPoint {
        let inner = frame.insetBy(dx: inset.width, dy: inset.height)
        let candidates = [
            CGPoint(x: inner.midX, y: inner.midY),
            CGPoint(x: inner.minX, y: inner.midY), CGPoint(x: inner.maxX, y: inner.midY),
            CGPoint(x: inner.minX, y: inner.maxY), CGPoint(x: inner.maxX, y: inner.maxY),
            CGPoint(x: inner.midX, y: inner.maxY), CGPoint(x: inner.minX, y: inner.minY),
            CGPoint(x: inner.maxX, y: inner.minY), CGPoint(x: inner.midX, y: inner.minY),
        ]
        return candidates.first { !cover.contains($0) } ?? CGPoint(x: inner.midX, y: inner.midY)
    }
}
