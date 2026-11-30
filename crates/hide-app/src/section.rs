//! The window's three sections, chosen in the toolbar or with ⌘1, ⌘2 and ⌘3.

/// One of the window's sections. Its index is the segment of the toolbar's control and the tag of
/// its item in the Janela menu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Section {
    #[default]
    Hide,
    Extract,
    Contacts,
}

impl Section {
    /// In the order of the toolbar.
    pub const ALL: [Section; 3] = [Section::Hide, Section::Extract, Section::Contacts];

    /// The section at a segment or menu tag. `None` for anything else, such as the -1 of a
    /// segmented control with nothing selected.
    pub fn at(index: isize) -> Option<Section> {
        usize::try_from(index)
            .ok()
            .and_then(|i| Self::ALL.get(i).copied())
    }

    pub fn index(self) -> isize {
        self as isize
    }

    /// The key of its title in Localizable.xcstrings.
    pub fn title_key(self) -> &'static str {
        match self {
            Section::Hide => "Ocultar",
            Section::Extract => "Extrair",
            Section::Contacts => "Contactos",
        }
    }

    /// The section an image pasted with ⌘V goes to while this one is shown: Ocultar takes it as
    /// the cover, and Extrair extracts it, also for Contactos, which takes no image. While
    /// `adding_contact`, though, «Adicionar contacto» is open in Contactos and reads its QR.
    pub fn where_a_pasted_image_goes(self, adding_contact: bool) -> Section {
        match self {
            Section::Hide => Section::Hide,
            Section::Contacts if adding_contact => Section::Contacts,
            Section::Extract | Section::Contacts => Section::Extract,
        }
    }

    /// The key that chooses it with ⌘.
    pub fn key_equivalent(self) -> &'static str {
        match self {
            Section::Hide => "1",
            Section::Extract => "2",
            Section::Contacts => "3",
        }
    }
}
