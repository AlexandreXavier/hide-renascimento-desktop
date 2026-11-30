import XCTest

/// The one window, with Ocultar, Extrair and Contactos chosen in the toolbar.
final class SectionsUITests: XCTestCase {
    override func setUp() {
        continueAfterFailure = false
    }

    @MainActor
    func testTheThreeSectionsAreInTheToolbar() {
        let app = XCUIApplication.hide()
        XCTAssertTrue(app.sections.waitForExistence(timeout: 10))
        for name in ["Ocultar", "Extrair", "Contactos"] {
            XCTAssertTrue(app.sections.radioButtons[name].exists, name)
        }
        XCTAssertTrue(app.sections.radioButtons["Ocultar"].isChosen)
    }

    @MainActor
    func testCommandAndANumberChoosesASection() {
        let app = XCUIApplication.hide()
        XCTAssertTrue(app.sections.waitForExistence(timeout: 10))
        for (key, name) in [("2", "Extrair"), ("3", "Contactos"), ("1", "Ocultar")] {
            app.typeKey(key, modifierFlags: .command)
            XCTAssertTrue(app.sections.radioButtons[name].isChosen, "⌘\(key) chooses \(name)")
        }
    }

    @MainActor
    func testClickingASegmentChoosesItsSection() {
        let app = XCUIApplication.hide()
        XCTAssertTrue(app.sections.waitForExistence(timeout: 10))
        app.sections.radioButtons["Contactos"].click()
        XCTAssertTrue(app.sections.radioButtons["Contactos"].isChosen)
        XCTAssertFalse(app.sections.radioButtons["Ocultar"].isChosen)
    }

    @MainActor
    func testTheMenusOfAMacAppAreThere() {
        let app = XCUIApplication.hide()
        XCTAssertTrue(app.sections.waitForExistence(timeout: 10))
        let menus = app.menuBars.firstMatch.menuBarItems
        for name in ["HIDE", "Ficheiro", "Editar", "Janela", "Ajuda"] {
            XCTAssertTrue(menus[name].exists, name)
        }
        for name in ["Ocultar", "Extrair", "Contactos"] {
            XCTAssertTrue(menus["Janela"].menuItems[name].exists, "Janela → \(name)")
        }
    }

    /// The texts come from the catalog through NSBundle, so they follow the language of the app.
    @MainActor
    func testTheWindowSpeaksTheLanguageOfTheApp() {
        let app = XCUIApplication.hide(in: "en")
        XCTAssertTrue(app.sections.waitForExistence(timeout: 10))
        for name in ["Hide", "Reveal", "Contacts"] {
            XCTAssertTrue(app.sections.radioButtons[name].exists, name)
        }
        let menus = app.menuBars.firstMatch.menuBarItems
        for name in ["File", "Edit", "Window", "Help"] {
            XCTAssertTrue(menus[name].exists, name)
        }
    }
}
