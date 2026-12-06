//! The parts of HIDE para Windows and HIDE para Linux that the engine leaves to each system, the
//! same crate on both: the image decoder in Rust (ADR-0007), the identity in the system's vault and
//! the contacts in the person's data folder (ADR-0008).
//!
//! It is portable between Windows and Linux. `cfg(windows)` and `cfg(target_os = "linux")` appear
//! only where the two systems differ, and `unsafe` only in calls to the system.
//!
//! Empty for now: each part arrives with its own ticket of the specification (#25).
