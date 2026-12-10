//! The depth of field's composite moved behind the upscaler where DLSS
//! (Super Resolution or Ray Reconstruction) upscales. NVIDIA's guides want
//! depth of field after the upscaler (the RR guide, 3.1: "absolutely"),
//! and the title blends its blur onto the scene's colour at the render
//! size before it (`PS_CompositeIndirectDrawBlend`, [`BLEND_COMPOSITE`];
//! seen in game 2026-12-09, the only composite gameplay ran).
//!
//! At the composite's indirect draw (`crate::draw`) into the picture the
//! last DLSS dispatch upscaled ([`note_upscaler`], [`moves`]), with a
//! pipeline whose draws can be recorded again (its blend `out = S + dst *
//! T` with S and T from the source alone, no depth or stencil written:
//! `HostPipeline::redrawable`), its render target is swapped for two
//! layers of ours of the target's size and format, the first holding 0 and
//! the second K ([`keep_value`]), and the draw is recorded into each: the
//! scene's colour stays sharp for the upscaler. The first layer then holds
//! S and the second S + K T ([`recovered`]); K large on float targets keeps
//! T's rounding small against a bright S (an 11-bit float rounds S + T in
//! steps of a 64th of it). Behind the upscaler's evaluation (`crate::dlss`),
//! `after.hlsl` puts them over the upscaled picture, `out = S + out * T`,
//! both read with bilinear filtering where the output pixel's point stands
//! in the jittered render (its render position plus the jitter offset,
//! which DLSS takes in the motion vectors' directions: a render pixel's
//! centre shows the unjittered point the offset before it,
//! [`Constants::of`]), and sets the layers to 0 and K again. Every exit of
//! a DLSS dispatch sets them so ([`reset`]); only a dispatch that
//! evaluated, of the picture the layers were drawn for, puts them over
//! it ([`Pair`]). The card runs a frame's composite before its upscaler
//! and the next frame's after it (both on the graphics queue), so one pair
//! of layers serves whatever order the lists are recorded in. New layers
//! are set in the list that made them, which another list sent ahead may
//! not see: the first upscaler dispatch after they are made only resets
//! them (that frame has no depth of field).
//!
//! What the title's composite does (its ISA, `DEVELOPMENT.md` section 6):
//! the circle of confusion from depth, the blur's own radius, and the
//! blurred colour sampled with a cubic B-spline, offset in strongly blurred
//! areas by a blue noise that changes every frame for the title's
//! depth-of-field-aware temporal resolve. That dither stays in the layers
//! (the shader is the title's); with the composite behind the upscaler it
//! is no longer upscaled with the picture.
//!
//! With the title's own anti-aliasing or FSR, nothing here runs. A failure
//! that will not change gives the move up for the run, said once: the
//! title's composite is drawn as it is from then on.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::Interface;

use crate::host::HostList;

/// The composite moved: `PS_CompositeIndirectDrawBlend_b2bfd10d`, the
/// first 16 digits of its container's hash as the layer prints it.
pub(crate) const BLEND_COMPOSITE: &str = "456f02b52910aabc";

/// The pass's source, compiled at its first use: `main` composes, `clear`
/// sets the layers again.
pub(crate) const SHADER: &str = include_str!("after.hlsl");

/// The state the layers rest in between lists: read by the pass.
const REST: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE;

/// Why the move was given up for the run.
static GIVEN_UP: OnceLock<String> = OnceLock::new();

fn give_up(why: String) {
    if GIVEN_UP.set(why.clone()).is_ok() {
        tracing::warn!("depth of field: no longer moved behind the upscaler; the title's composite runs as it is: {why}");
    }
}

fn held<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// The switch (`larp_game` setting `dof_after_dlss`): on by default.
static ASKED: AtomicBool = AtomicBool::new(true);

/// Asks for the composite behind the upscaler (on) or where the title
/// draws it (off). Off, the layers are let go at the next upscaler
/// dispatch, once they have been put over its picture.
pub(crate) fn ask(on: bool) {
    ASKED.store(on, Relaxed);
}

/// The switch ([`ask`]).
pub(crate) fn asked() -> bool {
    ASKED.load(Relaxed)
}

/// Whether `hash` (as the layer prints a program) is the composite moved.
pub(crate) fn is_moved_program(hash: &str) -> bool {
    hash.get(..16).is_some_and(|h| h.eq_ignore_ascii_case(BLEND_COMPOSITE))
}

/// The title object of the picture the last DLSS dispatch upscaled (its
/// colour input); 0 after an FSR dispatch, or none yet.
static UPSCALED: AtomicUsize = AtomicUsize::new(0);

/// At each upscaler dispatch (`crate::dlss`): the title object of the
/// colour DLSS upscales, or 0 where FSR answers.
pub(crate) fn note_upscaler(colour: usize) {
    UPSCALED.store(colour, Relaxed);
}

/// Whether a draw of the pixel program `hash` into title texture `target`
/// is to go into the layers now: the composite, into the picture the last
/// DLSS dispatch upscaled, DLSS answering the title's upscaler, not given
/// up. (A second view's composite, the title's own anti-aliasing and FSR
/// draw it as it is.)
pub(crate) fn moves(hash: &str, target: usize) -> bool {
    is_moved_program(hash)
        && asked()
        && GIVEN_UP.get().is_none()
        && target != 0
        && UPSCALED.load(Relaxed) == target
        && crate::dlss::upscaler() == crate::dlss::DLSS
}

/// What a pixel becomes under a blend `out = S + dst * T` recovered from
/// the layers: `l0` the blend over 0 (S), `l1` over `k` (S + k T). The
/// pass's `main` does this per channel (`after.hlsl`).
#[cfg(test)]
pub(crate) fn recovered(dst: f32, l0: f32, l1: f32, k: f32) -> f32 {
    l0 + dst * (l1 - l0) / k
}

/// What the second layer holds where nothing was drawn: 256 on a float
/// target (T read from S + 256 T, so its rounding is a 256th of S's), 1 on
/// any other (a normalised one holds no more).
pub(crate) fn keep_value(format: DXGI_FORMAT) -> f32 {
    match format {
        DXGI_FORMAT_R11G11B10_FLOAT
        | DXGI_FORMAT_R16G16B16A16_FLOAT
        | DXGI_FORMAT_R32G32B32A32_FLOAT
        | DXGI_FORMAT_R32G32B32_FLOAT
        | DXGI_FORMAT_R16G16_FLOAT
        | DXGI_FORMAT_R32G32_FLOAT
        | DXGI_FORMAT_R16_FLOAT
        | DXGI_FORMAT_R32_FLOAT => 256.0,
        _ => 1.0,
    }
}

/// The format a texture of `format` is read or written through: itself if
/// typed; a typeless 16- or 32-bit float RGBA one as floats; none for any
/// other typeless one.
pub(crate) fn output_view_format(format: DXGI_FORMAT) -> Option<DXGI_FORMAT> {
    match format {
        DXGI_FORMAT_R16G16B16A16_TYPELESS => Some(DXGI_FORMAT_R16G16B16A16_FLOAT),
        DXGI_FORMAT_R32G32B32A32_TYPELESS => Some(DXGI_FORMAT_R32G32B32A32_FLOAT),
        DXGI_FORMAT_R32G32B32_TYPELESS
        | DXGI_FORMAT_R32G32_TYPELESS
        | DXGI_FORMAT_R32G8X24_TYPELESS
        | DXGI_FORMAT_R10G10B10A2_TYPELESS
        | DXGI_FORMAT_R8G8B8A8_TYPELESS
        | DXGI_FORMAT_R16G16_TYPELESS
        | DXGI_FORMAT_R32_TYPELESS
        | DXGI_FORMAT_R24G8_TYPELESS
        | DXGI_FORMAT_R8G8_TYPELESS
        | DXGI_FORMAT_R16_TYPELESS
        | DXGI_FORMAT_R8_TYPELESS
        | DXGI_FORMAT_B8G8R8A8_TYPELESS
        | DXGI_FORMAT_B8G8R8X8_TYPELESS
        | DXGI_FORMAT_UNKNOWN => None,
        f => Some(f),
    }
}

/// Whether a layer pair is to be put over the picture at an upscaler
/// dispatch: `target` the title object it was drawn for, `ready` whether an
/// upscaler dispatch has reset it since it was made.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pair {
    target: usize,
    ready: bool,
}

impl Pair {
    /// At an upscaler dispatch of picture `colour`, which evaluated or not
    /// (`succeeded`): put over it only where the layers were reset by an
    /// earlier dispatch and drawn for this picture, and the evaluation
    /// wrote it.
    pub(crate) fn composes(&mut self, colour: usize, succeeded: bool) -> bool {
        let reset_before = self.ready;
        self.ready = true;
        reset_before && succeeded && colour == self.target
    }
}

/// The two layers: the composite's target's size and format, what they
/// were drawn for ([`Pair`]).
struct Layers {
    textures: [ID3D12Resource; 2],
    size: [u32; 2],
    format: DXGI_FORMAT,
    pair: Pair,
}

static LAYERS: Mutex<Option<Layers>> = Mutex::new(None);

/// The layers for title texture `target` of `size` and `format`: the ones
/// there are, or new ones (`true`: to be set to 0 and K before the draw).
/// None for a typeless format (the layers take the target's view format).
pub(crate) fn layers(size: [u32; 2], format: DXGI_FORMAT, target: usize) -> Option<([ID3D12Resource; 2], bool)> {
    if output_view_format(format) != Some(format) {
        return None;
    }
    let mut held = held(&LAYERS);
    if let Some(l) = held.as_mut().filter(|l| l.size == size && l.format == format) {
        l.pair.target = target;
        return Some((l.textures.clone(), false));
    }
    let host = crate::host::host()?;
    if !crate::sharpen::usable(&host.device, format) {
        give_up(format!("the composite's target format {} cannot be written by a compute shader here", format.0));
        return None;
    }
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: u64::from(size[0]),
        Height: size[1],
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET | D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
        ..Default::default()
    };
    let make = || -> Option<ID3D12Resource> {
        let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
        let mut made: Option<ID3D12Resource> = None;
        // SAFETY: plain creation of a texture.
        let result =
            unsafe { host.device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, REST, None, &mut made) };
        match (result, made) {
            (Ok(()), Some(t)) => {
                crate::hostmem::committed(crate::hostmem::Pool::DepthOfField, &heap, &t);
                Some(t)
            }
            (result, _) => {
                give_up(format!("a layer could not be made ({}x{}, format {}: {result:?})", size[0], size[1], format.0));
                None
            }
        }
    };
    let textures = [make()?, make()?];
    tracing::info!(
        size = format_args!("{}x{}", size[0], size[1]),
        format = format.0,
        "depth of field: layers made; the composite is drawn into them and put over the upscaled picture"
    );
    *held = Some(Layers { textures: textures.clone(), size, format, pair: Pair { target, ready: false } });
    Some((textures, true))
}

/// Ahead of the composite's draws into the layers (`crate::draw`), into
/// `list`: the layers made render targets, and set to 0 and K if `fresh`.
pub(crate) fn before_draws(list: &HostList, layers: &[ID3D12Resource; 2], fresh: bool) {
    let Some(host) = crate::host::host() else { return };
    use crate::host::transition;
    // SAFETY: an open list; our textures, resting in [`REST`]; this thread's
    // target slots, used at once.
    unsafe {
        list.list.ResourceBarrier(&layers.each_ref().map(|t| transition(t, REST, D3D12_RESOURCE_STATE_RENDER_TARGET)));
        if fresh {
            let keep = held(&LAYERS).as_ref().map_or(1.0, |l| keep_value(l.format));
            for (k, (layer, value)) in layers.iter().zip([0.0_f32, keep]).enumerate() {
                list.list.ClearRenderTargetView(host.rtv(k as u32, Some(layer), None), &[value; 4], None);
            }
        }
    }
    static SAID: std::sync::Once = std::sync::Once::new();
    SAID.call_once(|| tracing::info!("depth of field: the composite is drawn into the layers, not over the scene (said once)"));
}

/// Layer `layer`'s render target view, in this thread's first target slot
/// (valid until this thread makes another there).
pub(crate) fn target(layer: &ID3D12Resource) -> Option<D3D12_CPU_DESCRIPTOR_HANDLE> {
    Some(crate::host::host()?.rtv(0, Some(layer), None))
}

/// Behind the composite's draws into the layers: the layers back to
/// [`REST`], kept by `list`.
pub(crate) fn after_draws(list: &HostList, layers: &[ID3D12Resource; 2]) {
    use crate::host::transition;
    // SAFETY: an open list; our textures, made render targets by
    // [`before_draws`].
    unsafe {
        list.list.ResourceBarrier(&layers.each_ref().map(|t| transition(t, D3D12_RESOURCE_STATE_RENDER_TARGET, REST)));
    }
    for layer in layers {
        list.keep(layer);
    }
}

/// The pass's constants (`after.hlsl` `cbuffer Upscaled`).
#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(crate) struct Constants {
    /// The size written: the output's (`main`) or the layers' (`clear`).
    pub(crate) size: [u32; 2],
    /// Render pixels per output pixel.
    pub(crate) scale: [f32; 2],
    /// The jitter offset, in render pixels, as DLSS takes it.
    pub(crate) jitter: [f32; 2],
    /// One over the layers' size.
    pub(crate) inv_layer: [f32; 2],
    /// What the second layer holds where nothing was drawn ([`keep_value`]).
    pub(crate) keep: f32,
    pub(crate) pad: [f32; 3],
}

const CONSTANTS: u32 = (size_of::<Constants>() / 4) as u32;

impl Constants {
    /// For an output of `output` upscaled from `render`, the layers being
    /// `layer` (the render size, or more where the title renders into a
    /// part of a larger target), with the frame's `jitter`, the second layer
    /// set to `keep`.
    pub(crate) fn of(render: [u32; 2], output: [u32; 2], layer: [u32; 2], jitter: [f32; 2], keep: f32) -> Constants {
        let ratio = |r: u32, o: u32| r as f32 / o.max(1) as f32;
        Constants {
            size: output,
            scale: [ratio(render[0], output[0]), ratio(render[1], output[1])],
            jitter,
            inv_layer: [1.0 / layer[0].max(1) as f32, 1.0 / layer[1].max(1) as f32],
            keep,
            pad: [0.0; 3],
        }
    }

    /// Where the pass reads the layers for output pixel `p` (normalised).
    #[cfg(test)]
    fn at(&self, p: [u32; 2]) -> [f32; 2] {
        std::array::from_fn(|d| ((p[d] as f32 + 0.5) * self.scale[d] + self.jitter[d]) * self.inv_layer[d])
    }
}

/// Views a pass writes: the two layers read, the output written, and the
/// two layers written by `clear`.
const PASS_VIEWS: u32 = 5;
const SLOTS: u32 = crate::dlssrr::SLOTS;
const VIEWS: u32 = PASS_VIEWS * SLOTS;

struct Pass {
    views: ID3D12DescriptorHeap,
    cpu: usize,
    gpu: u64,
    step: u32,
    next: AtomicU32,
    root: ID3D12RootSignature,
    compose: OnceLock<Option<ID3D12PipelineState>>,
    clear: OnceLock<Option<ID3D12PipelineState>>,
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
        // t0, t1, then u0 to u2.
        let ranges = [
            D3D12_DESCRIPTOR_RANGE {
                RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
                NumDescriptors: 2,
                BaseShaderRegister: 0,
                RegisterSpace: 0,
                OffsetInDescriptorsFromTableStart: 0,
            },
            D3D12_DESCRIPTOR_RANGE {
                RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_UAV,
                NumDescriptors: 3,
                BaseShaderRegister: 0,
                RegisterSpace: 0,
                OffsetInDescriptorsFromTableStart: 2,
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
        let sampler = D3D12_STATIC_SAMPLER_DESC {
            Filter: D3D12_FILTER_MIN_MAG_MIP_LINEAR,
            AddressU: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            AddressV: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            AddressW: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            ComparisonFunc: D3D12_COMPARISON_FUNC_NEVER,
            MaxLOD: D3D12_FLOAT32_MAX,
            ShaderRegister: 0,
            RegisterSpace: 0,
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            ..Default::default()
        };
        let desc = D3D12_ROOT_SIGNATURE_DESC {
            NumParameters: params.len() as u32,
            pParameters: params.as_ptr(),
            NumStaticSamplers: 1,
            pStaticSamplers: &sampler,
            Flags: D3D12_ROOT_SIGNATURE_FLAG_NONE,
        };
        // SAFETY: the description points at the live parameters, ranges and
        // sampler; the blob's bytes are used before it is dropped; plain
        // heap creation and queries.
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
                compose: OnceLock::new(),
                clear: OnceLock::new(),
            })
        }
    }

    fn compiled(&self, device: &ID3D12Device, entry: windows::core::PCSTR) -> Option<ID3D12PipelineState> {
        let made = (|| {
            let code = crate::host::compile(SHADER, entry, windows::core::s!("cs_5_1"))?;
            // SAFETY: the description points at the live code and root
            // signature through the call.
            unsafe {
                device.CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                    pRootSignature: std::mem::transmute_copy(&self.root),
                    CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                    ..Default::default()
                })
            }
        })();
        made.map_err(|e| give_up(format!("its pipeline ({e})"))).ok()
    }

    fn compose(&self, device: &ID3D12Device) -> Option<&ID3D12PipelineState> {
        self.compose.get_or_init(|| self.compiled(device, windows::core::s!("main"))).as_ref()
    }

    fn clear(&self, device: &ID3D12Device) -> Option<&ID3D12PipelineState> {
        self.clear.get_or_init(|| self.compiled(device, windows::core::s!("clear"))).as_ref()
    }

    /// The first view's index of the slot holding the views of `key`
    /// (`crate::dlssrr::ViewSets`): a kept set's, or the ring's next slot
    /// with the views written by `write`.
    fn views_for(&self, key: Vec<(usize, i32)>, keep: Vec<ID3D12Resource>, write: impl FnOnce(u32)) -> u32 {
        static SETS: Mutex<crate::dlssrr::ViewSets> = Mutex::new(crate::dlssrr::ViewSets::new());
        let mut sets = held(&SETS);
        if let Some(slot) = sets.find(&key, self.next.load(Relaxed)) {
            return slot * PASS_VIEWS;
        }
        let taken = self.next.fetch_add(1, Relaxed);
        let slot = taken % SLOTS * PASS_VIEWS;
        write(slot);
        sets.keep(key, taken, keep);
        slot
    }

    fn at(&self, slot: u32, at: u32) -> D3D12_CPU_DESCRIPTOR_HANDLE {
        D3D12_CPU_DESCRIPTOR_HANDLE { ptr: self.cpu + ((slot + at) * self.step) as usize }
    }

    fn table(&self, slot: u32) -> D3D12_GPU_DESCRIPTOR_HANDLE {
        D3D12_GPU_DESCRIPTOR_HANDLE { ptr: self.gpu + u64::from(slot * self.step) }
    }
}

/// What the card's time in the pass goes under (`crate::cardzones`).
const CARD_PASS: &str = "layer: depth of field behind the upscaler";

/// The upscaled picture written: the host texture, its view format, and
/// whether the layers are put over it.
struct Picture<'a> {
    texture: &'a ID3D12Resource,
    format: DXGI_FORMAT,
    compose: bool,
}

/// The last output format found readable and writable in place.
static LOADABLE: AtomicI32 = AtomicI32::new(-1);

/// Behind the upscaler's evaluation (`crate::dlss`), recorded into `list`:
/// the layers put over `output` (the host texture of the title's output,
/// in the unordered access layout the title states for it, of the
/// dispatch's `upscale` size), upscaled from `render` (title object
/// `colour`) with the frame's `jitter`, where they were drawn for that
/// picture and the evaluation `succeeded` ([`Pair`]); then set to 0 and K
/// again. Nothing where there are no layers. The title's next draw or
/// dispatch sets its own state again.
#[allow(clippy::too_many_arguments)]
pub(crate) fn upscaled(
    list: &HostList,
    state: &mut crate::draw::State,
    output: *mut c_void,
    colour: usize,
    render: [u32; 2],
    upscale: [u32; 2],
    jitter: [f32; 2],
    succeeded: bool,
) {
    let Some(host) = crate::host::host() else { return };
    // SAFETY: the host texture of the title's output, alive through this call.
    let texture = unsafe { ID3D12Resource::from_raw_borrowed(&output) };
    let picture = texture.and_then(|texture| {
        // SAFETY: a live resource.
        let format = output_view_format(unsafe { texture.GetDesc() }.Format)?;
        if LOADABLE.load(Relaxed) != format.0 {
            if !crate::dlssrr::typed_load(&host.device, format) {
                give_up(format!("the upscaled picture's format {} cannot be read and written in place here", format.0));
                return None;
            }
            LOADABLE.store(format.0, Relaxed);
        }
        Some(Picture { texture, format, compose: true })
    });
    record(list, state, picture, colour, render, upscale, jitter, succeeded);
}

/// At an exit of a DLSS dispatch that does not reach [`upscaled`] (inputs
/// without host copies, no feature): the layers set to 0 and K again, so the
/// next frame's composite is drawn over nothing.
pub(crate) fn reset(list: &HostList, state: &mut crate::draw::State) {
    record(list, state, None, 0, [0, 0], [0, 0], [0.0, 0.0], false);
}

#[allow(clippy::too_many_arguments)]
fn record(
    list: &HostList,
    state: &mut crate::draw::State,
    picture: Option<Picture<'_>>,
    colour: usize,
    render: [u32; 2],
    upscale: [u32; 2],
    jitter: [f32; 2],
    succeeded: bool,
) {
    let (layers, layer_size, layer_format, compose) = {
        let mut held = held(&LAYERS);
        let Some(l) = held.as_mut() else { return };
        let composes = l.pair.composes(colour, succeeded);
        (l.textures.clone(), l.size, l.format, composes)
    };
    let Some(host) = crate::host::host() else { return };
    let Some(pass) = pass(&host.device) else { return };
    let (Some(compose_pipeline), Some(clear)) = (pass.compose(&host.device), pass.clear(&host.device)) else { return };
    let picture = picture.map(|p| Picture { compose: p.compose && compose && GIVEN_UP.get().is_none(), ..p });
    let keep = keep_value(layer_format);
    let constants = Constants::of(render, upscale, layer_size, jitter, keep);
    let clearing = Constants { size: layer_size, ..constants };
    let raw = |t: &ID3D12Resource| t.as_raw() as usize;
    let mut key = vec![(raw(&layers[0]), layer_format.0), (raw(&layers[1]), layer_format.0)];
    let mut keep_alive = vec![layers[0].clone(), layers[1].clone()];
    if let Some(p) = &picture {
        key.push((raw(p.texture), p.format.0));
        keep_alive.push(p.texture.clone());
    }
    let slot = pass.views_for(key, keep_alive, |slot| {
        let srv = D3D12_SHADER_RESOURCE_VIEW_DESC {
            Format: layer_format,
            ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
            Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
            Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                Texture2D: D3D12_TEX2D_SRV { MostDetailedMip: 0, MipLevels: 1, ..Default::default() },
            },
        };
        let uav = |format: DXGI_FORMAT| D3D12_UNORDERED_ACCESS_VIEW_DESC {
            Format: format,
            ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
            Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_UAV { MipSlice: 0, PlaneSlice: 0 } },
        };
        let no_counter = None::<&ID3D12Resource>;
        // SAFETY: live textures (or a null view where there is no picture);
        // a slot of our heap that no list reads (`crate::dlssrr::ViewSets`).
        unsafe {
            host.device.CreateShaderResourceView(&layers[0], Some(&srv), pass.at(slot, 0));
            host.device.CreateShaderResourceView(&layers[1], Some(&srv), pass.at(slot, 1));
            let (written, format) = match &picture {
                Some(p) => (Some(p.texture), p.format),
                None => (None, layer_format),
            };
            host.device.CreateUnorderedAccessView(written, no_counter, Some(&uav(format)), pass.at(slot, 2));
            host.device.CreateUnorderedAccessView(&layers[0], no_counter, Some(&uav(layer_format)), pass.at(slot, 3));
            host.device.CreateUnorderedAccessView(&layers[1], no_counter, Some(&uav(layer_format)), pass.at(slot, 4));
        }
    });
    let composing = picture.as_ref().is_some_and(|p| p.compose);
    if composing {
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| {
            tracing::info!(
                output = format_args!("{}x{}", upscale[0], upscale[1]),
                render = format_args!("{}x{}", render[0], render[1]),
                layers = format_args!("{}x{}", layer_size[0], layer_size[1]),
                layer_format = layer_format.0,
                keep,
                "depth of field: put over the upscaled picture (said once)"
            );
        });
    }
    crate::cardzones::own(list, CARD_PASS);
    #[cfg(feature = "diagnostics")]
    list.note_op(|| {
        let what = if composing { "composed and reset" } else { "reset" };
        format!("depth of field behind the upscaler (ours): {what}")
    });
    use crate::host::transition;
    if composing {
        // Whatever wrote the picture last (the upscaler, the sharpening) is done.
        crate::barriers::unordered_read(list, crate::barriers::UPSCALED_BEFORE);
    }
    let l = &list.list;
    // SAFETY: an open list; the title's output in its unordered access
    // layout, the layers resting in [`REST`]; our heap, root signature and
    // pipelines, live as long as the process; the root signature's
    // constants.
    unsafe {
        l.SetDescriptorHeaps(&[Some(pass.views.clone())]);
        l.SetComputeRootSignature(&pass.root);
        l.SetComputeRootDescriptorTable(1, pass.table(slot));
        if composing {
            l.SetPipelineState(compose_pipeline);
            l.SetComputeRoot32BitConstants(0, CONSTANTS, (&raw const constants).cast(), 0);
            l.Dispatch(upscale[0].div_ceil(8), upscale[1].div_ceil(8), 1);
        }
        // The layers back to 0 and K for the next frame's composite, once
        // they have been read.
        l.ResourceBarrier(&layers.each_ref().map(|t| transition(t, REST, D3D12_RESOURCE_STATE_UNORDERED_ACCESS)));
        l.SetPipelineState(clear);
        l.SetComputeRoot32BitConstants(0, CONSTANTS, (&raw const clearing).cast(), 0);
        l.Dispatch(layer_size[0].div_ceil(8), layer_size[1].div_ceil(8), 1);
        l.ResourceBarrier(&layers.each_ref().map(|t| transition(t, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, REST)));
    }
    for texture in &layers {
        list.keep(texture);
    }
    state.after_foreign(list);
    // Switched off: no composite goes into the layers from now on; this
    // dispatch put over its picture what one did, and the lists hold them.
    if !asked() {
        *held(&LAYERS) = None;
    }
}

#[cfg(test)]
mod tests {
    use super::{Constants, Pair, is_moved_program, keep_value, output_view_format, recovered};

    #[test]
    fn any_blend_of_the_source_alone_is_recovered_from_the_two_layers() {
        // A blend out = S + dst * T drawn over 0 and over K.
        let over = |s: f32, t: f32, dst: f32| s + dst * t;
        for k in [1.0, 256.0] {
            for dst in [0.0, 0.3, 1.0, 4.5] {
                for (c, a) in [(0.8_f32, 0.25_f32), (2.0, 1.0), (0.1, 0.0)] {
                    // Alpha (SrcAlpha, InvSrcAlpha), premultiplied (One,
                    // InvSrcAlpha), additive (One, One).
                    for (s, t) in [(c * a, 1.0 - a), (c, 1.0 - a), (c, 1.0)] {
                        let (l0, l1) = (over(s, t, 0.0), over(s, t, k));
                        let got = recovered(dst, l0, l1, k);
                        assert!((got - over(s, t, dst)).abs() < 1e-4, "{s} {t} {dst} {k}");
                    }
                }
            }
        }
        // No composite drawn there: the layers' own 0 and K.
        assert_eq!(recovered(0.7, 0.0, 256.0, 256.0), 0.7);
    }

    #[test]
    fn a_float_target_keeps_its_share_against_a_large_value() {
        use windows::Win32::Graphics::Dxgi::Common::*;
        // T read against K: its error is the rounding of S + K T over K.
        for f in [DXGI_FORMAT_R11G11B10_FLOAT, DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_FORMAT_R32G32B32A32_FLOAT] {
            assert_eq!(keep_value(f), 256.0, "{f:?}");
        }
        // A normalised target holds no more than 1.
        for f in [DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_R10G10B10A2_UNORM, DXGI_FORMAT_B8G8R8A8_UNORM] {
            assert_eq!(keep_value(f), 1.0, "{f:?}");
        }
    }

    #[test]
    fn a_layer_pair_is_put_over_the_picture_only_once_reset_and_for_its_picture() {
        // Made in one list with its reset; another list, sent ahead, may be
        // the first to read it: the first upscaler dispatch only resets it.
        let mut pair = Pair { target: 7, ready: false };
        assert!(!pair.composes(7, true));
        assert!(pair.composes(7, true));
        // Another picture upscaled (a second view's composite), or the
        // upscaler's evaluation failed: reset only.
        assert!(!pair.composes(8, true));
        assert!(!pair.composes(7, false));
        assert!(pair.composes(7, true));
    }

    #[test]
    fn a_typeless_output_is_written_only_through_a_format_it_maps_to() {
        use windows::Win32::Graphics::Dxgi::Common::*;
        assert_eq!(output_view_format(DXGI_FORMAT_R16G16B16A16_TYPELESS), Some(DXGI_FORMAT_R16G16B16A16_FLOAT));
        assert_eq!(output_view_format(DXGI_FORMAT_R16G16B16A16_FLOAT), Some(DXGI_FORMAT_R16G16B16A16_FLOAT));
        assert_eq!(output_view_format(DXGI_FORMAT_R11G11B10_FLOAT), Some(DXGI_FORMAT_R11G11B10_FLOAT));
        for f in [DXGI_FORMAT_R8G8B8A8_TYPELESS, DXGI_FORMAT_R10G10B10A2_TYPELESS, DXGI_FORMAT_R32_TYPELESS] {
            assert_eq!(output_view_format(f), None, "{f:?}");
        }
    }

    #[test]
    fn the_layers_are_read_where_the_output_pixel_stands_in_the_jittered_render() {
        // 1488x832 upscaled to 2560x1440, layers of the render size.
        let c = Constants::of([1488, 832], [2560, 1440], [1488, 832], [0.0, 0.0], 1.0);
        assert_eq!(c.size, [2560, 1440]);
        let centre = c.at([1279, 719]);
        assert!((centre[0] * 1488.0 - 1279.5 * 1488.0 / 2560.0).abs() < 1e-3);
        // The first output pixel's centre, unjittered, is inside the first
        // render pixel.
        let first = c.at([0, 0]);
        assert!(first[0] > 0.0 && first[0] * 1488.0 < 1.0);
        // A jitter of a quarter render pixel to the right and down: the
        // point shows a quarter pixel further on in the render.
        let j = Constants::of([1488, 832], [2560, 1440], [1488, 832], [0.25, 0.25], 1.0);
        let moved = j.at([1279, 719]);
        assert!((moved[0] * 1488.0 - (centre[0] * 1488.0 + 0.25)).abs() < 1e-3);
        assert!((moved[1] * 832.0 - (centre[1] * 832.0 + 0.25)).abs() < 1e-3);
        // A render in the top left of a larger target: read in its part.
        let big = Constants::of([1488, 832], [2560, 1440], [1920, 1080], [0.0, 0.0], 1.0);
        let corner = big.at([2559, 1439]);
        assert!(corner[0] < 1488.0 / 1920.0 && corner[1] < 832.0 / 1080.0);
    }

    #[test]
    fn the_constants_are_laid_out_as_the_shaders_cbuffer() {
        use std::mem::offset_of;
        // after.hlsl: uint2 size; float2 scale; float2 jitter; float2
        // inv_layer; float keep; float3 pad.
        assert_eq!(offset_of!(Constants, size), 0);
        assert_eq!(offset_of!(Constants, scale), 8);
        assert_eq!(offset_of!(Constants, jitter), 16);
        assert_eq!(offset_of!(Constants, inv_layer), 24);
        assert_eq!(offset_of!(Constants, keep), 32);
        assert_eq!(size_of::<Constants>(), 48);
    }

    #[test]
    fn the_switch_is_on_until_asked_off() {
        use super::{ask, asked};
        // (The only test that asks: the switch is the process's.)
        assert!(asked());
        ask(false);
        assert!(!asked());
        ask(true);
        assert!(asked());
    }

    #[test]
    fn only_the_blend_composite_is_moved() {
        assert!(is_moved_program("456f02b52910aabc"));
        assert!(is_moved_program("456F02B52910AABC9999"));
        // The other composites, and the stand-in.
        assert!(!is_moved_program("fc1d3a0b71275bae"));
        assert!(!is_moved_program("8bdf68156179f2a0"));
        assert!(!is_moved_program("0e0a8a266fe79a4a"));
        assert!(!is_moved_program("456f02b5"));
    }

    /// The system's compiler takes both of the pass's programs.
    #[cfg(windows)]
    #[test]
    fn the_shader_compiles() {
        use windows::core::s;
        for entry in [s!("main"), s!("clear")] {
            let code = crate::host::compile(super::SHADER, entry, s!("cs_5_1"));
            assert!(code.as_ref().is_ok_and(|c| !c.is_empty()), "{:?}", code.err());
        }
    }
}
