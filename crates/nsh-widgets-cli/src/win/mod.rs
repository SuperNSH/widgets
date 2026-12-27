pub mod hostfile;
pub mod manifest;
pub mod package;

#[cfg(any(windows, test))]
pub mod card;
#[cfg(any(windows, test))]
pub mod layout;

#[cfg(windows)]
mod bindings;
#[cfg(windows)]
pub mod board;
#[cfg(windows)]
mod paint;
#[cfg(windows)]
pub mod window;

#[cfg(test)]
mod tests;
