//! NVIDIA DLSS Ray Reconstruction (NGX feature 13) in place of DLSS Super
//! Resolution where the layer answers the title's FidelityFX upscaler
//! ([`crate::dlss`]).
//!
//! Nothing here runs unless NGX was made ready ([`crate::dlss::prepare`],
//! NVIDIA's cards only) and it said Ray Reconstruction is there
//! ([`available`]); every failure leaves DLSS Super Resolution running as
//! before, with one line saying why.
//!
//! # The feature ([`evaluate`])
//!
//! Evaluated where Super Resolution is, at the title's FidelityFX dispatch
//! (`crate::dlss` `dispatch`), on the title's list, with the same colour,
//! depth, motion vectors, jitter and output; Super Resolution is then not
//! evaluated that frame, and only one of the two features is alive for a
//! context. NVIDIA's RR guide (2026-06, revision 08) and the NGX headers
//! (`nvsdk_ngx_helpers_dlssd_d3d.h`) fix the rest:
//! - modes Performance, Balanced, Quality, Ultra Performance and DLAA only
//!   ([`rr_mode`]; the title's "ultra quality" stays with Super Resolution);
//! - made for the exact render size (no dynamic resolution, G-3.3), made
//!   again when it, the output or the preset changes ([`Made`]);
//! - no exposure texture, no auto exposure, no sharpening (G-3.7):
//!   pre-exposure and exposure scale 1;
//! - no responsivity mask (G-3.4.14: "normally ... not provided at all");
//! - the guide buffers ([`guides`]): diffuse and specular albedo, world
//!   normals with the roughness in their fourth channel, and, with the
//!   camera's matrices, the specular hit distance.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};

use windows::core::Interface;

use crate::dlss::{History, Map, Ngx, Params, lock, result_text, succeeded};
use crate::host::HostList;

mod guides;

pub(crate) use guides::{SLOTS, ViewSets, after_hit_writer, anchor_entries, at_anchor, hit_writer, typed_load};

/// What NGX is given for the specular hit distance: the texture and the
/// two matrices (16 `f32` each, row by row, alive with `camera`), or none of
/// the three where either is missing.
pub(crate) fn hit_inputs(
    camera: Option<&([[f32; 4]; 4], [[f32; 4]; 4])>,
    hit: Option<*mut c_void>,
) -> (*mut c_void, *const c_void, *const c_void) {
    match (camera, hit) {
        (Some((to_view, to_clip)), Some(hit)) => (hit, to_view.as_ptr().cast(), to_clip.as_ptr().cast()),
        _ => (std::ptr::null_mut(), std::ptr::null(), std::ptr::null()),
    }
}

/// Whether NGX offers Ray Reconstruction, set once by [`crate::dlss::prepare`].
static AVAILABLE: OnceLock<Result<(), String>> = OnceLock::new();

/// Ray Reconstruction's state on this machine, from NGX's capability map
/// (`SuperSamplingDenoising.*`, `nvsdk_ngx_defs_dlssd.h`): its model
/// library found and loaded (`Available`), the driver new enough
/// (`NeedsUpdatedDriver`, with the least version it needs), and the
/// feature's initialisation not refused (`FeatureInitResult`). A key NGX
/// does not give refuses nothing but `Available`.
pub(crate) fn availability_of(
    available: Option<i32>,
    needs_driver: Option<i32>,
    init_result: Option<i32>,
    min_driver: (Option<u32>, Option<u32>),
) -> Result<(), String> {
    if needs_driver.is_some_and(|v| v != 0) {
        return Err(match min_driver {
            (Some(major), Some(minor)) => format!("Ray Reconstruction needs driver {major}.{minor} or newer"),
            (Some(major), None) => format!("Ray Reconstruction needs driver {major} or newer"),
            _ => "Ray Reconstruction needs a newer driver".to_owned(),
        });
    }
    if available != Some(1) {
        return Err(format!(
            "Ray Reconstruction is not available (SuperSamplingDenoising.Available {available:?}): nvngx_dlssd.dll \
             not found or not loaded; model folder {}",
            crate::dlss::model_folder().as_deref().unwrap_or("none (the program's own)")
        ));
    }
    if let Some(result) = init_result
        && !crate::dlss::succeeded(result as u32)
    {
        return Err(format!(
            "Ray Reconstruction is denied for this application or could not be initialised \
             (SuperSamplingDenoising.FeatureInitResult {})",
            crate::dlss::result_text(result as u32)
        ));
    }
    Ok(())
}

/// Called once, by [`crate::dlss::prepare`], with what NGX said.
pub(crate) fn set_available(availability: Result<(), String>) {
    let _ = AVAILABLE.set(availability);
}

/// Whether Ray Reconstruction can run on this machine: Err says why not
/// (also where NGX was never made ready: other vendors, or DLSS refused).
pub(crate) fn available() -> Result<(), &'static str> {
    match AVAILABLE.get() {
        Some(Ok(())) => Ok(()),
        Some(Err(why)) => Err(why.as_str()),
        None => Err("NGX is not ready (DLSS's line says why)"),
    }
}

/// The presets NGX's header offers for Ray Reconstruction
/// (`NVSDK_NGX_RayReconstruction_Hint_Render_Preset`): 0, NVIDIA's for the
/// mode; D (4) and E (5), transformer models; F (6), "default model RR2".
/// 1 to 3 are removed, 7 to 15 "do not use".
pub const PRESETS: [u32; 4] = [0, 4, 5, 6];
pub(crate) const PRESET_F: u32 = 6;

/// The least jitter phases while Ray Reconstruction runs (G-3.6: "at least
/// 32", more is better).
pub(crate) const PHASES_LEAST: i32 = 64;

/// The settings' switch and preset ([`ask`], [`ask_preset`]).
static ASKED: AtomicBool = AtomicBool::new(false);
static PRESET: AtomicU32 = AtomicU32::new(PRESET_F);
/// Why Ray Reconstruction was given up for the run (an evaluation failed).
static GIVEN_UP: OnceLock<String> = OnceLock::new();

/// Asks for Ray Reconstruction in place of DLSS Super Resolution; from any
/// thread, taken at the next dispatch.
pub fn ask(on: bool) {
    ASKED.store(on, Relaxed);
    // Halton while it is on (`crate::dlss` `jitter_byte`).
    crate::dlss::put_jitter_pattern();
}

/// The switch alone: with it off nothing of this module's runs.
pub(crate) fn asked() -> bool {
    ASKED.load(Relaxed)
}

/// Asks for a preset ([`PRESETS`]); `None`, or one NGX does not offer, for
/// F. A feature made with another is made again at the next evaluation.
pub fn ask_preset(preset: Option<u32>) {
    PRESET.store(offered_preset(preset), Relaxed);
}

fn offered_preset(preset: Option<u32>) -> u32 {
    preset.filter(|p| PRESETS.contains(p)).unwrap_or(PRESET_F)
}

fn preset() -> u32 {
    PRESET.load(Relaxed)
}

fn preset_name(preset: u32) -> String {
    match preset {
        0 => "NVIDIA's for the mode".to_owned(),
        4..=6 => char::from(b'A' + (preset - 1) as u8).to_string(),
        n => n.to_string(),
    }
}

fn give_up(why: String) {
    if GIVEN_UP.set(why.clone()).is_ok() {
        tracing::error!("Ray Reconstruction given up for the run; DLSS Super Resolution runs from the next frame: {why}");
    }
}

/// Asked, available on this machine and not given up: Ray Reconstruction
/// runs wherever the mode and the frame's guide buffers allow.
pub(crate) fn able() -> bool {
    asked() && available().is_ok() && GIVEN_UP.get().is_none()
}

/// Whether the hooks that gather Ray Reconstruction's inputs run
/// (`crate::draw`): set at each FidelityFX dispatch ([`arm`]).
static ARMED: AtomicBool = AtomicBool::new(false);
/// The render size of the last FidelityFX dispatch that armed them, width
/// and height in one (`u32` each).
static RENDER: AtomicU64 = AtomicU64::new(0);

/// Whether Ray Reconstruction is to be evaluated at a dispatch: [`able`], on
/// a context DLSS answers (not FSR's or DittoSR's), for sizes and a preset
/// NGX has not refused a feature for (`refused`, [`Slot::refuses`]), at a
/// render-to-output ratio `ratio` of a mode it lists ([`rr_mode`]).
pub(crate) fn armed_for(able: bool, dlss_context: bool, refused: bool, ratio: f32) -> bool {
    able && dlss_context && !refused && rr_mode(ratio).is_some()
}

/// At each FidelityFX dispatch (`crate::dlss` `dispatch`): whether Ray
/// Reconstruction is to be evaluated at it ([`armed_for`]); the hooks that
/// copy its inputs run from here on only while so ([`armed`]), so nothing is
/// copied where it cannot run (another vendor, FSR, ultra quality, a feature
/// NGX refused, given up).
pub(crate) fn arm(dlss_context: bool, refused: bool, render: [u32; 2], output: [u32; 2]) -> bool {
    let armed = armed_for(able(), dlss_context, refused, render[0] as f32 / output[0].max(1) as f32);
    ARMED.store(armed, Relaxed);
    RENDER.store(u64::from(render[0]) | u64::from(render[1]) << 32, Relaxed);
    armed
}

/// Whether the input hooks run ([`arm`]).
pub(crate) fn armed() -> bool {
    ARMED.load(Relaxed)
}

/// The render size of the last dispatch [`arm`] saw.
pub(crate) fn render_size() -> [u32; 2] {
    let v = RENDER.load(Relaxed);
    [v as u32, (v >> 32) as u32]
}

/// The perf-quality value of a render-to-output ratio, for the modes Ray
/// Reconstruction lists (G-3.2): Super Resolution's bands
/// (`crate::dlss` `perf_quality`), but none for "ultra quality" (0.77).
pub(crate) fn rr_mode(ratio: f32) -> Option<i32> {
    match ratio {
        r if r >= 0.98 => Some(5), // DLAA
        r if r >= 0.70 => None,    // Ultra Quality: not a mode of RR's
        r if r >= 0.65 => Some(2), // MaxQuality (0.667)
        r if r >= 0.57 => Some(1), // Balanced (0.58)
        r if r >= 0.49 => Some(0), // MaxPerf (0.5)
        _ => Some(3),              // UltraPerformance (0.333)
    }
}

// FidelityFX's context flags (`ffx_upscale.h`) and NGX's creation flags
// (`NVSDK_NGX_DLSS_Feature_Flags`).
const FFX_HDR: u32 = 1 << 0;
const FFX_DISPLAY_RESOLUTION_MV: u32 = 1 << 1;
const FFX_MV_JITTERED: u32 = 1 << 2;
const FFX_DEPTH_INVERTED: u32 = 1 << 3;
const NGX_IS_HDR: i32 = 1 << 0;
const NGX_MV_LOW_RES: i32 = 1 << 1;
const NGX_MV_JITTERED: i32 = 1 << 2;
const NGX_DEPTH_INVERTED: i32 = 1 << 3;
const NGX_FEATURE_RAY_RECONSTRUCTION: i32 = 13;
/// `NVSDK_NGX_DLSS_Denoise_Mode_DLUnified`, `..._Roughness_Mode_Packed`,
/// `..._Depth_Type_HW`.
const DENOISE_MODE_UNIFIED: i32 = 1;
const ROUGHNESS_PACKED: u32 = 1;
const DEPTH_HW: u32 = 1;

/// The creation flags for a context's FidelityFX flags, as Super Resolution
/// maps them, but never auto exposure (64) or sharpening (32): neither is
/// supported by Ray Reconstruction (G-3.7).
pub(crate) fn create_flags(ffx: u32) -> i32 {
    let mut flags = 0;
    if ffx & FFX_HDR != 0 {
        flags |= NGX_IS_HDR;
    }
    if ffx & FFX_DISPLAY_RESOLUTION_MV == 0 {
        flags |= NGX_MV_LOW_RES;
    }
    if ffx & FFX_MV_JITTERED != 0 {
        flags |= NGX_MV_JITTERED;
    }
    if ffx & FFX_DEPTH_INVERTED != 0 {
        flags |= NGX_DEPTH_INVERTED;
    }
    flags
}

/// What a feature is made for: it is made again when any of it changes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Made {
    pub(crate) render: [u32; 2],
    pub(crate) output: [u32; 2],
    pub(crate) preset: u32,
}

impl Made {
    /// The exact sizes and preset (no dynamic resolution, G-3.3).
    pub(crate) fn fits(&self, asked: &Made) -> bool {
        self == asked
    }
}

/// A Ray Reconstruction feature and the parameter map it is evaluated
/// with; released when the last share goes (the context's slot and every
/// host list that evaluated it), as Super Resolution's.
struct Feature {
    handle: usize,
    params: usize,
    history: History,
    made: Made,
}

impl Drop for Feature {
    fn drop(&mut self) {
        let Some(ngx) = crate::dlss::ngx() else { return };
        let _held = lock();
        // SAFETY: a handle and a map from the core, used by nothing still to
        // run (every list that evaluated it held a share).
        unsafe {
            let result = (ngx.release)(self.handle as *mut c_void);
            if !succeeded(result) {
                tracing::warn!(result = %result_text(result), "Ray Reconstruction: a feature could not be released");
            }
            (ngx.destroy)(self.params as *mut Params);
        }
        RELEASED.fetch_add(1, Relaxed);
    }
}

/// A context's Ray Reconstruction feature, and what the last feature that
/// could not be made was asked for (not tried again while the same is).
#[derive(Default)]
pub(crate) struct Slot {
    feature: Mutex<Option<Arc<Feature>>>,
    refused: Mutex<Option<Made>>,
}

impl Slot {
    /// Whether NGX refused this context a feature for these sizes and the
    /// preset asked now (not tried again while they stay, [`evaluate`]).
    pub(crate) fn refuses(&self, render: [u32; 2], output: [u32; 2]) -> bool {
        *self.refused.lock().unwrap_or_else(|e| e.into_inner()) == Some(Made { render, output, preset: preset() })
    }

    /// Lets the context's share of its feature go (Super Resolution runs).
    pub(crate) fn release(&self) {
        let old = self.feature.lock().unwrap_or_else(|e| e.into_inner()).take();
        drop(old);
    }
}

/// Since the start: features made and released.
static CREATED: AtomicU64 = AtomicU64::new(0);
static RELEASED: AtomicU64 = AtomicU64::new(0);
/// The last evaluation's sizes and preset and its frame, for the status line.
static LAST: Mutex<Option<(Made, u64)>> = Mutex::new(None);
/// A last evaluation older than this many frames is not "running".
const STALE_FRAMES: u64 = 120;

/// Why NGX refused the last feature asked of it, until one is made.
static REFUSAL: Mutex<Option<String>> = Mutex::new(None);

/// For the settings menu and the upscaler's status: what runs, or why
/// Ray Reconstruction does not.
pub fn status() -> String {
    let now = crate::frame::current();
    let last = LAST
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .filter(|&(_, frame)| now.saturating_sub(frame) <= STALE_FRAMES)
        .map(|(made, _)| made);
    let refused = REFUSAL.lock().unwrap_or_else(|e| e.into_inner()).clone();
    status_of(&Said {
        asked: asked(),
        dlss: crate::dlss::upscaler() == crate::dlss::DLSS,
        available: available(),
        guides_given_up: guides::given_up(),
        given_up: GIVEN_UP.get().map(String::as_str),
        refused: refused.as_deref(),
        last,
    })
}

/// What [`status`] reads.
#[derive(Clone, Copy)]
struct Said<'a> {
    asked: bool,
    /// DLSS answers the title's upscaler.
    dlss: bool,
    available: Result<(), &'a str>,
    guides_given_up: Option<&'a str>,
    given_up: Option<&'a str>,
    /// NGX's refusal of the feature last asked.
    refused: Option<&'a str>,
    /// The last evaluation, if it is recent.
    last: Option<Made>,
}

/// [`status`] from what it reads.
fn status_of(s: &Said) -> String {
    use larp_core::i18n::{format, text};
    if !s.asked {
        return text("status.rr_off").to_owned();
    }
    if !s.dlss {
        return text("status.rr_needs_dlss").to_owned();
    }
    if let Err(why) = s.available.and(s.guides_given_up.map_or(Ok(()), Err)) {
        return format("status.rr_not_available", &[&why]);
    }
    if let Some(why) = s.given_up {
        return format("status.rr_given_up", &[&why]);
    }
    if let Some(why) = s.refused.filter(|_| s.last.is_none()) {
        return format("status.rr_refused", &[&why]);
    }
    match s.last {
        Some(m) => format(
            "status.rr_running",
            &[
                &preset_name(m.preset),
                &format_args!("{}x{}", m.render[0], m.render[1]),
                &format_args!("{}x{}", m.output[0], m.output[1]),
            ],
        ),
        None => text("status.rr_waiting").to_owned(),
    }
}

/// What the title's dispatch gives the evaluation (`crate::dlss` `dispatch`):
/// its context's FidelityFX flags; the host resources of its colour, depth,
/// motion vectors and output; jitter, vector scale, sizes, frame time and
/// the title's reset; the context's dispatch count; the projection's planes
/// and field of view (radians).
pub(crate) struct Inputs {
    pub(crate) ffx_flags: u32,
    pub(crate) color: *mut c_void,
    pub(crate) depth: *mut c_void,
    pub(crate) vectors: *mut c_void,
    pub(crate) output: *mut c_void,
    pub(crate) jitter: [f32; 2],
    pub(crate) vectors_scale: [f32; 2],
    pub(crate) render: [u32; 2],
    pub(crate) upscale: [u32; 2],
    pub(crate) frame_ms: f32,
    pub(crate) reset: bool,
    pub(crate) dispatch: u64,
    pub(crate) planes: [f32; 2],
    pub(crate) fov: f32,
}

/// What became of an upscaler dispatch Ray Reconstruction was armed for.
#[derive(Clone, Copy)]
pub(crate) enum Outcome {
    /// Evaluated: with a G-buffer copy recorded before the last upscaler
    /// dispatch (`late`: the title records across the frame's start; the
    /// card's order still makes it this frame's, `guides` `Recency`), with
    /// a specular hit distance and its matrices (`hit`).
    Evaluated { late: bool, hit: bool },
    /// No copy of the G-buffer for the frame: Super Resolution ran.
    NoGuides,
}

/// What the armed dispatches had since the last report.
#[derive(Clone, Copy, Default)]
pub(crate) struct Tally {
    evaluated: u64,
    late: u64,
    no_hit: u64,
    no_guides: u64,
}

impl Tally {
    pub(crate) fn add(&mut self, outcome: Outcome) {
        match outcome {
            Outcome::Evaluated { late, hit } => {
                self.evaluated += 1;
                self.late += u64::from(late);
                self.no_hit += u64::from(!hit);
            }
            Outcome::NoGuides => self.no_guides += 1,
        }
    }

    pub(crate) fn dispatches(&self) -> u64 {
        self.evaluated + self.no_guides
    }

    /// The report's line, with the copies (G-buffer, hit distance) and
    /// features (made, released) since the start.
    pub(crate) fn line(&self, copies: [u64; 2], features: [u64; 2]) -> String {
        format!(
            "{} evaluated ({} with a copy from before the last upscaler dispatch, {} without a hit distance), {} without a G-buffer (Super \
             Resolution ran); since the start {} G-buffer copies, {} hit distance copies, features {} made, {} released",
            self.evaluated, self.late, self.no_hit, self.no_guides, copies[0], copies[1], features[0], features[1]
        )
    }
}

/// Armed dispatches before the first report and between the next ones.
const REPORT_FIRST: u64 = 300;
const REPORT_EVERY: u64 = 1800;

/// Counts a dispatch's outcome; a line in the log at [`REPORT_FIRST`] armed
/// dispatches and then every [`REPORT_EVERY`] (what Gate A's run is read by).
fn tally(outcome: Outcome) {
    static TALLY: Mutex<(Tally, bool)> = Mutex::new((Tally { evaluated: 0, late: 0, no_hit: 0, no_guides: 0 }, false));
    let mut held = TALLY.lock().unwrap_or_else(|e| e.into_inner());
    let (tally, reported) = &mut *held;
    tally.add(outcome);
    if tally.dispatches() >= if *reported { REPORT_EVERY } else { REPORT_FIRST } {
        tracing::info!(
            "Ray Reconstruction, last {} armed dispatches: {}",
            tally.dispatches(),
            tally.line(guides::copies(), [CREATED.load(Relaxed), RELEASED.load(Relaxed)])
        );
        *tally = Tally::default();
        *reported = true;
    }
}

/// What the card's time in the feature's making and evaluation goes under
/// (`crate::cardzones`).
pub(crate) const CARD_RAY_RECONSTRUCTION: &str = "layer: DLSS ray reconstruction";

/// NGX's optimal render size for an output and mode (G-5.5), as its
/// `DLSSDOptimalSettingsCallback` gives it; None where the core gives no
/// callback or its maps' pointers cannot be read back. Its sharpness is
/// ignored (G-5.5). Called under [`lock`].
fn optimal_render(ngx: &Ngx, output: [u32; 2], quality: i32) -> Option<[u32; 2]> {
    let mut caps = std::ptr::null_mut();
    // SAFETY: the core's export; it writes the map's pointer.
    let result = unsafe { (ngx.capability)(&mut caps) };
    if !succeeded(result) || caps.is_null() {
        return None;
    }
    let map = Map { params: caps, layout: ngx.layout };
    let callback = map
        .reads_back_pointers()
        .then(|| map.get_pointer(c"DLSSDOptimalSettingsCallback"))
        .flatten()
        .filter(|p| !p.is_null());
    let optimal = callback.and_then(|callback| {
        map.set_u32(c"Width", output[0]);
        map.set_u32(c"Height", output[1]);
        map.set_i32(c"PerfQualityValue", quality);
        map.set_i32(c"RTXValue", 0);
        // SAFETY: NGX's `PFN_NVSDK_NGX_DLSS_GetOptimalSettingsCallback`
        // (`NVSDK_NGX_Result(*)(NVSDK_NGX_Parameter*)`, `__cdecl`), given
        // the map it came from.
        let callback: unsafe extern "C" fn(*mut Params) -> u32 = unsafe { std::mem::transmute(callback) };
        // SAFETY: a live map of the core's.
        let result = unsafe { callback(caps) };
        succeeded(result).then(|| Some([map.get_u32(c"OutWidth")?, map.get_u32(c"OutHeight")?])).flatten()
    });
    // SAFETY: a map from the capability call, which the caller destroys.
    unsafe { (ngx.destroy)(caps) };
    optimal
}

/// Whether NGX's optimal render size and the title's differ by more than
/// one line of the title's 16-pixel grid in either direction.
fn off_grid(optimal: [u32; 2], render: [u32; 2]) -> bool {
    optimal.iter().zip(render).any(|(&o, r)| o.abs_diff(r) > 16)
}

/// Makes a feature on `list` (raw) for `made` at perf-quality `quality`, by
/// the creation table of NVIDIA's helper (`NGX_D3D12_CREATE_DLSSD_EXT`)
/// plus the preset hints. Called under [`lock`].
fn make_feature(ngx: &Ngx, list: *mut c_void, ffx_flags: u32, made: Made, quality: i32) -> Option<Feature> {
    let _zone = larp_tracy::zone!("upscaler: make the ray reconstruction feature");
    let mut params = std::ptr::null_mut();
    // SAFETY: the export; it writes the map's pointer.
    let result = unsafe { (ngx.allocate)(&mut params) };
    if !succeeded(result) || params.is_null() {
        refused_once("allocating a parameter map", result);
        return None;
    }
    let map = Map { params, layout: ngx.layout };
    let flags = create_flags(ffx_flags);
    map.set_u32(c"CreationNodeMask", 1);
    map.set_u32(c"VisibilityNodeMask", 1);
    map.set_u32(c"Width", made.render[0]);
    map.set_u32(c"Height", made.render[1]);
    map.set_u32(c"OutWidth", made.output[0]);
    map.set_u32(c"OutHeight", made.output[1]);
    map.set_i32(c"PerfQualityValue", quality);
    map.set_i32(c"DLSS.Feature.Create.Flags", flags);
    map.set_i32(c"DLSS.Enable.Output.Subrects", 0);
    map.set_i32(c"DLSS.Denoise.Mode", DENOISE_MODE_UNIFIED);
    map.set_u32(c"DLSS.Roughness.Mode", ROUGHNESS_PACKED);
    map.set_u32(c"DLSS.Use.HW.Depth", DEPTH_HW);
    map.set_i32(c"FreeMemOnReleaseFeature", 1);
    for hint in [
        c"RayReconstruction.Hint.Render.Preset.DLAA",
        c"RayReconstruction.Hint.Render.Preset.Quality",
        c"RayReconstruction.Hint.Render.Preset.Balanced",
        c"RayReconstruction.Hint.Render.Preset.Performance",
        c"RayReconstruction.Hint.Render.Preset.UltraPerformance",
        c"RayReconstruction.Hint.Render.Preset.UltraQuality",
    ] {
        map.set_u32(hint, made.preset);
    }
    let mut handle = std::ptr::null_mut();
    let memory = |when| {
        if let Some(host) = crate::host::host() {
            host.log_video_memory(when);
        }
    };
    memory("right before the Ray Reconstruction feature is made");
    // SAFETY: an open host list, a map of the core's and its out pointer.
    let result = unsafe { (ngx.create)(list, NGX_FEATURE_RAY_RECONSTRUCTION, params, &mut handle) };
    memory("right after the Ray Reconstruction feature is made");
    if !succeeded(result) || handle.is_null() {
        // SAFETY: a map from `allocate`.
        unsafe { (ngx.destroy)(params) };
        refused_once("creating the feature", result);
        return None;
    }
    CREATED.fetch_add(1, Relaxed);
    *REFUSAL.lock().unwrap_or_else(|e| e.into_inner()) = None;
    let optimal = optimal_render(ngx, made.output, quality);
    tracing::info!(
        render = format_args!("{}x{}", made.render[0], made.render[1]),
        output = format_args!("{}x{}", made.output[0], made.output[1]),
        perf_quality = quality,
        preset = preset_name(made.preset),
        flags = format_args!("{flags:#x}"),
        ngx_optimal_render = %optimal.map_or("not given".to_owned(), |o| format!("{}x{}", o[0], o[1])),
        "Ray Reconstruction: feature made"
    );
    if let Some(optimal) = optimal
        && off_grid(optimal, made.render)
    {
        tracing::warn!(
            title = format_args!("{}x{}", made.render[0], made.render[1]),
            ngx = format_args!("{}x{}", optimal[0], optimal[1]),
            "Ray Reconstruction: the title's render size is more than one 16-pixel grid step from NGX's optimal one"
        );
    }
    Some(Feature { handle: handle as usize, params: params as usize, history: History::default(), made })
}

/// A creation that failed: kept for the status, said once (Super
/// Resolution runs instead).
fn refused_once(what: &str, result: u32) {
    *REFUSAL.lock().unwrap_or_else(|e| e.into_inner()) = Some(format!("{what}: {}", result_text(result)));
    static SAID: AtomicBool = AtomicBool::new(false);
    if !SAID.swap(true, Relaxed) {
        tracing::warn!(
            what,
            result = %result_text(result),
            "Ray Reconstruction: no feature; DLSS Super Resolution runs (not tried again until the size, mode or preset \
             changes; said once)"
        );
    }
}

/// Ray Reconstruction evaluated in place of Super Resolution, recorded into
/// `list` where the title's dispatch stands: its guide buffers first, then
/// the feature, made if it is not yet. `Some((result, reset))`: the
/// evaluation was recorded, Super Resolution is not to be this frame (an
/// evaluation that failed gives Ray Reconstruction up for the run, so the
/// next frame has Super Resolution); None: nothing was evaluated (no guide
/// buffers for this frame, or no feature), Super Resolution runs. The
/// list's state is NGX's or the guide pass's afterwards: the title's next
/// draw or dispatch sets its own.
pub(crate) fn evaluate(
    ngx: &Ngx,
    slot: &Slot,
    list: &HostList,
    state: &mut crate::draw::State,
    inputs: &Inputs,
) -> Option<(u32, bool)> {
    let _zone = larp_tracy::zone!("upscaler: ray reconstruction");
    let quality = rr_mode(inputs.render[0] as f32 / inputs.upscale[0].max(1) as f32)?;
    let asked = Made { render: inputs.render, output: inputs.upscale, preset: preset() };
    // A feature NGX refused for the same is not asked again, nor its inputs made.
    if *slot.refused.lock().unwrap_or_else(|e| e.into_inner()) == Some(asked) {
        return None;
    }
    let depth_inverted = inputs.ffx_flags & FFX_DEPTH_INVERTED != 0;
    // The camera's matrices at this dispatch, if the title's record is its camera.
    let camera = crate::dlssfg::view_matrices(inputs.planes, inputs.fov, depth_inverted);
    if camera.is_none() {
        static SAID: AtomicBool = AtomicBool::new(false);
        if !SAID.swap(true, Relaxed) {
            tracing::info!(
                "Ray Reconstruction: no camera for the upscaler's dispatch; the specular albedo takes N.V as 1 and no hit distance is given (said once)"
            );
        }
    }
    let Some(guides) = guides::record(list, state, inputs.render, inputs.depth, depth_inverted, camera.as_ref()) else {
        tally(Outcome::NoGuides);
        return None;
    };
    if guides.hit_distance.is_none() {
        static SAID: AtomicBool = AtomicBool::new(false);
        if !SAID.swap(true, Relaxed) {
            tracing::info!(
                "Ray Reconstruction: evaluated without a specular hit distance; the reflections' spatial filter was not \
                 seen this frame (reflections off or another path; said once, counted in the report)"
            );
        }
    }
    crate::cardzones::own(list, CARD_RAY_RECONSTRUCTION);
    let raw = list.list.as_raw();
    let mut made_here = false;
    let (feature, old) = {
        let mut held = slot.feature.lock().unwrap_or_else(|e| e.into_inner());
        let fits = held.as_ref().is_some_and(|f| f.made.fits(&asked));
        let mut refused = slot.refused.lock().unwrap_or_else(|e| e.into_inner());
        if fits {
            (held.clone(), None)
        } else if *refused == Some(asked) {
            (None, held.take())
        } else {
            made_here = true;
            let made = {
                let _held = lock();
                make_feature(ngx, raw, inputs.ffx_flags, asked, quality)
            };
            *refused = made.is_none().then_some(asked);
            let feature = made.map(Arc::new);
            let old = std::mem::replace(&mut *held, feature.clone());
            (feature, old)
        }
    };
    // The slot's share of a feature replaced goes outside its lock.
    drop(old);
    let Some(feature) = feature else {
        if made_here {
            // A creation that failed may have set NGX's own state on the list.
            state.after_foreign(list);
        }
        return None;
    };
    let map = Map { params: feature.params as *mut Params, layout: ngx.layout };
    let null = std::ptr::null_mut();
    let (result, reset) = {
        let _held = lock();
        let reset = feature.history.needs_reset(inputs.dispatch, inputs.reset);
        map.set_resource(c"Color", inputs.color);
        map.set_resource(c"Output", inputs.output);
        map.set_resource(c"Depth", inputs.depth);
        map.set_resource(c"MotionVectors", inputs.vectors);
        map.set_f32(c"Jitter.Offset.X", inputs.jitter[0]);
        map.set_f32(c"Jitter.Offset.Y", inputs.jitter[1]);
        let scale = inputs.vectors_scale.map(|s| if s == 0.0 { 1.0 } else { s });
        map.set_f32(c"MV.Scale.X", scale[0]);
        map.set_f32(c"MV.Scale.Y", scale[1]);
        map.set_i32(c"Reset", i32::from(reset));
        map.set_u32(c"DLSS.Render.Subrect.Dimensions.Width", inputs.render[0]);
        map.set_u32(c"DLSS.Render.Subrect.Dimensions.Height", inputs.render[1]);
        // No exposure of any kind (G-3.7).
        map.set_f32(c"DLSS.Pre.Exposure", 1.0);
        map.set_f32(c"DLSS.Exposure.Scale", 1.0);
        map.set_f32(c"FrameTimeDeltaInMsec", inputs.frame_ms);
        map.set_resource(c"DLSS.Input.DiffuseAlbedo", guides.diffuse);
        map.set_resource(c"DLSS.Input.SpecularAlbedo", guides.specular);
        // World normals, the roughness in their fourth channel (packed).
        map.set_resource(c"GBuffer.Normals", guides.normals_roughness);
        map.set_resource(c"GBuffer.Roughness", null);
        // Specular hit distance with the camera's matrices, or neither.
        let (hit, to_view, to_clip) = hit_inputs(camera.as_ref(), guides.hit_distance);
        map.set_resource(c"DLSSD.SpecularHitDistance", hit);
        map.set_pointer(c"WorldToViewMatrix", to_view);
        map.set_pointer(c"ViewToClipMatrix", to_clip);
        for unused in [
            c"GBuffer.SpecularMvec",
            c"ExposureTexture",
            c"TransparencyMask",
            c"DLSS.Input.Bias.Current.Color.Mask",
            c"DLSSD.ResponsivityMask",
            c"DLSSD.DepthOfFieldGuide",
            c"DLSSD.ScreenSpaceSubsurfaceScatteringGuide",
            c"DLSSD.ColorBeforeTransparency",
            c"DLSS.TransparencyLayer",
            c"DLSS.TransparencyLayerOpacity",
        ] {
            map.set_resource(unused, null);
        }
        // SAFETY: an open host list, a live feature and its map; every
        // pointer set lives until the call returns.
        let result = unsafe { (ngx.evaluate)(raw, feature.handle as *const c_void, map.params, std::ptr::null()) };
        feature.history.evaluated(inputs.dispatch, result);
        (result, reset)
    };
    // NGX left the list in a state of its own.
    state.after_foreign(list);
    let made = feature.made;
    // The list's run needs the feature: released only after it.
    list.hold(Box::new(feature));
    if succeeded(result) {
        *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some((made, crate::frame::current()));
        let hit = guides.hit_distance.is_some() && camera.is_some();
        tally(Outcome::Evaluated { late: guides.late, hit });
    } else {
        give_up(format!("its evaluation failed ({})", result_text(result)));
    }
    Some((result, reset))
}

#[cfg(test)]
mod feature_tests {
    use super::{Made, create_flags, offered_preset, rr_mode};

    #[test]
    fn only_the_modes_ray_reconstruction_lists_are_run() {
        assert_eq!(rr_mode(0.5), Some(0)); // Performance
        assert_eq!(rr_mode(0.58), Some(1)); // Balanced
        assert_eq!(rr_mode(1488.0 / 2560.0), Some(1)); // Balanced on the title's grid
        assert_eq!(rr_mode(0.667), Some(2)); // Quality
        assert_eq!(rr_mode(0.333), Some(3)); // Ultra Performance
        assert_eq!(rr_mode(1.0), Some(5)); // DLAA
        // "Ultra quality" (0.77) is no mode of Ray Reconstruction's.
        assert_eq!(rr_mode(0.77), None);
        assert_eq!(rr_mode(0.9), None);
    }

    #[test]
    fn create_flags_map_as_super_resolution_and_never_ask_exposure_or_sharpening() {
        const FFX_HDR: u32 = 1;
        const FFX_DISPLAY_RESOLUTION_MV: u32 = 2;
        const FFX_MV_JITTERED: u32 = 4;
        const FFX_DEPTH_INVERTED: u32 = 8;
        const FFX_AUTO_EXPOSURE: u32 = 32;
        // The title's context: HDR, render-size vectors, depth inverted, auto exposure.
        assert_eq!(create_flags(FFX_HDR | FFX_DEPTH_INVERTED | FFX_AUTO_EXPOSURE), 1 | 2 | 8);
        assert_eq!(create_flags(FFX_DISPLAY_RESOLUTION_MV), 0);
        assert_eq!(create_flags(FFX_MV_JITTERED), 2 | 4);
        for ffx in 0..=u8::MAX as u32 {
            let flags = create_flags(ffx);
            assert_eq!(flags & (32 | 64), 0, "{ffx:#x} -> {flags:#x}");
        }
    }

    #[test]
    fn a_feature_for_another_size_or_preset_does_not_fit() {
        let made = Made { render: [1488, 832], output: [2560, 1440], preset: 6 };
        assert!(made.fits(&made));
        // Exact render size: a smaller one does not fit (no dynamic resolution).
        assert!(!made.fits(&Made { render: [1280, 720], ..made }));
        assert!(!made.fits(&Made { render: [1488, 816], ..made }));
        assert!(!made.fits(&Made { output: [3840, 2160], ..made }));
        assert!(!made.fits(&Made { preset: 0, ..made }));
    }

    #[test]
    fn ngx_optimal_size_is_off_only_past_one_grid_step() {
        use super::off_grid;
        assert!(!off_grid([1485, 835], [1488, 832]));
        assert!(!off_grid([1504, 848], [1488, 832]));
        assert!(off_grid([1505, 832], [1488, 832]));
        assert!(off_grid([1488, 815], [1488, 832]));
    }

    #[test]
    fn only_a_preset_ngx_offers_is_asked_else_f() {
        assert_eq!(offered_preset(Some(13)), 6);
        assert_eq!(offered_preset(Some(5)), 5);
        assert_eq!(offered_preset(Some(4)), 4);
        assert_eq!(offered_preset(Some(0)), 0);
        assert_eq!(offered_preset(None), 6);
        for refused in [1, 2, 3, 7, 15, 99] {
            assert_eq!(offered_preset(Some(refused)), 6, "{refused}");
        }
    }
}

#[cfg(test)]
mod hit_distance_tests {
    use super::hit_inputs;

    #[test]
    fn without_a_camera_no_hit_distance_is_given() {
        let m = [[1.0f32, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
        let camera = (m, m);
        let hit = 0x1000 as *mut std::ffi::c_void;
        // Both: the texture and the two matrices, row by row.
        let (texture, to_view, to_clip) = hit_inputs(Some(&camera), Some(hit));
        assert_eq!(texture, hit);
        assert_eq!(to_view, camera.0.as_ptr().cast());
        assert_eq!(to_clip, camera.1.as_ptr().cast());
        // Either missing: neither (RR computes no specular motion from half of it).
        for (camera, hit) in [(None, Some(hit)), (Some(&camera), None), (None, None)] {
            let (texture, to_view, to_clip) = hit_inputs(camera, hit);
            assert!(texture.is_null() && to_view.is_null() && to_clip.is_null());
        }
    }
}

#[cfg(test)]
mod status_tests {
    use super::{Made, Outcome, Said, Tally, armed_for, status_of};

    #[test]
    fn the_status_says_what_runs_or_why_nothing_does() {
        let made = Made { render: [1488, 832], output: [2560, 1440], preset: 6 };
        let on = Said {
            asked: true,
            dlss: true,
            available: Ok(()),
            guides_given_up: None,
            given_up: None,
            refused: None,
            last: None,
        };
        assert!(status_of(&Said { asked: false, last: Some(made), ..on }).starts_with("Off"));
        let s = status_of(&Said { dlss: false, ..on });
        assert!(s.contains("DLSS"), "{s}");
        let s = status_of(&Said { available: Err("needs driver 580.0 or newer"), ..on });
        assert!(s.contains("580.0"), "{s}");
        let s = status_of(&Said { given_up: Some("its evaluation failed (0xbad00004)"), last: Some(made), ..on });
        assert!(s.contains("0xbad00004"), "{s}");
        let s = status_of(&Said { guides_given_up: Some("G-buffer target GB1 is not a plain 8-bit RGBA texture"), ..on });
        assert!(s.contains("GB1"), "{s}");
        // NGX's refusal is named, not taken for a wait.
        let s = status_of(&Said { refused: Some("0xbad00007 (FeatureNotSupported)"), ..on });
        assert!(s.contains("0xbad00007") && s.contains("NGX"), "{s}");
        let s = status_of(&Said { last: Some(made), ..on });
        assert!(s.contains('F') && s.contains("1488x832") && s.contains("2560x1440"), "{s}");
        let s = status_of(&on);
        assert!(s.contains("G-buffer"), "{s}");
    }

    #[test]
    fn the_hooks_are_armed_only_where_ray_reconstruction_can_run() {
        assert!(armed_for(true, true, false, 0.58));
        assert!(armed_for(true, true, false, 1.0));
        // Not able (off, unavailable on this machine, given up).
        assert!(!armed_for(false, true, false, 0.58));
        // An FSR or DittoSR context.
        assert!(!armed_for(true, false, false, 0.58));
        // Ultra quality, no mode of Ray Reconstruction's.
        assert!(!armed_for(true, true, false, 0.77));
        // NGX refused a feature for these sizes and preset: nothing copied
        // for it while they stay.
        assert!(!armed_for(true, true, true, 0.58));
    }

    #[test]
    fn the_report_counts_what_each_dispatch_had() {
        let mut t = Tally::default();
        t.add(Outcome::Evaluated { late: false, hit: true });
        t.add(Outcome::Evaluated { late: true, hit: false });
        t.add(Outcome::NoGuides);
        t.add(Outcome::Evaluated { late: false, hit: true });
        assert_eq!(t.dispatches(), 4);
        let line = t.line([5, 3], [1, 0]);
        for part in ["3 evaluated", "1 with a copy from before the last upscaler dispatch", "1 without a G-buffer", "1 without a hit distance",
            "5 G-buffer copies", "3 hit distance copies", "1 made", "0 released"]
        {
            assert!(line.contains(part), "{part}: {line}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::availability_of;

    const NGX_SUCCESS: i32 = 1;

    #[test]
    fn a_ready_feature_is_available() {
        assert_eq!(availability_of(Some(1), Some(0), Some(NGX_SUCCESS), (None, None)), Ok(()));
        // A driver that gives no init result or no driver flag is not refused for it.
        assert_eq!(availability_of(Some(1), None, None, (None, None)), Ok(()));
    }

    #[test]
    fn a_missing_model_names_its_library_and_folder() {
        for available in [None, Some(0)] {
            let why = availability_of(available, Some(0), Some(NGX_SUCCESS), (None, None)).unwrap_err();
            assert!(why.contains("nvngx_dlssd.dll"), "{why}");
            assert!(why.contains("model folder"), "{why}");
        }
    }

    #[test]
    fn an_old_driver_names_the_minimum_it_needs() {
        let why = availability_of(Some(1), Some(1), Some(NGX_SUCCESS), (Some(580), Some(0))).unwrap_err();
        assert!(why.contains("580.0"), "{why}");
        // Without the version NGX still says the driver is too old.
        let why = availability_of(Some(1), Some(1), Some(NGX_SUCCESS), (None, None)).unwrap_err();
        assert!(why.contains("driver"), "{why}");
    }

    #[test]
    fn a_failed_feature_init_is_shown_as_ngx_names_it() {
        let why = availability_of(Some(1), Some(0), Some(0xBAD0_0011_u32 as i32), (None, None)).unwrap_err();
        assert!(why.contains("0xbad00011"), "{why}");
        assert!(why.contains("Denied"), "{why}");
    }
}
