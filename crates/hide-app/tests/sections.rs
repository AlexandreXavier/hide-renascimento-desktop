//! The window's three sections, as the toolbar and the Janela menu offer them.

use hide_app::Section;

#[test]
fn the_window_offers_ocultar_extrair_and_contactos_in_this_order() {
    let titles: Vec<&str> = Section::ALL.iter().map(|s| s.title_key()).collect();
    assert_eq!(titles, ["Ocultar", "Extrair", "Contactos"]);
}

#[test]
fn command_1_2_and_3_choose_the_sections_in_order() {
    let keys: Vec<&str> = Section::ALL.iter().map(|s| s.key_equivalent()).collect();
    assert_eq!(keys, ["1", "2", "3"]);
}

#[test]
fn a_segment_or_menu_tag_names_its_section() {
    assert_eq!(Section::at(0), Some(Section::Hide));
    assert_eq!(Section::at(1), Some(Section::Extract));
    assert_eq!(Section::at(2), Some(Section::Contacts));
    for section in Section::ALL {
        assert_eq!(Section::at(section.index()), Some(section));
    }
}

#[test]
fn no_selected_segment_names_no_section() {
    // NSSegmentedControl answers -1 when nothing is selected.
    assert_eq!(Section::at(-1), None);
    assert_eq!(Section::at(3), None);
}

#[test]
fn the_app_opens_on_ocultar() {
    assert_eq!(Section::default(), Section::Hide);
}

/// ⌘V with an image: Ocultar takes it as the cover, Extrair extracts it, and Contactos, which
/// takes no image, sends it to Extrair.
#[test]
fn an_image_pasted_in_contactos_goes_to_extrair() {
    for adding_contact in [false, true] {
        assert_eq!(
            Section::Hide.where_a_pasted_image_goes(adding_contact),
            Section::Hide
        );
        assert_eq!(
            Section::Extract.where_a_pasted_image_goes(adding_contact),
            Section::Extract
        );
    }
    assert_eq!(
        Section::Contacts.where_a_pasted_image_goes(false),
        Section::Extract
    );
}

/// While «Adicionar contacto» is open in Contactos, the image's QR is read there.
#[test]
fn an_image_pasted_while_a_contact_is_added_stays_in_contactos() {
    assert_eq!(
        Section::Contacts.where_a_pasted_image_goes(true),
        Section::Contacts
    );
}
