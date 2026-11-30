//! A contact link, `https://app.hideapp.uk/#contacto=<code>`, as it reaches the app from outside.
//! Clicked in Safari, Mail or WhatsApp, it comes as a universal link: a browsing activity, which
//! Handoff also sends. The associated domain (Config/HIDE.entitlements) and the file the site
//! publishes there give this app those addresses only; every other one stays in the browser. A link
//! opened with the app by name comes as a URL to open instead.

use hide_core::Identity;
use objc2_foundation::{NSArray, NSURL, NSUserActivity, NSUserActivityTypeBrowsingWeb};

/// A contact link, whatever follows `contacto=`: one with a broken code is explained as such.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContactLink(String);

impl ContactLink {
    /// The contact link `activity` continues, when it browses one.
    pub fn in_activity(activity: &NSUserActivity) -> Option<ContactLink> {
        // SAFETY: a constant of Foundation.
        let browsing = unsafe { NSUserActivityTypeBrowsingWeb };
        if &*activity.activityType() != browsing {
            return None;
        }
        Self::from_url(&*activity.webpageURL()?)
    }

    /// The contact link among `urls`, when the app is asked to open it: the last one, which
    /// replaces any before it.
    pub fn in_urls(urls: &NSArray<NSURL>) -> Option<ContactLink> {
        urls.to_vec()
            .iter()
            .rev()
            .find_map(|url| Self::from_url(url))
    }

    /// The link as it came, as «Adicionar contacto» shows it.
    pub fn text(&self) -> &str {
        &self.0
    }

    fn from_url(url: &NSURL) -> Option<ContactLink> {
        let link = url.absoluteString()?.to_string();
        Identity::is_contact_link(&link).then_some(ContactLink(link))
    }
}
