#[cfg(unix)]
#[path = "first.rs"]
mod twin;
#[cfg(not(unix))]
#[path = "second.rs"]
mod twin;
