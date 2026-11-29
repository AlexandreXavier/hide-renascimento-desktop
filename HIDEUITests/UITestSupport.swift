import XCTest

extension XCUIApplication {
    /// HIDE launched in a language of the app: "pt-PT", "en" or "es".
    @MainActor
    static func hide(in language: String = "pt-PT") -> XCUIApplication {
        let app = XCUIApplication()
        let locale = ["pt-PT": "pt_PT", "en": "en_GB", "es": "es_ES"][language] ?? language
        app.launchArguments += ["-AppleLanguages", "(\(language))", "-AppleLocale", locale]
        app.launch()
        return app
    }

    /// The segmented control of the toolbar that chooses the section.
    @MainActor
    var sections: XCUIElement {
        radioGroups["sections"]
    }

    /// Chooses `file` with Ficheiro → Abrir… (⌘O): in the open panel, ⌘⇧G takes the path.
    @MainActor
    func choose(file: URL) {
        typeKey("o", modifierFlags: .command)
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
