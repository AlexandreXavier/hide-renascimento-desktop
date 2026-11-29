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
}

extension XCUIElement {
    /// A segment of the sections control is chosen when its value is 1.
    @MainActor
    var isChosen: Bool {
        (value as? Int) == 1 || (value as? NSNumber)?.intValue == 1 || isSelected
    }
}
