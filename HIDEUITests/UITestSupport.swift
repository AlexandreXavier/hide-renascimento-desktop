import AppKit
import XCTest

extension XCUIApplication {
    /// The contacts file of the UI tests that do not keep contacts: never written, so they never
    /// read the person's `contactos.json`.
    nonisolated static let noContacts = "ui-test-sem-contactos"
    /// The Keychain item of the UI tests that do not keep an identity: never created, so they
    /// never read the person's identity, and an addressed message is not for them.
    nonisolated static let noIdentity = "ui-test-sem-identidade"

    /// HIDE launched in a language of the app: "pt-PT", "en" or "es", with `environment` added
    /// to its environment. Its contacts are those of `noContacts` and its identity that of
    /// `noIdentity` unless `environment` names others.
    @MainActor
    static func hide(in language: String = "pt-PT", environment: [String: String] = [:]) -> XCUIApplication {
        let app = XCUIApplication()
        let locale = ["pt-PT": "pt_PT", "en": "en_GB", "es": "es_ES"][language] ?? language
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
