//! NVIDIA's neural rendering (DLSS 5) on the finished picture, before the interface and the panels come over it.
//!
//! The model wants the picture as it is shown (display colours), and the depth and movements of the frame, which the engine names when it has its
//! picture made as large as the screen and may write again before that is shown: they are copied there ([`copied`]) and wait until the list they
//! belong to goes to the card ([`ran`]). At the present ([`over`]) the model's answer goes into a texture of ours, which is shown in the picture's
//! place; the engine's own stays as it is. Where the model works at a part of the size, or the picture is made for a screen in HDR, it sees a
//! smaller one of eight bits, and its change is laid on the picture (`shaders/neural.hlsl`).
//!
//! It is called through the driver's part of NGX ([`super::dlss`]), which looks for `nvngx_dlssnr.dll` in the folders it was given at the start and
//! has the say whether file, card and driver will do. Nothing of it is in this program. From Darner's `dlss/neural.rs` (GPL-3.0-or-later). The file
//! of Darner's releases NGX refuses; [`super::neural_direct`] can call it past NGX, if asked to.
use std::any::Any;
use std::ffi::{CStr, c_void};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::*};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use larp_game::settings::NrLevel;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::Interface;

use super::decode::typeless;
use super::dlss_inputs::says;
use super::dlss::{GetParams, Map, Ngx, ONE, held, slot, well};
use super::generate::{self, Copies, Lie, Said, plain, texture, turn};
use super::neural_direct::{self, Direct};
use super::nvidia_files::{NEURAL as LIBRARY, folders};
use super::textures::Tex;
use crate::d3d::err;

const FEATURE: i32 = 18;
const SHADER: &[u8] = include_bytes!("../../shaders/neural.dxil");
/// What the model reads and writes when it does not get the picture itself.
const PROXY: DXGI_FORMAT = DXGI_FORMAT_R8G8B8A8_UNORM;
/// HDR10: the most a pixel's light is raised by the model's change.
const MOST: f32 = 2.0;
/// So long without a frame it can work on, and its memory on the card is let go.
const IDLE: Duration = Duration::from_secs(60);
/// After such a gap the model's own past is of no use.
const GAP: Duration = Duration::from_millis(250);
/// How long a state in which it only waits must last before the log hears of it.
const TOLD_AFTER: Duration = Duration::from_secs(2);

// ---- What is wanted -----------------------------------------------------------------------------------------------------------------------

static ASKED: AtomicBool = AtomicBool::new(false);
static FORCED: AtomicBool = AtomicBool::new(false);
/// How much of the picture's width and height the model works at (bits of a float).
static PART: AtomicU32 = AtomicU32::new(1f32.to_bits());
/// Counts how often it was switched: what was refused before is tried again.
static EPOCH: AtomicU64 = AtomicU64::new(0);
/// It takes no frame as things are (refused, or no NGX): nothing is copied for it.
static NO_USE: AtomicBool = AtomicBool::new(false);

/// The player switches it on or off; it counts from the next frame on.
pub(crate) fn ask(on: bool) {
    if ASKED.swap(on, Relaxed) != on {
        EPOCH.fetch_add(1, Relaxed);
        WORKED.store(false, Relaxed);
        NO_USE.store(false, Relaxed);
        if on {
            held(&SESSION).room.clear_pause_for_retry(Instant::now());
        }
    }
}

/// Bypass VRAM pressure and eviction guardrails when the player selects `force on`.
pub(crate) fn ask_force(on: bool) {
    if FORCED.swap(on, Relaxed) != on {
        EPOCH.fetch_add(1, Relaxed);
        NO_USE.store(false, Relaxed);
        if on {
            held(&SESSION).room = Room::NEW;
        }
    }
}

pub(crate) fn ask_part(part: f32) {
    let bits = part.clamp(0.25, 1.0).to_bits();
    if PART.swap(bits, Relaxed) != bits {
        clear_pause_for_retry();
    }
}

/// Grants a short grace window so transient hitches right after changing a live
/// graphics/Frame-Warp setting never trip the slow-frame eviction guard.
pub(crate) fn note_live_change() {
    held(&SESSION).room.note_live_change(Instant::now());
}

/// Clears any guardrail cooldown/pause so an explicit user action (Off->On, F3,
/// lowering NR resolution, changing preset, or F10 Reset GPU/FG) retries right away.
pub(crate) fn clear_pause_for_retry() {
    held(&SESSION).room.clear_pause_for_retry(Instant::now());
    NO_USE.store(false, Relaxed);
}

// Darner 91a50d0 (GPL-3.0-or-later). These are presentation settings, separate from
// the NGX options in dlss5.ini. Editing those options must leave both F10 controls intact.
const MOST_PASSES: u32 = 10;
static REQUESTED_PASSES: AtomicU32 = AtomicU32::new(1);
static COLOR: AtomicU32 = AtomicU32::new(1f32.to_bits());

pub(crate) fn ask_passes(passes: u32) {
    let passes = passes.clamp(1, MOST_PASSES);
    if REQUESTED_PASSES.swap(passes, Relaxed) != passes {
        EPOCH.fetch_add(1, Relaxed);
        NO_USE.store(false, Relaxed);
    }
}

pub(crate) fn ask_color(color: f32) {
    let color = color.clamp(0.0, 1.0);
    let before = f32::from_bits(COLOR.swap(color.to_bits(), Relaxed));
    if (before < 1.0) != (color < 1.0) {
        EPOCH.fetch_add(1, Relaxed);
        NO_USE.store(false, Relaxed);
    }
}

/// The model has worked since it was switched on.
static WORKED: AtomicBool = AtomicBool::new(false);

/// The card's device is gone. If the model had a part in this session, the next start is without it.
pub(super) fn lost() {
    if ASKED.load(Relaxed) && WORKED.load(Relaxed) {
        crate::settings::off_after_loss("neural_rendering");
    }
}

/// The run crashed in the model's library: the next start is without the model, or it would crash again and again. (R&S Studio leaves it out after any
/// run that ended without saying goodbye while it was on, the Task Manager's doing too: `nr-session.lock`.) `LARP_NR_GUARDRAILS=0`: it stays on.
pub(super) fn crashed(place: &str) {
    if ASKED.load(Relaxed) && guarded() && is_the_models(place) {
        crate::settings::off_after_loss("neural_rendering");
    }
}

fn is_the_models(place: &str) -> bool {
    let library = place.split('+').next().unwrap_or_default();
    library.rsplit(['\\', '/']).next().is_some_and(|name| name.eq_ignore_ascii_case(LIBRARY))
}

/// How the model works, as Darner's menu has it (`skin` below nought: as the model likes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Options {
    pub(crate) preset: u32,
    pub(crate) style: u32,
    pub(crate) intensity: f32,
    pub(crate) tone: f32,
    pub(crate) structure: f32,
    pub(crate) skin: f32,
    pub(crate) mask: bool,
    pub(crate) ui: bool,
}

/// As R&S Studio gives them (`crates/larp-gpu/src/dlss/nr.rs`).
pub(crate) const DEFAULTS: Options = Options { preset: 0, style: 0, intensity: 1.0, tone: 0.0, structure: 1.0, skin: -1.0, mask: true, ui: true };
impl Options {
    /// The model wants them when it is made and for every picture.
    fn tell(&self, map: Map) {
        let levels =
            [(c"DLSSNR.Intensity", self.intensity), (c"DLSSNR.LocalToneStrength", self.tone), (c"DLSSNR.LocalStructureStrength", self.structure), (c"DLSSNR.SkinStructureStrength", self.skin)];
        levels.into_iter().for_each(|(name, value)| map.f32(name, value));
        let choices = [(c"DLSSNR.Style", self.style), (c"DLSSNR.UseAutoMask", self.mask.into()), (c"DLSSNR.UICorrection", self.ui.into())];
        choices.into_iter().for_each(|(name, value)| map.u32(name, value));
    }
}

static OPTIONS: Mutex<Options> = Mutex::new(DEFAULTS);

/// One of the levels, which are options of `settings.ini`, from the next frame on; not chosen: as [`DEFAULTS`] has it.
pub(crate) fn ask_level(of: NrLevel, value: Option<f32>) {
    let mut options = held(&OPTIONS);
    let (level, usual, least) = match of {
        NrLevel::Intensity => (&mut options.intensity, DEFAULTS.intensity, 0.0),
        NrLevel::Structure => (&mut options.structure, DEFAULTS.structure, 0.0),
        NrLevel::Tone => (&mut options.tone, DEFAULTS.tone, 0.0),
        NrLevel::Skin => (&mut options.skin, DEFAULTS.skin, DEFAULTS.skin),
    };
    *level = value.filter(|v| v.is_finite()).map_or(usual, |v| v.clamp(least, 1.0));
}

/// The model's preset (`DLSSNR.Hint.Render.Preset`), an option of `settings.ini`: 0 to 3. A change makes the model anew.
pub(crate) fn ask_preset(preset: Option<u32>) {
    let preset = preset.map_or(DEFAULTS.preset, |v| v.min(3));
    let mut options = held(&OPTIONS);
    let before = options.preset;
    options.preset = preset;
    drop(options);
    if before != preset {
        EPOCH.fetch_add(1, Relaxed);
        clear_pause_for_retry();
    }
}

/// The model's look (`DLSSNR.Style`), an option of `settings.ini`: 0 standard, 1 natural, 2 cinematic, 3. Counts from the next frame on.
pub(crate) fn ask_style(style: Option<u32>) {
    let mut options = held(&OPTIONS);
    options.style = style.map_or(DEFAULTS.style, |v| v.min(3));
}

/// The others, which are F1's alone (`mask` and `ui` stay in `dlss5.ini`). They count from the next frame on.
pub(crate) fn configure(Options { mask, ui, .. }: Options) {
    let mut options = held(&OPTIONS);
    *options = Options { mask, ui, ..*options };
}

/// Whether it is wanted, and whether it made a picture lately.
pub(super) fn asked() -> bool {
    ASKED.load(Relaxed)
}

/// Whether DLSS 5 Neural Rendering currently owns an active model in VRAM.
static ACTIVE: AtomicBool = AtomicBool::new(false);

pub(crate) fn is_active() -> bool {
    ACTIVE.load(Relaxed)
}

pub(super) fn works() -> bool {
    asked() && held(&SESSION).last.is_some_and(|at| at.elapsed() < std::time::Duration::from_secs(1))
}

/// What it does now, for the menu.
pub(crate) fn status() -> String {
    if !ASKED.load(Relaxed) {
        return "DLSS 5 is off".into();
    }
    match held(&SESSION).told.last.as_str() {
        "" => "DLSS 5: no frame yet".into(),
        state => format!("DLSS 5: {state}"),
    }
}

/// The driver's part of NGX, whether or not that has an upscaler for this card, and its function that says what it can do.
static CORE: OnceLock<(Ngx, GetParams)> = OnceLock::new();

pub(super) fn core_is(ngx: &Ngx, able: GetParams) {
    let _ = CORE.set((*ngx, able));
}

// ---- What a frame gives --------------------------------------------------------------------------------------------------------------------

pub(super) struct Inputs {
    pub(super) copies: Arc<Copies>,
    said: Said,
}

/// What was gathered, on its way to a present.
struct Way {
    /// By the number of the list it was recorded in.
    pending: Vec<(u64, Inputs)>,
    /// Its list went to the card, and no present took it yet.
    ran: Option<Inputs>,
}

static WAY: Mutex<Way> = Mutex::new(Way { pending: Vec::new(), ran: None });
/// Something is pending.
static ANY: AtomicBool = AtomicBool::new(false);

impl Way {
    fn recorded(&mut self, list: u64, inputs: Inputs) {
        // (Lists that never go to the card leave theirs here.)
        if self.pending.len() >= 8 {
            self.pending.remove(0);
        }
        self.pending.push((list, inputs));
    }

    fn ran(&mut self, list: u64) {
        let Some(i) = self.pending.iter().position(|&(of, _)| of == list) else { return };
        let mut inputs = self.pending.remove(i).1;
        // (Nobody showed the one before: that the picture has nothing before it still counts.)
        inputs.said.reset |= self.ran.as_ref().is_some_and(|before| before.said.reset);
        self.ran = Some(inputs);
    }

    /// A present in flight still owns its copies. Leave the common cache
    /// alone if frame generation or Frame Warp is using it too.
    fn let_go(&mut self) {
        self.pending.clear();
        self.ran = None;
        ANY.store(false, Release);
        if generate::asked().0 == 0 && !super::warp::wanted() {
            generate::copies_go();
        }
    }
}

/// An upscaler's work is in `list`, which is open: the frame's depth and movements are copied behind it. Nothing, if nobody wants them.
/// `there`: the generator of pictures between the frames had them copied already. [`recorded`] has to follow. (Whoever makes the engine's picture as large as the screen calls both.)
pub(super) fn copied(list: &ID3D12GraphicsCommandList7, depth: &Tex, vectors: &Tex, said: Said, there: Option<&Arc<Copies>>) -> Option<Inputs> {
    if !ASKED.load(Relaxed) || NO_USE.load(Relaxed) {
        return None;
    }
    let copies = match there.map_or_else(|| generate::copy(list, depth, vectors, true), |there| Ok(there.clone())) {
        Ok(copies) => copies,
        Err(why) => {
            NO_USE.store(true, Relaxed);
            tracing::warn!("neural rendering: not until it is switched off and on: {why}");
            return None;
        }
    };
    Some(Inputs { copies, said })
}

/// They were recorded in the list of this number.
pub(super) fn recorded(list: u64, inputs: Inputs) {
    let mut way = held(&WAY);
    if !ASKED.load(Relaxed) || NO_USE.load(Acquire) {
        return;
    }
    way.recorded(list, inputs);
    ANY.store(true, Release);
}

/// The depth and movements of the frame that is shown next, if the model is to work on it.
pub(super) fn next() -> Option<Arc<Copies>> {
    if !ASKED.load(Relaxed) || NO_USE.load(Relaxed) {
        return None;
    }
    held(&WAY).ran.as_ref().map(|i| i.copies.clone())
}

/// The list of this number goes to the card.
#[inline]
pub(super) fn ran(list: u64) {
    if ANY.load(Acquire) {
        let mut way = held(&WAY);
        way.ran(list);
        ANY.store(!way.pending.is_empty(), Release);
    }
}

fn written(device: &ID3D12Device, size: [u32; 2], format: DXGI_FORMAT) -> Result<ID3D12Resource, String> {
    let res = texture(device, &plain(size, format, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS))?;
    super::card::priority_tiered(device, &res, D3D12_RESIDENCY_PRIORITY_HIGH);
    Ok(res)
}

// ---- Our passes around the model -------------------------------------------------------------------------------------------------------------

/// The constants of `shaders/neural.hlsl`.
#[repr(C)]
#[derive(Clone, Copy)]
struct Constants {
    resolve: u32,
    hdr: u32,
    first: u32,
    same_size: u32,
    size: [u32; 2],
    work: [u32; 2],
    white: f32,
    most: f32,
    colour: f32,
}
const WORDS: u32 = (size_of::<Constants>() / 4) as u32;

/// Three views a pass reads through and one it writes through.
const VIEWS: u32 = 4;
/// Passes until a view is written again: two a present, and more presents than are ever on their way.
const PASSES: u32 = 64;

struct Bridge {
    device: ID3D12Device,
    signature: ID3D12RootSignature,
    pipeline: ID3D12PipelineState,
    views: ID3D12DescriptorHeap,
    next: AtomicU32,
}

impl Bridge {
    fn new(device: &ID3D12Device) -> Result<Bridge, String> {
        let parameters = [D3D12_ROOT_PARAMETER1 {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
            Anonymous: D3D12_ROOT_PARAMETER1_0 { Constants: D3D12_ROOT_CONSTANTS { Num32BitValues: WORDS, ..Default::default() } },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
        }];
        let stretch = D3D12_STATIC_SAMPLER_DESC {
            Filter: D3D12_FILTER_MIN_MAG_MIP_LINEAR,
            AddressU: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            AddressV: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            AddressW: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            MaxLOD: D3D12_FLOAT32_MAX,
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            ..Default::default()
        };
        let desc = D3D12_VERSIONED_ROOT_SIGNATURE_DESC {
            Version: D3D_ROOT_SIGNATURE_VERSION_1_1,
            Anonymous: D3D12_VERSIONED_ROOT_SIGNATURE_DESC_0 {
                Desc_1_1: D3D12_ROOT_SIGNATURE_DESC1 {
                    NumParameters: 1,
                    pParameters: parameters.as_ptr(),
                    NumStaticSamplers: 1,
                    pStaticSamplers: &stretch,
                    Flags: D3D12_ROOT_SIGNATURE_FLAG_CBV_SRV_UAV_HEAP_DIRECTLY_INDEXED,
                },
            },
        };
        // SAFETY: descriptions that live for the calls, with a program of ours.
        unsafe {
            let mut blob = None;
            D3D12SerializeVersionedRootSignature(&desc, &mut blob, None).map_err(err("a root signature"))?;
            let blob: ID3DBlob = blob.ok_or("no root signature")?;
            let bytes = std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize());
            let signature: ID3D12RootSignature = device.CreateRootSignature(0, bytes).map_err(err("a root signature"))?;
            let desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
                // (Borrowed for the call.)
                pRootSignature: std::mem::transmute_copy(&signature),
                CS: D3D12_SHADER_BYTECODE { pShaderBytecode: SHADER.as_ptr().cast(), BytecodeLength: SHADER.len() },
                ..Default::default()
            };
            let heap = D3D12_DESCRIPTOR_HEAP_DESC {
                Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
                NumDescriptors: VIEWS * PASSES,
                Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                ..Default::default()
            };
            Ok(Bridge {
                device: device.clone(),
                pipeline: device.CreateComputePipelineState(&desc).map_err(err("a pipeline"))?,
                views: device.CreateDescriptorHeap(&heap).map_err(err("room for views"))?,
                signature,
                next: AtomicU32::new(0),
            })
        }
    }

    /// Records one pass over `over` texels of `into`.
    ///
    /// # Safety
    /// An open list; what is read is at home, `into` lies [`Lie::Written`], and all live until it has run.
    unsafe fn pass(&self, list: &ID3D12GraphicsCommandList7, read: &[(&ID3D12Resource, DXGI_FORMAT)], into: (&ID3D12Resource, DXGI_FORMAT), over: [u32; 2], constants: Constants) {
        let first = self.next.fetch_add(1, Relaxed) % PASSES * VIEWS;
        // SAFETY: the caller's; the views are this pass's alone until the ring comes round.
        unsafe {
            let start = self.views.GetCPUDescriptorHandleForHeapStart().ptr;
            let step = self.device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) as usize;
            let place = |i: u32| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: start + step * (first + i) as usize };
            for (i, &(texture, format)) in read.iter().enumerate() {
                let desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
                    Format: format,
                    ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
                    Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                    Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_SRV { MipLevels: 1, ..Default::default() } },
                };
                self.device.CreateShaderResourceView(texture, Some(&desc), place(i as u32));
            }
            let desc = D3D12_UNORDERED_ACCESS_VIEW_DESC { Format: into.1, ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D, ..Default::default() };
            self.device.CreateUnorderedAccessView(into.0, None, Some(&desc), place(VIEWS - 1));
            let constants = Constants { first, ..constants };
            list.SetDescriptorHeaps(&[Some(self.views.clone())]);
            list.SetComputeRootSignature(&self.signature);
            list.SetPipelineState(&self.pipeline);
            list.SetComputeRoot32BitConstants(0, WORDS, (&raw const constants).cast(), 0);
            list.Dispatch(over[0].div_ceil(8), over[1].div_ceil(8), 1);
        }
    }
}

// ---- The model -----------------------------------------------------------------------------------------------------------------------------

/// The library's names for a texture and the part of it that counts.
macro_rules! names {
    ($name:literal) => {
        names!(@ $name, "", "SubrectBaseX", "SubrectBaseY", "SubrectWidth", "SubrectHeight")
    };
    (@ $name:literal, $($tail:literal),*) => {
        [$(match CStr::from_bytes_with_nul(concat!("DLSSNR.", $name, $tail, "\0").as_bytes()) {
            Ok(name) => name,
            Err(_) => unreachable!(),
        }),*]
    };
}
/// Made by the library for one picture; let go of once no list that names it is on its way (each keeps a share).
struct Feature {
    ngx: Ngx,
    /// The library itself, where it is called past NGX.
    direct: Option<&'static Direct>,
    handle: usize,
    params: usize,
}

impl Drop for Feature {
    fn drop(&mut self) {
        let _one = held(&ONE);
        // SAFETY: made by the library for us; every list that used it has run.
        unsafe {
            match self.direct {
                Some(direct) => direct.release(self.handle as *mut c_void),
                None => _ = (self.ngx.release)(self.handle as *mut c_void),
            }
            (self.ngx.destroy)(self.params as *mut c_void);
        }
    }
}

impl Feature {
    fn new(ngx: Ngx, direct: Option<&'static Direct>, list: &ID3D12GraphicsCommandList7, [width, height]: [u32; 2]) -> Result<Feature, String> {
        let _one = held(&ONE);
        let mut params = std::ptr::null_mut();
        // SAFETY: a place for the answer.
        let said = unsafe { (ngx.allocate)(&mut params) };
        if !well(said) || params.is_null() {
            return Err(format!("no parameters ({said:#x})"));
        }
        let map = Map(params);
        let preset = held(&OPTIONS).preset;
        for name in [c"Width", c"OutWidth", c"DLSSNR.Width", c"DLSSNR.InputWidth", c"DLSSNR.OutputWidth", c"DLSSNR.Output.Width"] {
            map.u32(name, width);
        }
        for name in [c"Height", c"OutHeight", c"DLSSNR.Height", c"DLSSNR.InputHeight", c"DLSSNR.OutputHeight", c"DLSSNR.Output.Height"] {
            map.u32(name, height);
        }
        for (name, value) in [(c"DLSSNR.Enabled", 1), (c"CreationNodeMask", 1), (c"VisibilityNodeMask", 1), (c"DLSSNR.Hint.Render.Preset", preset)] {
            map.u32(name, value);
        }
        held(&OPTIONS).tell(map);
        let mut handle = std::ptr::null_mut();
        // SAFETY: an open list of ours, the parameters just filled, a place for the answer.
        let said = unsafe {
            match direct {
                Some(direct) => direct.create(list.as_raw(), FEATURE, params, &mut handle),
                None => (ngx.create)(list.as_raw(), FEATURE, params, &mut handle),
            }
        };
        if !well(said) || handle.is_null() {
            // SAFETY: made just now.
            unsafe { (ngx.destroy)(params) };
            return Err(format!("{said:#x}"));
        }
        Ok(Feature { ngx, direct, handle: handle as usize, params: params as usize })
    }

    /// The model works on `color`, of `size`, into `out`.
    ///
    /// # Safety
    /// An open list; `color` and the frame's copies are at home, `out` lies [`Lie::Written`], and all live until it has run, as does this.
    unsafe fn evaluate(&self, list: &ID3D12GraphicsCommandList7, color: &ID3D12Resource, out: &ID3D12Resource, size: [u32; 2], inputs: &Inputs, reset: bool) -> Result<(), String> {
        let _one = held(&ONE);
        let map = Map(self.params as *mut c_void);
        let said = &inputs.said;
        for name in [c"DLSSNR.Backbuffer", c"DLSSNR.ControlMask", c"DLSSNR.UI", c"DLSSNR.UIAlpha"] {
            map.resource(name, std::ptr::null_mut());
        }
        let parts: [(&ID3D12Resource, [u32; 2], [&CStr; 5]); 4] = [
            (color, size, names!("Color")),
            (out, size, names!("Output")),
            (&inputs.copies.depth, said.render, names!("Depth")),
            (&inputs.copies.vectors, said.vectors_size, names!("MVec")),
        ];
        for (texture, [width, height], [name, x, y, w, h]) in parts {
            map.resource(name, texture.as_raw());
            for (name, value) in [(x, 0), (y, 0), (w, width), (h, height)] {
                map.u32(name, value);
            }
        }
        held(&OPTIONS).tell(map);
        let or_one = |v: f32| if v == 0.0 { 1.0 } else { v };
        for (name, value) in [
            (c"DLSSNR.MVecScaleX", or_one(said.vectors_scale[0])),
            (c"DLSSNR.MVecScaleY", or_one(said.vectors_scale[1])),
        ] {
            map.f32(name, value);
        }
        for (name, value) in [
            (c"DLSSNR.Enabled", 1),
            (c"DLSSNR.Reset", reset.into()),
            (c"DLSSNR.DepthInverted", said.inverted.into()),
        ] {
            map.u32(name, value);
        }
        // SAFETY: the caller's.
        let said = unsafe {
            match self.direct {
                Some(direct) => direct.evaluate(list.as_raw(), self.handle as *const c_void, map.0),
                None => (self.ngx.evaluate)(list.as_raw(), self.handle as *const c_void, map.0, std::ptr::null()),
            }
        };
        if well(said) { Ok(()) } else { Err(format!("the library refuses a picture ({said:#x})")) }
    }
}

/// The file Darner's releases come with, where Darner looks for it. It has the library's name but another size than NVIDIA's own, and Darner calls
/// it past NGX.
fn beside(program: &Path) -> Option<PathBuf> {
    // (`dlss-nr-compat` is where the launcher puts it, beside `rinphetamin.exe`: the native program lies one folder further down.)
    let places = [Some(program), program.parent()];
    let folders = ["", "dlss-nr-compat", "dlss5-compat"];
    places.into_iter().flatten().flat_map(|at| folders.map(|folder| at.join(folder).join(LIBRARY))).find(|p| darner_s(p))
}

fn darner_s(file: &Path) -> bool {
    std::fs::metadata(file).is_ok_and(|m| m.is_file() && m.len() == neural_direct::SIZE)
}

/// It, wherever it is found.
fn darners() -> Option<PathBuf> {
    let program = std::env::current_exe().ok().and_then(|exe| exe.parent().map(PathBuf::from));
    // (`darner.exe`, which the player starts, lies in the game's folder; this program in one of its own there.)
    let game = std::env::var_os("LARP_GAME_DIR").map(PathBuf::from);
    folders().into_iter().map(|folder| folder.join(LIBRARY)).find(|f| darner_s(f)).or_else(|| [game, program].into_iter().flatten().find_map(|at| beside(&at)))
}

/// Why the library made nothing, as NGX and the folders have it; `said`: its answer.
fn why_not(able: GetParams, ngx: Ngx, said: &str) -> String {
    let (mut old, mut there) = (None, None);
    {
        let _one = held(&ONE);
        let mut can = std::ptr::null_mut();
        // SAFETY: a place for the answer, and what it made for us is given back.
        unsafe {
            if well(able(&mut can)) && !can.is_null() {
                let map = Map(can);
                if map.get(slot::GET_I32, c"DLSSNR.NeedsUpdatedDriver").is_some_and(|v| v != 0) {
                    old = Some([c"DLSSNR.MinDriverVersionMajor", c"DLSSNR.MinDriverVersionMinor"].map(|name| map.get(slot::GET_U32, name).unwrap_or(0)));
                }
                there = map.get(slot::GET_I32, c"DLSSNR.Available");
                (ngx.destroy)(can);
            }
        }
    }
    let file = folders().into_iter().map(|folder| folder.join(LIBRARY)).any(|f| f.is_file() && !darner_s(&f));
    reason(said, file, darners(), old, there == Some(0))
}

fn reason(said: &str, file: bool, other: Option<PathBuf>, old: Option<[u32; 2]>, none: bool) -> String {
    match (old, file, other) {
        (Some([major, minor]), ..) if major != 0 => format!("it needs NVIDIA's driver {major}.{minor:02} or a newer one ({said})"),
        (Some(_), ..) => format!("it needs a newer driver of NVIDIA's ({said})"),
        (None, false, Some(other)) => {
            format!("NVIDIA's own {LIBRARY} is not in the dlss folder or beside the program; {} is R&S Studio's, which NGX refuses ({said})", other.display())
        }
        (None, false, None) => format!("{LIBRARY} is not in the dlss folder or beside the program ({said})"),
        (None, true, _) if none => format!("this card or driver does not take it, or not this {LIBRARY} ({said})"),
        (None, true, _) => format!("NGX refuses it ({said})"),
    }
}

// ---- At the present ------------------------------------------------------------------------------------------------------------------------

/// A picture it can work on: the format it is seen in and the answer's. (What lies in the texture is what the screen is given, `screen.rs`.)
fn seen_as(format: u32, hdr: bool) -> Option<DXGI_FORMAT> {
    let plain = match format {
        27..=29 => DXGI_FORMAT_R8G8B8A8_UNORM,
        87 | 90 | 91 => DXGI_FORMAT_B8G8R8A8_UNORM,
        23 | 24 => DXGI_FORMAT_R10G10B10A2_UNORM,
        _ => return None,
    };
    (!hdr || plain == DXGI_FORMAT_R10G10B10A2_UNORM).then_some(plain)
}

/// The size the model works at: even numbers, and no fewer than it takes.
fn worked_at(size: [u32; 2], part: f32) -> [u32; 2] {
    if part >= 1.0 { size } else { size.map(|n| ((n as f32 * part / 2.0).round() as u32 * 2).clamp(64.min(n), n)) }
}

/// The part of the size that counts: the player's once it has stood for a moment. (Each other one has the model made anew.)
struct Settles {
    counts: f32,
    wish: Option<(f32, Instant)>,
}

impl Settles {
    fn to(&mut self, asked: f32, now: Instant) -> f32 {
        const STANDS: Duration = Duration::from_millis(250);
        match self.wish {
            _ if asked == self.counts => self.wish = None,
            Some((value, since)) if value == asked => {
                if now.saturating_duration_since(since) >= STANDS {
                    (self.counts, self.wish) = (value, None);
                }
            }
            _ => self.wish = Some((asked, now)),
        }
        self.counts
    }
}

// ---- Where the card's memory is short ----------------------------------------------------------------------------------------------------------

/// `LARP_NR_GUARDRAILS`: the model gives its memory back while the card has too little. (All of this from R&S Studio's `nr.rs`; the pressure of
/// its pool of textures has no like here.)
fn guarded() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| says("LARP_NR_GUARDRAILS"))
}

/// LARP_PC_NR_PRESSURE=0 keeps the original over-budget guardrails.
fn pressure_guard() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| says("LARP_PC_NR_PRESSURE"))
}

/// The library is called past NGX.
static PAST: AtomicBool = AtomicBool::new(false);

/// `LARP_NR_DIRECT_LEGACY=0`: whether it has to rest because DLSS makes more pictures than the driver offers for the card ([`super::unlock`]). Both at
/// once, with this library past NGX, hung some cards; RTX 40 mostly bear it, so nobody is asked to rest otherwise. (From R&S Studio's `nr/runtime.rs`, and
/// there from VODKA v0.8.0; GPL-3.0-or-later.)
fn beside_unlocked() -> bool {
    static RESTS: OnceLock<bool> = OnceLock::new();
    *RESTS.get_or_init(|| guarded() && std::env::var("LARP_NR_DIRECT_LEGACY").is_ok_and(|v| v.trim() == "0")) && PAST.load(Relaxed) && super::generate::unlocked()
}

/// Over its room by so much for so many frames in a row, or by much more once, and the model goes. (To open the phone takes some for a moment.)
const SLACK: u64 = 64 << 20;
const STRAINED: u32 = 30;
const FAR_OVER: u64 = 512 << 20;
/// It comes back when so much more than it needs has been free for so many frames: fewer if the card is not short at all, more if it was far over,
/// or if the model had just come back.
const SPARE: u64 = 256 << 20;
const ROOMY_FRAMES: u32 = 75;
const FRAMES: u32 = 120;
const SLOW_FRAMES: u32 = 300;
const JUST: u64 = 1800;

/// Minimum cooldown after an eviction spiral before DLSS 5 may allocate again.
const EVICTION_COOLDOWN: Duration = Duration::from_secs(60);
const EVICTION_STREAK_LIMIT: u32 = 6;
const SLOW_STREAK_LIMIT: u32 = 12;
const SETTING_GRACE: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spiral {
    None,
    Evicted,
    Stalled,
}

struct Pause {
    good: u32,
    roomy: u32,
    slow: bool,
    until: Option<Instant>,
}

struct Room {
    frame: u64,
    strained: u32,
    evicted_streak: u32,
    slow_streak: u32,
    grace_until: Option<Instant>,
    manual_retry: bool,
    pause: Option<Pause>,
    back: Option<u64>,
}

impl Room {
    const NEW: Room = Room {
        frame: 0,
        strained: 0,
        evicted_streak: 0,
        slow_streak: 0,
        grace_until: None,
        manual_retry: false,
        pause: None,
        back: None,
    };

    fn note_live_change(&mut self, now: Instant) {
        self.grace_until = Some(now + SETTING_GRACE);
        self.slow_streak = 0;
    }

    fn clear_pause_for_retry(&mut self, now: Instant) {
        self.pause = None;
        self.strained = 0;
        self.evicted_streak = 0;
        self.slow_streak = 0;
        self.grace_until = Some(now + SETTING_GRACE);
        self.manual_retry = true;
    }

    /// Protects DLSS 5 against WDDM eviction spirals: if Windows has evicted >= 256 MiB to RAM
    /// for >= 6 consecutive frames, or frame times stall >= 200 ms near budget for >= 12 frames
    /// outside the post-setting grace window, pause DLSS 5 with a 60 s cooldown and slow recovery.
    fn eviction_spiral(&mut self, there: bool, strayed_bytes: u64, frame_ms: f32, memory: Option<[u64; 2]>, now: Instant) -> Spiral {
        if !there {
            self.evicted_streak = 0;
            self.slow_streak = 0;
            return Spiral::None;
        }
        if strayed_bytes >= (256 << 20) {
            self.evicted_streak = self.evicted_streak.saturating_add(1);
        } else {
            self.evicted_streak = 0;
        }
        let in_grace = self.grace_until.is_some_and(|until| now < until);
        let tight = memory.is_some_and(|[used, room]| room != 0 && used.saturating_add(512 << 20) >= room);
        if in_grace {
            self.slow_streak = 0;
        } else if frame_ms >= 200.0 && tight {
            self.slow_streak = self.slow_streak.saturating_add(1);
        } else {
            self.slow_streak = 0;
        }
        if self.evicted_streak >= EVICTION_STREAK_LIMIT {
            self.evicted_streak = 0;
            self.slow_streak = 0;
            self.pause = Some(Pause { good: 0, roomy: 0, slow: true, until: Some(now + EVICTION_COOLDOWN) });
            return Spiral::Evicted;
        }
        if self.slow_streak >= SLOW_STREAK_LIMIT {
            self.evicted_streak = 0;
            self.slow_streak = 0;
            self.pause = Some(Pause { good: 0, roomy: 0, slow: true, until: Some(now + EVICTION_COOLDOWN) });
            return Spiral::Stalled;
        }
        Spiral::None
    }

    /// On small cards (< 11 GiB physical VRAM and < 10 GiB DXGI budget) leave 384 MiB for the engine;
    /// on 12 GB+ cards (e.g. RTX 4070 SUPER 11,997 MiB, even when Windows lowers dynamic DXGI budget
    /// to ~9.3–10.0 GiB) leave 128 MiB so DLSS 5 is not misclassified as an 8 GB card and deadlocked.
    fn pressure(&mut self, there: bool, memory: Option<[u64; 2]>, physical_vram: u64, need: u64, roomy: bool, now: Instant) -> bool {
        let large_card = physical_vram >= (11 << 30) || memory.is_some_and(|[_, room]| room >= (10 << 30));
        let budget = memory.filter(|&[_, room]| room != 0).map(|[used, room]| {
            let reserve = if large_card { 128 << 20 } else { 384 << 20 };
            [used, room.saturating_sub(reserve).max(1)]
        });
        // A failed query must never authorize a fresh model allocation.
        let must_wait_roomy = budget.is_none() || (!roomy && !large_card);
        if !there && (must_wait_roomy || budget.is_some_and(|[used, room]| room.saturating_sub(used) < need.saturating_add(SPARE))) {
            let slow = self.back.is_some_and(|at| self.frame - at <= JUST) || memory.is_some_and(|[used, room]| room != 0 && used.saturating_sub(room) > FAR_OVER);
            let pause = self.pause.get_or_insert(Pause { good: 0, roomy: 0, slow, until: None });
            pause.slow |= slow;
            // No good sample during a refusal, even if the budget just rose.
            return self.lacks(false, None, need, false, now);
        }
        self.lacks(there, budget, need, roomy || large_card, now)
    }

    /// Whether the model has to do without this frame. `there`: it is made. `memory`: what is used and how much may be; `need`: what it takes itself.
    fn lacks(&mut self, there: bool, memory: Option<[u64; 2]>, need: u64, roomy: bool, now: Instant) -> bool {
        self.frame += 1;
        let over = |by: u64| memory.is_some_and(|[used, room]| room != 0 && used.saturating_sub(room) > by);
        self.strained = if over(SLACK) { self.strained.saturating_add(1) } else { 0 };
        let Some(pause) = &mut self.pause else {
            // (Never for its own memory; one that is not made yet begins only where there is room.)
            if !(if there { over(FAR_OVER) || self.strained >= STRAINED } else { over(0) }) {
                return false;
            }
            let again = self.back.is_some_and(|at| self.frame - at <= JUST);
            self.pause = Some(Pause { good: 0, roomy: 0, slow: over(FAR_OVER) || again, until: None });
            return true;
        };
        let cooled = pause.until.is_none_or(|t| now >= t);
        let good = cooled && !there && memory.is_some_and(|[used, room]| room.saturating_sub(used) >= need.saturating_add(SPARE));
        pause.good = if good { pause.good + 1 } else { 0 };
        pause.roomy = if good && roomy { pause.roomy + 1 } else { 0 };
        if cooled && if pause.slow { pause.good >= SLOW_FRAMES } else { pause.roomy >= ROOMY_FRAMES || pause.good >= FRAMES } {
            (self.pause, self.back) = (None, Some(self.frame));
            return false;
        }
        true
    }
}

/// Estimated VRAM used by `nvngx_dlssnr.dll` itself (observed ~766 MiB at 3440x1440 on RTX 4070 SUPER).
fn model_vram(work: [u32; 2], passes: u32) -> u64 {
    let pixels = u64::from(work[0]).saturating_mul(u64::from(work[1]));
    let per_pass = (320u64 << 20).saturating_add(pixels.saturating_mul(96));
    per_pass.saturating_mul(u64::from(passes.max(1)))
}

/// What the model and the bridge textures around it take.
fn needs(key: &Key) -> u64 {
    let of = |[w, h]: [u32; 2]| u64::from(w) * u64::from(h);
    // Extra passes alternate with one additional texture, independent of the pass count.
    let bridge = 4 * of(key.size) + (8 + 4 * u64::from(key.passes > 1)) * of(key.work);
    bridge.saturating_add(model_vram(key.work, key.passes))
}

/// What it is made for. Anything else, and it is made anew.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Key {
    epoch: u64,
    size: [u32; 2],
    work: [u32; 2],
    format: u32,
    hdr: bool,
    passes: u32,
    /// Resolve even at full size in SDR when restoring the original colours.
    laid: bool,
}

struct Made {
    key: Key,
    /// Each pass owns its own temporal history.
    features: Vec<Feature>,
    /// Built once when the available pass count is known.
    status: String,
    aside: Option<ID3D12Resource>,
    /// What the model is shown and what it gives, where that is not the picture itself.
    between: Option<[ID3D12Resource; 2]>,
    out: ID3D12Resource,
}

struct Session {
    made: Option<Arc<Made>>,
    refused: Option<Key>,
    /// When the model last worked.
    last: Option<Instant>,
    told: Told,
    settles: Settles,
    room: Room,
    ahead: Ahead,
    #[cfg(test)]
    worked: u32,
}

/// Making it takes a third of a second, for which the first frame of the world would wait. So while there is nothing to work on (a menu, a load)
/// but the engine has begun with its upscaler, a thread makes it for the picture that was shown for so many frames, if the card has room to spare.
/// `LARP_NR_AHEAD=0` leaves it to that frame.
const AHEAD_AFTER: u32 = 60;
const AHEAD_ROOM: u64 = 2 << 30;

struct Ahead {
    seen: Option<Key>,
    frames: u32,
    /// Once for each time it is switched on.
    decided: Option<u64>,
    /// A thread is at it.
    busy: bool,
}

impl Ahead {
    const NEW: Ahead = Ahead { seen: None, frames: 0, decided: None, busy: false };

    /// A frame without anything to work on. Whether to make it now.
    fn due(&mut self, key: Key) -> bool {
        if self.busy || self.decided == Some(key.epoch) {
            return false;
        }
        if self.seen != Some(key) {
            (self.seen, self.frames) = (Some(key), 0);
        }
        self.frames += 1;
        let due = self.frames >= AHEAD_AFTER;
        if due {
            self.decided = Some(key.epoch);
        }
        due
    }
}

/// On a thread of its own.
fn make_ahead(device: &ID3D12Device, key: Key, seen: DXGI_FORMAT) {
    let began = Instant::now();
    let made = super::dlss::on_a_list_of_ours(device, |list| make(device, list, key, seen));
    let mut s = held(&SESSION);
    s.ahead.busy = false;
    // (What nobody wants any more goes; the card is through with it.)
    if !ASKED.load(Relaxed) || EPOCH.load(Relaxed) != key.epoch || s.made.is_some() || s.room.pause.is_some() {
        return;
    }
    match made {
        Ok(made) => {
            s.made = Some(Arc::new(made));
            tracing::info!("neural rendering: made ahead in {:?}", began.elapsed());
        }
        Err(why) => s.refuse(key, &why),
    }
}

static SESSION: Mutex<Session> = Mutex::new(Session { made: None, refused: None, last: None, told: Told { last: String::new(), waits: None }, settles: Settles { counts: 1.0, wish: None }, room: Room::NEW, ahead: Ahead::NEW, #[cfg(test)] worked: 0 });

/// What the log has heard: each state once, when it begins.
struct Told {
    last: String,
    waits: Option<(String, Instant)>,
}

impl Told {
    /// Whether to say `state` now. `sure`: it is not one that a single frame without anything makes.
    fn says(&mut self, state: &str, sure: bool, now: Instant) -> bool {
        if self.last == state {
            self.waits = None;
            return false;
        }
        if !sure {
            match &self.waits {
                Some((was, since)) if was == state => {
                    if now.saturating_duration_since(*since) < TOLD_AFTER {
                        return false;
                    }
                }
                _ => {
                    self.waits = Some((state.to_owned(), now));
                    return false;
                }
            }
        }
        self.waits = None;
        state.clone_into(&mut self.last);
        true
    }
}

impl Session {
    fn say(&mut self, state: &str, sure: bool) {
        if self.told.says(state, sure, Instant::now()) {
            if super::card::transitions() {
                tracing::info!(target:"nr_state", frame=super::card::frame_id(), asked=asked(), has_model=self.made.is_some(),
                    slow_hold=self.room.pause.as_ref().is_some_and(|p| p.slow), reason=state, "NR transition");
            } else {
                tracing::info!("neural rendering: {state}");
            }
        }
    }

    fn refuse(&mut self, key: Key, why: &str) {
        (self.made, self.refused, self.last) = (None, Some(key), None);
        NO_USE.store(true, Relaxed);
        self.say(&format!("not used, the picture stays as it is: {why}"), true);
    }

    fn make(&mut self, device: &ID3D12Device, list: &ID3D12GraphicsCommandList7, key: Key, seen: DXGI_FORMAT) -> Result<Arc<Made>, String> {
        let made = Arc::new(make(device, list, key, seen)?);
        self.made = Some(made.clone());
        (self.refused, self.last) = (None, None);
        Ok(made)
    }
}

/// All it takes for such a picture; `list` is open.
fn make(device: &ID3D12Device, list: &ID3D12GraphicsCommandList7, key: Key, seen: DXGI_FORMAT) -> Result<Made, String> {
    let &(ngx, able) = CORE.get().ok_or("there is no NGX")?;
    // (NGX has no views in a typeless texture's own format.)
    let between = if key.hdr || key.laid || key.work != key.size || typeless(key.format) {
        Some([written(device, key.work, PROXY)?, written(device, key.work, PROXY)?])
    } else {
        None
    };
    let out = written(device, key.size, seen)?;
    let feature = Feature::new(ngx, None, list, key.work).or_else(|said| {
        if !neural_direct::wanted() {
            return Err(why_not(able, ngx, &said));
        }
        let direct = neural_direct::get(device, darners()).and_then(|direct| Feature::new(ngx, Some(direct), list, key.work));
        PAST.store(direct.is_ok(), Relaxed);
        direct.map_err(|why| format!("{}; past NGX: {why}", why_not(able, ngx, &said)))
    })?;
    let direct = feature.direct;
    let mut features = vec![feature];
    let mut aside = None;
    if key.passes > 1 {
        let format = if between.is_some() { PROXY } else { seen };
        let more = written(device, key.work, format).and_then(|extra| {
            aside = Some(extra);
            for _ in 1..key.passes {
                features.push(Feature::new(ngx, direct, list, key.work)?);
            }
            Ok(())
        });
        if let Err(why) = more {
            if features.len() == 1 {
                aside = None;
            }
            tracing::warn!("neural rendering: created {} of {} passes: {why}", features.len(), key.passes);
        }
    }
    WORKED.store(true, Relaxed);
    tracing::info!("neural rendering: made for a picture of {:?} (format {}{}), the model works at {:?}, {} pass(es)", key.size, key.format, if key.hdr { ", HDR10" } else { "" }, key.work, features.len());
    let passes = features.len();
    let status = if passes < key.passes as usize {
        format!("running {passes} of {} passes, additional passes unavailable", key.passes)
    } else if passes > 1 {
        format!("it works on the picture as shown, {passes} passes")
    } else {
        "it works on the picture as shown".into()
    };
    Ok(Made { key, features, status, aside, between, out })
}

fn bridge(device: &ID3D12Device) -> Result<&'static Bridge, String> {
    static BRIDGE: OnceLock<Result<Bridge, String>> = OnceLock::new();
    BRIDGE.get_or_init(|| Bridge::new(device)).as_ref().map_err(Clone::clone)
}

fn notify_pause(title: &str, body: String, immediate: bool) {
    static LAST_PAUSE_NOTICE_MS: AtomicU64 = AtomicU64::new(0);
    static BEGAN: OnceLock<Instant> = OnceLock::new();
    let now_ms = BEGAN.get_or_init(Instant::now).elapsed().as_millis() as u64;
    let last = LAST_PAUSE_NOTICE_MS.load(Relaxed);
    if immediate || last == 0 || now_ms.saturating_sub(last) >= 60_000 {
        LAST_PAUSE_NOTICE_MS.store(now_ms, Relaxed);
        crate::panels::notice(title, body);
    }
}

/// The list [`over`] recorded into does not go to the card: what was made in it never was.
pub(super) fn not_run() {
    held(&SESSION).made = None;
}

/// A frame is shown, by `list`, which is open: the model works on `picture`. `white`: the picture is HDR10, and white is so many nits. What to show in
/// its place, at home when the list has run, and the format to see it in; none: the picture itself. `copies`: where the frame's depth and movements lie
/// for this list, if not where the engine's lists put them. `keeps`: what has to live until then.
///
/// # Safety
/// `picture` is at home and lives until the list has run.
pub(super) unsafe fn over(
    device: &ID3D12Device,
    list: &ID3D12GraphicsCommandList7,
    picture: &ID3D12Resource,
    white: Option<f32>,
    copies: Option<&Arc<Copies>>,
    keeps: &mut Vec<Box<dyn Any + Send>>,
) -> Option<(ID3D12Resource, DXGI_FORMAT)> {
    let mut s = held(&SESSION);
    if !ASKED.load(Relaxed) {
        ACTIVE.store(false, Relaxed);
        let old = s.made.take();
        if old.is_some() || !s.told.last.is_empty() {
            held(&WAY).let_go();
            (s.refused, s.last) = (None, None);
            s.room = Room::NEW;
            s.told = Told { last: String::new(), waits: None };
            tracing::info!("neural rendering: switched off");
        }
        drop(s);
        drop(old);
        return None;
    }
    let inputs = held(&WAY).ran.take();
    if CORE.get().is_none() {
        NO_USE.store(true, Relaxed);
        s.say("not used, the picture stays as it is: the driver's part of DLSS is not there or was not asked for", true);
        return None;
    }
    // SAFETY: a plain question about a live texture.
    let desc = unsafe { picture.GetDesc() };
    let size = [desc.Width as u32, desc.Height];
    let part = f32::from_bits(PART.load(Relaxed));
    // (Nothing is made yet: nothing would be made for nothing.)
    let part = if s.made.is_none() { s.settles = Settles { counts: part, wish: None }; part } else { s.settles.to(part, Instant::now()) };
    let color = f32::from_bits(COLOR.load(Relaxed));
    let key = Key {
        epoch: EPOCH.load(Relaxed),
        passes: REQUESTED_PASSES.load(Relaxed),
        laid: color < 1.0,
        size,
        work: worked_at(size, part),
        format: desc.Format.0 as u32,
        hdr: white.is_some(),
    };
    if s.refused == Some(key) {
        return None;
    }
    let Some(seen) = seen_as(key.format, key.hdr).filter(|_| desc.SampleDesc.Count == 1) else {
        s.refuse(key, &format!("it does not take a picture of format {}", key.format));
        return None;
    };
    if guarded() && !FORCED.load(Relaxed) {
        let now = Instant::now();
        let memory = super::card::memory_used();
        let physical_vram = super::card::get().map_or(0, |c| c.memory);
        let need = needs(&key);
        let roomy = !super::card::short();
        let strayed_bytes = super::strayed::bytes();
        let frame_ms = super::frames::latest().max(super::frames::usual()).as_secs_f32() * 1000.0;
        let there_now = s.ahead.busy || s.made.as_ref().is_some_and(|made| made.key == key);
        let spiral = s.room.eviction_spiral(there_now, strayed_bytes, frame_ms, memory, now);
        let lacks = match spiral {
            Spiral::Evicted => {
                let vram_msg = match memory {
                    Some([used, room]) => format!("{}/{} MiB", used >> 20, room >> 20),
                    None => "không đọc được".into(),
                };
                tracing::warn!(
                    "neural rendering: auto-paused — Windows evicted {} MiB to RAM (vram={}, frame={:.1}ms); rollback LARP_NR_GUARDRAILS=0",
                    strayed_bytes >> 20,
                    vram_msg,
                    frame_ms
                );
                notify_pause(
                    "DLSS 5 Tạm Dừng (VRAM)",
                    format!(
                        "Windows đẩy {} MiB sang RAM ({vram_msg}). Hạ NR Scale 75%/50% hoặc chọn Force on trong F10.",
                        strayed_bytes >> 20
                    ),
                    false,
                );
                true
            }
            Spiral::Stalled => {
                let vram_msg = match memory {
                    Some([used, room]) => format!("{}/{} MiB", used >> 20, room >> 20),
                    None => "không đọc được".into(),
                };
                tracing::warn!(
                    "neural rendering: auto-paused — {} slow frames >=200ms near VRAM limit (vram={}, frame={:.1}ms, evicted={} MiB); rollback LARP_NR_GUARDRAILS=0",
                    SLOW_STREAK_LIMIT,
                    vram_msg,
                    frame_ms,
                    strayed_bytes >> 20
                );
                notify_pause(
                    "DLSS 5 Tạm Dừng (VRAM)",
                    format!(
                        "{SLOW_STREAK_LIMIT} khung >200ms sát trần VRAM ({vram_msg}). Hạ NR Scale 75%/50% hoặc chọn Force on trong F10."
                    ),
                    false,
                );
                true
            }
            Spiral::None if pressure_guard() => s.room.pressure(there_now, memory, physical_vram, need, roomy, now),
            Spiral::None => {
                let made = s.made.is_some();
                s.room.lacks(made, memory, need, roomy, now)
            }
        };
        if lacks {
            ACTIVE.store(false, Relaxed);
            // Lists on their way keep their own Arc. Stop recording new copies
            // for the duration of the pause, including during a background build.
            if pressure_guard() && !NO_USE.swap(true, AcqRel) {
                held(&WAY).let_go();
            }
            let old = s.made.take();
            s.last = None;
            if spiral == Spiral::None && s.room.manual_retry {
                s.room.manual_retry = false;
                let detail = match memory {
                    Some([used, room]) => format!("{}/{} MiB, cần ~{} MiB trống", used >> 20, room >> 20, need.saturating_add(SPARE) >> 20),
                    None => format!("không đọc được budget, cần ~{} MiB trống", need.saturating_add(SPARE) >> 20),
                };
                notify_pause(
                    "DLSS 5 Chờ VRAM Trống",
                    format!("Chưa đủ VRAM để bật lại ({detail}). Hạ NR Scale 75%/50% hoặc chọn Force on trong F10."),
                    true,
                );
            }
            let reason = match spiral {
                Spiral::Evicted => "paused: Windows evicted VRAM to RAM",
                Spiral::Stalled => "paused: repeated slow frames near VRAM budget",
                Spiral::None if memory.is_none_or(|[_, budget]| budget == 0) => "waiting for a valid VRAM sample",
                Spiral::None if s.room.pause.as_ref().is_some_and(|p| p.slow) => "paused: extended VRAM protection after severe or repeated pressure",
                Spiral::None => "paused: waiting for stable VRAM headroom",
            };
            s.say(reason, true);
            drop(s);
            drop(old);
            return None;
        }
        s.room.manual_retry = false;
    } else if FORCED.load(Relaxed) {
        static STRESS_FRAMES: AtomicU32 = AtomicU32::new(0);
        static LAST_WARN_MS: AtomicU64 = AtomicU64::new(0);
        static BEGAN: OnceLock<Instant> = OnceLock::new();
        let memory = super::card::memory_used();
        let strayed_bytes = super::strayed::bytes();
        let critical = strayed_bytes >= (384 << 20)
            || memory.is_some_and(|[used, room]| room != 0 && used > room);
        if critical {
            let frames = STRESS_FRAMES.fetch_add(1, Relaxed) + 1;
            let now_ms = BEGAN.get_or_init(Instant::now).elapsed().as_millis() as u64;
            let last = LAST_WARN_MS.load(Relaxed);
            if frames >= 30 && (last == 0 || now_ms.saturating_sub(last) >= 60_000) {
                LAST_WARN_MS.store(now_ms, Relaxed);
                tracing::warn!(
                    "neural rendering: DLSS 5 Forced ON under critical VRAM pressure (strayed={} MiB, memory={:?}) - risk of DXGI_ERROR_DEVICE_HUNG (0x887A0006)",
                    strayed_bytes >> 20,
                    memory
                );
                crate::panels::notice(
                    "DLSS 5 VRAM Warning",
                    "VRAM full while DLSS 5 is Forced ON - risk of GPU hang (0x887A0006). Lower NR Scale to 50% or Upscaler Quality.",
                );
            }
        } else {
            STRESS_FRAMES.store(0, Relaxed);
        }
    }
    NO_USE.store(false, Release);
    let Some(mut inputs) = inputs else {
        // (A menu, a film, a load; or the engine's own upscaler, which names neither.)
        if s.last.is_some_and(|last| last.elapsed() > IDLE) {
            (s.made, s.last) = (None, None);
        }
        s.say("waits for a frame with depth and movements (they come with DLSS or FSR as the upscaler)", false);
        static AHEAD: OnceLock<bool> = OnceLock::new();
        if s.made.is_none() && *AHEAD.get_or_init(|| says("LARP_NR_AHEAD")) && super::dlss::has_context() && s.ahead.due(key) {
            let free = super::card::memory_used().is_some_and(|[used, room]| used + AHEAD_ROOM <= room);
            let device = device.clone();
            s.ahead.busy = free && std::thread::Builder::new().name("neural ahead".into()).spawn(move || make_ahead(&device, key, seen)).is_ok();
        }
        return None;
    };
    // (It is there in a moment: this frame is shown without it.)
    if s.ahead.busy && s.made.is_none() {
        return None;
    }
    let made = match s.made.clone().filter(|made| made.key == key) {
        Some(made) => Ok(made),
        None if beside_unlocked() => Err(String::new()),
        None => {
            // (Lists on their way keep the old one.)
            s.made = None;
            s.make(device, list, key, seen)
        }
    };
    if beside_unlocked() {
        made.into_iter().for_each(|made| keeps.push(Box::new(made)));
        (s.made, s.last) = (None, None);
        s.say("paused while DLSS makes more pictures than the driver offers for this card (LARP_NR_DIRECT_LEGACY=0)", true);
        return None;
    }
    if let Some(copies) = copies {
        inputs.copies = copies.clone();
    }
    let done = made.and_then(|made| {
        keeps.push(Box::new(made.clone()));
        keeps.push(Box::new(inputs.copies.clone()));
        let reset = inputs.said.reset || s.last.is_none_or(|last| last.elapsed() > GAP);
        // SAFETY: the caller's; what is ours is kept with the list, and lies at home between presents.
        unsafe { made.work(device, list, (picture, seen), (white, color), &inputs, reset) }?;
        Ok(made)
    });
    match done {
        Ok(made) => {
            ACTIVE.store(true, Relaxed);
            s.last = Some(Instant::now());
            #[cfg(test)]
            {
                s.worked += 1;
            }
            s.say(&made.status, true);
            Some((made.out.clone(), seen))
        }
        Err(why) => {
            s.refuse(key, &why);
            None
        }
    }
}

impl Made {
    /// # Safety
    /// As for [`over`]; this and the frame's copies live until the list has run.
    unsafe fn work(
        &self,
        device: &ID3D12Device,
        list: &ID3D12GraphicsCommandList7,
        (picture, seen): (&ID3D12Resource, DXGI_FORMAT),
        (white, color): (Option<f32>, f32),
        inputs: &Inputs,
        reset: bool,
    ) -> Result<(), String> {
        let Key { size, work, .. } = self.key;
        let Some([shown, given]) = &self.between else {
            // SAFETY: the caller's.
            return unsafe { passes(&self.features, list, picture, [&self.out, self.aside.as_ref().unwrap_or(&self.out)], size, inputs, reset) };
        };
        let bridge = bridge(device)?;
        // SAFETY: the caller's; each is turned before it is written and back before it is read.
        unsafe {
            encode(bridge, list, (picture, seen), shown, self.key, white);
            passes(&self.features, list, shown, [given, self.aside.as_ref().unwrap_or(given)], work, inputs, reset)?;
            resolve(bridge, list, (picture, seen), [shown, given], &self.out, constants(self.key, white, true, color));
        }
        Ok(())
    }
}

/// Alternate destinations backwards from the final pass so the last result always lands in the output texture.
fn gives_last(n: usize, of: usize) -> bool {
    (of - 1 - n) % 2 == 0
}

/// The models one after the other: the first on `picture`, each other on what the one before gave. The last one's answer is in `last`; `aside` is
/// another texture where there are several.
///
/// # Safety
/// As for [`Feature::evaluate`]; `last` and `aside` are at home, and are again behind this.
unsafe fn passes(features: &[Feature], list: &ID3D12GraphicsCommandList7, picture: &ID3D12Resource, [last, aside]: [&ID3D12Resource; 2], size: [u32; 2], inputs: &Inputs, reset: bool) -> Result<(), String> {
    let mut from = picture;
    for (n, feature) in features.iter().enumerate() {
        let into = if gives_last(n, features.len()) { last } else { aside };
        // SAFETY: the caller's; each is turned before it is written and back before it is read.
        unsafe {
            turn(list, &[into], Lie::Home, Lie::Written);
            let done = feature.evaluate(list, from, into, size, inputs, reset);
            turn(list, &[into], Lie::Written, Lie::Home);
            done?;
        }
        from = into;
    }
    Ok(())
}

/// At the picture's own size each pixel the model sees is one of the picture's. `LARP_NR_ENCODE_ONE_TAP=0`: it is the mean of four times that one.
fn one_tap() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| says("LARP_NR_ENCODE_ONE_TAP"))
}

fn constants(key: Key, white: Option<f32>, resolve: bool, colour: f32) -> Constants {
    Constants {
        resolve: resolve.into(),
        hdr: key.hdr.into(),
        first: 0,
        same_size: (key.size == key.work && (resolve || one_tap())).into(),
        size: key.size,
        work: key.work,
        white: white.unwrap_or(1.0).max(80.0),
        most: MOST,
        colour,
    }
}

/// What the model is shown, made of the picture.
///
/// # Safety
/// An open list; both are at home and live until it has run.
unsafe fn encode(bridge: &Bridge, list: &ID3D12GraphicsCommandList7, picture: (&ID3D12Resource, DXGI_FORMAT), shown: &ID3D12Resource, key: Key, white: Option<f32>) {
    // SAFETY: the caller's.
    unsafe {
        turn(list, &[shown], Lie::Home, Lie::Written);
        bridge.pass(list, &[picture], (shown, PROXY), key.work, constants(key, white, false, 1.0));
        turn(list, &[shown], Lie::Written, Lie::Home);
    }
}

/// The model's change, laid on the picture.
///
/// # Safety
/// As for [`encode`].
unsafe fn resolve(
    bridge: &Bridge,
    list: &ID3D12GraphicsCommandList7,
    picture: (&ID3D12Resource, DXGI_FORMAT),
    [shown, given]: [&ID3D12Resource; 2],
    out: &ID3D12Resource,
    params: Constants,
) {
    // SAFETY: the caller's.
    unsafe {
        turn(list, &[out], Lie::Home, Lie::Written);
        bridge.pass(list, &[picture, (shown, PROXY), (given, PROXY)], (out, picture.1), params.size, params);
        turn(list, &[out], Lie::Written, Lie::Home);
    }
}

#[cfg(test)]
#[path = "neural_tests.rs"]
pub(super) mod tests;

#[cfg(test)]
mod pressure_tests {
    use super::*;

    #[test]
    fn invalid_budget_cannot_start_or_count_toward_nr_recovery() {
        let now = Instant::now();
        let mut room = Room::NEW;
        let good = Some([7 << 30, 12 << 30]);
        assert!(room.pressure(false, None, 0, 0, true, now));
        for _ in 1..ROOMY_FRAMES {
            assert!(room.pressure(false, good, 0, 0, true, now));
        }
        assert!(room.pressure(false, Some([0, 0]), 0, 0, true, now));
        for _ in 1..ROOMY_FRAMES {
            assert!(room.pressure(false, good, 0, 0, true, now));
        }
        assert!(!room.pressure(false, good, 0, 0, true, now));
    }

    #[test]
    fn sustained_eviction_spiral_pauses_nr_immediately() {
        let t0 = Instant::now();
        let mut room = Room::NEW;
        let mem = Some([9 << 30, 10 << 30]);
        assert!((0..EVICTION_STREAK_LIMIT - 1).all(|_| room.eviction_spiral(true, 300 << 20, 45.0, mem, t0) == Spiral::None));
        assert_eq!(room.eviction_spiral(true, 300 << 20, 45.0, mem, t0), Spiral::Evicted);
        assert!(room.pause.as_ref().is_some_and(|p| p.slow && p.until.is_some()));
        // Cooldown holds recovery back until 60s have elapsed.
        let good = Some([5 << 30, 12 << 30]);
        assert!((0..SLOW_FRAMES + 10).all(|_| room.pressure(false, good, 0, 0, true, t0 + Duration::from_secs(30))));
        assert!((1..SLOW_FRAMES).all(|_| room.pressure(false, good, 0, 0, true, t0 + EVICTION_COOLDOWN)));
        assert!(!room.pressure(false, good, 0, 0, true, t0 + EVICTION_COOLDOWN));

        // Slow frame while tight triggers Spiral::Stalled after SLOW_STREAK_LIMIT frames.
        let mut room2 = Room::NEW;
        assert!((0..SLOW_STREAK_LIMIT - 1).all(|_| room2.eviction_spiral(true, 0, 250.0, Some([9800 << 20, 10 << 30]), t0) == Spiral::None));
        assert_eq!(room2.eviction_spiral(true, 0, 250.0, Some([9800 << 20, 10 << 30]), t0), Spiral::Stalled);
        assert!(room2.pause.as_ref().is_some_and(|p| p.slow));
        // When not active, never triggers.
        let mut room3 = Room::NEW;
        assert!((0..30).all(|_| room3.eviction_spiral(false, 600 << 20, 500.0, mem, t0) == Spiral::None));
    }

    #[test]
    fn small_cards_ignore_a_blip_and_pause_on_sustained_pressure() {
        let now = Instant::now();
        for room in [6 << 30, 8 << 30] {
            let mut state = Room::NEW;
            let tight = Some([room - (256 << 20), room]);
            assert!(!state.pressure(true, tight, 0, 0, false, now));
            assert!(!state.pressure(true, Some([room / 2, room]), 0, 0, true, now));
            assert!((1..STRAINED).all(|_| !state.pressure(true, tight, 0, 0, false, now)));
            assert!(state.pressure(true, tight, 0, 0, false, now));
        }
        // 12 GB+ cards (e.g. RTX 4070 SUPER) keep a lighter 128 MiB reserve so they don't drop DLSS 5 prematurely.
        let mut mid = Room::NEW;
        assert!((0..2 * STRAINED).all(|_| !mid.pressure(true, Some([(12 << 30) - (160 << 20), 12 << 30]), 0, 0, false, now)));
        let mut large = Room::NEW;
        assert!((0..2 * STRAINED).all(|_| !large.pressure(true, Some([(16 << 30) - (256 << 20), 16 << 30]), 0, 0, false, now)));
    }

    #[test]
    fn a_spike_or_repeat_pause_needs_a_full_stable_recovery() {
        let now = Instant::now();
        let room = 8 << 30;
        let good = Some([room - (2 << 30), room]);
        let mut state = Room::NEW;
        assert!(state.pressure(true, Some([room + (200 << 20), room]), 0, 0, false, now));
        assert!((1..SLOW_FRAMES).all(|_| state.pressure(false, good, 0, 0, true, now)));
        assert!(state.pressure(false, good, 0, 0, false, now), "an allocation just failed");
        assert!((1..SLOW_FRAMES).all(|_| state.pressure(false, good, 0, 0, true, now)));
        assert!(!state.pressure(false, good, 0, 0, true, now));
        for _ in 0..STRAINED {
            state.pressure(true, Some([room - (200 << 20), room]), 0, 0, false, now);
        }
        assert!(state.pause.is_some_and(|pause| pause.slow));
    }

    #[test]
    fn startup_includes_the_textures_and_spare_before_allocating() {
        let now = Instant::now();
        let room = 12 << 30;
        let need = 512 << 20;
        let mut state = Room::NEW;
        // 12 GiB uses 128 MiB reserve + 512 MiB need + 256 MiB spare = 896 MiB required headroom.
        assert!(state.pressure(false, Some([room - (700 << 20), room]), 0, need, true, now));
        let enough = Some([room - (2 << 30), room]);
        assert!((1..ROOMY_FRAMES).all(|_| state.pressure(false, enough, 0, need, true, now)));
        assert!(!state.pressure(false, enough, 0, need, true, now));
    }

    #[test]
    fn reserve_threshold_switches_at_10240_mib_and_waits_for_missing_inputs() {
        let now = Instant::now();
        let need = 512 << 20;
        // 10239 MiB uses 384 MiB reserve (+512 need +256 spare = 1152 MiB).
        let below = 10_239u64 << 20;
        let mut r_below = Room::NEW;
        assert!(r_below.pressure(false, Some([below - (1000 << 20), below]), 0, need, true, now));

        // 10240 MiB uses 128 MiB reserve (+512 need +256 spare = 896 MiB):
        // 1000 MiB free fits immediately without entering pause.
        let at_10g = 10_240u64 << 20;
        let mut r_at = Room::NEW;
        assert!(!r_at.pressure(false, Some([at_10g - (1000 << 20), at_10g]), 0, need, true, now));

        // Missing inputs (wait) stays silent before 2s, reports once at 2s/10s/65s.
        let mut told = Told { last: String::new(), waits: None };
        let t0 = Instant::now();
        assert!(!told.says("waits", false, t0));
        assert!(told.says("waits", false, t0 + Duration::from_secs(2)));
        assert!(!told.says("waits", false, t0 + Duration::from_secs(10)));
        assert!(!told.says("waits", false, t0 + Duration::from_secs(65)));
    }

    #[test]
    fn physical_12gb_card_keeps_large_card_reserve_even_when_dxgi_budget_dips_below_10gib() {
        let now = Instant::now();
        let physical_vram = 11_997u64 << 20; // RTX 4070 SUPER
        let dxgi_budget = 9_500u64 << 20; // Shrunk by Windows/background apps below 10 GiB
        let need = 512u64 << 20;
        // 128 MiB reserve + 512 MiB need + 256 MiB spare = 896 MiB required.
        // With 1000 MiB free and roomy=false (pressure=tight), physical 12 GB must start immediately!
        let mut state = Room::NEW;
        assert!(!state.pressure(false, Some([dxgi_budget - (1000 << 20), dxgi_budget]), physical_vram, need, false, now));
        // Same inputs with unknown physical VRAM (0) still treat < 10 GiB as small card and pause.
        let mut small = Room::NEW;
        assert!(small.pressure(false, Some([dxgi_budget - (1000 << 20), dxgi_budget]), 0, need, false, now));
    }

    #[test]
    fn setting_change_grace_blocks_false_slow_frame_auto_pause_but_keeps_eviction_guard() {
        let t0 = Instant::now();
        let mem = Some([9_200u64 << 20, 9_500u64 << 20]);
        let mut room = Room::NEW;
        room.note_live_change(t0);
        // 20 slow frames inside the 5s grace window never trip Spiral::Stalled.
        assert!((0..20).all(|i| room.eviction_spiral(true, 216 << 20, 350.0, mem, t0 + Duration::from_millis(i * 100)) == Spiral::None));
        // Sustained >=256 MiB eviction still trips Spiral::Evicted even during grace.
        assert!((0..EVICTION_STREAK_LIMIT - 1).all(|_| room.eviction_spiral(true, 300 << 20, 350.0, mem, t0 + Duration::from_secs(2)) == Spiral::None));
        assert_eq!(room.eviction_spiral(true, 300 << 20, 350.0, mem, t0 + Duration::from_secs(2)), Spiral::Evicted);
    }

    #[test]
    fn clear_pause_for_retry_clears_cooldown_and_arms_manual_retry_flag() {
        let t0 = Instant::now();
        {
            let mut s = held(&SESSION);
            s.room.pause = Some(Pause { good: 0, roomy: 0, slow: true, until: Some(t0 + EVICTION_COOLDOWN) });
            s.room.strained = STRAINED;
            s.room.evicted_streak = 4;
            s.room.slow_streak = 8;
        }
        NO_USE.store(true, Relaxed);
        clear_pause_for_retry();
        let s = held(&SESSION);
        assert!(s.room.pause.is_none());
        assert_eq!(s.room.strained, 0);
        assert_eq!(s.room.evicted_streak, 0);
        assert_eq!(s.room.slow_streak, 0);
        assert!(s.room.manual_retry);
        assert!(s.room.grace_until.is_some());
        assert!(!NO_USE.load(Relaxed));
    }

    #[test]
    fn needs_includes_dlssnr_model_footprint_across_resolutions() {
        let make = |size: [u32; 2], passes: u32| Key { epoch: 0, size, work: size, format: 28, hdr: false, passes, laid: false };
        let fhd = needs(&make([1920, 1080], 1)) >> 20;
        let qhd = needs(&make([2560, 1440], 1)) >> 20;
        let uw = needs(&make([3440, 1440], 1)) >> 20;
        let uhd = needs(&make([3840, 2160], 1)) >> 20;
        let uw2 = needs(&make([3440, 1440], 2)) >> 20;
        assert!((520..=560).contains(&fhd), "1080p={fhd} MiB");
        assert!((680..=730).contains(&qhd), "1440p={qhd} MiB");
        assert!((800..=860).contains(&uw), "3440x1440={uw} MiB");
        assert!((1100..=1200).contains(&uhd), "4K={uhd} MiB");
        assert!(uw2 > uw + 600, "2 passes={uw2} MiB vs 1 pass={uw} MiB");
    }

    #[test]
    fn ask_force_clears_pause_state_and_bypasses_guardrails() {
        let now = Instant::now();
        {
            let mut s = held(&SESSION);
            s.room.pause = Some(Pause { good: 0, roomy: 0, slow: true, until: Some(now + EVICTION_COOLDOWN) });
        }
        NO_USE.store(true, Relaxed);
        FORCED.store(false, Relaxed);
        ask_force(true);
        assert!(FORCED.load(Relaxed));
        assert!(!NO_USE.load(Relaxed));
        assert!(held(&SESSION).room.pause.is_none());
        ask_force(false);
        assert!(!FORCED.load(Relaxed));
    }
}
