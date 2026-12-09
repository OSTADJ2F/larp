//! Ray Reconstruction's guide buffers, made by a pass of ours from the
//! title's G-buffer (NVIDIA's RR guide 3.4.1 to 3.4.4).
//!
//! # Where the G-buffer is taken
//!
//! The one program that reads the whole G-buffer in one dispatch is the
//! title's material classing, `tiled_lighting:CS_GenerateMaterialMasks`
//! ([`ANCHOR`]; `DENOISING-RR-BRIEF.md` 10a): at its dispatch
//! (`crate::draw`), its three targets GB0 to GB2 are copied into textures of
//! ours ([`at_anchor`]), and the copies are stamped with the title's render
//! frame (`crate::dlss::render_frame`). Whether the title writes the targets
//! again before its upscaler's dispatch is not known, so they are copied
//! where they are read.
//!
//! There is one copy, which the card's order makes the frame's: a frame's
//! copy runs before its upscaler (its lighting, which the upscaler follows,
//! waits for the classing), and the next frame's after it (its G-buffer is
//! drawn after this frame's upscaler on the graphics queue, and a wait on
//! another queue waits for all of that). The title records a frame's lists
//! on several threads while the next frame begins, so the order in which the
//! copy and the upscaler's dispatch are recorded says nothing of the frame
//! (the render frame of the copy is one behind the dispatch's in most
//! frames): a copy chosen by recording order could be a frame's that has
//! not run yet. The stamps only say whether a copy is recent: a frame with
//! no G-buffer of its own (a menu) has none after the next.
//!
//! # The pass ([`record`])
//!
//! At the upscaler's dispatch, `guides.hlsl` turns the frame's copies and
//! the dispatch's depth into the three guides, at the render size, in
//! textures of ours resting in the non-pixel shader resource state NGX
//! reads its inputs in: diffuse albedo (sRGB decoded), specular albedo (the
//! guide's `EnvBRDFApprox2` of F0, the squared roughness and N.V) and
//! world normals with the perceptual roughness in their fourth channel
//! (`DLSS.Roughness.Mode` packed); the sky (depth at the far value) has the
//! guide's defaults. N.V needs the camera; without it N.V is 1.
//!
//! The specular hit distance (G-3.4.9) is the reflections' own: the
//! spatial filter writes it per 2x2 block ([`hit_writer`]), copied right
//! behind its dispatch ([`after_hit_writer`]) by a shader of ours that reads
//! it through an unordered access view (`hitcopy.hlsl`): the layout the
//! dispatch wrote it in is set by a list the title records alongside, not
//! known where the copy is recorded, and a copy's barriers would need it.
//! Where two filters write it in a frame (their tiles), it is copied after
//! each, the last copy holding both. The pass takes for each pixel
//! its block's (a neighbouring block's where the block's depth is more than
//! 5 % off the pixel's, the nearest by depth), as a distance (its absolute
//! value; 0 where there is none), 65504 for the sky.
//!
//! A copy is the frame's until [`DRY_MOST`] upscaler dispatches in a row
//! were recorded with none between them ([`Recency`]); after that, a frame
//! has no G-buffer of its own (a menu, the pause map, a video), no guides,
//! and Ray Reconstruction gives way to Super Resolution. The render frame
//! clock could not tell such a frame from one recorded late, and each
//! cost two features made and two history resets.
//!
//! Some materials keep other data in GB2.gb (eyes: a vector) and the
//! guides read it as F0 all the same: their specular albedo is off.
//!
//! A failure that will not change (a G-buffer format not 8-bit RGBA, the
//! compiler, the host's objects) gives the guides up for the run, said once.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::Interface;

use crate::descriptor::View;
use crate::host::HostList;
use crate::object::This;

/// The pass's source, compiled at its first use.
pub(crate) const SHADER: &str = include_str!("guides.hlsl");
/// The hit distance's copy's source, compiled at its first use.
pub(crate) const HIT_SHADER: &str = include_str!("hitcopy.hlsl");
/// The G-buffer's copy's source, compiled at its first use.
pub(crate) const GBUFFER_SHADER: &str = include_str!("gbcopy.hlsl");

/// The program that reads the whole G-buffer: the first 16 digits of its
/// container's hash, as the layer prints it.
pub(crate) const ANCHOR: &str = "f0c91b4d2578f5bf";
/// Its table's root parameter (user data 4) and the entries in it (32-byte
/// views: the listing's dword offset over 8) holding GB0 (t115, dword 584),
/// GB1 (t116, 1168) and GB2 (t117, 752).
pub(crate) const ANCHOR_TABLE: u8 = 0;
pub(crate) const ANCHOR_ENTRIES: [u32; 3] = [73, 146, 94];

fn program_is(hash: &str, program: &str) -> bool {
    hash.get(..16).is_some_and(|h| h.eq_ignore_ascii_case(program))
}

/// The table's root parameter and [`ANCHOR_ENTRIES`] if `hash` is the
/// anchor's program.
pub(crate) fn anchor_entries(hash: &str) -> Option<(u8, [u32; 3])> {
    program_is(hash, ANCHOR).then_some((ANCHOR_TABLE, ANCHOR_ENTRIES))
}

/// The reflections' spatial filters, `sr_denoising:CS_SpatialFilter` and
/// `CS_SpatialFilter_Std` (same bindings): they write the hit distance,
/// `u32` (user data 5's table, root parameter 1, dword 80): per 2x2 block
/// (+-distance, a vector) at the block's coordinates, into a texture of the
/// render size (seen in game, RGBA16F), negative where the filter had
/// samples (`DENOISING-RR-BRIEF.md` 10a).
pub(crate) const HIT_WRITERS: [&str; 2] = ["ff6fdf23ce0b9048", "63381c3250b287fa"];
pub(crate) const HIT_TABLE: u8 = 1;
pub(crate) const HIT_ENTRY: u32 = 10;

/// The table's root parameter and entry of the hit distance if `hash` is a
/// spatial filter's program.
pub(crate) fn hit_writer(hash: &str) -> Option<(u8, u32)> {
    HIT_WRITERS.iter().any(|p| program_is(hash, p)).then_some((HIT_TABLE, HIT_ENTRY))
}

/// This frame's guide buffers, the host textures, each resting in the
/// non-pixel shader resource state.
pub(crate) struct Guides {
    pub(crate) diffuse: *mut c_void,
    pub(crate) specular: *mut c_void,
    pub(crate) normals_roughness: *mut c_void,
    /// The specular hit distance, where the frame's reflections gave one.
    pub(crate) hit_distance: Option<*mut c_void>,
    /// Made from the frame before's G-buffer.
    pub(crate) late: bool,
}

/// The format the pass reads a hit distance texture of `format` through:
/// floats only (a typeless one as floats); none for any other.
pub(crate) fn hit_view_format(format: DXGI_FORMAT) -> Option<DXGI_FORMAT> {
    match format {
        DXGI_FORMAT_R16G16B16A16_TYPELESS | DXGI_FORMAT_R16G16B16A16_FLOAT => Some(DXGI_FORMAT_R16G16B16A16_FLOAT),
        DXGI_FORMAT_R32G32B32A32_TYPELESS | DXGI_FORMAT_R32G32B32A32_FLOAT => Some(DXGI_FORMAT_R32G32B32A32_FLOAT),
        DXGI_FORMAT_R16G16_TYPELESS | DXGI_FORMAT_R16G16_FLOAT => Some(DXGI_FORMAT_R16G16_FLOAT),
        DXGI_FORMAT_R32G32_TYPELESS | DXGI_FORMAT_R32G32_FLOAT => Some(DXGI_FORMAT_R32G32_FLOAT),
        DXGI_FORMAT_R16_TYPELESS | DXGI_FORMAT_R16_FLOAT => Some(DXGI_FORMAT_R16_FLOAT),
        DXGI_FORMAT_R32_TYPELESS | DXGI_FORMAT_R32_FLOAT => Some(DXGI_FORMAT_R32_FLOAT),
        _ => None,
    }
}

/// Whether a hit distance texture of `size` holds the render size's 2x2
/// blocks at their places: the render size itself (the title's: the filter
/// writes the top left quarter, `CS_SpatialFilter_Std` 0x14d4 stores at
/// the block's own coordinates), or a quarter of it (half each side,
/// rounded either way).
pub(crate) fn hit_texture_fits(size: (u64, u32), render: [u32; 2]) -> bool {
    let fits = |side: u32, of: u32| of != 0 && (side == of || side == of / 2 || side == of.div_ceil(2));
    u32::try_from(size.0).is_ok_and(|w| fits(w, render[0])) && fits(size.1, render[1])
}

/// The part of a hit distance texture of `size` ([`hit_texture_fits`])
/// that holds the render size's blocks, which the copy takes: each side
/// half the render's rounded up (the last block of an odd side), or the
/// texture's where it is smaller (a quarter-size one rounded down).
pub(crate) fn hit_region(size: (u64, u32), render: [u32; 2]) -> [u32; 2] {
    let width = u32::try_from(size.0).unwrap_or(u32::MAX);
    [width.min(render[0].div_ceil(2)), size.1.min(render[1].div_ceil(2))]
}

/// Whether shaders on the host can load from `format` through a typed
/// unordered access view.
pub(crate) fn typed_load(device: &ID3D12Device, format: DXGI_FORMAT) -> bool {
    let mut support = D3D12_FEATURE_DATA_FORMAT_SUPPORT { Format: format, ..Default::default() };
    // SAFETY: a plain query into a struct of its size.
    let asked = unsafe {
        device.CheckFeatureSupport(D3D12_FEATURE_FORMAT_SUPPORT, (&raw mut support).cast(), size_of_val(&support) as u32)
    };
    asked.is_ok()
        && support.Support1.0 & D3D12_FORMAT_SUPPORT1_TYPED_UNORDERED_ACCESS_VIEW.0 != 0
        && support.Support2.0 & D3D12_FORMAT_SUPPORT2_UAV_TYPED_LOAD.0 != 0
}

/// What a copy is for an upscaler dispatch ([`Recency`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Take {
    /// Recorded since the last upscaler dispatch.
    Fresh,
    /// Recorded before it, with fewer than [`DRY_MOST`] upscaler dispatches
    /// since: the title records a frame's lists on several threads across
    /// the frame's start, so a dispatch may be recorded ahead of its frame's
    /// copy (the card's order still makes the one copy the frame's).
    Late,
    /// None yet, or [`DRY_MOST`] upscaler dispatches in a row had none: a
    /// frame with no G-buffer of its own (a menu, the pause map, a video).
    None,
}

/// Upscaler dispatches in a row with no copy recorded between them, from
/// which on a copy is not the frame's. Recording order, not the render
/// frame clock: the clock was seen three and more frames off a copy's
/// frame, so a stamp could not tell a frame with no G-buffer from one
/// recorded late, and each such frame cost two features made (Super
/// Resolution's for it, Ray Reconstruction's again) and two history resets.
const DRY_MOST: u32 = 3;

/// How many upscaler dispatches were recorded since the last copy.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Recency {
    since: u32,
}

/// No copy recorded yet.
const NEVER: u32 = u32::MAX;

impl Default for Recency {
    fn default() -> Self {
        Recency { since: NEVER }
    }
}

impl Recency {
    /// A copy was recorded.
    pub(crate) fn copied(&mut self) {
        self.since = 0;
    }

    /// What the copy is for the upscaler dispatch being recorded.
    pub(crate) fn take(&mut self) -> Take {
        let since = self.since;
        if since == NEVER {
            return Take::None;
        }
        self.since = since.saturating_add(1).min(NEVER - 1);
        match since {
            0 => Take::Fresh,
            s if s < DRY_MOST => Take::Late,
            _ => Take::None,
        }
    }
}

/// The render frame the last copy was made in: which spatial filter of a
/// frame is its first ([`takes_writer`]).
#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct Stamps {
    anchor: Option<u64>,
}

impl Stamps {
    /// The copy was made in frame `frame`.
    pub(crate) fn anchored(&mut self, frame: u64) {
        self.anchor = Some(frame);
    }

    /// Whether a copy was made in frame `now` already.
    pub(crate) fn stamped(&self, now: u64) -> bool {
        self.anchor == Some(now)
    }
}

/// The shader's constants (`guides.hlsl` `cbuffer Guides`).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(crate) struct Constants {
    pub(crate) size: [u32; 2],
    pub(crate) flags: u32,
    pub(crate) depth_ratio: f32,
    pub(crate) right: [f32; 4],
    pub(crate) up: [f32; 4],
    pub(crate) back: [f32; 4],
    pub(crate) ray_scale: [f32; 2],
    pub(crate) pad: [f32; 2],
}

const CONSTANTS: u32 = (size_of::<Constants>() / 4) as u32;
const F_CAMERA: u32 = 1;
const F_DEPTH_INVERTED: u32 = 2;
const F_HIT: u32 = 4;

/// The format a G-buffer target of `format` is read through for its copy,
/// its bytes as stored (no sRGB decode): 8-bit RGBA only. The view gives the
/// channels in order, so the copies are RGBA ([`COPY_FORMAT`]) whatever
/// order the target keeps them in.
pub(crate) fn gbuffer_view(format: DXGI_FORMAT) -> Option<DXGI_FORMAT> {
    match format {
        DXGI_FORMAT_R8G8B8A8_TYPELESS | DXGI_FORMAT_R8G8B8A8_UNORM | DXGI_FORMAT_R8G8B8A8_UNORM_SRGB => {
            Some(DXGI_FORMAT_R8G8B8A8_UNORM)
        }
        DXGI_FORMAT_B8G8R8A8_TYPELESS | DXGI_FORMAT_B8G8R8A8_UNORM | DXGI_FORMAT_B8G8R8A8_UNORM_SRGB => {
            Some(DXGI_FORMAT_B8G8R8A8_UNORM)
        }
        _ => None,
    }
}

/// The G-buffer copies' format, and the one the pass reads them through.
const COPY_FORMAT: DXGI_FORMAT = DXGI_FORMAT_R8G8B8A8_UNORM;

/// The state our textures rest in between lists: what NGX reads its inputs
/// in, and our pass reads the copies in.
const REST: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE;
/// A copy's identity: width, height, levels, format of the title's target.
type Key = (u64, u32, u16, i32);

/// One frame's copies of GB0 to GB2 ([`COPY_FORMAT`]), for targets of
/// `keys`, read through views of `sources`' formats, all of size `size`.
#[derive(Clone)]
struct CopySet {
    textures: [ID3D12Resource; 3],
    keys: [Key; 3],
    sources: [DXGI_FORMAT; 3],
    size: [u32; 2],
}

struct Anchor {
    recency: Recency,
    copies: Option<CopySet>,
}

static ANCHOR_STATE: Mutex<Anchor> = Mutex::new(Anchor { recency: Recency { since: NEVER }, copies: None });

/// The copy of the reflections' hit distance, how recent it is (as the
/// G-buffer's), the render frame it was made in and the title's texture
/// it was taken from (which writer of a frame is taken, [`takes_writer`]).
struct HitCopies {
    recency: Recency,
    stamps: Stamps,
    copy: Option<(ID3D12Resource, Key)>,
    source: usize,
}

static HIT_STATE: Mutex<HitCopies> = Mutex::new(HitCopies {
    recency: Recency { since: NEVER },
    stamps: Stamps { anchor: None },
    copy: None,
    source: 0,
});

/// Why the guides were given up for the run.
static GIVEN_UP: OnceLock<String> = OnceLock::new();
/// Since the start: copies of the G-buffer and of the hit distance.
static COPIED: AtomicU64 = AtomicU64::new(0);
static HIT_COPIED: AtomicU64 = AtomicU64::new(0);

/// Since the start: copies of the G-buffer and of the hit distance.
pub(crate) fn copies() -> [u64; 2] {
    [COPIED.load(Relaxed), HIT_COPIED.load(Relaxed)]
}

fn held<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

fn give_up(why: String) {
    if GIVEN_UP.set(why.clone()).is_ok() {
        tracing::warn!("Ray Reconstruction: guide buffers given up for the run, DLSS Super Resolution runs: {why}");
    }
}

/// Why the guides cannot be made in this run, if so.
pub(crate) fn given_up() -> Option<&'static str> {
    GIVEN_UP.get().map(String::as_str)
}

/// A texture of ours, made in [`REST`].
fn make_texture(device: &ID3D12Device, desc: &D3D12_RESOURCE_DESC, what: &str) -> Option<ID3D12Resource> {
    let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
    let mut made: Option<ID3D12Resource> = None;
    // SAFETY: plain creation of a texture.
    let result = unsafe { device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, desc, REST, None, &mut made) };
    match (result, made) {
        (Ok(()), Some(t)) => {
            crate::hostmem::committed(crate::hostmem::Pool::RayReconstruction, &heap, &t);
            crate::residency::set_resource(device, &t, crate::residency::Priority::Critical);
            Some(t)
        }
        (result, _) => {
            give_up(format!("{what} could not be made ({}x{}, format {}: {result:?})", desc.Width, desc.Height, desc.Format.0));
            None
        }
    }
}

/// Copies of the title's three targets (`sources`), made for their sizes
/// and formats if `old` is not.
fn copy_set(device: &ID3D12Device, sources: &[&ID3D12Resource; 3], old: Option<&CopySet>) -> Option<CopySet> {
    let descs = sources.map(|t| {
        // SAFETY: a live resource.
        unsafe { t.GetDesc() }
    });
    let keys = descs.map(|d| (d.Width, d.Height, d.MipLevels, d.Format.0));
    if let Some(old) = old.filter(|o| o.keys == keys) {
        return Some(old.clone());
    }
    let size = [u32::try_from(descs[0].Width).unwrap_or(0), descs[0].Height];
    let mut textures = Vec::with_capacity(3);
    let mut views = [DXGI_FORMAT_UNKNOWN; 3];
    for (k, desc) in descs.iter().enumerate() {
        let plain = desc.Dimension == D3D12_RESOURCE_DIMENSION_TEXTURE2D
            && desc.DepthOrArraySize == 1
            && desc.SampleDesc.Count == 1
            && [u32::try_from(desc.Width).unwrap_or(0), desc.Height] == size
            && size[0] != 0;
        let Some(view) = gbuffer_view(desc.Format).filter(|_| plain) else {
            give_up(format!(
                "G-buffer target GB{k} is not a plain 8-bit RGBA texture of GB0's size (format {}, {} slices, {} samples, {}x{})",
                desc.Format.0, desc.DepthOrArraySize, desc.SampleDesc.Count, desc.Width, desc.Height
            ));
            return None;
        };
        let ours = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: u64::from(size[0]),
            Height: size[1],
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: COPY_FORMAT,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
            ..Default::default()
        };
        textures.push(make_texture(device, &ours, "a copy of the G-buffer")?);
        views[k] = view;
    }
    let textures: [ID3D12Resource; 3] = textures.try_into().ok()?;
    static SAID: AtomicBool = AtomicBool::new(false);
    if !SAID.swap(true, Relaxed) {
        tracing::info!(
            gb0 = ?keys[0],
            gb1 = ?keys[1],
            gb2 = ?keys[2],
            "Ray Reconstruction: copies of the G-buffer made (width, height, levels, format of each target)"
        );
    }
    Some(CopySet { textures, keys, sources: views, size })
}

/// The title texture a view of the anchor's table names: a view of a
/// texture object, or of a texture the title placed in memory as the
/// object made for that memory.
fn texture_of(view: Option<View>) -> Option<This> {
    match view? {
        View::Shader(r, _) => Some(r as This),
        placed @ View::Placed(..) => match crate::descriptor::host::placed_texture(&placed)? {
            View::Shader(r, _) => Some(r as This),
            _ => None,
        },
        _ => None,
    }
}

/// What the card's time in the anchor's copies goes under (`crate::cardzones`).
const CARD_COPY: &str = "layer: DLSS ray reconstruction's copy of the G-buffer";

/// At the anchor's dispatch (`crate::draw`), ahead of its bind: `views` are
/// the views its table has at [`ANCHOR_ENTRIES`]. GB0 to GB2 are copied into
/// the copies by `gbcopy.hlsl`, recorded into `list` ahead of the dispatch,
/// and the copy is stamped with the render frame. The shader reads them
/// through shader views, as the dispatch does: the title's barrier ahead of
/// the dispatch puts them in a layout that holds that read and orders their
/// writes before its compute work, which ours is. (A copy's read would need
/// a layout the layer knows they are in here, which it may not: lists are
/// recorded alongside.) The title's next draw or dispatch sets its own
/// state again (`state`).
pub(crate) fn at_anchor(list: &HostList, state: &mut crate::draw::State, views: [Option<View>; 3]) {
    if GIVEN_UP.get().is_some() {
        return;
    }
    let titles = views.map(texture_of);
    let hosts = titles.map(|t| t.and_then(crate::resource::host_copy));
    let [Some(t0), Some(t1), Some(t2)] = titles else {
        static SAID: AtomicBool = AtomicBool::new(false);
        if !SAID.swap(true, Relaxed) {
            tracing::warn!(
                found = ?titles.map(|t| t.is_some()),
                "Ray Reconstruction: the G-buffer program's views name no texture where GB0 to GB2 are expected; no \
                 guides this frame (said once)"
            );
        }
        return;
    };
    let [Some(h0), Some(h1), Some(h2)] = hosts else { return };
    let Some(host) = crate::host::host() else { return };
    let mut anchor = held(&ANCHOR_STATE);
    let sources = [&h0.texture, &h1.texture, &h2.texture];
    let Some(copies) = copy_set(&host.device, &sources, anchor.copies.as_ref()) else { return };
    let Some(pass) = pass(&host.device) else { return };
    let Some(pipeline) = pass.gbuffer_pipeline(&host.device) else { return };
    anchor.copies = Some(copies.clone());
    crate::cardzones::own(list, CARD_COPY);
    #[cfg(feature = "diagnostics")]
    list.note_op(|| "Ray Reconstruction G-buffer copies (ours): GB0 to GB2 through shader views".to_owned());
    // Read as the dispatch reads them.
    const NON_PIXEL_SHADER_RESOURCE: u32 = 0x40;
    for title in [t0, t1, t2] {
        crate::list::uses(list, title, NON_PIXEL_SHADER_RESOURCE);
    }
    let key = sources
        .iter()
        .zip(copies.sources)
        .map(|(t, f)| (t.as_raw() as usize, f.0))
        .chain(copies.textures.iter().map(|t| (t.as_raw() as usize, COPY_FORMAT.0)))
        .collect();
    let keep = sources.iter().map(|t| (*t).clone()).chain(copies.textures.iter().cloned()).collect();
    let slot = pass.views_for(&ANCHOR_VIEWS, key, keep, |slot| {
        for (k, (theirs, ours)) in sources.iter().zip(&copies.textures).enumerate() {
            let k = k as u32;
            // SAFETY: live textures; a slot of our heap that no list reads
            // (`ViewSets`).
            unsafe {
                host.device.CreateShaderResourceView(*theirs, Some(&srv_desc(copies.sources[k as usize])), pass.at(slot, k));
                host.device.CreateUnorderedAccessView(ours, None::<&ID3D12Resource>, Some(&uav_desc(COPY_FORMAT)), pass.at(slot, 5 + k));
            }
        }
    });
    use crate::host::transition;
    let to_write = |t: &ID3D12Resource| transition(t, REST, D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
    let to_rest = |t: &ID3D12Resource| transition(t, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, REST);
    let l = &list.list;
    // SAFETY: an open host list; the title's three textures in the layout
    // its dispatch reads them in through shader views, ours resting in
    // [`REST`], all of `copies.size`; our heap, root signature and pipeline,
    // live as long as the process; two of the root signature's constants.
    unsafe {
        l.ResourceBarrier(&copies.textures.each_ref().map(to_write));
        l.SetDescriptorHeaps(&[Some(pass.views.clone())]);
        l.SetComputeRootSignature(&pass.root);
        l.SetPipelineState(pipeline);
        l.SetComputeRoot32BitConstants(0, 2, copies.size.as_ptr().cast(), 0);
        l.SetComputeRootDescriptorTable(1, pass.table(slot));
        l.Dispatch(copies.size[0].div_ceil(8), copies.size[1].div_ceil(8), 1);
        l.ResourceBarrier(&copies.textures.each_ref().map(to_rest));
    }
    for texture in &copies.textures {
        list.keep(texture);
    }
    // The title's host textures outlive a release of theirs until the list has run.
    list.hold(Box::new([h0, h1, h2]));
    state.after_foreign(list);
    anchor.recency.copied();
    COPIED.fetch_add(1, Relaxed);
}

/// What the card's time in the hit distance's copy goes under.
const CARD_HIT: &str = "layer: DLSS ray reconstruction's copy of the hit distance";

/// Right behind a spatial filter's dispatch ([`hit_writer`], `crate::draw`):
/// `view` is the view its table has where it writes the hit distance. Its
/// blocks ([`hit_region`]) are copied into this frame's copy of ours by
/// `hitcopy.hlsl`, recorded into `list` between the waits of a read through
/// an unordered view (`crate::barriers::UNORDERED_READ_BEFORE`), the
/// title's texture left in the layout its dispatch wrote it in, and the
/// copy stamped. The title's next draw or dispatch sets its own state
/// again (`state`).
pub(crate) fn after_hit_writer(list: &HostList, state: &mut crate::draw::State, hash: &str, view: Option<View>) {
    if GIVEN_UP.get().is_some() {
        return;
    }
    let said = |why: String| {
        static SAID: AtomicBool = AtomicBool::new(false);
        if !SAID.swap(true, Relaxed) {
            tracing::info!(why, "Ray Reconstruction: a spatial filter's hit distance is not taken (said once)");
        }
    };
    let Some(View::Unordered(r, _, _)) = view else {
        said(format!("{hash}: its view is no unordered view of a texture object"));
        return;
    };
    let Some(theirs) = crate::resource::host_copy(r as This) else { return };
    // SAFETY: a live resource.
    let desc = unsafe { theirs.texture.GetDesc() };
    let render = crate::dlssrr::render_size();
    let plain = desc.Dimension == D3D12_RESOURCE_DIMENSION_TEXTURE2D && desc.DepthOrArraySize == 1;
    let format = hit_view_format(desc.Format).filter(|_| plain && hit_texture_fits((desc.Width, desc.Height), render));
    let Some(format) = format else {
        said(format!(
            "{hash}: its texture is {}x{} in format {}, not a float 2D texture of the render size {}x{} or a quarter of it",
            desc.Width, desc.Height, desc.Format.0, render[0], render[1]
        ));
        return;
    };
    let now = crate::dlss::render_frame();
    let source = theirs.texture.as_raw() as usize;
    let mut hit = held(&HIT_STATE);
    // A second writer in a frame: of the same texture, its tiles beside the
    // first's (the copy is taken again, whole); of another (the title's
    // glass or water reflections may have their own), not taken.
    if !takes_writer(&hit.stamps, now, hit.source, source) {
        static SAID: AtomicBool = AtomicBool::new(false);
        if !SAID.swap(true, Relaxed) {
            tracing::info!(
                hash,
                "Ray Reconstruction: a second spatial filter in a frame writes another texture; the frame's first is \
                 the hit distance (said once)"
            );
        }
        return;
    }
    let Some(host) = crate::host::host() else { return };
    let Some(pass) = pass(&host.device) else { return };
    let Some(pipeline) = pass.hit_pipeline(&host.device) else { return };
    let region = hit_region((desc.Width, desc.Height), render);
    let key = (u64::from(region[0]), region[1], 1, desc.Format.0);
    let ours = match hit.copy.as_ref().filter(|(_, k)| *k == key) {
        Some((t, _)) => t.clone(),
        None => {
            if !typed_load(&host.device, format) {
                said(format!("{hash}: format {} cannot be read through an unordered access view here", format.0));
                return;
            }
            // The distance alone, in the title's 16-bit float.
            let like = D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                Width: u64::from(region[0]),
                Height: region[1],
                DepthOrArraySize: 1,
                MipLevels: 1,
                Format: DXGI_FORMAT_R16_FLOAT,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
                ..Default::default()
            };
            let Some(made) = make_texture(&host.device, &like, "a copy of the hit distance") else { return };
            tracing::info!(
                size = format_args!("{}x{}", region[0], region[1]),
                of = format_args!("{}x{}", desc.Width, desc.Height),
                format = desc.Format.0,
                "Ray Reconstruction: a copy of the reflections' hit distance made"
            );
            hit.copy = Some((made.clone(), key));
            made
        }
    };
    let key = vec![(theirs.texture.as_raw() as usize, format.0), (ours.as_raw() as usize, DXGI_FORMAT_R16_FLOAT.0)];
    let slot = pass.views_for(&HIT_VIEWS, key, vec![theirs.texture.clone(), ours.clone()], |slot| {
        // SAFETY: live textures; a slot of our heap that no list reads
        // (`ViewSets`).
        unsafe {
            host.device.CreateUnorderedAccessView(&theirs.texture, None::<&ID3D12Resource>, Some(&uav_desc(format)), pass.at(slot, 5));
            host.device.CreateUnorderedAccessView(
                &ours,
                None::<&ID3D12Resource>,
                Some(&uav_desc(DXGI_FORMAT_R16_FLOAT)),
                pass.at(slot, 6),
            );
        }
    });
    crate::cardzones::own(list, CARD_HIT);
    #[cfg(feature = "diagnostics")]
    list.note_op(|| format!("Ray Reconstruction hit distance (ours): {hash}'s, read through an unordered view"));
    use crate::host::transition;
    crate::barriers::unordered_read(list, crate::barriers::UNORDERED_READ_BEFORE);
    let l = &list.list;
    // SAFETY: an open list; the title's texture, which the list holds, in
    // the layout its dispatch wrote it in through an unordered view, and
    // ours, which the list keeps, resting in [`REST`]; our heap, root
    // signature and pipeline, live as long as the process; two of the root
    // signature's constants.
    unsafe {
        l.ResourceBarrier(&[transition(&ours, REST, D3D12_RESOURCE_STATE_UNORDERED_ACCESS)]);
        l.SetDescriptorHeaps(&[Some(pass.views.clone())]);
        l.SetComputeRootSignature(&pass.root);
        l.SetPipelineState(pipeline);
        l.SetComputeRoot32BitConstants(0, 2, region.as_ptr().cast(), 0);
        l.SetComputeRootDescriptorTable(1, pass.table(slot));
        l.Dispatch(region[0].div_ceil(8), region[1].div_ceil(8), 1);
        l.ResourceBarrier(&[transition(&ours, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, REST)]);
    }
    crate::barriers::unordered_read(list, crate::barriers::UNORDERED_READ_AFTER);
    list.keep(&ours);
    list.hold(Box::new(theirs));
    state.after_foreign(list);
    hit.source = source;
    hit.stamps.anchored(now);
    hit.recency.copied();
    HIT_COPIED.fetch_add(1, Relaxed);
}

/// Whether a spatial filter's dispatch in frame `now` writing texture
/// `source` gives the frame's hit distance: the frame's first, or a later
/// one of the same texture as the copies made in it (`stamps`, from
/// `copied`), whose tiles are beside the first's.
fn takes_writer(stamps: &Stamps, now: u64, copied: usize, source: usize) -> bool {
    !stamps.stamped(now) || copied == source
}

/// A shader view of a texture's first level in `format`.
fn srv_desc(format: DXGI_FORMAT) -> D3D12_SHADER_RESOURCE_VIEW_DESC {
    D3D12_SHADER_RESOURCE_VIEW_DESC {
        Format: format,
        ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
        Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
        Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
            Texture2D: D3D12_TEX2D_SRV { MostDetailedMip: 0, MipLevels: 1, ..Default::default() },
        },
    }
}

/// A typed unordered access view of a texture's first level in `format`.
fn uav_desc(format: DXGI_FORMAT) -> D3D12_UNORDERED_ACCESS_VIEW_DESC {
    D3D12_UNORDERED_ACCESS_VIEW_DESC {
        Format: format,
        ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
        Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_UAV { MipSlice: 0, PlaneSlice: 0 } },
    }
}

/// Views in our heap, a ring of [`SLOTS`] slots of nine (the root
/// signature's table: five shader views, four unordered access views). A
/// site of ours (the G-buffer's copy, the hit distance's, the pass) writes a
/// slot's views once for the textures and formats they name and uses that
/// slot again while they are the same ([`ViewSets`]): no slot is written
/// while a list in the air may read it. Only a new set takes the next slot,
/// so the ring comes round to one only after [`SLOTS`] new sets (sizes or
/// textures changed that often), far more frames than are ever in the air.
const PASS_VIEWS: u32 = 9;
pub(crate) const SLOTS: u32 = 256;
const VIEWS: u32 = PASS_VIEWS * SLOTS;
/// Sets a site keeps: two, for a texture and its twin taking turns. Each
/// holds its textures, so after a size change the old set's stay in video
/// memory until a newer set pushes it out.
pub(crate) const KEPT_SETS: usize = 2;

/// A site's sets of views ([`VIEWS`]): what each names (texture, format),
/// the ring's count when its slot was taken, and its textures, held so
/// that none is released and another made at its address while it is kept.
#[derive(Default)]
pub(crate) struct ViewSets {
    sets: Vec<ViewSet>,
}

struct ViewSet {
    key: Vec<(usize, i32)>,
    taken: u32,
    _held: Vec<ID3D12Resource>,
}

impl ViewSets {
    /// None kept.
    pub(crate) const fn new() -> ViewSets {
        ViewSets { sets: Vec::new() }
    }

    /// The ring slot of the kept set naming `key`, unless the ring (its
    /// count `taken_now`) has come round to that slot since.
    pub(crate) fn find(&self, key: &[(usize, i32)], taken_now: u32) -> Option<u32> {
        self.sets.iter().find(|s| s.key == key && taken_now.wrapping_sub(s.taken) < SLOTS).map(|s| s.taken % SLOTS)
    }

    /// Keeps a set written into the slot the ring's count `taken` gave, with
    /// its textures; the oldest past [`KEPT_SETS`] goes.
    pub(crate) fn keep(&mut self, key: Vec<(usize, i32)>, taken: u32, held: Vec<ID3D12Resource>) {
        self.sets.retain(|s| s.key != key);
        self.sets.push(ViewSet { key, taken, _held: held });
        if self.sets.len() > KEPT_SETS {
            self.sets.remove(0);
        }
    }
}

/// The sites' sets: the G-buffer's copy, the hit distance's, the pass.
static ANCHOR_VIEWS: Mutex<ViewSets> = Mutex::new(ViewSets::new());
static HIT_VIEWS: Mutex<ViewSets> = Mutex::new(ViewSets::new());
static PASS_SETS: Mutex<ViewSets> = Mutex::new(ViewSets::new());

/// The guide textures at a render size, and their formats.
struct Outputs {
    size: [u32; 2],
    textures: [ID3D12Resource; 4],
    formats: [DXGI_FORMAT; 4],
}

/// What the pass records with: the heap of its views, the root signature,
/// the pipeline (made at its first pass, None if it could not be), the hit
/// distance's copy's (the same root signature), and the guide textures.
struct Pass {
    views: ID3D12DescriptorHeap,
    cpu: usize,
    gpu: u64,
    step: u32,
    next: AtomicU32,
    root: ID3D12RootSignature,
    pipeline: OnceLock<Option<ID3D12PipelineState>>,
    hit_pipeline: OnceLock<Option<ID3D12PipelineState>>,
    gbuffer_pipeline: OnceLock<Option<ID3D12PipelineState>>,
    outputs: Mutex<Option<Outputs>>,
}

// SAFETY: D3D12 objects are free-threaded.
unsafe impl Send for Pass {}
// SAFETY: as above.
unsafe impl Sync for Pass {}

fn pass(device: &ID3D12Device) -> Option<&'static Pass> {
    static PASS: OnceLock<Option<Pass>> = OnceLock::new();
    PASS.get_or_init(|| Pass::new(device).map_err(|e| give_up(format!("its heap or root signature ({e})"))).ok())
        .as_ref()
}

impl Pass {
    fn new(device: &ID3D12Device) -> windows::core::Result<Pass> {
        let kind = D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
        // t0 to t4, then u0 to u3.
        let ranges = [
            D3D12_DESCRIPTOR_RANGE {
                RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
                NumDescriptors: 5,
                BaseShaderRegister: 0,
                RegisterSpace: 0,
                OffsetInDescriptorsFromTableStart: 0,
            },
            D3D12_DESCRIPTOR_RANGE {
                RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_UAV,
                NumDescriptors: 4,
                BaseShaderRegister: 0,
                RegisterSpace: 0,
                OffsetInDescriptorsFromTableStart: 5,
            },
        ];
        let params = [
            crate::host::root_param_constants(0, CONSTANTS),
            D3D12_ROOT_PARAMETER {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
                Anonymous: D3D12_ROOT_PARAMETER_0 {
                    DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE {
                        NumDescriptorRanges: ranges.len() as u32,
                        pDescriptorRanges: ranges.as_ptr(),
                    },
                },
                ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            },
        ];
        let desc = D3D12_ROOT_SIGNATURE_DESC {
            NumParameters: params.len() as u32,
            pParameters: params.as_ptr(),
            NumStaticSamplers: 0,
            pStaticSamplers: std::ptr::null(),
            Flags: D3D12_ROOT_SIGNATURE_FLAG_NONE,
        };
        // SAFETY: the description points at the live parameters and ranges;
        // the blob's bytes are used before it is dropped; plain heap
        // creation and queries.
        unsafe {
            let mut blob: Option<windows::Win32::Graphics::Direct3D::ID3DBlob> = None;
            D3D12SerializeRootSignature(&desc, D3D_ROOT_SIGNATURE_VERSION_1, &mut blob, None)?;
            let blob = blob.ok_or_else(windows::core::Error::empty)?;
            let bytes = std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize());
            let root: ID3D12RootSignature = device.CreateRootSignature(0, bytes)?;
            let views: ID3D12DescriptorHeap = device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                Type: kind,
                NumDescriptors: VIEWS,
                Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                NodeMask: 0,
            })?;
            Ok(Pass {
                cpu: views.GetCPUDescriptorHandleForHeapStart().ptr,
                gpu: views.GetGPUDescriptorHandleForHeapStart().ptr,
                step: device.GetDescriptorHandleIncrementSize(kind),
                views,
                next: AtomicU32::new(0),
                root,
                pipeline: OnceLock::new(),
                hit_pipeline: OnceLock::new(),
                gbuffer_pipeline: OnceLock::new(),
                outputs: Mutex::new(None),
            })
        }
    }

    fn pipeline(&self, device: &ID3D12Device) -> Option<&ID3D12PipelineState> {
        self.pipeline
            .get_or_init(|| self.compiled(device, SHADER).map_err(|e| give_up(format!("its pipeline ({e})"))).ok())
            .as_ref()
    }

    /// The hit distance's copy's pipeline: None if it could not be made,
    /// said once (the guides go on without a hit distance).
    fn hit_pipeline(&self, device: &ID3D12Device) -> Option<&ID3D12PipelineState> {
        self.hit_pipeline
            .get_or_init(|| {
                self.compiled(device, HIT_SHADER)
                    .map_err(|e| {
                        tracing::warn!("Ray Reconstruction: the hit distance's copy could not be made, none is given ({e})");
                    })
                    .ok()
            })
            .as_ref()
    }

    /// The G-buffer's copy's pipeline: None if it could not be made (the
    /// guides are given up).
    fn gbuffer_pipeline(&self, device: &ID3D12Device) -> Option<&ID3D12PipelineState> {
        self.gbuffer_pipeline
            .get_or_init(|| {
                self.compiled(device, GBUFFER_SHADER).map_err(|e| give_up(format!("the G-buffer copy's pipeline ({e})"))).ok()
            })
            .as_ref()
    }

    /// A compute pipeline of `source`'s `main` on the root signature.
    fn compiled(&self, device: &ID3D12Device, source: &str) -> windows::core::Result<ID3D12PipelineState> {
        use windows::core::s;
        let code = crate::host::compile(source, s!("main"), s!("cs_5_1"))?;
        // SAFETY: the description points at the live code and root
        // signature through the call.
        unsafe {
            device.CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(&self.root),
                CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                ..Default::default()
            })
        }
    }

    /// The first view's index of the slot holding the views of `key` for a
    /// site (`sets`): a kept set's, or the ring's next slot with the views
    /// written by `write` (given that index) and kept with `keep`, the
    /// textures they name.
    fn views_for(
        &self,
        sets: &Mutex<ViewSets>,
        key: Vec<(usize, i32)>,
        keep: Vec<ID3D12Resource>,
        write: impl FnOnce(u32),
    ) -> u32 {
        let mut sets = held(sets);
        if let Some(slot) = sets.find(&key, self.next.load(Relaxed)) {
            return slot * PASS_VIEWS;
        }
        let taken = self.next.fetch_add(1, Relaxed);
        let slot = taken % SLOTS * PASS_VIEWS;
        write(slot);
        sets.keep(key, taken, keep);
        slot
    }

    /// The view `at` of slot `slot`, to write.
    fn at(&self, slot: u32, at: u32) -> D3D12_CPU_DESCRIPTOR_HANDLE {
        D3D12_CPU_DESCRIPTOR_HANDLE { ptr: self.cpu + ((slot + at) * self.step) as usize }
    }

    /// Slot `slot` as the root signature's table.
    fn table(&self, slot: u32) -> D3D12_GPU_DESCRIPTOR_HANDLE {
        D3D12_GPU_DESCRIPTOR_HANDLE { ptr: self.gpu + u64::from(slot * self.step) }
    }

    /// The guide textures for a render size: the ones there are if they
    /// have it, else new ones.
    fn outputs(&self, device: &ID3D12Device, size: [u32; 2]) -> Option<([ID3D12Resource; 4], [DXGI_FORMAT; 4])> {
        let mut outputs = held(&self.outputs);
        if let Some(o) = outputs.as_ref().filter(|o| o.size == size) {
            return Some((o.textures.clone(), o.formats));
        }
        // Three channels, linear (G-3.4.1, 3.4.2); the normals in 16-bit
        // floats with the roughness (G-3.4.3, 3.4.4).
        let albedo = if crate::sharpen::usable(device, DXGI_FORMAT_R11G11B10_FLOAT) {
            DXGI_FORMAT_R11G11B10_FLOAT
        } else {
            DXGI_FORMAT_R16G16B16A16_FLOAT
        };
        // The hit distance in a 16-bit float (G-3.4.9).
        let formats = [albedo, albedo, DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_FORMAT_R16_FLOAT];
        let mut textures = Vec::with_capacity(4);
        let whats = ["the diffuse albedo guide", "the specular albedo guide", "the normals guide", "the hit distance guide"];
        for (format, what) in formats.iter().zip(whats) {
            let desc = D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                Width: u64::from(size[0].max(1)),
                Height: size[1].max(1),
                DepthOrArraySize: 1,
                MipLevels: 1,
                Format: *format,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
                ..Default::default()
            };
            textures.push(make_texture(device, &desc, what)?);
        }
        let textures: [ID3D12Resource; 4] = textures.try_into().ok()?;
        tracing::info!(
            size = format_args!("{}x{}", size[0], size[1]),
            albedo_format = albedo.0,
            "Ray Reconstruction: guide buffers made for the render size"
        );
        *outputs = Some(Outputs { size, textures: textures.clone(), formats });
        Some((textures, formats))
    }
}

/// What the card's time in the pass goes under (`crate::cardzones`).
const CARD_PASS: &str = "layer: DLSS ray reconstruction's guide buffers";

/// The camera for the pass: the shader's axes and ray slopes from the
/// dispatch's world-to-view and view-to-clip ([`crate::dlssfg::view_matrices`]).
fn camera_constants(constants: &mut Constants, from_world: &[[f32; 4]; 4], to_clip: &[[f32; 4]; 4]) {
    // The world-to-view rotation's columns are the camera's axes in the world.
    let column = |j: usize| [from_world[0][j], from_world[1][j], from_world[2][j], 0.0];
    constants.right = column(0);
    constants.up = column(1);
    constants.back = column(2);
    constants.ray_scale = [1.0 / to_clip[0][0], 1.0 / to_clip[1][1]];
    constants.flags |= F_CAMERA;
}

/// At the upscaler's dispatch: the pass recorded into `list` for a render
/// size of `render`, from this frame's copies (or the frame before's, once)
/// and the dispatch's depth (`depth`, the host texture, readable by
/// shaders; `depth_inverted`: near 1, far 0), with the camera's matrices
/// where there are some; and its textures. None: no copy for this frame,
/// or the guides were given up. The title's next draw or dispatch sets its
/// own state again.
pub(crate) fn record(
    list: &HostList,
    state: &mut crate::draw::State,
    render: [u32; 2],
    depth: *mut c_void,
    depth_inverted: bool,
    camera: Option<&([[f32; 4]; 4], [[f32; 4]; 4])>,
) -> Option<Guides> {
    if GIVEN_UP.get().is_some() {
        return None;
    }
    // The frame's hit distance, as its G-buffer's copy (both counted at
    // every upscaler dispatch).
    let hit = {
        let mut hit = held(&HIT_STATE);
        match hit.recency.take() {
            Take::None => None,
            Take::Fresh | Take::Late => hit.copy.as_ref().map(|(t, _)| t.clone()),
        }
    };
    let (copies, late) = {
        let mut anchor = held(&ANCHOR_STATE);
        let late = match anchor.recency.take() {
            Take::None => return None,
            Take::Late => true,
            Take::Fresh => false,
        };
        (anchor.copies.clone()?, late)
    };
    // SAFETY: the host texture of the dispatch's depth, alive through this call.
    let Some(depth) = (unsafe { ID3D12Resource::from_raw_borrowed(&depth) }) else {
        static SAID: AtomicBool = AtomicBool::new(false);
        if !SAID.swap(true, Relaxed) {
            tracing::info!("Ray Reconstruction: an upscaler dispatch without a depth texture has no guides (said once)");
        }
        return None;
    };
    let host = crate::host::host()?;
    let pass = pass(&host.device)?;
    let pipeline = pass.pipeline(&host.device)?;
    let (outputs, formats) = pass.outputs(&host.device, render)?;
    let mut constants = Constants { size: render, depth_ratio: 0.05, ..Default::default() };
    if depth_inverted {
        constants.flags |= F_DEPTH_INVERTED;
    }
    if let Some((from_world, to_clip)) = camera {
        camera_constants(&mut constants, from_world, to_clip);
    }
    if hit.is_some() {
        constants.flags |= F_HIT;
    }
    // SAFETY: a live resource.
    let depth_format = crate::mvfg::read_format(unsafe { depth.GetDesc() }.Format);
    // (A float format: checked at the copy.)
    let hit_format = hit.as_ref().map_or(DXGI_FORMAT_R32G32B32A32_FLOAT, |t| {
        // SAFETY: a live resource.
        hit_view_format(unsafe { t.GetDesc() }.Format).unwrap_or(DXGI_FORMAT_R16G16B16A16_FLOAT)
    });
    let raw = |t: &ID3D12Resource| t.as_raw() as usize;
    let mut key: Vec<(usize, i32)> = copies.textures.iter().map(|t| (raw(t), COPY_FORMAT.0)).collect();
    key.push((raw(depth), depth_format.0));
    key.push((hit.as_ref().map_or(0, raw), hit_format.0));
    key.extend(outputs.iter().zip(formats).map(|(t, f)| (raw(t), f.0)));
    let keep = copies.textures.iter().chain(Some(depth)).chain(&hit).chain(&outputs).cloned().collect();
    let slot = pass.views_for(&PASS_SETS, key, keep, |slot| {
        let cpu = |at: u32| pass.at(slot, at);
        // SAFETY: live textures; slots of our heap that no list reads
        // (`ViewSets`).
        unsafe {
            for (k, texture) in copies.textures.iter().enumerate() {
                host.device.CreateShaderResourceView(texture, Some(&srv_desc(COPY_FORMAT)), cpu(k as u32));
            }
            host.device.CreateShaderResourceView(depth, Some(&srv_desc(depth_format)), cpu(3));
            match &hit {
                Some(texture) => host.device.CreateShaderResourceView(texture, Some(&srv_desc(hit_format)), cpu(4)),
                // A null view: the shader reads none (`F_HIT`).
                None => host.device.CreateShaderResourceView(None, Some(&srv_desc(hit_format)), cpu(4)),
            }
            for (k, (texture, format)) in outputs.iter().zip(formats).enumerate() {
                host.device.CreateUnorderedAccessView(texture, None::<&ID3D12Resource>, Some(&uav_desc(format)), cpu(5 + k as u32));
            }
        }
    });
    use crate::host::transition;
    let to_write = |t: &ID3D12Resource| transition(t, REST, D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
    let to_rest = |t: &ID3D12Resource| transition(t, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, REST);
    crate::cardzones::own(list, CARD_PASS);
    #[cfg(feature = "diagnostics")]
    list.note_op(|| "Ray Reconstruction guide buffers (ours): from the G-buffer's copies and the depth".to_owned());
    let l = &list.list;
    // SAFETY: an open list; our textures, which the list keeps, and the
    // dispatch's depth, live; our heap, root signature and pipeline, live as
    // long as the process; constants of the root signature's count.
    unsafe {
        l.ResourceBarrier(&outputs.each_ref().map(to_write));
        l.SetDescriptorHeaps(&[Some(pass.views.clone())]);
        l.SetComputeRootSignature(&pass.root);
        l.SetPipelineState(pipeline);
        l.SetComputeRoot32BitConstants(0, CONSTANTS, (&raw const constants).cast(), 0);
        l.SetComputeRootDescriptorTable(1, pass.table(slot));
        l.Dispatch(render[0].div_ceil(8), render[1].div_ceil(8), 1);
        l.ResourceBarrier(&outputs.each_ref().map(to_rest));
    }
    for texture in outputs.iter().chain(&copies.textures).chain(&hit) {
        list.keep(texture);
    }
    state.after_foreign(list);
    Some(Guides {
        diffuse: outputs[0].as_raw(),
        specular: outputs[1].as_raw(),
        normals_roughness: outputs[2].as_raw(),
        hit_distance: hit.is_some().then(|| outputs[3].as_raw()),
        late,
    })
}

#[cfg(test)]
mod tests {
    use super::{
        Constants, Recency, Stamps, Take, anchor_entries, gbuffer_view, hit_region, hit_texture_fits, hit_view_format, hit_writer,
        takes_writer,
    };

    #[test]
    fn only_a_float_hit_distance_is_read() {
        use windows::Win32::Graphics::Dxgi::Common::*;
        for (given, read) in [
            (DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_FORMAT_R16G16B16A16_FLOAT),
            (DXGI_FORMAT_R16G16B16A16_TYPELESS, DXGI_FORMAT_R16G16B16A16_FLOAT),
            (DXGI_FORMAT_R32G32B32A32_FLOAT, DXGI_FORMAT_R32G32B32A32_FLOAT),
            (DXGI_FORMAT_R32G32B32A32_TYPELESS, DXGI_FORMAT_R32G32B32A32_FLOAT),
            (DXGI_FORMAT_R32_FLOAT, DXGI_FORMAT_R32_FLOAT),
            (DXGI_FORMAT_R16_FLOAT, DXGI_FORMAT_R16_FLOAT),
        ] {
            assert_eq!(hit_view_format(given), Some(read), "{given:?}");
        }
        for refused in [DXGI_FORMAT_R32G32B32A32_UINT, DXGI_FORMAT_R16G16B16A16_UINT, DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_R32_UINT] {
            assert_eq!(hit_view_format(refused), None, "{refused:?}");
        }
    }

    #[test]
    fn the_hit_distance_copy_covers_the_blocks_of_the_render_size() {
        // A render-size texture: its top left quarter, each side half the
        // render's rounded up (the last block of an odd side).
        assert_eq!(hit_region((1488, 832), [1488, 832]), [744, 416]);
        assert_eq!(hit_region((1489, 833), [1489, 833]), [745, 417]);
        // A quarter-size one: all of it, rounded either way.
        assert_eq!(hit_region((744, 416), [1488, 832]), [744, 416]);
        assert_eq!(hit_region((744, 416), [1489, 833]), [744, 416]);
        assert_eq!(hit_region((745, 417), [1489, 833]), [745, 417]);
    }

    #[test]
    fn the_hit_distance_comes_from_a_render_size_or_quarter_size_texture() {
        // The filter writes one texel per 2x2 block at the block's place: in
        // the title's texture of the render size (as it is, 1488x832 at
        // 1488x832), its top left quarter; or a quarter-size one whole.
        assert!(hit_texture_fits((1488, 832), [1488, 832]));
        assert!(hit_texture_fits((744, 416), [1488, 832]));
        // An odd render side rounds either way.
        assert!(hit_texture_fits((745, 417), [1489, 833]));
        assert!(hit_texture_fits((744, 416), [1489, 833]));
        assert!(!hit_texture_fits((372, 208), [1488, 832]));
        assert!(!hit_texture_fits((2560, 1440), [1488, 832]));
        assert!(!hit_texture_fits((744, 416), [0, 0]));
    }

    #[test]
    fn a_second_hit_distance_writer_in_a_frame_is_taken_only_for_the_same_texture() {
        let mut s = Stamps::default();
        // The frame's first, of any texture.
        assert!(takes_writer(&s, 5, 0, 0xa));
        s.anchored(5);
        // A second of the same texture (its tiles beside the first's): taken
        // again; of another: not.
        assert!(takes_writer(&s, 5, 0xa, 0xa));
        assert!(!takes_writer(&s, 5, 0xa, 0xb));
        // The next frame's first, of any texture.
        assert!(takes_writer(&s, 6, 0xa, 0xb));
    }

    #[test]
    fn the_hit_distance_is_taken_from_both_spatial_filters() {
        // sr_denoising:CS_SpatialFilter and _Std: u32, user data 5's table
        // (root parameter 1), dword 80.
        assert_eq!(hit_writer("ff6fdf23ce0b9048"), Some((1, 10)));
        assert_eq!(hit_writer("63381c3250b287fa"), Some((1, 10)));
        assert_eq!(hit_writer("71883e40620a567a"), None);
        assert_eq!(hit_writer(""), None);
    }

    #[test]
    fn the_sky_has_the_largest_half_float_as_hit_distance() {
        // G-3.4.9: FP16's largest (the shader's SKY_HIT_DISTANCE).
        assert!(super::SHADER.contains("static const float SKY_HIT_DISTANCE = 65504.0;"));
    }

    #[test]
    fn the_anchor_is_the_material_classing_by_its_hash() {
        assert_eq!(anchor_entries("f0c91b4d2578f5bf"), Some((0, [73, 146, 94])));
        assert_eq!(anchor_entries("F0C91B4D2578F5BF"), Some((0, [73, 146, 94])));
        assert_eq!(anchor_entries("f0c91b4d2578f5bf0123"), Some((0, [73, 146, 94])));
        // The lighting combine reads no G-buffer; a short or other hash is none.
        assert_eq!(anchor_entries("ab619d0b7b7684d2"), None);
        assert_eq!(anchor_entries("f0c91b4d"), None);
        assert_eq!(anchor_entries(""), None);
    }

    #[test]
    fn a_copy_recorded_since_the_last_upscaler_dispatch_is_fresh() {
        let mut r = Recency::default();
        r.copied();
        assert_eq!(r.take(), Take::Fresh);
        r.copied();
        assert_eq!(r.take(), Take::Fresh);
    }

    #[test]
    fn a_copy_is_the_frames_until_three_upscaler_dispatches_had_none() {
        // The title records a frame's lists on several threads across the
        // frame's start: an upscaler dispatch may be recorded before its
        // frame's copy, or two in a row with no copy between them; the
        // card's order still makes the one copy the frame's.
        let mut r = Recency::default();
        r.copied();
        assert_eq!(r.take(), Take::Fresh);
        assert_eq!(r.take(), Take::Late);
        assert_eq!(r.take(), Take::Late);
        // Three in a row with none: a frame with no G-buffer (a menu).
        assert_eq!(r.take(), Take::None);
        assert_eq!(r.take(), Take::None);
        // Copies again: the next is the frame's.
        r.copied();
        r.copied();
        assert_eq!(r.take(), Take::Fresh);
    }

    #[test]
    fn no_copy_yet_is_none() {
        let mut r = Recency::default();
        assert_eq!(r.take(), Take::None);
        assert_eq!(r.take(), Take::None);
    }

    #[test]
    fn the_constants_are_laid_out_as_the_shaders_cbuffer() {
        use std::mem::offset_of;
        // guides.hlsl: uint2 size; uint flags; float depth_ratio;
        // float4 right, up, back; float2 ray_scale; float2 pad.
        assert_eq!(offset_of!(Constants, size), 0);
        assert_eq!(offset_of!(Constants, flags), 8);
        assert_eq!(offset_of!(Constants, right), 16);
        assert_eq!(offset_of!(Constants, up), 32);
        assert_eq!(offset_of!(Constants, back), 48);
        assert_eq!(offset_of!(Constants, ray_scale), 64);
        assert_eq!(size_of::<Constants>(), 80);
        let hlsl = super::SHADER;
        for name in ["uint2 size", "uint flags", "float depth_ratio", "float4 right", "float4 up", "float4 back", "float2 ray_scale"] {
            assert!(hlsl.contains(name), "{name}");
        }
    }

    /// The RR guide's appendix (`EnvBRDFApprox2`), written again from its
    /// text, with three values worked out apart from it (float64).
    fn env_brdf_approx2(specular: [f32; 3], alpha: f32, nov: f32) -> [f32; 3] {
        let nov = nov.abs();
        let x = [1.0, nov, nov * nov, nov * nov * nov];
        let y = [1.0, alpha, alpha * alpha, alpha * alpha * alpha];
        // float2x2 / float3x3 rows, mul(M, v): each row dotted with v.
        let m2x2 = |m: [f32; 4], v: [f32; 2]| [m[0] * v[0] + m[1] * v[1], m[2] * v[0] + m[3] * v[1]];
        let m3x3 = |m: [f32; 9], v: [f32; 3]| {
            [0, 1, 2].map(|r| m[r * 3] * v[0] + m[r * 3 + 1] * v[1] + m[r * 3 + 2] * v[2])
        };
        let dot2 = |a: [f32; 2], b: [f32; 2]| a[0] * b[0] + a[1] * b[1];
        let dot3 = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let m1 = [0.99044, -1.28514, 1.29678, -0.755907];
        let m2 = [1.0, 2.92338, 59.4188, 20.3225, -27.0302, 222.592, 121.563, 626.13, 316.627];
        let m3 = [0.0365463, 3.32707, 9.0632, -9.04756];
        let m4 = [1.0, 3.59685, -1.36772, 9.04401, -16.3174, 9.22949, 5.56589, 19.7886, -20.2123];
        let mut bias = dot2(m2x2(m1, [x[0], x[1]]), [y[0], y[1]]) / dot3(m3x3(m2, [x[0], x[1], x[3]]), [y[0], y[1], y[3]]);
        let scale = dot2(m2x2(m3, [x[0], x[1]]), [y[0], y[1]]) / dot3(m3x3(m4, [x[0], x[2], x[3]]), [y[0], y[1], y[3]]);
        bias *= (specular[1] * 50.0).clamp(0.0, 1.0);
        specular.map(|s| s * scale.max(0.0) + bias.max(0.0))
    }

    #[test]
    fn the_specular_albedo_formula_gives_the_values_worked_out_apart() {
        let close = |got: [f32; 3], want: [f32; 3]| {
            got.iter().zip(want).all(|(g, w)| (g - w).abs() < 2e-5)
        };
        let got = env_brdf_approx2([0.04; 3], 0.25, 1.0);
        assert!(close(got, [0.035462; 3]), "{got:?}");
        let got = env_brdf_approx2([0.04; 3], 0.5, 0.2);
        assert!(close(got, [0.059620; 3]), "{got:?}");
        let got = env_brdf_approx2([1.0, 0.77, 0.34], 0.01, 1.0);
        assert!(close(got, [1.035422, 0.797275, 0.352044]), "{got:?}");
        // The shader has the same matrices, digit for digit.
        for literal in ["0.99044", "-1.28514", "1.29678", "-0.755907", "2.92338", "59.4188", "20.3225", "-27.0302",
            "222.592", "121.563", "626.13", "316.627", "0.0365463", "3.32707", "9.0632", "-9.04756", "3.59685",
            "-1.36772", "9.04401", "-16.3174", "9.22949", "5.56589", "19.7886", "-20.2123"]
        {
            assert!(super::SHADER.contains(literal), "{literal}");
        }
    }

    /// The system's compiler takes the pass as the layer compiles it at its
    /// first use (cs_5_1, `crate::host::compile`).
    #[cfg(windows)]
    #[test]
    fn the_guide_shader_compiles() {
        use windows::core::s;
        let code = crate::host::compile(super::SHADER, s!("main"), s!("cs_5_1"));
        assert!(code.as_ref().is_ok_and(|c| !c.is_empty()), "{:?}", code.err());
    }

    /// As the pass: the hit distance's copy.
    #[cfg(windows)]
    #[test]
    fn the_hit_distance_copy_shader_compiles() {
        use windows::core::s;
        let code = crate::host::compile(super::HIT_SHADER, s!("main"), s!("cs_5_1"));
        assert!(code.as_ref().is_ok_and(|c| !c.is_empty()), "{:?}", code.err());
    }

    #[test]
    fn only_eight_bit_rgba_g_buffer_targets_are_read() {
        // Read as stored (no sRGB decode): its bytes are copied as they are.
        use windows::Win32::Graphics::Dxgi::Common::*;
        for f in [DXGI_FORMAT_R8G8B8A8_TYPELESS, DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_R8G8B8A8_UNORM_SRGB] {
            assert_eq!(gbuffer_view(f), Some(DXGI_FORMAT_R8G8B8A8_UNORM));
        }
        for f in [DXGI_FORMAT_B8G8R8A8_TYPELESS, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_B8G8R8A8_UNORM_SRGB] {
            assert_eq!(gbuffer_view(f), Some(DXGI_FORMAT_B8G8R8A8_UNORM));
        }
        for f in [DXGI_FORMAT_R10G10B10A2_UNORM, DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_FORMAT_R8G8B8A8_UINT] {
            assert_eq!(gbuffer_view(f), None, "{f:?}");
        }
    }

    /// As the pass: the G-buffer's copy.
    #[cfg(windows)]
    #[test]
    fn the_g_buffer_copy_shader_compiles() {
        use windows::core::s;
        let code = crate::host::compile(super::GBUFFER_SHADER, s!("main"), s!("cs_5_1"));
        assert!(code.as_ref().is_ok_and(|c| !c.is_empty()), "{:?}", code.err());
    }

    #[test]
    fn a_set_of_views_is_written_once_and_its_slot_used_while_it_is_kept() {
        use super::{SLOTS, ViewSets};
        let a = vec![(0x10, 28), (0x20, 28)];
        let b = vec![(0x30, 10)];
        let mut sets = ViewSets::default();
        // None kept: written (the ring's 5th slot taken).
        assert_eq!(sets.find(&a, 5), None);
        sets.keep(a.clone(), 5, Vec::new());
        // The same textures and formats: its slot, nothing written.
        assert_eq!(sets.find(&a, 6), Some(5 % SLOTS));
        // Another format of one of them, or other textures: written.
        assert_eq!(sets.find(&[(0x10, 27), (0x20, 28)], 6), None);
        assert_eq!(sets.find(&b, 6), None);
        // Two sets taking turns (a texture and its twin): both kept.
        sets.keep(b.clone(), 6, Vec::new());
        assert_eq!(sets.find(&a, 7), Some(5));
        assert_eq!(sets.find(&b, 7), Some(6));
        // Once the ring has come round to its slot, it is not used again.
        assert_eq!(sets.find(&a, 5 + SLOTS), None);
        assert_eq!(sets.find(&b, 5 + SLOTS), Some(6));
    }

    #[test]
    fn only_the_last_few_sets_are_kept() {
        use super::{KEPT_SETS, ViewSets};
        let mut sets = ViewSets::default();
        for k in 0..=KEPT_SETS {
            sets.keep(vec![(k, 0)], k as u32, Vec::new());
        }
        // The oldest is let go (its textures with it).
        assert_eq!(sets.find(&[(0, 0)], KEPT_SETS as u32 + 1), None);
        assert_eq!(sets.find(&[(KEPT_SETS, 0)], KEPT_SETS as u32 + 1), Some(KEPT_SETS as u32));
    }
}
