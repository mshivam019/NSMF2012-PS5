#[cfg_attr(feature = "nightly-rustdoc", doc(cfg(target_os = "windows")))]
#[cfg_attr(not(feature = "nightly-rustdoc"), cfg(target_os = "windows"))]
pub mod win32;

#[cfg(target_os = "windows")]
pub(crate) use win32 as imp;

#[cfg(not(any(target_os = "windows", target_os = "android")))]
pub(crate) mod sdl;

#[cfg(not(any(target_os = "windows", target_os = "android")))]
pub(crate) use sdl as imp;

#[cfg_attr(feature = "nightly-rustdoc", doc(cfg(target_os = "android")))]
#[cfg_attr(not(feature = "nightly-rustdoc"), cfg(target_os = "android"))]
pub mod android;

#[cfg(target_os = "android")]
pub(crate) use android as imp;
