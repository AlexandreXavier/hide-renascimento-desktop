//! The extension trait of `Option` that option-ext 0.2 offers, with the same names, written anew:
//! the original is under MPL-2.0, which ADR-0006 keeps out of what compiles into the app. dirs-sys,
//! through Tauri's dirs, uses `contains` to read the XDG user folders on Linux.
#![forbid(unsafe_code)]
#![no_std]

/// More methods for `Option`.
pub trait OptionExt<T> {
    /// Whether the option is `Some` of a value equal to `x`.
    fn contains<U>(&self, x: &U) -> bool
    where
        U: PartialEq<T>;

    /// `f` of the value, or `default` when there is none.
    fn map_or2<U, F: FnOnce(T) -> U>(self, f: F, default: U) -> U;

    /// `f` of the value, or what `default` gives when there is none.
    fn map_or_else2<U, F: FnOnce(T) -> U, D: FnOnce() -> U>(self, f: F, default: D) -> U;
}

impl<T> OptionExt<T> for Option<T> {
    fn contains<U>(&self, x: &U) -> bool
    where
        U: PartialEq<T>,
    {
        self.as_ref().is_some_and(|value| x == value)
    }

    fn map_or2<U, F: FnOnce(T) -> U>(self, f: F, default: U) -> U {
        self.map_or(default, f)
    }

    fn map_or_else2<U, F: FnOnce(T) -> U, D: FnOnce() -> U>(self, f: F, default: D) -> U {
        self.map_or_else(default, f)
    }
}

#[cfg(test)]
mod tests {
    use super::OptionExt;

    #[test]
    fn contains_only_an_equal_value() {
        assert!(Some("XDG_DESKTOP_DIR").contains(&"XDG_DESKTOP_DIR"));
        assert!(!Some("XDG_MUSIC_DIR").contains(&"XDG_DESKTOP_DIR"));
        assert!(!None::<&str>.contains(&"XDG_DESKTOP_DIR"));
    }

    #[test]
    fn maps_or_falls_back() {
        assert_eq!(Some(2).map_or2(|n| n * 3, 0), 6);
        assert_eq!(None::<i32>.map_or2(|n| n * 3, 0), 0);
        assert_eq!(Some(2).map_or_else2(|n| n * 3, || 7), 6);
        assert_eq!(None::<i32>.map_or_else2(|n| n * 3, || 7), 7);
    }
}
