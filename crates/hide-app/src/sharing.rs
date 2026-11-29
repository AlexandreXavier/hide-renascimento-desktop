//! Partilhar: the result of Ocultar handed to AirDrop, Mensagens, Mail or another app as its PNG
//! file, with no text of the app beside it.
//!
//! A service shares files, so the PNG is written to a folder of its own in the app's temporary
//! folder, as «imagem.png» in the language of the app. That copy is removed when the sharing is
//! discarded or let go (Ocultar starts over, or the result is closed), and whatever a crash left
//! there when the app opens or quits.

use std::cell::RefCell;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{
    AllocAnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send,
};
use objc2_app_kit::{
    NSSharingService, NSSharingServiceDelegate, NSSharingServicePicker,
    NSSharingServicePickerDelegate, NSView,
};
use objc2_foundation::{NSArray, NSError, NSObject, NSObjectProtocol, NSRectEdge, NSString, NSURL};

use crate::text::tr;

/// Where the copies shared are, one folder for each.
fn root() -> PathBuf {
    std::env::temp_dir().join("Partilhar")
}

pub struct Ivars {
    folder: PathBuf,
    file: PathBuf,
    on_shared: Box<dyn Fn()>,
    picker: RefCell<Option<Retained<NSSharingServicePicker>>>,
}

impl Drop for Ivars {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

define_class!(
    /// One Partilhar of one result: the file, the picker of services, and what to do once a
    /// service has shared it.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HIDESharing"]
    #[ivars = Ivars]
    pub struct Sharing;

    unsafe impl NSObjectProtocol for Sharing {}

    unsafe impl NSSharingServicePickerDelegate for Sharing {
        /// A service was chosen, or none (the picker was dismissed). Either way nothing has left
        /// the app yet.
        #[unsafe(method(sharingServicePicker:didChooseSharingService:))]
        fn did_choose(
            &self,
            _picker: &NSSharingServicePicker,
            _service: Option<&NSSharingService>,
        ) {
        }

        /// The service chosen tells this sharing whether it delivered.
        #[unsafe(method_id(sharingServicePicker:delegateForSharingService:))]
        fn delegate_for(
            &self,
            _picker: &NSSharingServicePicker,
            _service: &NSSharingService,
        ) -> Option<Retained<ProtocolObject<dyn NSSharingServiceDelegate>>> {
            Some(ProtocolObject::from_retained(self.retain()))
        }
    }

    unsafe impl NSSharingServiceDelegate for Sharing {
        /// A destination received the image: it left the app.
        #[unsafe(method(sharingService:didShareItems:))]
        fn did_share(&self, _service: &NSSharingService, _items: &NSArray) {
            (self.ivars().on_shared)();
        }

        /// Cancelled or not sent: the image is still only here.
        #[unsafe(method(sharingService:didFailToShareItems:error:))]
        fn did_fail(&self, _service: &NSSharingService, _items: &NSArray, _error: &NSError) {}
    }
);

impl Sharing {
    /// Writes `png` to be shared; `on_shared` runs each time a service says it shared it.
    pub fn new(
        png: &[u8],
        on_shared: impl Fn() + 'static,
        mtm: MainThreadMarker,
    ) -> io::Result<Retained<Sharing>> {
        let folder = new_folder()?;
        let file = folder.join(format!("{}.png", tr("imagem")));
        if let Err(error) = std::fs::write(&file, png) {
            let _ = std::fs::remove_dir_all(&folder);
            return Err(error);
        }
        let this = Self::alloc(mtm).set_ivars(Ivars {
            folder,
            file,
            on_shared: Box::new(on_shared),
            picker: RefCell::new(None),
        });
        // SAFETY: init is NSObject's designated initialiser.
        Ok(unsafe { msg_send![super(this), init] })
    }

    /// The copy shared.
    pub fn file(&self) -> PathBuf {
        self.ivars().file.clone()
    }

    /// What the picker offers to the services: the file's URL, and nothing else.
    pub fn items(&self) -> Retained<NSArray> {
        let path = NSString::from_str(&self.ivars().file.to_string_lossy());
        let url = NSURL::fileURLWithPath(&path);
        NSArray::from_retained_slice(&[Retained::<AnyObject>::from(url)])
    }

    /// The services that share a file, under `view` (the Partilhar button).
    pub fn show(&self, view: &NSView) {
        // SAFETY: an NSURL is one of the items a picker shares.
        let picker = unsafe {
            NSSharingServicePicker::initWithItems(NSSharingServicePicker::alloc(), &self.items())
        };
        picker.setDelegate(Some(ProtocolObject::from_ref(self)));
        picker.showRelativeToRect_ofView_preferredEdge(view.bounds(), view, NSRectEdge::MinY);
        self.ivars().picker.replace(Some(picker));
    }

    /// Removes the copy shared. A service still sending it may fail.
    pub fn discard(&self) {
        let _ = std::fs::remove_dir_all(&self.ivars().folder);
    }

    /// Removes every copy a sharing left, for when the app opens and quits.
    pub fn discard_left_over() {
        let _ = std::fs::remove_dir_all(root());
    }
}

/// A new, empty folder of [`root`].
fn new_folder() -> io::Result<PathBuf> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let root = root();
    std::fs::create_dir_all(&root)?;
    loop {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let folder = root.join(format!("{}-{n}", std::process::id()));
        match std::fs::create_dir(&folder) {
            Ok(()) => return Ok(folder),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
}
