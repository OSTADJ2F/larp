//! Ray Reconstruction's guide buffers, made by a pass of ours from the
//! title's G-buffer.

use std::ffi::c_void;

use crate::host::HostList;

/// This frame's guide buffers, the host textures, each resting in the
/// non-pixel shader resource layout NGX reads its inputs in.
pub(crate) struct Guides {
    pub(crate) diffuse: *mut c_void,
    pub(crate) specular: *mut c_void,
    pub(crate) normals_roughness: *mut c_void,
}

/// Whether the title's G-buffer was seen for this frame. Not yet: no frame
/// has guide buffers, so Ray Reconstruction never runs.
pub(crate) fn seen() -> bool {
    false
}

/// At the upscaler's dispatch: the pass recorded into `list`, and its
/// textures. None: no G-buffer was seen for this frame.
pub(crate) fn record(_list: &HostList, _state: &mut crate::draw::State, _render: [u32; 2]) -> Option<Guides> {
    None
}
