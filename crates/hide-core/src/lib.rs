//! The engine of HIDE, translated from the HideCore of HIDE para iPhone e iPad (ADR-0001).
//!
//! It is portable: nothing from Apple, and no `unsafe`. Opening images and keeping the identity and
//! the contacts sit behind traits that `hide-macos` implements.
#![forbid(unsafe_code)]
