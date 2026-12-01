import AppKit
import XCTest

/// The app in the language of the Mac: Portuguese, English or Spanish, with English for any other,
/// also in what the system provides (the menu items AppKit adds, the open panel, «About»), and
/// numbers written as that language writes them. Each launch pins its language with launch
/// arguments; nothing of the Mac's own settings is read or changed.
@MainActor
final class LanguageUITests: XCTestCase {
    private static let fixtures = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent()
        .appendingPathComponent("crates/hide-macos/tests/fixtures/web")

    /// This test's own folder, for the files it makes.
    private var folder: URL!

    override func setUpWithError() throws {
        continueAfterFailure = false
        folder = FileManager.default.temporaryDirectory.appendingPathComponent("hide-ui-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    }

    override func tearDownWithError() throws {
        try? FileManager.default.removeItem(at: folder)
    }

    func testAMacInAnotherLanguageShowsTheAppInEnglish() throws {
        try assertTheAppSpeaks(Words(
            language: "en",
            sections: ["Hide", "Reveal", "Contacts"],
            menus: [
                "HIDE": ["About HIDE", "Services", "Hide HIDE", "Hide Others", "Show All", "Quit HIDE"],
                "File": ["Open…", "Close", "Save…"],
                "Edit": ["Undo", "Redo", "Cut", "Copy", "Paste", "Select All"],
                "Window": ["Minimize", "Zoom", "Hide", "Reveal", "Contacts", "Bring All to Front"],
                "Help": ["HIDE Help"],
            ],
            systemMenuItems: ["Edit": ["Start Dictation…", "Emoji & Symbols"]],
            panel: ["Open", "Cancel"], version: "Version ",
            empty: "Choose a cover image to see the space available.",
            message: "Message", cover: "1,280 × 960 px", hide: "Hide message", save: "Save…",
            noMessage: "No message was found in this image.",
            addContact: "Add contact",
            invalidCode: "This code is not valid. Ask the person to share it again.",
            thirdParty: "This app includes third-party code, under these licences:"
        ), on: "fr")
    }

    func testAMacInSpanishShowsTheAppInSpanish() throws {
        try assertTheAppSpeaks(Words(
            language: "es",
            sections: ["Ocultar", "Extraer", "Contactos"],
            menus: [
                "HIDE": ["Acerca de HIDE", "Servicios", "Ocultar HIDE", "Ocultar otros", "Mostrar todo", "Salir de HIDE"],
                "Archivo": ["Abrir…", "Cerrar", "Guardar…"],
                "Edición": ["Deshacer", "Rehacer", "Cortar", "Copiar", "Pegar", "Seleccionar todo"],
                "Ventana": ["Minimizar", "Zoom", "Ocultar", "Extraer", "Contactos", "Traer todo al frente"],
                "Ayuda": ["Ayuda de HIDE"],
            ],
            systemMenuItems: ["Edición": ["Iniciar dictado…", "Emojis y símbolos"]],
            panel: ["Abrir", "Cancelar"], version: "Versión ",
            empty: "Elige una imagen de cobertura para ver el espacio disponible.",
            message: "Mensaje", cover: "1280 × 960 px", hide: "Ocultar mensaje", save: "Guardar…",
            noMessage: "No se ha encontrado ningún mensaje en esta imagen.",
            addContact: "Añadir contacto",
            invalidCode: "Este código no es válido. Pide a la persona que lo comparta de nuevo.",
            thirdParty: "Esta app incluye código de terceros, con estas licencias:"
        ), on: "es")
    }

    /// A reduced photo holds 2378 bytes, which English groups and Spanish and Portuguese do not:
    /// they only group numbers of five digits or more. Mexico's Spanish groups them, and a Mac in
    /// a language the app does not speak reads English numbers, not its own region's.
    func testTheSpaceAvailableIsWrittenAsTheLanguageWritesNumbers() throws {
        let english = ("Write the message to hide. This image holds 2,378 bytes.", "3 of 2,378 bytes", "Message")
        let languages = [
            ("en", english),
            ("es", ("Escribe el mensaje que vas a ocultar. En esta imagen caben 2378 bytes.", "3 de 2378 bytes", "Mensaje")),
            ("pt-PT", ("Escreva a mensagem a ocultar. Cabem 2378 bytes nesta imagem.", "3 de 2378 bytes", "Mensagem")),
            ("es-MX", ("Escribe el mensaje que vas a ocultar. En esta imagen caben 2,378 bytes.", "3 de 2,378 bytes", "Mensaje")),
            ("fr", english),
        ]
        let photo = try makePhoto(width: 2000, height: 1500, in: folder)
        for (language, (space, used, message)) in languages {
            let app = XCUIApplication.hide(in: language)
            XCTAssertTrue(app.sections.waitForExistence(timeout: 10))
            app.choose(file: photo)
            assertShows(space, in: app, "in \(language), the space available", timeout: 30)
            let editor = app.textViews[message]
            editor.click()
            editor.typeText("abc")
            assertShows(used, in: app, "in \(language), the space used")
            app.terminate()
        }
    }

    /// «Guardar…» proposes «imagem.png», «image.png» or «imagen.png». The same name is the one the
    /// result gets dragged out and shared (crates/hide-app/src/files.rs).
    func testTheSavedImageIsNamedInTheLanguageOfTheApp() throws {
        let photo = try makePhoto(width: 800, height: 600, in: folder)
        let languages = [
            ("en", "image", "Message", "Hide message", "Save…"),
            ("es", "imagen", "Mensaje", "Ocultar mensaje", "Guardar…"),
        ]
        for (language, name, message, hide, save) in languages {
            let app = XCUIApplication.hide(in: language)
            XCTAssertTrue(app.sections.waitForExistence(timeout: 10))
            app.choose(file: photo)
            let button = app.buttons[hide]
            let editor = app.textViews[message]
            editor.click()
            editor.typeText("abc")
            let ready = expectation(for: NSPredicate(format: "isEnabled == true"), evaluatedWith: button)
            wait(for: [ready], timeout: 30)
            button.click()
            XCTAssertTrue(app.buttons[save].waitForExistence(timeout: 60), "the result never appeared")
            let file = saveWithCommandS(in: app, to: folder, expecting: name)
            XCTAssertEqual(file.lastPathComponent, "\(name).png")
            app.terminate()
        }
    }

    // MARK: - Every text of the app in one language

    /// What a person reads of the app in one language.
    private struct Words {
        /// The language of the app they are in.
        let language: String
        let sections: [String]
        /// The title of each menu of the menu bar, and the items the app puts in it.
        let menus: [String: [String]]
        /// The items AppKit puts in each menu, titled by the system.
        let systemMenuItems: [String: [String]]
        /// The buttons of the open panel, which another process of the system draws.
        let panel: [String]
        /// How the «About» panel writes the version, which AppKit titles.
        let version: String
        let empty, message, cover, hide, save, noMessage, addContact, invalidCode, thirdParty: String
    }

    /// HIDE on a Mac in `language` reads as `words` say, and no section or menu shows a text of
    /// the catalog in another language.
    private func assertTheAppSpeaks(_ words: Words, on language: String) throws {
        let catalog = try Catalog(language: words.language)
        keepClipboard()
        let app = XCUIApplication.hide(in: language)
        XCTAssertTrue(app.sections.waitForExistence(timeout: 10))
        for name in words.sections {
            XCTAssertTrue(app.sections.radioButtons[name].exists, name)
        }

        // The menus: the app's own items and the system's.
        let bar = app.menuBars.firstMatch
        for (menu, items) in words.menus {
            let title = bar.menuBarItems[menu]
            XCTAssertTrue(title.exists, "the menu \(menu)")
            for item in items + (words.systemMenuItems[menu] ?? []) {
                XCTAssertTrue(title.menuItems[item].exists, "\(menu) → \(item)")
            }
        }
        try assertNoForeignText(in: bar, catalog, "the menu bar")

        // Ocultar: empty, with a cover and a message, and its result.
        assertShows(words.empty, in: app, "Ocultar, empty")
        XCTAssertTrue(app.buttons[words.hide].exists, words.hide)
        try assertNoForeignText(in: app.windows.firstMatch, catalog, "Ocultar, empty")

        app.typeKey("o", modifierFlags: .command)
        let panel = app.sheets.firstMatch.exists ? app.sheets.firstMatch : app.dialogs.firstMatch
        XCTAssertTrue(panel.waitForExistence(timeout: 10), "the open panel appears")
        for (identifier, title) in zip(["OKButton", "CancelButton"], words.panel) {
            XCTAssertEqual(panel.buttons[identifier].title, title, "the open panel's \(identifier)")
        }
        panel.buttons["CancelButton"].click()
        XCTAssertTrue(panel.waitForNonExistence(timeout: 10), "the open panel closes")

        app.choose(file: try makePhoto(width: 2000, height: 1500, in: folder))
        assertShows(words.cover, in: app, "the cover never opened", timeout: 30)
        let editor = app.textViews[words.message]
        editor.click()
        editor.typeText("xyz")
        try assertNoForeignText(in: app.windows.firstMatch, catalog, "Ocultar, with a message")
        app.buttons[words.hide].click()
        XCTAssertTrue(app.buttons[words.save].waitForExistence(timeout: 60), "the result never appeared")
        try assertNoForeignText(in: app.windows.firstMatch, catalog, "the result")

        // Extrair: empty, an image with nothing in it, and one with a message.
        app.typeKey("2", modifierFlags: .command)
        try assertNoForeignText(in: app.windows.firstMatch, catalog, "Extrair, empty")
        try putOnClipboard([(.png, Data(contentsOf: Self.fixtures.appendingPathComponent("sem-mensagem.png")))])
        app.typeKey("v", modifierFlags: .command)
        assertShows(words.noMessage, in: app, "Extrair, no message", timeout: 30)
        try assertNoForeignText(in: app.windows.firstMatch, catalog, "Extrair, no message")
        try putOnClipboard([(.png, Data(contentsOf: Self.fixtures.appendingPathComponent("aberta.png")))])
        app.typeKey("v", modifierFlags: .command)
        XCTAssertNotNil(app.extractedMessage(timeout: 30))
        try assertNoForeignText(in: app.windows.firstMatch, catalog, "Extrair, a message")

        // Contactos, with no identity: nothing is created and nothing saved.
        app.typeKey("3", modifierFlags: .command)
        try assertNoForeignText(in: app.windows.firstMatch, catalog, "Contactos")
        app.buttons[words.addContact].click()
        let code = app.textFields["codigo-do-contacto"]
        XCTAssertTrue(code.waitForExistence(timeout: 10))
        code.typeText("npub1nada\t")
        assertShows(words.invalidCode, in: app, "an invalid code")
        try assertNoForeignText(in: app.windows.firstMatch, catalog, "«Adicionar contacto»")

        // «About», which AppKit draws.
        app.menuBars.menuBarItems["HIDE"].click()
        app.menuBars.menuItems[words.menus["HIDE"]![0]].click()
        let version = app.staticTexts.matching(NSPredicate(format: "value BEGINSWITH %@", words.version)).firstMatch
        XCTAssertTrue(version.waitForExistence(timeout: 10), "«About» writes the version in the language of the app")
        let credits = app.textViews.matching(NSPredicate(format: "value BEGINSWITH %@", words.thirdParty)).firstMatch
        XCTAssertTrue(credits.exists, "«About» introduces the notices in the language of the app")
        app.terminate()
    }

    private func assertShows(_ value: String, in app: XCUIApplication, _ what: String, timeout: TimeInterval = 10,
                             file: StaticString = #filePath, line: UInt = #line) {
        let shown = app.staticTexts.matching(NSPredicate(format: "value == %@", value)).firstMatch
        guard !shown.waitForExistence(timeout: timeout) else { return }
        let onScreen = app.windows.firstMatch.staticTexts.allElementsBoundByIndex.compactMap { $0.value as? String }
        XCTFail("\(what): the window never shows «\(value)»; it shows \(onScreen)", file: file, line: line)
    }

    /// No title, label, value or placeholder under `element` is a text of the catalog in another
    /// language than `catalog`'s.
    private func assertNoForeignText(in element: XCUIElement, _ catalog: Catalog, _ screen: String,
                                     file: StaticString = #filePath, line: UInt = #line) throws {
        var texts: Set<String> = []
        func collect(_ snapshot: any XCUIElementSnapshot) {
            let all = [snapshot.title, snapshot.label, snapshot.placeholderValue ?? "", snapshot.value as? String ?? ""]
            texts.formUnion(all.filter { !$0.isEmpty })
            snapshot.children.forEach(collect)
        }
        collect(try element.snapshot())
        XCTAssertFalse(texts.isEmpty, "\(screen) shows no text", file: file, line: line)
        let attachment = XCTAttachment(string: texts.sorted().joined(separator: "\n"))
        attachment.name = "\(catalog.language): \(screen)"
        attachment.lifetime = .keepAlways
        add(attachment)
        let foreign = texts.filter(catalog.isForeign).sorted()
        XCTAssertEqual(foreign, [], "\(screen), in \(catalog.language), shows texts of another language", file: file, line: line)
    }

    /// The texts of HIDE/Localizable.xcstrings, as patterns: what the app fills in (`%@`) is any text.
    private struct Catalog {
        let language: String
        private let own: [NSRegularExpression]
        private let others: [NSRegularExpression]

        init(language: String) throws {
            self.language = language
            let file = URL(fileURLWithPath: #filePath)
                .deletingLastPathComponent().deletingLastPathComponent()
                .appendingPathComponent("HIDE/Localizable.xcstrings")
            let root = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(contentsOf: file)) as? [String: Any])
            let strings = try XCTUnwrap(root["strings"] as? [String: [String: Any]])
            var own: [NSRegularExpression] = [], others: [NSRegularExpression] = []
            for entry in strings.values {
                let localizations = try XCTUnwrap(entry["localizations"] as? [String: [String: [String: String]]])
                for (of, unit) in localizations {
                    let value = try XCTUnwrap(unit["stringUnit"]?["value"])
                    let pattern = NSRegularExpression.escapedPattern(for: value)
                        .replacingOccurrences(of: #"%(\d+\\\$)?@"#, with: #"[\\s\\S]+"#, options: .regularExpression)
                    let expression = try NSRegularExpression(pattern: "^\(pattern)$")
                    if of == language { own.append(expression) } else { others.append(expression) }
                }
            }
            self.own = own
            self.others = others
        }

        /// A text of the catalog in another language, and in this one none.
        func isForeign(_ text: String) -> Bool {
            let range = NSRange(text.startIndex..., in: text)
            let matches = { (expression: NSRegularExpression) in expression.firstMatch(in: text, range: range) != nil }
            return !own.contains(where: matches) && others.contains(where: matches)
        }
    }
}
