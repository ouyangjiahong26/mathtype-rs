//! The browse menus' host-independent logic, tested on every platform.
//!
//! The add-in's library is empty outside Windows, where it is a COM server, so the module is
//! included here as part of an integration test instead. On Windows the same file is part of
//! the library.

#[path = "../src/browse.rs"]
mod browse;
