//! The WebAssembly side of the JavaScript package. `index.js` is the only caller.

use sator::{Geometry, operations};

/// The caller releases the result with `free`.
#[unsafe(no_mangle)]
pub extern "C" fn grid(nx: u32, ny: u32, nz: u32, sx: f32, sy: f32, sz: f32) -> *mut Geometry {
    Box::into_raw(Box::new(operations::grid([nx, ny, nz], [sx, sy, sz])))
}

/// Where the positions start. They stay there until `free`.
///
/// # Safety
/// The geometry comes from `grid` and has not been released.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn positions(geometry: *const Geometry) -> *const f32 {
    unsafe { &*geometry }.positions().as_ptr()
}

/// # Safety
/// The geometry comes from `grid` and has not been released.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn free(geometry: *mut Geometry) {
    drop(unsafe { Box::from_raw(geometry) });
}
