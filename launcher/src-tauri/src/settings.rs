use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::Path,
};

use anyhow::{Context, Result, ensure};
use serde::Serialize;

#[allow(dead_code)]
#[path = "../../../crates/larp-game/src/settings.rs"]
mod title;
pub use title::{Page, SETTINGS};

pub type Values = BTreeMap<String, String>;
pub const DEFAULT: &str = "default";

pub fn output_name(name: &str) -> String {
    let text: String = name
        .chars()
        .map(|c| if c.is_control() || matches!(c, ';' | '#') { ' ' } else { c })
        .collect();
    text.trim().chars().take(80).collect()
}

fn is_output_name(name: &str) -> bool {
    !name.is_empty() && output_name(name) == name
}

// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later.
// 0.6.0: changes graphics options only (`apply_ps5_pro_preset_for`).
const PS5_PRO_PRESET: &[(&str, &str)] = &[
    ("upscaler", "dlss"),
    ("upscaler_mode", "quality"),
    ("ray_reconstruction", "on"),
    // Max Ray Tracing goes with Ray Reconstruction (`ps5_pro_values_for`): without it the
    // edges of car windows fray and reflections smear while the camera turns.
    ("beer_rr", "on"),
    ("frame_generation", "off"),
    ("frame_generator", "dlss"),
    ("frame_rate", "60"),
    ("first_person", "off"),
    ("motion_blur", "off"),
    ("reflex", "on"),
    ("draw_scale", "100%"),
    // 0.5.1: as VODKA and LMB ship it (ultra structures, ray-traced shadows of distant
    // lights, long shadows below); the guarded options stay off (screen-space sun
    // shadows 0, VRS, tree tessellation, unclamped volumetrics: larp-hle clamps them).
    ("bvh_quality", "ultra"),
    ("rt_directional_shadows", "low"),
    ("rt_lod_light_shadows", "on"),
    ("rt_dynamic_shadows", "on"),
    // Ultra GI produces white outdoor fog (see larp-hle's clamp_gi_ultra).
    ("global_illumination_quality", "high"),
    ("reflection_quality", "high"),
    ("mirror_quality", "high"),
    ("directional_shadow_quality", "high"),
    ("local_shadow_quality", "high"),
    ("shadow_soft_shadows", "high"),
    ("directional_screen_space_shadow_quality", "0"),
    ("desired_fps", "60"),
    // Leave the aggregate graphics_quality_preset at the title default, as
    // in PS5 Pro.ini. Select the individual quality levels explicitly.
    ("lighting_quality", "high"),
    ("particle_quality", "high"),
    ("subsurface_scatter_quality", "high"),
    ("tessellation", "high"),
    ("texture_quality", "high"),
    ("volumetrics_quality", "medium"),
    ("water_quality", "high"),
    ("async_compute_enabled", "off"),
    ("damage_models_enabled", "on"),
    ("decal_quality", "high"),
    ("decoration_resolution_shift", "0"),
    ("deepsurface_quality", "high"),
    ("fur_display_quality", "high"),
    ("hair_gpu_memory_budget", "high"),
    ("hair_simulation_quality", "high"),
    ("texture_streaming_quality", "high"),
    // The console's own value for both. "high", as before, was a step below it.
    ("ped_max_texture_quality", "ultra"),
    ("ped_prop_max_texture_quality", "ultra"),
    ("pom_quality", "high"),
    ("shadow_alpha_shadow_quality", "high"),
    ("shadow_alpha_tinted_shadows", "on"),
    ("shadow_grass_shadows", "high"),
    ("shadow_long_shadows", "on"),
    ("shadow_particle_shadows", "on"),
    ("tree_tessellation_enabled", "off"),
    ("vehicle_max_texture_quality", "ultra"),
    ("vehicle_hd_count", "2"),
    ("volumetrics_lighting_quality", "medium"),
    // Keep the raymarch grid aligned with interior occlusion under DLSS.
    ("volumetrics_raymarch_resolution_unclamped", "off"),
    ("water_lighting_quality", "high"),
    ("water_simulation_quality", "high"),
    ("water_surface_wave_sim_quality", "high"),
    ("weapon_max_texture_quality", "high"),
    ("map_msaa", "on"),
    ("vrs_enabled", "off"),
    ("timecycle_quality", "medium"),
];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Definition {
    key: &'static str,
    label: &'static str,
    description: &'static str,
    choices: Vec<&'static str>,
    default_detail: Option<&'static str>,
    advanced: bool,
    launch_only: bool,
}

struct FileSetting {
    key: &'static str,
    page: Page,
    label: &'static str,
    about: &'static str,
    choices: title::TitleChoices,
    default_detail: Option<&'static str>,
    at_launch: bool,
    free: Option<fn(&str) -> bool>,
}

fn native_def(
    key: &'static str,
    label: &'static str,
    about: &'static str,
    texts: &'static [title::Choice],
    usual: &'static str,
) -> FileSetting {
    FileSetting {
        key,
        page: Page::Picture,
        label,
        about,
        choices: title::TitleChoices::Fixed(texts),
        default_detail: Some(usual),
        at_launch: false,
        free: None,
    }
}

const NO_CHOICES: &[title::Choice] = &[];

fn is_output(id: &str) -> bool {
    id.starts_with('{') && id.len() < 200 && id.chars().all(|c| c.is_ascii_graphic() && !matches!(c, ';' | '#' | '='))
}

macro_rules! scene_levels {
    ($($n:literal),+) => {
        const DARKENING_CHOICES: &[title::Choice] = &[
            title::Choice { text: "custom", value: -1.0 },
            title::Choice { text: "0%", value: 0.0 },
            $(title::Choice { text: concat!($n, "%"), value: $n as f64 / 100.0 }),+
        ];
        const TEMPERATURE_CHOICES: [title::Choice; 201] = {
            let mut choices = [title::Choice { text: "0%", value: 0.0 }; 201];
            $(
                choices[100 - $n] = title::Choice { text: concat!("-", $n, "%"), value: -($n as f64) / 100.0 };
                choices[100 + $n] = title::Choice { text: concat!("+", $n, "%"), value: $n as f64 / 100.0 };
            )+
            choices
        };
    };
}
scene_levels!(
    1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25,
    26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50,
    51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75,
    76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 94, 95, 96, 97, 98, 99, 100
);

fn native_upscaling() -> [FileSetting; 4] {
    use title::Choice;
    const fn c(text: &'static str, value: f64) -> Choice { Choice { text, value } }
    const SWITCH: &[Choice] = &[c("off", 0.0), c("on", 1.0)];
    const DLSS_PRESETS: &[Choice] = &[c("k", 11.0), c("j", 10.0), c("m", 13.0), c("l", 12.0)];
    const NR_PASSES: &[Choice] = &[
        c("1", 1.0), c("2", 2.0), c("3", 3.0), c("4", 4.0), c("5", 5.0),
        c("6", 6.0), c("7", 7.0), c("8", 8.0), c("9", 9.0), c("10", 10.0),
    ];
    const NR_COLOR_TONE: &[Choice] = &[
        c("0%", 0.0), c("5%", 0.05), c("10%", 0.1), c("15%", 0.15), c("20%", 0.2), c("25%", 0.25), c("30%", 0.3),
        c("35%", 0.35), c("40%", 0.4), c("45%", 0.45), c("50%", 0.5), c("55%", 0.55), c("60%", 0.6), c("65%", 0.65),
        c("70%", 0.7), c("75%", 0.75), c("80%", 0.8), c("85%", 0.85), c("90%", 0.9), c("95%", 0.95), c("100%", 1.0),
    ];
    [
        native_def("dlss_preset", "DLSS model", "The model DLSS works with. Default: M, and K at native size, where M costs more of the card's time.", DLSS_PRESETS, "m, k on RTX 20 and 30"),
        native_def("fsr4_int8", "FSR 4 INT8 model", "FSR with your own amd_fidelityfx_upscaler_dx12.dll from the folder fsr4-int8 beside settings.ini in the place of AMD's. Applies at the next launch.", SWITCH, "off"),
        native_def("nr_passes", "NR Passes", "Run DLSS 5 on its own result up to ten times. Each pass costs GPU time and memory. Changing the count reloads the model.", NR_PASSES, "1"),
        native_def("nr_color_tone", "NR Color Tone", "Blend in DLSS 5 colors. At 0% only light and detail change. Below 100% this adds a color pass and may reload the model.", NR_COLOR_TONE, "100%"),
    ]
}

fn native_ray_tracing() -> [FileSetting; 12] {
    use title::Choice;
    const fn c(text: &'static str, value: f64) -> Choice { Choice { text, value } }
    const SWITCH: &[Choice] = &[c("off", 0.0), c("on", 1.0)];
    const HW_BUILD: &[Choice] = &[c("card", 1.0)];
    const HW_TRIANGLES: &[Choice] = &[c("on", 1.0)];
    const HW_COMPACT: &[Choice] = &[c("title", 1.0)];
    const SHADOW_LIFT: &[Choice] = &[
        c("off", 0.0), c("10%", 0.03), c("20%", 0.06), c("30%", 0.09), c("40%", 0.12), c("50%", 0.15),
        c("60%", 0.18), c("70%", 0.21), c("80%", 0.24), c("90%", 0.27), c("100%", 0.3),
    ];
    const LIGHT_ESTIMATE: &[Choice] = &[c("0.8", 0.8), c("1", 1.0), c("0.5", 0.5), c("off", 0.0)];
    const NEUTRAL_PROBE: &[Choice] = &[c("off", 0.0), c("on", 0.3)];
    const FOG_CAP: &[Choice] = &[c("1", 1.0), c("0.5", 0.5), c("0.6", 0.6), c("0.75", 0.75), c("1.5", 1.5), c("2", 2.0), c("no cap", 0.0)];
    const MIRROR_LIGHT: &[Choice] = &[c("1", 1.0), c("off", 0.0), c("2", 2.0), c("4", 4.0)];
    [
        native_def("full_reflections", "Full-detail reflections", "Traces ray-traced reflections at full detail at every quality level, as the title's Ultra does. Costs GPU time. Applies at the next launch.", SWITCH, "off"),
        native_def("hw_rt_host", "RT build (hardware)", "The card's own builder, in memory of its own. There is no other way in this program.", HW_BUILD, "card"),
        native_def("hw_rt_positions", "RT hit triangles (HW)", "Programs always find the triangles that rays hit. There is no other way in this program.", HW_TRIANGLES, "on"),
        native_def("hw_rt_compact", "RT compaction (HW)", "Structures are made smaller when the title asks for it. There is no other way in this program.", HW_COMPACT, "title"),
        native_def("distant_rt_shadows", "Distant RT shadows", "Off: far lights throw no shadows by rays, which is a little faster.", SWITCH, "on"),
        native_def("shadow_lift", "Gray shadow lift", "Makes the dark parts of the finished picture lighter; bright ones and the interface stay. In HDR black stays black as well.", SHADOW_LIFT, "off"),
        native_def("water_light", "Water light", "Off: no light in the depth of water, which is darker and bluer then, and a little faster.", SWITCH, "on"),
        native_def("light_estimate", "Light estimate", "Puts an estimate where rays would find the light of walls and floors. More is brighter in the shade; off, rooms are dark. Only with ray tracing off.", LIGHT_ESTIMATE, "0.8"),
        native_def("neutral_probe", "Neutral probe light", "The same faint grey light everywhere in place of the light estimate. Only with ray tracing off.", NEUTRAL_PROBE, "off"),
        native_def("reflection_estimate", "Reflection estimate", "Reflections show an estimate of what is around. Its colours are rough. Only with ray tracing off.", SWITCH, "off"),
        native_def("fog_cap", "Fog brightness cap", "The most fog and haze are lit, as a multiple of the light around. Less is less glow. Needs the light estimate. Only with ray tracing off.", FOG_CAP, "1"),
        native_def("mirror_light", "Mirror light", "Lights the room in mirrors, which is black otherwise. More is brighter. Needs the light estimate. Only with ray tracing off.", MIRROR_LIGHT, "1"),
    ]
}

fn native_picture_and_effects() -> [FileSetting; 8] {
    use title::Choice;
    const fn c(text: &'static str, value: f64) -> Choice { Choice { text, value } }
    const SWITCH: &[Choice] = &[c("off", 0.0), c("on", 1.0)];
    const DOLBY_VISION: &[Choice] = &[c("off", 0.0), c("auto", 2.0), c("on", 1.0)];
    const WEATHER: &[Choice] = &[c("game", 0.0), c("rain", 1.0), c("varied", 2.0)];
    const HDR_BRIGHTNESS_MULT: &[Choice] = &[
        c("0.25x", 0.25), c("0.50x", 0.5), c("0.75x", 0.75), c("0.875x", 0.875),
        c("1.00x", 1.0), c("1.125x", 1.125), c("1.25x", 1.25), c("1.50x", 1.5),
        c("1.75x", 1.75), c("2.00x", 2.0), c("2.50x", 2.5), c("3.00x", 3.0),
        c("3.50x", 3.5), c("4.00x", 4.0),
    ];
    const HDR_PEAK_NITS: &[Choice] = &[
        c("Display", 0.0), c("400", 400.0), c("500", 500.0), c("600", 600.0),
        c("700", 700.0), c("800", 800.0), c("900", 900.0), c("1000", 1000.0),
        c("1200", 1200.0), c("1400", 1400.0), c("1500", 1500.0), c("1600", 1600.0),
        c("2000", 2000.0), c("3000", 3000.0), c("4000", 4000.0), c("10000", 10000.0),
    ];
    [
        native_def("hdr_brightness_multiplier", "HDR Brightness Multiplier", "Scale HDR scene exposure from 0.25x to 4x. HUD brightness stays the same.", HDR_BRIGHTNESS_MULT, "1.00x"),
        native_def("hdr_peak_nits", "HDR Peak Nits", "The brightest the game makes its HDR picture for. Display follows the peak the screen reports. Applies at the next launch.", HDR_PEAK_NITS, "Display"),
        native_def("dolby_vision", "Windows Dolby Vision compatibility", "Leaves out HDR10 metadata on the swap chain so Windows handles Dolby Vision processing (output stays PQ/BT.2020). Applies at the next launch.", DOLBY_VISION, "off"),
        native_def("color_temperature", "Color temperature", "Cool the scene toward blue or warm it toward yellow. At 0% the colors are unchanged. The separate interface keeps its own colors.", &TEMPERATURE_CHOICES, "0%"),
        native_def("darkening_strength", "Screen darkening strength", "Scale dark edges and the screen overlay together. Reset to custom to follow their individual switches.", DARKENING_CHOICES, "custom"),
        native_def("screen_overlay", "Screen overlay", "Off: no texture is laid over the whole picture.", SWITCH, "on"),
        native_def("lens_flare", "Lens flare", "Off: the sun and lamps make no flares in the lens.", SWITCH, "on"),
        native_def("weather", "Weather", "Rain: wet weathers bring rain that falls. Varied: every weather in turn too, seasons and story not followed. Applies at the next launch.", WEATHER, "game"),
    ]
}

fn native_display_and_system() -> [FileSetting; 25] {
    use title::Choice;
    const fn c(text: &'static str, value: f64) -> Choice { Choice { text, value } }
    const SWITCH: &[Choice] = &[c("off", 0.0), c("on", 1.0)];
    const MIP_BIASES: &[Choice] = &[
        c("off", 0.0), c("stable", 102.0), c("auto", 100.0), c("auto-soft", 101.0),
        c("-3", -3.0), c("-2.75", -2.75), c("-2.5", -2.5), c("-2.25", -2.25),
        c("-2", -2.0), c("-1.75", -1.75), c("-1.5", -1.5), c("-1.25", -1.25),
        c("-1", -1.0), c("-0.75", -0.75), c("-0.5", -0.5), c("-0.25", -0.25),
        c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0),
    ];
    const LEAVE_OUT: &[Choice] = &[c("run", 1.0), c("left out", 0.0)];
    const PANEL_SIDES: &[Choice] = &[c("left", 0.0), c("right", 1.0)];
    const HUD_PLACEMENT: &[Choice] = &[c("centered", 0.0), c("screen edges", 1.0)];
    const HUD_SCALE: &[Choice] = &[c("50%", 0.5), c("75%", 0.75), c("100%", 1.0), c("125%", 1.25), c("150%", 1.5)];
    const ADAPTERS: &[Choice] = &[c("1", 1.0), c("2", 2.0), c("3", 3.0), c("4", 4.0)];
    const PACE: &[Choice] = &[c("off", 0.0), c("auto", -1.0), c("1", 1.0), c("2", 2.0), c("4", 4.0)];
    const SKIP_INTRO: &[Choice] = &[c("off", 0.0), c("on", 1.0), c("all", 2.0)];
    const DARK_TITLE: &[Choice] = &[c("off", 0.0), c("on", 1.0), c("auto", 2.0)];
    const PAUSE_IDLE: &[Choice] = &[c("off", 0.0), c("1 min", 60.0), c("5 min", 300.0)];
    const SHOT_FOLDER: &[Choice] = &[c("rsstudio", 0.0), c("pictures", 1.0), c("captures", 2.0)];
    const DSP_GAIN: &[Choice] = &[c("100%", 1.0), c("150%", 1.5), c("200%", 2.0), c("300%", 3.0), c("400%", 4.0)];
    const ASPECTS: &[Choice] = &[c("16:9", 0.0), c("16:10", 1.0), c("21:9", 2.0), c("32:9", 3.0), c("4:3", 4.0)];
    const SUPERSAMPLING: &[Choice] = &[c("off", 0.0), c("1.25", 1.25), c("1.5", 1.5), c("2", 2.0)];
    const PRELOAD_WORKERS: &[Choice] = &[
        c("auto", 0.0), c("1", 1.0), c("2", 2.0), c("4", 4.0), c("6", 6.0),
        c("8", 8.0), c("12", 12.0), c("16", 16.0), c("24", 24.0), c("32", 32.0),
    ];
    const PAD_FP: &[Choice] = &[c("off", 0.0), c("square_dpad_down", 1.0), c("stick_clicks", 2.0), c("steam_grip", 3.0)];
    [
        native_def("aspect_ratio", "Aspect ratio", "The shape of the picture at a Resolution of 2560x1440, with as many lines: 21:9 is 3440x1440. Applies at the next launch.", ASPECTS, "16:9"),
        native_def("supersampling", "Supersampling", "Draws a larger picture than the Resolution and brings it down to it. Only up to 3840x2160 (2560x1440 on Series S). Applies at the next launch.", SUPERSAMPLING, "off"),
        native_def("stretch", "Stretch", "Fills a window of another shape with the picture, in place of black beside it.", SWITCH, "off"),
        native_def("pause_bars", "Black bars beside the pause menu", "On a picture wider than 16:9: black beside the pause menu and the map, in place of the world.", SWITCH, "on"),
        native_def("cutscene_bars", "Black bars in cutscenes", "The game's black bars above and below its cutscenes.", SWITCH, "on"),
        native_def("adapter", "Graphics card", "Which card draws the game, by its place in the PC's list of cards; another takes over if it cannot. Applies at the next launch.", ADAPTERS, "Windows' choice"),
        native_def("pace", "Frame pacing", "Each frame stays for the same number of screen refreshes. Auto: for as few as the PC keeps up with.", PACE, "off"),
        native_def("dark_title", "Dark title bar", "The window's title bar; auto is as Windows has its apps.", DARK_TITLE, "auto"),
        native_def("skip_intro", "Skip intro videos", "On leaves out the videos before the menu; all leaves out the menu's moving pictures as well.", SKIP_INTRO, "off"),
        native_def("skip_start", "Skip start screen", "Presses A for you every two seconds until the world is there.", SWITCH, "off"),
        native_def("keep_awake", "Keep screen on", "The screen stays on while the game runs.", SWITCH, "on"),
        native_def("pause_idle", "Idle power saver", "Paused and not touched for this long, the game goes at 5 frames a second until you touch something.", PAUSE_IDLE, "off"),
        native_def("record_side", "Render thread priority boost", "The threads that draw go before the game's other workers. Off: as the game ranks them. Applies at the next launch.", SWITCH, "on"),
        native_def("screenshot_folder", "Screenshot folder", "Where pictures of the screen go: beside your saves, in Pictures, or in Videos/Captures.", SHOT_FOLDER, "rsstudio"),
        native_def("dsp_gain", "World speaker volume", "How loud the echo of rooms and the world's loudspeakers is.", DSP_GAIN, "100%"),
        native_def("preload_workers", "Precompile workers", "How many threads compile shaders before the game starts. Auto: all of the processor's but two. Applies at the next launch.", PRELOAD_WORKERS, "auto"),
        native_def("mip_bias", "Texture LOD bias", "Below 0 surfaces are sharper and may flicker. Stable follows the upscaler's render size where the title has not asked for sharper ones itself. Applies at the next launch.", MIP_BIASES, "stable"),
        native_def("leave_out", "Heap defrag and heat haze", "Left out: neither the heap's defragmentation nor the shimmering air run. For tests.", LEAVE_OUT, "run"),
        native_def("nvapi_cvv", "NVAPI CPU-Visible VRAM (CVV)", "For an NVIDIA card with Resizable BAR where Windows has no memory of the card the processor writes: NVIDIA's driver gives it. Applies at the next launch.", SWITCH, "off"),
        native_def("hud_placement", "HUD placement", "Experimental: where the radar is on a picture wider than 16:9, beside the rest of the interface or at the screen's edge.", HUD_PLACEMENT, "centered"),
        native_def("hud_scale", "HUD scale", "Experimental: the size of the radar, which stays in the lower left corner.", HUD_SCALE, "100%"),
        native_def("panel_side", "F9 panel side", "Put the F9 performance overlay in the top left (the default) or the top right corner of the screen.", PANEL_SIDES, "left"),
        native_def("pad_first_person", "First-person shortcut", "Switch camera for this session. A full trigger keeps both chords free for aiming. Steam Grip uses the upper right paddle.", PAD_FP, "off"),
        native_def("camera_notice", "Camera switch notice", "Show First person or Third person when switching views with F7 or the controller shortcut.", SWITCH, "on"),
        native_def("first_person_prompt", "In-game 1P/3P prompt", "Adds the game's own button prompt to switch between first and third person. Applies at the next launch.", SWITCH, "off"),
    ]
}

fn overlay_settings() -> [FileSetting; 3] {
    use title::Choice;
    const fn c(text: &'static str, value: f64) -> Choice { Choice { text, value } }
    const MODES: &[Choice] = &[c("off", 0.0), c("mini", 1.0), c("simple", 2.0), c("full", 3.0)];
    const F7: &[Choice] = &[c("f7", 118.0), c("off", 0.0)];
    const KEYS: &[Choice] = &[
        c("f1", 112.0), c("f2", 113.0), c("f3", 114.0), c("f4", 115.0), c("f5", 116.0), c("f6", 117.0), c("f7", 118.0), c("f8", 119.0), c("f9", 120.0),
        c("insert", 45.0), c("home", 36.0), c("end", 35.0), c("pageup", 33.0), c("pagedown", 34.0), c("pause", 19.0), c("scrolllock", 145.0), c("off", 0.0),
    ];
    [
        native_def("overlay_mode", "Performance overlay mode", "Size of the performance overlay. Its key changes this too, and the next start remembers it.", MODES, "launcher"),
        native_def("overlay_key", "Performance overlay key", "Goes through Off, Mini, Simple and Full. The key does nothing else in the game then. Off: no key.", KEYS, "f9"),
        native_def("first_person_key", "First-person key", "Choose Off to free F7 for another action.", F7, "f7"),
    ]
}

fn sound_settings() -> [FileSetting; 8] {
    use title::Choice;
    const fn c(text: &'static str, value: f64) -> Choice { Choice { text, value } }
    const SWITCH: &[Choice] = &[c("off", 0.0), c("on", 1.0)];
    const SPEAKERS: &[Choice] = &[c("auto", 0.0), c("stereo", 2.0), c("5.1", 6.0), c("7.1", 8.0)];
    const LATENCIES: &[Choice] = &[c("auto", 0.0), c("low", 1.0), c("safe", 2.0)];
    const CORES: &[Choice] = &[c("fast", 0.0), c("primary", 1.0), c("all", 2.0)];
    const VOLUMES: &[Choice] = &[
        c("0%", 0.0), c("5%", 5.0), c("10%", 10.0), c("15%", 15.0), c("20%", 20.0), c("25%", 25.0), c("30%", 30.0),
        c("35%", 35.0), c("40%", 40.0), c("45%", 45.0), c("50%", 50.0), c("55%", 55.0), c("60%", 60.0), c("65%", 65.0),
        c("70%", 70.0), c("75%", 75.0), c("80%", 80.0), c("85%", 85.0), c("90%", 90.0), c("95%", 95.0), c("100%", 100.0),
    ];
    [
        FileSetting {
            free: Some(is_output),
            ..native_def("audio_device", "Output device", "Where the sound plays. If it is unplugged, the Windows default takes over.", NO_CHOICES, "Windows default")
        },
        FileSetting {
            free: Some(is_output_name),
            ..native_def("audio_device_name", "", "", NO_CHOICES, "")
        },
        native_def("audio_volume", "Volume", "How loud the game is. The game's slider in Windows' volume mixer counts on top of it.", VOLUMES, "100%"),
        native_def("audio_mute_background", "Mute in the background", "Silent while another window is in front.", SWITCH, "off"),
        native_def("audio_speakers", "Speakers", "Auto follows the output device.", SPEAKERS, "auto"),
        native_def("audio_latency", "Audio latency", "Safe adds 43 ms to prevent crackling when the CPU is busy.", LATENCIES, "auto"),
        native_def("audio_cores", "Audio cores", "Where the audio threads run: beside the frame threads, one per physical core, or on any core.", CORES, "fast"),
        native_def("audio_realtime", "Real-time audio", "Puts the audio threads in Windows' Pro Audio scheduling. Can slow small or hybrid processors. Applies at the next launch.", SWITCH, "off"),
    ]
}

fn file_settings() -> impl Iterator<Item = FileSetting> {
    use title::{Choice, TitleChoices};
    let core = [
        FileSetting {
            key: "ray_tracing", page: Page::Picture, label: "Ray Tracing",
            about: "Off: faster and lighter on video memory, with darker rooms and simpler reflections. Requires Native. Applies at the next launch.",
            choices: TitleChoices::Fixed(&[Choice { text: "hardware", value: 1.0 }, Choice { text: "software", value: 2.0 }, Choice { text: "off", value: 0.0 }]),
            default_detail: Some("hardware"), at_launch: false, free: None,
        },
        FileSetting {
            key: "path_tracing", page: Page::Picture, label: "Path Tracing",
            about: "Lite traces contact shadows and fills reflection guides. Full adds sun shadows and diffuse bounce. Requires Native, DLSS Ray Reconstruction and DXR 1.1.",
            choices: TitleChoices::Fixed(&[Choice { text: "off", value: 0.0 }, Choice { text: "lite", value: 1.0 }, Choice { text: "full", value: 2.0 }]),
            default_detail: Some("off"), at_launch: false, free: None,
        },
        FileSetting {
            key: "standalone_rtao", page: Page::Picture, label: "Standalone RTAO",
            about: "Trace ambient occlusion while Path Tracing is off. Requires Native, DXR 1.1 and DLSS, FSR or XeSS.",
            choices: TitleChoices::Fixed(&[Choice { text: "off", value: 0.0 }, Choice { text: "on", value: 1.0 }]),
            default_detail: Some("off"), at_launch: false, free: None,
        },
        FileSetting {
            key: "sharper_textures", page: Page::Picture, label: "Sharper Textures",
            about: "Loads textures based on screen resolution rather than the smaller upscaler render resolution, and keeps loading detail above ~100 km/h. Uses more VRAM; keep off when video memory is almost full. Requires Native.",
            choices: TitleChoices::Fixed(&[Choice { text: "off", value: 0.0 }, Choice { text: "on", value: 1.0 }]),
            default_detail: Some("off"), at_launch: false, free: None,
        },
        FileSetting {
            key: "rr_preset", page: Page::Picture, label: "Ray Reconstruction preset",
            about: "The model Ray Reconstruction works with. Auto: E, and F for Performance and Ultra Performance where the driver has it.",
            choices: TitleChoices::Fixed(&[
                Choice { text: "auto", value: 0.0 },
                Choice { text: "d", value: 4.0 },
                Choice { text: "e", value: 5.0 },
                Choice { text: "f", value: 6.0 },
            ]),
            default_detail: Some("auto"), at_launch: false, free: None,
        },
        FileSetting {
            key: "exposure", page: Page::Picture, label: "Exposure (EV)",
            about: "Makes the finished picture brighter or darker, not the interface over it (-2.0 to +2.0 EV).",
            choices: TitleChoices::Fixed(&[
                Choice { text: "-2.0", value: -2.0 }, Choice { text: "-1.5", value: -1.5 },
                Choice { text: "-1.0", value: -1.0 }, Choice { text: "-0.75", value: -0.75 },
                Choice { text: "-0.5", value: -0.5 }, Choice { text: "-0.25", value: -0.25 },
                Choice { text: "0.0", value: 0.0 }, Choice { text: "+0.25", value: 0.25 },
                Choice { text: "+0.5", value: 0.5 }, Choice { text: "+0.75", value: 0.75 },
                Choice { text: "+1.0", value: 1.0 }, Choice { text: "+1.5", value: 1.5 },
                Choice { text: "+2.0", value: 2.0 },
            ]),
            default_detail: Some("0.0 EV"), at_launch: false, free: None,
        },
    ];
    let extras = core
        .into_iter()
        .chain(native_upscaling())
        .chain(native_ray_tracing())
        .chain(native_picture_and_effects())
        .chain(native_display_and_system())
        .chain(overlay_settings())
        .chain(sound_settings())
        .filter(|def| !SETTINGS.iter().any(|s| s.key == def.key));
    SETTINGS
        .iter()
        .filter(|s| !s.ini_only())
        .map(|s| FileSetting {
            key: s.key,
            page: s.page,
            label: s.label,
            about: s.about,
            choices: s.choices,
            default_detail: s.target.layer_default(),
            at_launch: s.at_launch(),
            free: None,
        })
        .chain(extras)
}

impl FileSetting {
    fn has(&self, value: &str) -> bool {
        self.free.is_some_and(|free| free(value)) || self.choices.iter().any(|choice| choice.text == value)
    }
}

pub fn definitions() -> Vec<Definition> {
    file_settings()
        .filter(|def| !def.label.is_empty())
        .map(|def| Definition {
            key: def.key,
            label: def.label,
            description: def.about,
            choices: def.choices.iter().map(|choice| choice.text).collect(),
            default_detail: def.default_detail,
            advanced: def.page == Page::Untested,
            launch_only: def.at_launch,
        })
        .collect()
}

fn entry(line: &str) -> Option<(&str, &str)> {
    let line = line.trim();
    if line.starts_with([';', '#', '[']) {
        return None;
    }
    let (key, value) = line.split_once('=')?;
    Some((key.trim(), value.split([';', '#']).next()?.trim()))
}

fn parse_value<'a>(def: &FileSetting, value: &'a str) -> Option<&'a str> {
    if value.eq_ignore_ascii_case(DEFAULT) {
        return Some(DEFAULT);
    }
    if let Some(free) = def.free {
        return Some(value).filter(|v| free(v));
    }
    let value = SETTINGS.iter().find(|s| s.key == def.key).map_or(value, |s| s.choice_word(value));
    def.choices
        .iter()
        .find(|choice| choice.text.eq_ignore_ascii_case(value))
        .or_else(|| {
            let number = value.parse::<f64>().ok()?;
            def.choices
                .iter()
                .find(|choice| (choice.value - number).abs() < 1e-4)
        })
        .map(|choice| choice.text)
}

fn parse(text: &str) -> Values {
    let mut values = Values::new();
    for (key, value) in text
        .trim_start_matches('\u{feff}')
        .lines()
        .filter_map(entry)
    {
        if let Some(def) = file_settings().find(|def| !def.at_launch && def.key == key)
            && let Some(resolved) = parse_value(&def, value)
        {
            if resolved == DEFAULT {
                values.remove(key);
            } else {
                values.insert(key.into(), resolved.into());
            }
        }
    }
    values
}

pub fn read_optional(path: &Path) -> Result<String> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(error) => Err(error).with_context(|| format!("Reading {}", path.display())),
    }
}

pub fn atomic_write(path: &Path, data: &[u8]) -> Result<()> {
    use std::io::Write;
    let parent = path
        .parent()
        .context("Destination has no parent directory")?;
    fs::create_dir_all(parent).with_context(|| format!("Creating {}", parent.display()))?;
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    file.write_all(data)?;
    file.as_file().sync_all()?;
    file.persist(path)
        .with_context(|| format!("Replacing {}", path.display()))?;
    Ok(())
}

pub fn path(data_dir: &Path) -> std::path::PathBuf {
    data_dir.join("7952987A").join("settings.ini")
}

pub fn load(data_dir: &Path) -> Result<Values> {
    Ok(parse(&read_optional(&path(data_dir))?))
}

fn backup_path(data_dir: &Path) -> std::path::PathBuf {
    path(data_dir).with_file_name("settings-old.ini")
}

pub fn has_settings_backup(data_dir: &Path) -> Result<bool> {
    let backup = backup_path(data_dir);
    match fs::metadata(&backup) {
        Ok(info) => Ok(info.is_file()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error).with_context(|| format!("Checking {}", backup.display())),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GpuPresetProfile {
    pub(crate) vendor_id: u32,
    pub(crate) vram_bytes: u64,
    pub(crate) name: String,
}

const VENDOR_NVIDIA: u32 = 0x10de;
const VENDOR_AMD: u32 = 0x1002;
const VENDOR_INTEL: u32 = 0x8086;
/// Minimum dedicated VRAM before the PS5 Pro preset enables DLSS Ray Reconstruction
/// automatically (~11 GiB floor to cover 12 GB-class cards with WDDM/GiB rounding
/// while keeping 8–10 GB cards protected from NGX RR weight + guide VRAM pressure).
const RR_PRESET_MIN_VRAM_BYTES: u64 = 11 * 1024 * 1024 * 1024;

/// Whether an NVIDIA adapter name has Ada Lovelace (RTX 40) or Blackwell (RTX 50)
/// hardware Optical Flow support required for native DLSS Frame Generation.
/// Turing (RTX 20 / Quadro RTX / TITAN RTX), Ampere (RTX 30 / RTX A), and GTX cards
/// lack DLSS-G hardware and must use XeSS Frame Generation instead.
pub(crate) fn nvidia_supports_dlss_fg(gpu_name: &str) -> bool {
    let lower = gpu_name.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return true;
    }
    if lower.contains("ada generation") || lower.contains("blackwell") {
        return true;
    }
    if lower.contains("gtx")
        || lower.contains("quadro")
        || lower.contains("titan")
        || lower.contains("rtx a")
    {
        return false;
    }
    if let Some(pos) = lower.find("rtx") {
        let rest = lower[pos + 3..].trim_start_matches([' ', '-', '_']);
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(model) = digits.parse::<u32>() {
            if (2000..4000).contains(&model) {
                return false;
            }
            if model >= 4000 {
                return true;
            }
        }
    }
    false
}

/// Whether an NVIDIA adapter needs `MFGUnlocker.dll` to unlock 3×/4× Multi Frame Gen.
/// ONLY RTX 40 (Ada Lovelace) needs it: RTX 50 (Blackwell) has native 4× MFG in the
/// NVIDIA driver (loading `MFGUnlocker.dll` causes Streamline mutex contention), and
/// RTX 20/30 / GTX / Quadro / TITAN / RTX A lack DLSS-G Optical Flow hardware.
pub(crate) fn nvidia_needs_mfg_unlocker(gpu_name: &str) -> bool {
    let lower = gpu_name.trim().to_ascii_lowercase();
    if lower.is_empty() || lower.contains("blackwell") {
        return false;
    }
    if lower.contains("ada generation") {
        return true;
    }
    if lower.contains("gtx")
        || lower.contains("quadro")
        || lower.contains("titan")
        || lower.contains("rtx a")
    {
        return false;
    }
    if let Some(pos) = lower.find("rtx") {
        let rest = lower[pos + 3..].trim_start_matches([' ', '-', '_']);
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(model) = digits.parse::<u32>() {
            return (4000..5000).contains(&model);
        }
    }
    false
}

/// Whether the primary detected GPU on this PC supports native NVIDIA DLSS Frame
/// Generation (RTX 40 / RTX 50 Ada/Blackwell). Returns `false` for RTX 20/30, GTX,
/// AMD, Intel, or unidentified adapters.
pub(crate) fn detected_gpu_supports_dlss_fg() -> bool {
    detect_gpu().is_some_and(|gpu| {
        gpu.vendor_id == VENDOR_NVIDIA && nvidia_supports_dlss_fg(&gpu.name)
    })
}

/// Whether an NVIDIA adapter name has Tensor Cores required for DLSS Super Resolution
/// and Ray Reconstruction (excludes GTX 10/16 and other non-RTX GPUs).
pub(crate) fn nvidia_supports_dlss(gpu_name: &str) -> bool {
    let lower = gpu_name.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return true;
    }
    if lower.contains("gtx") {
        return false;
    }
    lower.contains("rtx") || lower.contains("ada generation") || lower.contains("blackwell")
}

/// Whether an NVIDIA adapter supports the Ampere SM86 `DLSS INT8` wrapper (`dlssg_sm86.dll`).
/// Strictly limited to RTX 30 series / RTX A-series Ampere cards: RTX 40/50 run native
/// FP8/FP16 DLSS faster, and RTX 20 (Turing SM75) / GTX lack SM86 INT8 support.
pub(crate) fn nvidia_supports_sm86_int8(gpu_name: &str) -> bool {
    let lower = gpu_name.trim().to_ascii_lowercase();
    if lower.is_empty()
        || lower.contains("gtx")
        || lower.contains("ada generation")
        || lower.contains("blackwell")
        || lower.contains("titan")
        || lower.contains("quadro")
    {
        return false;
    }
    if lower.contains("rtx a") {
        return true;
    }
    if let Some(pos) = lower.find("rtx") {
        let rest = lower[pos + 3..].trim_start_matches([' ', '-', '_']);
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(model) = digits.parse::<u32>() {
            return (3000..4000).contains(&model);
        }
    }
    false
}

/// Whether the primary detected GPU on this PC is a non-RTX NVIDIA card (e.g. GTX 10/16).
pub(crate) fn detected_gpu_is_gtx() -> bool {
    detect_gpu().is_some_and(|gpu| {
        gpu.vendor_id == VENDOR_NVIDIA && !nvidia_supports_dlss(&gpu.name)
    })
}

/// Whether the primary detected GPU on this PC supports the SM86 `DLSS INT8` wrapper
/// (strictly NVIDIA Ampere RTX 30 / RTX A-series).
pub(crate) fn detected_gpu_supports_sm86_int8() -> bool {
    detect_gpu().is_some_and(|gpu| {
        gpu.vendor_id == VENDOR_NVIDIA && nvidia_supports_sm86_int8(&gpu.name)
    })
}

/// Whether the primary detected GPU on this PC should load `MFGUnlocker.dll`
/// (strictly NVIDIA RTX 40 / Ada Lovelace only).
pub(crate) fn detected_gpu_needs_mfg_unlocker() -> bool {
    detect_gpu().is_some_and(|gpu| {
        gpu.vendor_id == VENDOR_NVIDIA && nvidia_needs_mfg_unlocker(&gpu.name)
    })
}

// Match the host's DXGI order where available. Legacy enumeration is in
// display order, so a laptop's display adapter can precede the discrete GPU.
#[cfg(any(windows, test))]
fn pick_gpu(
    adapters: &[GpuPresetProfile],
    high_performance_order: bool,
) -> Option<GpuPresetProfile> {
    if high_performance_order {
        adapters
            .iter()
            .find(|gpu| gpu.vram_bytes > 0)
            .or(adapters.first())
            .cloned()
    } else {
        adapters
            .iter()
            .min_by_key(|gpu| std::cmp::Reverse(gpu.vram_bytes))
            .cloned()
    }
}

/// The card the presets go by. Windows is asked once: listing the cards takes a moment (a laptop wakes its second one
/// for it), and every preset button asked again.
pub(crate) fn detect_gpu() -> Option<GpuPresetProfile> {
    static GPU: std::sync::OnceLock<GpuPresetProfile> = std::sync::OnceLock::new();
    match GPU.get() {
        Some(gpu) => Some(gpu.clone()),
        None => find_gpu().map(|gpu| GPU.get_or_init(|| gpu).clone()),
    }
}

#[cfg(windows)]
fn find_gpu() -> Option<GpuPresetProfile> {
    use windows::{
        Win32::Graphics::Dxgi::{
            CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE,
            DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE, IDXGIAdapter1, IDXGIFactory1, IDXGIFactory6,
        },
        core::Interface,
    };

    // SAFETY: plain DXGI adapter enumeration; descriptors are filled by DXGI.
    unsafe {
        let factory = CreateDXGIFactory1::<IDXGIFactory1>().ok()?;
        let preferred = factory.cast::<IDXGIFactory6>().ok();
        let enumerate = |preferred: Option<&IDXGIFactory6>| {
            let adapters: Vec<_> = (0..)
                .map_while(|index| {
                    match preferred {
                        Some(f6) => f6.EnumAdapterByGpuPreference::<IDXGIAdapter1>(
                            index,
                            DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE,
                        ),
                        None => factory.EnumAdapters1(index),
                    }
                    .ok()
                })
                .filter_map(|adapter| adapter.GetDesc1().ok())
                .filter(|desc| {
                    desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0
                        && (desc.VendorId, desc.DeviceId) != (0x1414, 0x8c)
                        && (desc.DedicatedVideoMemory > 0
                            || matches!(desc.VendorId, VENDOR_NVIDIA | VENDOR_AMD | VENDOR_INTEL))
                })
                .map(|desc| GpuPresetProfile {
                    vendor_id: desc.VendorId,
                    vram_bytes: desc.DedicatedVideoMemory as u64,
                    name: String::from_utf16_lossy(&desc.Description)
                        .trim_end_matches('\0')
                        .trim()
                        .to_owned(),
                })
                .collect();
            pick_gpu(&adapters, preferred.is_some())
        };
        preferred
            .as_ref()
            .and_then(|f6| enumerate(Some(f6)))
            .or_else(|| enumerate(None))
    }
}

#[cfg(not(windows))]
fn find_gpu() -> Option<GpuPresetProfile> {
    None
}

fn ps5_pro_values() -> Values {
    PS5_PRO_PRESET
        .iter()
        .map(|&(key, value)| (key.into(), value.into()))
        .collect()
}

/// Minimum dedicated VRAM required for the enlarged stream pool (`pager.rs`
/// unlocks past 6.09 GiB only at >= 14 GiB), so PS5 Pro lowers texture
/// streaming from `high` to `medium` below 14 GiB (e.g. 12 GB GPUs).
const HIGH_STREAMING_MIN_VRAM_BYTES: u64 = 14 << 30;
/// Dedicated VRAM ceiling for 4 GB-class GPUs (~3.3–4.0 GiB DXGI, e.g. RTX 3050 4 GB Laptop).
const SMALL_4G_VRAM_MAX_BYTES: u64 = 5 << 30;
/// Dedicated VRAM ceiling for 6 GB-class GPUs (~5.8–6.0 GiB DXGI; matches Native PC `small_card` `< 7 GiB`).
const SMALL_6G_VRAM_MAX_BYTES: u64 = 7 << 30;
/// Dedicated VRAM ceiling for 8 GB-class GPUs (~7.7–8.0 GiB DXGI, cleanly below 10 GB RTX 3080 ~9.8 GiB).
const MID_8G_VRAM_MAX_BYTES: u64 = 9_500 << 20;
/// Dedicated VRAM ceiling for 10 GB-class GPUs (~9.8–10.0 GiB DXGI, cleanly below 12 GB ~11.7 GiB).
const MID_10G_VRAM_MAX_BYTES: u64 = RR_PRESET_MIN_VRAM_BYTES;
/// Dedicated VRAM ceiling for 16 GB-class GPUs (~15.6–16.0 GiB DXGI, cleanly below 24 GB ~23.5 GiB).
const HIGH_16G_VRAM_MAX_BYTES: u64 = 20 << 30;

/// Canonical 7-tier VRAM classification shared by presets, pre-launch `core_lock`, and benchmark checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum VramTier {
    Unknown,
    Gb4,
    Gb6,
    Gb8,
    Gb10,
    Gb12,
    Gb16,
    Gb24Plus,
}

impl VramTier {
    pub(crate) fn from_bytes(vram_bytes: u64) -> Self {
        if vram_bytes == 0 {
            Self::Unknown
        } else if vram_bytes < SMALL_4G_VRAM_MAX_BYTES {
            Self::Gb4
        } else if vram_bytes < SMALL_6G_VRAM_MAX_BYTES {
            Self::Gb6
        } else if vram_bytes < MID_8G_VRAM_MAX_BYTES {
            Self::Gb8
        } else if vram_bytes < MID_10G_VRAM_MAX_BYTES {
            Self::Gb10
        } else if vram_bytes < HIGH_STREAMING_MIN_VRAM_BYTES {
            Self::Gb12
        } else if vram_bytes < HIGH_16G_VRAM_MAX_BYTES {
            Self::Gb16
        } else {
            Self::Gb24Plus
        }
    }

    #[allow(dead_code)]
    pub(crate) fn recommended_profile(self) -> &'static str {
        match self {
            Self::Gb4 | Self::Gb6 => "low",
            Self::Gb8 | Self::Gb10 => "medium",
            Self::Gb12 | Self::Gb16 => "ps5_pro",
            Self::Gb24Plus => "ultra",
            Self::Unknown => "ps5_pro",
        }
    }
}

/// Surgical 6-tier VRAM tuning across every hardware profile so each GPU class (6 / 8 / 10 / 12 / 16 / 24+ GB)
/// runs its highest sustainable visual fidelity without spilling into shared system RAM or hitting `0x887A0006`.
fn tune_graphics_for_vram_tier(values: &mut Values, profile_id: &str, tier: VramTier) {
    match tier {
        VramTier::Gb24Plus => {}
        VramTier::Unknown => {
            // Undetected GPU stays conservative (12 GB safe floor) until DXGI reports VRAM.
            if profile_id == "ps5_pro" {
                values.insert("texture_streaming_quality".into(), "medium".into());
                values.insert("bvh_quality".into(), "high".into());
                values.insert("ped_max_texture_quality".into(), "high".into());
                values.insert("ped_prop_max_texture_quality".into(), "high".into());
                values.insert("vehicle_max_texture_quality".into(), "high".into());
            }
        }
        VramTier::Gb4 => {
            values.insert("texture_streaming_quality".into(), "low".into());
            values.insert("texture_quality".into(), "low".into());
            values.insert("ped_max_texture_quality".into(), "low".into());
            values.insert("ped_prop_max_texture_quality".into(), "low".into());
            values.insert("vehicle_max_texture_quality".into(), "low".into());
            values.insert("weapon_max_texture_quality".into(), "low".into());
            values.insert("vehicle_hd_count".into(), "0".into());
            values.insert("bvh_quality".into(), "low".into());
            values.insert("rt_directional_shadows".into(), "low".into());
            values.insert("rt_local_shadows".into(), "low".into());
            values.insert("rt_lod_light_shadows".into(), "off".into());
            values.insert("rt_dynamic_shadows".into(), "off".into());
            values.insert("hair_gpu_memory_budget".into(), "low".into());
            values.insert("reflection_quality".into(), "low".into());
            values.insert("mirror_quality".into(), "low".into());
            values.insert("volumetrics_quality".into(), "low".into());
            values.insert("volumetrics_lighting_quality".into(), "low".into());
            values.insert("water_reflection_res_x".into(), "256".into());
            values.insert("water_reflection_res_y".into(), "128".into());
            values.insert("shadow_long_shadows".into(), "off".into());
            values.insert("shadow_particle_shadows".into(), "off".into());
            values.insert("map_msaa".into(), "off".into());
            values.insert("ray_reconstruction".into(), "off".into());
            values.insert("beer_rr".into(), "off".into());
            values.insert("neural_rendering".into(), "off".into());
            values.insert("full_reflections".into(), "off".into());
            values.insert("upscaler_mode".into(), "ultra performance".into());
            values.insert("draw_scale".into(), "70%".into());
            values.insert("crowd_density".into(), "50%".into());
            values.insert("traffic_density".into(), "50%".into());
        }
        VramTier::Gb6 => {
            values.insert("texture_detail".into(), "1 level down".into());
            values.insert("texture_streaming_quality".into(), "low".into());
            values.insert("texture_quality".into(), "medium".into());
            values.insert("ped_max_texture_quality".into(), "medium".into());
            values.insert("ped_prop_max_texture_quality".into(), "low".into());
            values.insert("vehicle_max_texture_quality".into(), "medium".into());
            values.insert("weapon_max_texture_quality".into(), "medium".into());
            values.insert("vehicle_hd_count".into(), "0".into());
            values.insert("bvh_quality".into(), "low".into());
            values.insert("rt_directional_shadows".into(), "low".into());
            values.insert("rt_local_shadows".into(), "low".into());
            values.insert("rt_lod_light_shadows".into(), "off".into());
            values.insert("rt_dynamic_shadows".into(), "off".into());
            values.insert("hair_gpu_memory_budget".into(), "low".into());
            values.insert("reflection_quality".into(), "low".into());
            values.insert("mirror_quality".into(), "low".into());
            values.insert("volumetrics_quality".into(), "low".into());
            values.insert("volumetrics_lighting_quality".into(), "low".into());
            values.insert("water_reflection_res_x".into(), "256".into());
            values.insert("water_reflection_res_y".into(), "128".into());
            values.insert("shadow_long_shadows".into(), "off".into());
            values.insert("shadow_particle_shadows".into(), "off".into());
            values.insert("map_msaa".into(), "off".into());
            values.insert("ray_reconstruction".into(), "off".into());
            values.insert("beer_rr".into(), "off".into());
            values.insert("neural_rendering".into(), "off".into());
            values.insert("full_reflections".into(), "off".into());
            values.insert("upscaler_mode".into(), "performance".into());
            if profile_id == "low" {
                values.insert("draw_scale".into(), "70%".into());
                values.insert("crowd_density".into(), "50%".into());
                values.insert("traffic_density".into(), "50%".into());
            } else {
                values.insert("draw_scale".into(), "80%".into());
                values.insert("crowd_density".into(), "65%".into());
                values.insert("traffic_density".into(), "65%".into());
            }
        }
        VramTier::Gb8 => {
            values.insert("texture_streaming_quality".into(), "low".into());
            values.insert("texture_quality".into(), "high".into());
            values.insert("ped_max_texture_quality".into(), "high".into());
            values.insert("ped_prop_max_texture_quality".into(), "medium".into());
            values.insert("vehicle_max_texture_quality".into(), "high".into());
            values.insert("vehicle_hd_count".into(), "1".into());
            values.insert("bvh_quality".into(), if profile_id == "low" { "low" } else { "medium" }.into());
            values.insert("rt_directional_shadows".into(), "low".into());
            values.insert("rt_local_shadows".into(), if profile_id == "low" { "low" } else { "medium" }.into());
            values.insert("rt_lod_light_shadows".into(), "off".into());
            values.insert("rt_dynamic_shadows".into(), "off".into());
            values.insert("hair_gpu_memory_budget".into(), "low".into());
            values.insert("reflection_quality".into(), if profile_id == "low" { "low" } else { "medium" }.into());
            values.insert("mirror_quality".into(), if profile_id == "low" { "low" } else { "medium" }.into());
            values.insert("volumetrics_lighting_quality".into(), "low".into());
            values.insert("shadow_particle_shadows".into(), "off".into());
            values.insert("map_msaa".into(), "off".into());
            values.insert("ray_reconstruction".into(), "off".into());
            values.insert("beer_rr".into(), "off".into());
            values.insert("neural_rendering".into(), "off".into());
            values.insert("path_tracing".into(), "off".into());
            values.insert("standalone_rtao".into(), "off".into());
            values.insert("full_reflections".into(), "off".into());
            values.insert("upscaler_mode".into(), "balanced".into());
            if matches!(profile_id, "ps5_pro" | "ultra") {
                values.insert("draw_scale".into(), "90%".into());
            }
        }
        VramTier::Gb10 => {
            values.insert("texture_streaming_quality".into(), if profile_id == "low" { "low" } else { "medium" }.into());
            values.insert("texture_quality".into(), "high".into());
            values.insert("ped_max_texture_quality".into(), "high".into());
            values.insert("ped_prop_max_texture_quality".into(), "high".into());
            values.insert("vehicle_max_texture_quality".into(), "high".into());
            values.insert("vehicle_hd_count".into(), if profile_id == "low" { "1" } else { "2" }.into());
            values.insert(
                "bvh_quality".into(),
                match profile_id {
                    "low" => "low",
                    "medium" => "medium",
                    _ => "high",
                }
                .into(),
            );
            values.insert("hair_gpu_memory_budget".into(), if profile_id == "low" { "low" } else { "medium" }.into());
            values.insert("ray_reconstruction".into(), "off".into());
            values.insert("beer_rr".into(), "off".into());
            values.insert("neural_rendering".into(), "off".into());
            values.insert("full_reflections".into(), "off".into());
            values.insert("upscaler_mode".into(), if profile_id == "low" { "balanced" } else { "quality" }.into());
        }
        VramTier::Gb12 => {
            // Benchmarked golden 12 GB profile (RTX 3080 Ti / RTX 4070 / 4070 SUPER class).
            if matches!(profile_id, "low" | "medium" | "ps5_pro") {
                values.insert("full_reflections".into(), "off".into());
            }
            if matches!(profile_id, "ps5_pro" | "ultra") {
                values.insert("texture_streaming_quality".into(), "high".into());
                values.insert("bvh_quality".into(), "high".into());
                values.insert("ped_max_texture_quality".into(), "high".into());
                values.insert("ped_prop_max_texture_quality".into(), "high".into());
                values.insert("vehicle_max_texture_quality".into(), "high".into());
                values.insert("vehicle_hd_count".into(), "2".into());
                values.insert("global_illumination_quality".into(), "high".into());
                values.insert("upscaler_mode".into(), "quality".into());
            }
        }
        VramTier::Gb16 => {
            if profile_id == "ps5_pro" {
                values.insert("texture_streaming_quality".into(), "high".into());
                values.insert("bvh_quality".into(), "ultra".into());
                values.insert("ped_max_texture_quality".into(), "ultra".into());
                values.insert("ped_prop_max_texture_quality".into(), "ultra".into());
                values.insert("vehicle_max_texture_quality".into(), "ultra".into());
                values.insert("vehicle_hd_count".into(), "4".into());
            }
        }
    }
}

/// Adapts the PS5 Pro preset to the detected GPU vendor and VRAM so non-NVIDIA
/// GPUs get native upscalers (`fsr` / `xess`), `ray_reconstruction = on` is
/// only enabled on NVIDIA GPUs with >= 12 GB class VRAM, and GPUs under 14 GiB
/// lower `texture_streaming_quality`, `bvh_quality`, and ped/vehicle texture
/// caps to prevent >10.7 GiB WDDM VRAM overflow in dense 15k-draw districts.
fn ps5_pro_values_for(gpu: Option<GpuPresetProfile>) -> Values {
    let mut values = ps5_pro_values();
    let vram_bytes = gpu.as_ref().map(|g| g.vram_bytes).unwrap_or(0);
    let tier = VramTier::from_bytes(vram_bytes);
    tune_graphics_for_vram_tier(&mut values, "ps5_pro", tier);
    match gpu.as_ref() {
        Some(g) if g.vendor_id == VENDOR_NVIDIA => {
            if !nvidia_supports_dlss(&g.name) {
                values.insert("upscaler".into(), "fsr".into());
                values.insert("frame_generator".into(), "fsr".into());
                values.insert("ray_reconstruction".into(), "off".into());
                values.insert("beer_rr".into(), "off".into());
                values.insert("neural_rendering".into(), "off".into());
            } else {
                if !nvidia_supports_dlss_fg(&g.name) {
                    values.insert("frame_generator".into(), "xess".into());
                }
                if vram_bytes < RR_PRESET_MIN_VRAM_BYTES {
                    values.insert("ray_reconstruction".into(), "off".into());
                }
            }
        }
        Some(g) => {
            let backend = if g.vendor_id == VENDOR_INTEL {
                "xess"
            } else {
                "fsr"
            };
            values.insert("upscaler".into(), backend.into());
            values.insert("frame_generator".into(), backend.into());
            values.insert("reflex".into(), "off".into());
            values.insert("ray_reconstruction".into(), "off".into());
        }
        None => {
            // Auto tries available DLSS, then FSR. Forcing an unavailable
            // backend would bypass that fallback on an unidentified GPU.
            values.remove("upscaler");
            values.remove("frame_generator");
            values.insert("ray_reconstruction".into(), "off".into());
        }
    }
    if values.get("ray_reconstruction").map(String::as_str) != Some("on") {
        values.insert("beer_rr".into(), "off".into());
    }
    values
}

/// Keys of the preset that are no graphics quality but the player's own choice. PS5 Pro gives
/// them a value only where the player has none; the console presets leave them alone.
const PLAYERS_OWN: &[&str] = &[
    "frame_generation",
    "frame_generator",
    "frame_rate",
    "first_person",
    "motion_blur",
    "reflex",
    "draw_scale",
];

/// The graphics options among the picture settings. The others there are the player's: the
/// screen and HDR, screen effects, crowds and traffic, sharpening, the overlay.
const PICTURE_QUALITY: &[&str] = &[
    "upscaler",
    "upscaler_mode",
    "ray_reconstruction",
    "rr_mode",
    "rr_preset",
    "beer_rr",
    "neural_rendering",
    "neural_rendering_scale",
    "texture_detail",
    "scaling_mode",
    "taa",
];

/// Graphics options of the native version alone: they are in the player's file once chosen in
/// its menu, and no preset names them.
const NATIVE_QUALITY: &[&str] = &["rr_preset"];

/// `text` without the lines of [`NATIVE_QUALITY`] (their comments stay), so that a preset
/// puts these back to the title's own too.
fn without_native_quality(text: &str) -> String {
    text.split_inclusive('\n')
        .filter_map(|line| {
            if !entry(line).is_some_and(|(key, _)| NATIVE_QUALITY.contains(&key)) {
                return Some(line.to_owned());
            }
            comment_only(line)
        })
        .collect()
}

/// Saves the current settings.ini to settings-old.ini, then sets the graphics options: each
/// one the preset does not name goes back to the title's own, so none stays from another
/// preset or card. Every other line of the file is the player's and is kept.
fn apply_ps5_pro_preset_for(data_dir: &Path, gpu: Option<GpuPresetProfile>) -> Result<Values> {
    let own = load(data_dir)?;
    let mut values: Values = SETTINGS
        .iter()
        .filter(|def| !def.ini_only() && !def.at_launch())
        .filter(|def| def.page == Page::Untested || PICTURE_QUALITY.contains(&def.key))
        .map(|def| (def.key.into(), DEFAULT.into()))
        .collect();
    values.extend(ps5_pro_values_for(gpu));
    values.retain(|key, _| !PLAYERS_OWN.contains(&key.as_str()) || !own.contains_key(key));
    backup_and_write(data_dir, |text| rewrite(&without_native_quality(text), &values))
}

/// Keys a settings file may carry between PCs: every key the launcher
/// writes, except the ones set at launch.
pub fn shareable_keys() -> impl Iterator<Item = &'static str> {
    file_settings()
        .filter(|def| !def.at_launch && def.free.is_none())
        .map(|def| def.key)
}

/// Whether `value` is one of `key`'s choices (or `default`).
pub fn valid_choice(key: &str, value: &str) -> bool {
    file_settings()
        .find(|def| def.key == key && !def.at_launch)
        .is_some_and(|def| value == DEFAULT || def.has(value))
}

/// Saves `settings-old.ini`, then resets all graphics/upscaling/sound/advanced keys to defaults.
pub fn reset_all_settings(data_dir: &Path) -> Result<Values> {
    let mut changes = Values::new();
    for key in shareable_keys() {
        changes.insert(key.to_owned(), DEFAULT.to_owned());
    }
    for key in ["color_preset", "color_preset_strength", "yellow_filter", "color_temperature", "exposure", "shadow_lift", "nr_style", "nr_preset"] {
        changes.insert(key.to_owned(), DEFAULT.to_owned());
    }
    save_with_backup(data_dir, &changes)
}

/// Saves the current settings.ini to settings-old.ini, then applies `changes`
/// like [`save`] (other lines of the file are kept).
pub fn save_with_backup(data_dir: &Path, changes: &Values) -> Result<Values> {
    backup_and_write(data_dir, |text| rewrite(text, changes))
}

fn backup_and_write(data_dir: &Path, new: impl FnOnce(&str) -> Result<String>) -> Result<Values> {
    let current = path(data_dir);
    let before = match fs::read(&current) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(error) => return Err(error).with_context(|| format!("Reading {}", current.display())),
    };
    let after = new(&String::from_utf8_lossy(&before))?;
    atomic_write(&backup_path(data_dir), &before)?;
    atomic_write(&current, after.as_bytes())?;
    Ok(parse(&after))
}

/// What Series X keeps above the console on a PC: the finest textures of cars, people
/// and decals (memory, not GPU time; Series X runs with the 6236 MiB texture pool).
const SERIES_X_TEXTURES: &[(&str, &str)] = &[
    ("texture_quality", "high"),
    ("vehicle_max_texture_quality", "ultra"),
    ("ped_max_texture_quality", "ultra"),
    ("ped_prop_max_texture_quality", "ultra"),
    ("decal_quality", "high"),
];

/// The console presets (R&S Studio 0.5.1, after VODKA's console profiles and
/// larp-more-better's `series-s` / `series-x`, GPL-3.0-or-later): every graphics
/// quality the PS5 Pro preset sets goes back to the title's own default, which the
/// title picks for the console it runs as, so the three choices differ.
/// - Series S: DLSS Balanced, no Ray Reconstruction: really asks less of the GPU.
/// - Series X: DLSS Quality and the finest textures of cars, people and decals.
///
/// Merged into the player's file (`save_with_backup`), so the ↺ button restores it.
fn console_values(console: &str) -> Values {
    let mut values: Values = PS5_PRO_PRESET
        .iter()
        .filter(|(key, _)| *key != "upscaler" && !PLAYERS_OWN.contains(key))
        .map(|&(key, _)| (key.into(), DEFAULT.into()))
        .collect();
    if console == "series-x" {
        values.insert("upscaler_mode".into(), "quality".into());
        values.extend(SERIES_X_TEXTURES.iter().map(|&(key, value)| (key.into(), value.into())));
    } else {
        values.insert("upscaler_mode".into(), "balanced".into());
        values.insert("ray_reconstruction".into(), "off".into());
    }
    values
}

pub fn apply_console_preset(data_dir: &Path, console: &str) -> Result<Values> {
    ensure!(matches!(console, "series-s" | "series-x"), "Choose a console");
    let values = console_values(console);
    backup_and_write(data_dir, |text| rewrite(&without_native_quality(text), &values))
}

/// Whether a card with `vram_bytes` of dedicated memory starts on Series X: from
/// 12 GB-class cards (the same ~11 GiB floor as Ray Reconstruction in the PS5 Pro
/// preset). Smaller ones start on Series S, whose texture pool (3977 MiB instead
/// of 6236) leaves an 8-10 GB card room for the rest.
pub fn series_x_for_vram(vram_bytes: u64) -> bool {
    vram_bytes >= RR_PRESET_MIN_VRAM_BYTES
}

/// The dedicated memory of the card the presets go by; 0 when unknown.
pub fn detected_vram() -> u64 {
    static VRAM: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *VRAM.get_or_init(|| detect_gpu().map_or(0, |gpu| gpu.vram_bytes))
}

/// The graphics options the PS5 Pro preset sets on this PC, as `load` reads them back: the
/// launcher shows the preset as the active one while the settings have them all.
pub fn ps5_pro_preset_values() -> Result<Values> {
    let mut values = ps5_pro_values_for(detect_gpu());
    values.retain(|key, _| !PLAYERS_OWN.contains(&key.as_str()));
    Ok(parse(&rewrite("", &values)?))
}

pub fn apply_ps5_pro_preset(data_dir: &Path) -> Result<Values> {
    apply_ps5_pro_preset_for(data_dir, detect_gpu())
}

pub fn restore_settings_backup(data_dir: &Path) -> Result<Values> {
    let backup = backup_path(data_dir);
    let before = fs::read(&backup).with_context(|| format!("Reading {}", backup.display()))?;
    atomic_write(&path(data_dir), &before)?;
    fs::remove_file(&backup).with_context(|| format!("Removing {}", backup.display()))?;
    load(data_dir)
}

// ---------------------------------------------------------------------------
// R&S Studio 4 Deep Hardware Graphics Profiles (Low / Medium / PS5 Pro / Ultra)
// Every key and value is strictly validated against `crates/larp-game/src/settings.rs`.
// Safety clamps preserved: global_illumination_quality <= "high",
// volumetrics_raymarch_resolution_unclamped = "off", tree_tessellation_enabled = "off",
// vrs_enabled = "off", directional_screen_space_shadow_quality = "0",
// async_compute_enabled = "off".
// ---------------------------------------------------------------------------

pub const LOW_PROFILE_PRESET: &[(&str, &str)] = &[
    ("upscaler_mode", "balanced"),
    ("upscaler_sharpening", "0.3"),
    ("upscaler_sharpener", "rcas"),
    ("ray_reconstruction", "off"),
    ("beer_rr", "off"),
    ("frame_generation", "2x"),
    ("frame_rate", "60"),
    ("motion_blur", "off"),
    ("depth_of_field", "off"),
    ("draw_scale", "80%"),
    ("crowd_density", "75%"),
    ("traffic_density", "75%"),
    ("texture_detail", "full"),
    ("texture_quality", "high"),
    ("texture_streaming_quality", "low"),
    ("ped_max_texture_quality", "high"),
    ("ped_prop_max_texture_quality", "high"),
    ("vehicle_max_texture_quality", "high"),
    ("weapon_max_texture_quality", "high"),
    ("decal_quality", "medium"),
    ("vehicle_hd_count", "1"),
    ("bvh_quality", "low"),
    ("rt_directional_shadows", "low"),
    ("rt_local_shadows", "low"),
    ("rt_lod_light_shadows", "off"),
    ("rt_dynamic_shadows", "off"),
    ("global_illumination_quality", "medium"),
    ("lighting_quality", "medium"),
    ("reflection_quality", "low"),
    ("mirror_quality", "low"),
    ("directional_shadow_quality", "medium"),
    ("local_shadow_quality", "low"),
    ("shadow_soft_shadows", "low"),
    ("shadow_alpha_shadow_quality", "low"),
    ("shadow_alpha_tinted_shadows", "off"),
    ("shadow_grass_shadows", "low"),
    ("shadow_long_shadows", "off"),
    ("shadow_particle_shadows", "off"),
    ("directional_screen_space_shadow_quality", "0"),
    ("volumetrics_quality", "low"),
    ("volumetrics_lighting_quality", "low"),
    ("volumetrics_raymarch_resolution_unclamped", "off"),
    ("water_quality", "medium"),
    ("water_lighting_quality", "low"),
    ("water_simulation_quality", "low"),
    ("water_surface_wave_sim_quality", "medium"),
    ("particle_quality", "medium"),
    ("subsurface_scatter_quality", "medium"),
    ("tessellation", "low"),
    ("pom_quality", "low"),
    ("deepsurface_quality", "low"),
    ("fur_display_quality", "low"),
    ("hair_gpu_memory_budget", "low"),
    ("hair_simulation_quality", "low"),
    ("tree_tessellation_enabled", "off"),
    ("async_compute_enabled", "off"),
    ("vrs_enabled", "off"),
    ("map_msaa", "off"),
    ("timecycle_quality", "low"),
    ("desired_fps", "60"),
];

pub const MEDIUM_PROFILE_PRESET: &[(&str, &str)] = &[
    ("upscaler_mode", "quality"),
    ("upscaler_sharpening", "0.2"),
    ("upscaler_sharpener", "rcas"),
    ("ray_reconstruction", "off"),
    ("beer_rr", "off"),
    ("frame_generation", "2x"),
    ("frame_rate", "60"),
    ("motion_blur", "off"),
    ("draw_scale", "100%"),
    ("crowd_density", "100%"),
    ("traffic_density", "100%"),
    ("texture_detail", "full"),
    ("texture_quality", "high"),
    ("texture_streaming_quality", "medium"),
    ("ped_max_texture_quality", "ultra"),
    ("ped_prop_max_texture_quality", "high"),
    ("vehicle_max_texture_quality", "ultra"),
    ("weapon_max_texture_quality", "high"),
    ("decal_quality", "high"),
    ("vehicle_hd_count", "2"),
    ("bvh_quality", "medium"),
    ("rt_directional_shadows", "low"),
    ("rt_local_shadows", "medium"),
    ("rt_lod_light_shadows", "off"),
    ("rt_dynamic_shadows", "on"),
    ("global_illumination_quality", "high"),
    ("lighting_quality", "high"),
    ("reflection_quality", "medium"),
    ("mirror_quality", "medium"),
    ("directional_shadow_quality", "high"),
    ("local_shadow_quality", "medium"),
    ("shadow_soft_shadows", "medium"),
    ("shadow_alpha_shadow_quality", "medium"),
    ("shadow_alpha_tinted_shadows", "on"),
    ("shadow_grass_shadows", "medium"),
    ("shadow_long_shadows", "on"),
    ("shadow_particle_shadows", "on"),
    ("directional_screen_space_shadow_quality", "0"),
    ("volumetrics_quality", "medium"),
    ("volumetrics_lighting_quality", "low"),
    ("volumetrics_raymarch_resolution_unclamped", "off"),
    ("water_quality", "high"),
    ("water_lighting_quality", "medium"),
    ("water_simulation_quality", "medium"),
    ("water_surface_wave_sim_quality", "high"),
    ("particle_quality", "high"),
    ("subsurface_scatter_quality", "high"),
    ("tessellation", "medium"),
    ("pom_quality", "medium"),
    ("deepsurface_quality", "medium"),
    ("fur_display_quality", "medium"),
    ("hair_gpu_memory_budget", "medium"),
    ("hair_simulation_quality", "medium"),
    ("tree_tessellation_enabled", "off"),
    ("async_compute_enabled", "off"),
    ("vrs_enabled", "off"),
    ("map_msaa", "on"),
    ("timecycle_quality", "medium"),
    ("desired_fps", "60"),
];

pub const ULTRA_PROFILE_PRESET: &[(&str, &str)] = &[
    ("upscaler_mode", "quality"),
    ("upscaler_sharpening", "0.2"),
    ("upscaler_sharpener", "rcas"),
    ("ray_reconstruction", "on"),
    ("beer_rr", "on"),
    ("frame_generation", "2x"),
    ("frame_rate", "120"),
    ("motion_blur", "off"),
    ("draw_scale", "100%"),
    ("crowd_density", "100%"),
    ("traffic_density", "100%"),
    ("texture_detail", "full"),
    ("texture_quality", "ultra"),
    ("texture_streaming_quality", "ultra"),
    ("ped_max_texture_quality", "ultra"),
    ("ped_prop_max_texture_quality", "ultra"),
    ("vehicle_max_texture_quality", "ultra"),
    ("weapon_max_texture_quality", "ultra"),
    ("decal_quality", "ultra"),
    ("vehicle_hd_count", "6"),
    ("bvh_quality", "ultra"),
    ("rt_directional_shadows", "high"),
    ("rt_local_shadows", "high"),
    ("rt_lod_light_shadows", "on"),
    ("rt_dynamic_shadows", "on"),
    // Keep GI at high: ultra GI causes white outdoor fog in this engine build.
    ("global_illumination_quality", "high"),
    ("lighting_quality", "ultra"),
    ("reflection_quality", "ultra"),
    ("mirror_quality", "ultra"),
    ("directional_shadow_quality", "ultra"),
    ("local_shadow_quality", "high"),
    ("shadow_soft_shadows", "ultra"),
    ("shadow_alpha_shadow_quality", "ultra"),
    ("shadow_alpha_tinted_shadows", "on"),
    ("shadow_grass_shadows", "high"),
    ("shadow_long_shadows", "on"),
    ("shadow_particle_shadows", "on"),
    ("directional_screen_space_shadow_quality", "0"),
    ("volumetrics_quality", "high"),
    ("volumetrics_lighting_quality", "high"),
    ("volumetrics_raymarch_resolution_unclamped", "off"),
    ("water_quality", "ultra"),
    ("water_lighting_quality", "high"),
    ("water_simulation_quality", "high"),
    ("water_surface_wave_sim_quality", "ultra"),
    ("particle_quality", "ultra"),
    ("subsurface_scatter_quality", "ultra"),
    ("tessellation", "high"),
    ("pom_quality", "ultra"),
    ("deepsurface_quality", "ultra"),
    ("fur_display_quality", "high"),
    ("hair_gpu_memory_budget", "ultra"),
    ("hair_simulation_quality", "high"),
    ("tree_tessellation_enabled", "off"),
    ("async_compute_enabled", "off"),
    ("vrs_enabled", "off"),
    ("map_msaa", "on"),
    ("timecycle_quality", "high"),
    ("desired_fps", "60"),
];

pub(crate) fn hardware_profile_values_for(id: &str, gpu: Option<GpuPresetProfile>) -> Result<(Values, &'static str)> {
    let vram_bytes = gpu.as_ref().map(|g| g.vram_bytes).unwrap_or(0);
    let low_vram_console = vram_bytes > 0 && vram_bytes < MID_8G_VRAM_MAX_BYTES;
    if id == "ps5_pro" {
        let mut v = ps5_pro_values_for(gpu);
        let tier = VramTier::from_bytes(vram_bytes);
        let sharp = if matches!(tier, VramTier::Gb12 | VramTier::Gb16 | VramTier::Gb24Plus) {
            "0.4"
        } else {
            "0.2"
        };
        v.insert("upscaler_sharpening".into(), sharp.into());
        v.insert("upscaler_sharpener".into(), "rcas".into());
        return Ok((v, if low_vram_console { "series-s" } else { "series-x" }));
    }
    let (table, default_console) = match id {
        "low" => (LOW_PROFILE_PRESET, "series-s"),
        "medium" => (MEDIUM_PROFILE_PRESET, "series-x"),
        "ultra" => (ULTRA_PROFILE_PRESET, "series-x"),
        _ => anyhow::bail!("Unknown hardware profile: {id}"),
    };
    let console = if low_vram_console { "series-s" } else { default_console };
    let mut values: Values = table.iter().map(|&(k, v)| (k.into(), v.into())).collect();
    match gpu.as_ref() {
        Some(g) if g.vendor_id == VENDOR_NVIDIA => {
            if !nvidia_supports_dlss(&g.name) {
                values.insert("upscaler".into(), "fsr".into());
                values.insert("frame_generator".into(), "fsr".into());
                values.insert("reflex".into(), "on".into());
                values.insert("ray_reconstruction".into(), "off".into());
                values.insert("beer_rr".into(), "off".into());
                values.insert("neural_rendering".into(), "off".into());
            } else {
                values.insert("upscaler".into(), "dlss".into());
                values.insert(
                    "frame_generator".into(),
                    if nvidia_supports_dlss_fg(&g.name) {
                        "dlss"
                    } else {
                        "xess"
                    }
                    .into(),
                );
                values.insert("reflex".into(), if id == "ultra" { "boost" } else { "on" }.into());
                if id == "ultra" && vram_bytes < RR_PRESET_MIN_VRAM_BYTES {
                    values.insert("ray_reconstruction".into(), "off".into());
                    values.insert("beer_rr".into(), "off".into());
                }
            }
        }
        Some(g) if g.vendor_id == VENDOR_INTEL => {
            values.insert("upscaler".into(), "xess".into());
            values.insert("frame_generator".into(), "xess".into());
            values.insert("reflex".into(), "off".into());
            values.insert("ray_reconstruction".into(), "off".into());
            values.insert("beer_rr".into(), "off".into());
        }
        Some(_) => {
            values.insert("upscaler".into(), "fsr".into());
            values.insert("frame_generator".into(), "fsr".into());
            values.insert("reflex".into(), "off".into());
            values.insert("ray_reconstruction".into(), "off".into());
            values.insert("beer_rr".into(), "off".into());
        }
        None => {
            values.insert("ray_reconstruction".into(), "off".into());
            values.insert("beer_rr".into(), "off".into());
        }
    }
    let tier = VramTier::from_bytes(vram_bytes);
    if id == "ultra" && matches!(tier, VramTier::Gb12 | VramTier::Gb16 | VramTier::Gb24Plus) {
        values.insert("upscaler_sharpening".into(), "0.4".into());
        values.insert("upscaler_sharpener".into(), "rcas".into());
    }
    tune_graphics_for_vram_tier(&mut values, id, tier);
    Ok((values, console))
}

fn parse_resolution_wh(res: &str) -> Option<(u32, u32)> {
    let (w, h) = res.trim().split_once('x').or_else(|| res.trim().split_once('X'))?;
    Some((w.trim().parse().ok()?, h.trim().parse().ok()?))
}

/// Returns `true` when the active output resolution (or primary display when set to Auto)
/// is ultrawide 3440x1440+ or higher pixel count (e.g. 4K).
pub(crate) fn is_high_res_display(resolution: &str, display: Option<(u32, u32)>) -> bool {
    let wh = if !resolution.trim().is_empty() && resolution != DEFAULT {
        parse_resolution_wh(resolution)
    } else {
        display
    };
    wh.is_some_and(|(w, h)| w >= 3440 || (u64::from(w) * u64::from(h)) >= (3440u64 * 1440u64))
}

/// Returns `true` when the active output resolution is 2560x1440+ or equivalent pixel count.
pub(crate) fn is_1440p_or_higher(resolution: &str, display: Option<(u32, u32)>) -> bool {
    let wh = if !resolution.trim().is_empty() && resolution != DEFAULT {
        parse_resolution_wh(resolution)
    } else {
        display
    };
    wh.is_some_and(|(w, h)| w >= 2560 || (u64::from(w) * u64::from(h)) >= (2560u64 * 1440u64))
}

/// Returns `true` when the active output resolution is 1920x1080+ or equivalent pixel count.
pub(crate) fn is_1080p_or_higher(resolution: &str, display: Option<(u32, u32)>) -> bool {
    let wh = if !resolution.trim().is_empty() && resolution != DEFAULT {
        parse_resolution_wh(resolution)
    } else {
        display
    };
    wh.is_some_and(|(w, h)| w >= 1920 || (u64::from(w) * u64::from(h)) >= (1920u64 * 1080u64))
}

/// Returns a safe clamped output resolution when the active resolution (or primary display
/// when set to Auto) exceeds a 4 GB or 6 GB GPU's VRAM budget.
pub(crate) fn safe_resolution_for_vram(
    resolution: &str,
    vram_bytes: u64,
    display: Option<(u32, u32)>,
) -> Option<String> {
    let (w, h) = if !resolution.trim().is_empty() && resolution != DEFAULT {
        parse_resolution_wh(resolution)
    } else {
        display
    }?;
    let is_16_10 = u64::from(w) * 10 == u64::from(h) * 16;
    match VramTier::from_bytes(vram_bytes) {
        VramTier::Gb6 => {
            if w > 1920 || (u64::from(w) * u64::from(h)) > (1920u64 * 1200u64) {
                Some(if is_16_10 { "1920x1200" } else { "1920x1080" }.into())
            } else {
                None
            }
        }
        VramTier::Gb4 => {
            if w > 1600 || (u64::from(w) * u64::from(h)) > (1600u64 * 900u64) {
                Some(if is_16_10 { "1440x900" } else { "1280x720" }.into())
            } else {
                None
            }
        }
        _ => None,
    }
}

pub(crate) fn apply_hardware_profile_for(
    data_dir: &Path,
    config: &mut crate::config::Config,
    profile_id: &str,
    gpu: Option<GpuPresetProfile>,
) -> Result<(Values, &'static str)> {
    apply_hardware_profile_with_display(
        data_dir,
        config,
        profile_id,
        gpu,
        crate::hardware::primary_display(),
    )
}

pub(crate) fn apply_hardware_profile_with_display(
    data_dir: &Path,
    config: &mut crate::config::Config,
    profile_id: &str,
    gpu: Option<GpuPresetProfile>,
    display: Option<(u32, u32)>,
) -> Result<(Values, &'static str)> {
    let vram_bytes = gpu.as_ref().map_or(0, |g| g.vram_bytes);
    let tier = VramTier::from_bytes(vram_bytes);
    let mfg_unlocker_needed = gpu
        .as_ref()
        .is_some_and(|g| g.vendor_id == VENDOR_NVIDIA && nvidia_needs_mfg_unlocker(&g.name));
    let is_nvidia = gpu
        .as_ref()
        .is_some_and(|g| g.vendor_id == VENDOR_NVIDIA && nvidia_supports_dlss(&g.name));
    let is_nvidia_12g = is_nvidia && vram_bytes >= RR_PRESET_MIN_VRAM_BYTES;
    let is_nvidia_16g = is_nvidia && vram_bytes >= HIGH_STREAMING_MIN_VRAM_BYTES;
    let (profile_vals, console) = hardware_profile_values_for(profile_id, gpu)?;
    let existing = load(data_dir).unwrap_or_default();
    let mut full: Values = SETTINGS
        .iter()
        .filter(|def| !def.ini_only() && !def.at_launch())
        .filter(|def| def.page == Page::Untested || PICTURE_QUALITY.contains(&def.key))
        .map(|def| (def.key.into(), DEFAULT.into()))
        .collect();
    full.extend(profile_vals);
    if matches!(full.get("frame_generation").map(String::as_str), Some("2x" | "3x" | "4x")) {
        full.insert("frame_warp".into(), "off".into());
    }
    let high_res = is_high_res_display(&config.launch.resolution, display);
    let qhd_plus = is_1440p_or_higher(&config.launch.resolution, display);
    if tier == VramTier::Gb8 {
        if matches!(full.get("frame_generation").map(String::as_str), Some("3x" | "4x")) {
            full.insert("frame_generation".into(), "2x".into());
        }
        full.insert("path_tracing".into(), "off".into());
        full.insert("standalone_rtao".into(), "off".into());
        full.insert("full_reflections".into(), "off".into());
        if high_res {
            full.insert("texture_quality".into(), "medium".into());
            if matches!(
                full.get("upscaler_mode").map(String::as_str),
                Some("native" | "ultra quality" | "quality" | "balanced")
            ) {
                full.insert("upscaler_mode".into(), "performance".into());
            }
            full.insert("upscaler_sharpening".into(), "0.3".into());
        } else if qhd_plus {
            if matches!(
                full.get("upscaler_mode").map(String::as_str),
                Some("native" | "ultra quality" | "quality")
            ) {
                full.insert("upscaler_mode".into(), "balanced".into());
            }
            full.insert("upscaler_sharpening".into(), "0.3".into());
        }
    } else if matches!(tier, VramTier::Gb10 | VramTier::Gb12)
        && high_res
    {
        if matches!(full.get("upscaler_mode").map(String::as_str), Some("native" | "ultra quality")) {
            full.insert("upscaler_mode".into(), "quality".into());
        }
        if tier == VramTier::Gb12 {
            full.insert("full_reflections".into(), "off".into());
            if matches!(profile_id, "ps5_pro" | "medium") {
                full.insert("texture_streaming_quality".into(), "medium".into());
                config.launch.rt_far_objects = false;
            }
        }
    }
    if matches!(profile_id, "ps5_pro" | "ultra")
        && is_nvidia_12g
        && let Some(nr_val) = existing
            .get("neural_rendering")
            .map(String::as_str)
            .filter(|v| is_nr_enabled(Some(v)))
    {
        full.insert("neural_rendering".into(), nr_val.into());
        if let Some(scale) = existing.get("neural_rendering_scale")
            && valid_choice("neural_rendering_scale", scale)
        {
            full.insert("neural_rendering_scale".into(), scale.clone());
        }
    }
    let saved = backup_and_write(data_dir, |text| rewrite(&without_native_quality(text), &full))?;

    config.hardware_profile = profile_id.into();
    config.initial_profile_applied = true;
    config.launch.console = console.into();
    config.launch.mip_bias = None;
    config.launch.mip_bias_mode = "stable".into();
    config.launch.weather_fix = true;
    config.launch.use_mfg_unlocker = mfg_unlocker_needed;
    config.launch.rcas_tiled = true;
    config.launch.sun_leaf_shadows = true;
    config.launch.keep_mod_job_hooks = true;
    config.launch.lazy_pipelines = false;
    config.launch.prepare_mode = "full".into();
    if config.launch.lighting_split == "auto" {
        config.launch.lighting_split = "on".into();
    }
    if config.launch.async_bvh_builds == "auto" {
        config.launch.async_bvh_builds = "on".into();
    }
    if config.launch.cpu_profile.trim().is_empty()
        || !crate::cpu_profile::is_known(&config.launch.cpu_profile)
    {
        config.launch.cpu_profile = "auto".into();
    }
    match (tier, profile_id) {
        (VramTier::Gb4, _) => {
            config.launch.stream_budget = Some(1024);
            config.launch.card_budget = None;
            config.launch.kept_mips_mb = Some(32);
            config.launch.texture_policy = Some("vram".into());
            config.launch.raw_shadows = "off".into();
            config.launch.rt_ultra = "off".into();
        }
        (VramTier::Gb6, _) => {
            config.launch.stream_budget = Some(1536);
            config.launch.card_budget = None;
            config.launch.kept_mips_mb = Some(64);
            config.launch.texture_policy = Some("vram".into());
            config.launch.raw_shadows = "off".into();
            config.launch.rt_ultra = "off".into();
        }
        (VramTier::Gb8, p) => {
            config.launch.stream_budget = Some(if high_res {
                2200
            } else if qhd_plus {
                2400
            } else if p == "low" {
                3072
            } else {
                3328
            });
            config.launch.card_budget = None;
            config.launch.kept_mips_mb = Some(192);
            config.launch.texture_policy = Some("vram".into());
            config.launch.raw_shadows = "off".into();
            config.launch.rt_ultra = "off".into();
        }
        (VramTier::Gb10, p) => {
            config.launch.stream_budget = Some(if p == "low" { 3600 } else { 4096 });
            config.launch.card_budget = None;
            config.launch.kept_mips_mb = Some(256);
            config.launch.texture_policy = Some("vram".into());
            config.launch.raw_shadows = "off".into();
            config.launch.rt_ultra = "off".into();
        }
        (VramTier::Gb12, p) => {
            config.launch.stream_budget = Some(match p {
                "low" => 3600,
                "medium" => 4096,
                _ => 4608,
            });
            config.launch.card_budget = None;
            config.launch.kept_mips_mb = Some(if p == "ultra" { 512 } else { 256 });
            config.launch.texture_policy = Some("vram".into());
            config.launch.raw_shadows = match p {
                "ps5_pro" | "ultra" if is_nvidia_12g => "sun",
                _ => "off",
            }
            .into();
            config.launch.rt_ultra = "off".into();
        }
        (VramTier::Gb16, p) => {
            config.launch.stream_budget = (p == "low").then_some(3600);
            config.launch.card_budget = None;
            config.launch.kept_mips_mb = match p {
                "low" => Some(256),
                "medium" => Some(512),
                "ps5_pro" => Some(1024),
                "ultra" => Some(1536),
                _ => None,
            };
            config.launch.texture_policy = match p {
                "ultra" => Some("full".into()),
                "low" | "medium" => Some("vram".into()),
                _ => None,
            };
            config.launch.raw_shadows = match p {
                "ps5_pro" if is_nvidia_16g => "sun",
                "ultra" if is_nvidia_16g => "both",
                _ => "off",
            }
            .into();
            config.launch.rt_ultra = if p == "ultra" && is_nvidia_16g { "crisp" } else { "off" }.into();
        }
        (VramTier::Gb24Plus | VramTier::Unknown, p) => {
            config.launch.stream_budget = (p == "low").then_some(3600);
            config.launch.card_budget = None;
            config.launch.kept_mips_mb = match p {
                "low" => Some(256),
                "medium" => Some(512),
                "ps5_pro" => Some(1024),
                "ultra" => Some(2048),
                _ => None,
            };
            config.launch.texture_policy = match p {
                "ultra" => Some("full".into()),
                "low" | "medium" => Some("vram".into()),
                _ => None,
            };
            config.launch.raw_shadows = match p {
                "ps5_pro" if is_nvidia_16g => "sun",
                "ultra" if is_nvidia_16g => "both",
                _ => "off",
            }
            .into();
            config.launch.rt_ultra = if p == "ultra" && is_nvidia_16g { "crisp" } else { "off" }.into();
        }
    }
    config.launch.aniso_all = true;
    Ok((saved, console))
}

/// Non-blocking hardware advisory emitted when a user raises a setting past their GPU tier's
/// recommended preset. Settings are preserved (never silently reverted).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingWarning {
    pub key: String,
    pub current: String,
    pub recommended: String,
    pub severity: &'static str,
    pub code: &'static str,
    pub message: String,
}

/// Repairs only hard crash / impossible-hardware `settings.ini` keys when `core_lock` is ON.
/// User quality choices (upscaler_mode, frame_generation, frame_generator on RTX 30,
/// ray_reconstruction, neural_rendering, path_tracing, standalone_rtao, textures, BVH) are
/// NEVER silently overwritten — instead `audit_title_settings_warnings` surfaces live warnings.
/// Creates a one-time `settings-old.ini` backup before modifying an existing file.
pub(crate) fn enforce_safe_title_settings_for(
    data_dir: &Path,
    gpu: Option<GpuPresetProfile>,
) -> Result<Vec<(&'static str, &'static str)>> {
    enforce_safe_title_settings_with_res(data_dir, gpu, "", None)
}

pub(crate) fn enforce_safe_title_settings_with_res(
    data_dir: &Path,
    gpu: Option<GpuPresetProfile>,
    _resolution: &str,
    _display: Option<(u32, u32)>,
) -> Result<Vec<(&'static str, &'static str)>> {
    let current = path(data_dir);
    let existing = load(data_dir)?;
    let mut updates: Values = Values::new();
    let mut healed: Vec<(&'static str, &'static str)> = Vec::new();
    let mut set_if = |key: &'static str, val: &'static str, cond: bool| {
        if cond && existing.get(key).map(String::as_str) != Some(val) {
            updates.insert(key.into(), val.into());
            healed.push((key, val));
        }
    };

    // Hard D3D12 deadlock bug: async compute must stay off.
    let async_compute = existing.get("async_compute_enabled").map(String::as_str);
    set_if(
        "async_compute_enabled",
        "off",
        async_compute.is_none() || async_compute == Some("on"),
    );

    // Fill default frame_rate only when unset (never overwrite user's choice of 30/60/uncapped).
    set_if("frame_rate", "60", !existing.contains_key("frame_rate"));

    // Hard pacing deadlock: Frame Warp cannot run simultaneously with Frame Generation.
    let fg_on = matches!(
        existing.get("frame_generation").map(String::as_str),
        Some("2x" | "3x" | "4x")
    );
    set_if(
        "frame_warp",
        "off",
        fg_on && existing.get("frame_warp").map(String::as_str) == Some("on"),
    );

    if let Some(g) = gpu.as_ref() {
        if g.vendor_id == VENDOR_NVIDIA {
            // Fill default Reflex / DLSS only when missing.
            set_if("reflex", "on", !existing.contains_key("reflex"));
            if !nvidia_supports_dlss(&g.name) {
                // Non-RTX NVIDIA (GTX): literally has no Tensor Cores.
                let up = existing.get("upscaler").map(String::as_str);
                set_if("upscaler", "fsr", up.is_none() || up == Some("dlss"));
                let fg_gen = existing.get("frame_generator").map(String::as_str);
                set_if("frame_generator", "fsr", fg_gen.is_none() || fg_gen == Some("dlss"));
                set_if(
                    "ray_reconstruction",
                    "off",
                    existing.get("ray_reconstruction").map(String::as_str) == Some("on"),
                );
                set_if(
                    "beer_rr",
                    "off",
                    existing.get("beer_rr").map(String::as_str) == Some("on"),
                );
                set_if(
                    "neural_rendering",
                    "off",
                    is_nr_enabled(existing.get("neural_rendering").map(String::as_str)),
                );
            } else {
                set_if("upscaler", "dlss", !existing.contains_key("upscaler"));
                // Only default frame_generator to XeSS when unset on non-40/50 cards;
                // never overwrite an explicit user choice of `dlss` on RTX 30 (SM86 FG).
                if !nvidia_supports_dlss_fg(&g.name) {
                    set_if("frame_generator", "xess", !existing.contains_key("frame_generator"));
                }
            }
        } else {
            // AMD / Intel: literally cannot run NVIDIA NGX DLSS.
            let backend = if g.vendor_id == VENDOR_INTEL { "xess" } else { "fsr" };
            let up = existing.get("upscaler").map(String::as_str);
            set_if("upscaler", backend, up.is_none() || up == Some("dlss"));
            let fg_gen = existing.get("frame_generator").map(String::as_str);
            set_if("frame_generator", backend, fg_gen.is_none() || fg_gen == Some("dlss"));
            set_if(
                "ray_reconstruction",
                "off",
                existing.get("ray_reconstruction").map(String::as_str) == Some("on"),
            );
            set_if(
                "beer_rr",
                "off",
                existing.get("beer_rr").map(String::as_str) == Some("on"),
            );
            set_if(
                "neural_rendering",
                "off",
                is_nr_enabled(existing.get("neural_rendering").map(String::as_str)),
            );
        }
    }

    if updates.is_empty() {
        return Ok(healed);
    }

    let before = match fs::read(&current) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(error) => return Err(error).with_context(|| format!("Reading {}", current.display())),
    };
    let after = rewrite(&String::from_utf8_lossy(&before), &updates)?;
    if !before.is_empty() && !has_settings_backup(data_dir).unwrap_or(true) {
        atomic_write(&backup_path(data_dir), &before)?;
    }
    atomic_write(&current, after.as_bytes())?;
    Ok(healed)
}

fn is_nr_enabled(val: Option<&str>) -> bool {
    matches!(
        val.map(str::trim),
        Some(v) if v.eq_ignore_ascii_case("on") || v.eq_ignore_ascii_case("force on")
    )
}

#[derive(Clone, Debug)]
pub(crate) struct AuditContext {
    pub optiscaler_xefg: bool,
    pub optiscaler_mult: u32,
    pub optiscaler_ready: bool,
    pub optiscaler_blocked_file: Option<String>,
    pub ram_bytes: u64,
    pub rt_far_objects: bool,
    pub engine: String,
}

impl Default for AuditContext {
    fn default() -> Self {
        Self {
            optiscaler_xefg: false,
            optiscaler_mult: 0,
            optiscaler_ready: true,
            optiscaler_blocked_file: None,
            ram_bytes: 0,
            rt_far_objects: false,
            engine: String::new(),
        }
    }
}

/// Evaluates current `settings.ini` values against the GPU tier and returns non-blocking
/// warnings for heavy or experimental overrides. Never mutates `settings.ini`.
pub(crate) fn audit_title_settings_warnings(
    existing: &Values,
    gpu: Option<&GpuPresetProfile>,
    resolution: &str,
    display: Option<(u32, u32)>,
) -> Vec<SettingWarning> {
    audit_title_settings_warnings_with_context(
        existing,
        gpu,
        resolution,
        display,
        AuditContext::default(),
    )
}

/// Evaluates current `settings.ini` values along with runtime launch context (OptiScaler
/// multiplier, system RAM) and returns non-blocking warnings without mutating `settings.ini`.
pub(crate) fn audit_title_settings_warnings_with_context(
    existing: &Values,
    gpu: Option<&GpuPresetProfile>,
    resolution: &str,
    display: Option<(u32, u32)>,
    ctx: AuditContext,
) -> Vec<SettingWarning> {
    let mut out = Vec::new();
    let get = |k: &str| existing.get(k).map(|s| s.trim().to_ascii_lowercase());
    let mut push = |key: &str, current: &str, recommended: &str, severity: &'static str, code: &'static str, message: String| {
        out.push(SettingWarning {
            key: key.into(),
            current: current.into(),
            recommended: recommended.into(),
            severity,
            code,
            message,
        });
    };

    let fg_val = get("frame_generation").unwrap_or_default();
    let fg_on = matches!(fg_val.as_str(), "2x" | "3x" | "4x");
    let fg_gen = get("frame_generator").unwrap_or_default();
    let nr_raw = get("neural_rendering");
    let nr_on = is_nr_enabled(nr_raw.as_deref());
    let nr_cur = nr_raw.as_deref().unwrap_or("on");
    let mut tier_for_ram = VramTier::Unknown;

    if let Some(g) = gpu {
        let high_res = is_high_res_display(resolution, display);
        let qhd_plus = is_1440p_or_higher(resolution, display);
        let fhd_plus = is_1080p_or_higher(resolution, display);
        let tier = VramTier::from_bytes(g.vram_bytes);
        tier_for_ram = tier;

        if g.vendor_id == VENDOR_NVIDIA && nvidia_supports_dlss(&g.name) && fg_gen == "dlss" && fg_on {
            if nvidia_supports_sm86_int8(&g.name) {
                push(
                    "frame_generator",
                    "dlss",
                    "xess",
                    "info",
                    "sm86_int8_fg",
                    "RTX 30 (Ampere): đang bật SM86 INT8 DLSS Frame Generation (dlssg_sm86.dll, thử nghiệm, tốn thêm VRAM). Nếu không ổn định hãy chuyển về XeSS FG.".into(),
                );
            } else if !nvidia_supports_dlss_fg(&g.name) {
                push(
                    "frame_generator",
                    "dlss",
                    "xess",
                    "warn",
                    "turing_no_dlss_fg",
                    "RTX 20 (Turing) không có DLSS FG gốc lẫn SM86 INT8 FG — engine sẽ tự chuyển sang XeSS 2x.".into(),
                );
            }
        }

        match tier {
            VramTier::Gb4 => {
                if let Some(tq) = get("texture_quality").filter(|v| matches!(v.as_str(), "medium" | "high" | "ultra")) {
                    push("texture_quality", &tq, "low", "warn", "vram_4gb_textures", "GPU 4 GB: Texture trên mức Low rất dễ tràn VRAM gây tụt FPS hoặc mất mặt đường.".into());
                }
                if let Some(ts) = get("texture_streaming_quality").filter(|v| v != "low") {
                    push("texture_streaming_quality", &ts, "low", "warn", "vram_4gb_streaming", "GPU 4 GB: nên giữ Texture Streaming ở Low để tránh tràn bộ nhớ.".into());
                }
                if get("ray_reconstruction").as_deref() == Some("on") {
                    push("ray_reconstruction", "on", "off", "warn", "vram_4gb_rr", "GPU 4 GB: bật Ray Reconstruction sẽ chiếm quá nhiều VRAM.".into());
                }
                if nr_on {
                    push("neural_rendering", nr_cur, "off", "warn", "vram_4gb_nr", "GPU 4 GB: DLSS 5 Neural Rendering có thể gây treo hoặc tụt còn vài FPS.".into());
                }
                if let Some(pt) = get("path_tracing").filter(|v| !matches!(v.as_str(), "off" | "default")) {
                    push("path_tracing", &pt, "off", "warn", "vram_4gb_pt", "GPU 4 GB: Path Tracing rất nặng VRAM và GPU trên card 4 GB.".into());
                }
                if get("standalone_rtao").as_deref() == Some("on") {
                    push("standalone_rtao", "on", "off", "warn", "vram_4gb_rtao", "GPU 4 GB: Standalone RTAO làm giảm mạnh FPS.".into());
                }
                if let Some(bvh) = get("bvh_quality").filter(|v| v != "low") {
                    push("bvh_quality", &bvh, "low", "warn", "vram_4gb_bvh", "GPU 4 GB: BVH trên Low tiêu thụ nhiều VRAM cho cấu trúc tia.".into());
                }
                if let Some(up) = get("upscaler_mode") {
                    let over = if fhd_plus {
                        matches!(up.as_str(), "native" | "ultra quality" | "quality" | "balanced" | "performance")
                    } else {
                        matches!(up.as_str(), "native" | "ultra quality" | "quality" | "balanced")
                    };
                    if over {
                        let rec = if fhd_plus { "ultra performance" } else { "performance" };
                        push("upscaler_mode", &up, rec, "warn", "vram_4gb_upscale", format!("GPU 4 GB: mức upscale '{up}' vượt ngưỡng an toàn (khuyến nghị '{rec}')."));
                    }
                }
            }
            VramTier::Gb6 => {
                if let Some(td) = get("texture_detail").filter(|v| matches!(v.as_str(), "full" | "default")) {
                    push("texture_detail", &td, "1 level down", "warn", "vram_6gb_tex_detail", "GPU 6 GB: nên đặt Texture Detail ở '1 level down' để tránh lỗi mất texture/caro.".into());
                }
                if let Some(tq) = get("texture_quality").filter(|v| matches!(v.as_str(), "high" | "ultra")) {
                    push("texture_quality", &tq, "medium", "warn", "vram_6gb_textures", "GPU 6 GB: Texture High/Ultra dễ tràn VRAM (khuyến nghị Medium).".into());
                }
                if let Some(ts) = get("texture_streaming_quality").filter(|v| v != "low") {
                    push("texture_streaming_quality", &ts, "low", "warn", "vram_6gb_streaming", "GPU 6 GB: nên để Texture Streaming ở Low.".into());
                }
                if get("ray_reconstruction").as_deref() == Some("on") {
                    push("ray_reconstruction", "on", "off", "warn", "vram_6gb_rr", "GPU 6 GB: Ray Reconstruction chiếm nhiều VRAM và dễ tự tạm dừng.".into());
                }
                if nr_on {
                    push("neural_rendering", nr_cur, "off", "warn", "vram_6gb_nr", "GPU 6 GB: DLSS 5 Neural Rendering rất dễ đẩy VRAM ra RAM.".into());
                }
                if let Some(pt) = get("path_tracing").filter(|v| !matches!(v.as_str(), "off" | "default")) {
                    push("path_tracing", &pt, "off", "warn", "vram_6gb_pt", "GPU 6 GB: Path Tracing rất nặng trên card 6 GB.".into());
                }
                if get("standalone_rtao").as_deref() == Some("on") {
                    push("standalone_rtao", "on", "off", "warn", "vram_6gb_rtao", "GPU 6 GB: Standalone RTAO làm nặng GPU đáng kể.".into());
                }
                if let Some(bvh) = get("bvh_quality").filter(|v| v != "low") {
                    push("bvh_quality", &bvh, "low", "warn", "vram_6gb_bvh", "GPU 6 GB: nên giữ BVH ở Low.".into());
                }
                if let Some(up) = get("upscaler_mode") {
                    let over = if qhd_plus {
                        matches!(up.as_str(), "native" | "ultra quality" | "quality" | "balanced" | "performance")
                    } else {
                        matches!(up.as_str(), "native" | "ultra quality" | "quality")
                    };
                    if over {
                        let rec = if qhd_plus { "ultra performance" } else { "performance" };
                        push("upscaler_mode", &up, rec, "warn", "vram_6gb_upscale", format!("GPU 6 GB: '{up}' có nguy cơ tràn VRAM (khuyến nghị '{rec}')."));
                    }
                }
            }
            VramTier::Gb8 => {
                if let Some(ts) = get("texture_streaming_quality").filter(|v| v != "low") {
                    push("texture_streaming_quality", &ts, "low", "warn", "vram_8gb_streaming", "GPU 8 GB: nên giữ Texture Streaming ở Low.".into());
                }
                if let Some(bvh) = get("bvh_quality").filter(|v| matches!(v.as_str(), "high" | "ultra")) {
                    push("bvh_quality", &bvh, "medium", "warn", "vram_8gb_bvh", "GPU 8 GB: BVH High/Ultra ăn nhiều VRAM (khuyến nghị Medium).".into());
                }
                if get("ray_reconstruction").as_deref() == Some("on") {
                    push("ray_reconstruction", "on", "off", "warn", "vram_8gb_rr", "GPU 8 GB: Ray Reconstruction dễ gây thiếu VRAM.".into());
                }
                if nr_on {
                    push("neural_rendering", nr_cur, "off", "warn", "vram_8gb_nr", "GPU 8 GB: DLSS 5 Neural Rendering có thể tụt mạnh FPS khi hết VRAM.".into());
                }
                if ctx.engine.eq_ignore_ascii_case("classic")
                    && matches!(get("texture_detail").as_deref(), Some("full" | "default"))
                {
                    let cur = get("texture_detail").unwrap_or_else(|| "full".into());
                    push(
                        "texture_detail",
                        &cur,
                        "1 level down",
                        "warn",
                        "classic_8gb_texture_detail_full",
                        "GPU 8 GB trên lõi Classic: Texture Detail ở mức Full dễ cạn VRAM (>90%) gây màn hình đen/lấp lánh (khuyến nghị '1 level down').".into(),
                    );
                }
                if let Some(pt) = get("path_tracing").filter(|v| !matches!(v.as_str(), "off" | "default")) {
                    push("path_tracing", &pt, "off", "warn", "vram_8gb_pt", "GPU 8 GB: Path Tracing nặng VRAM và GPU (khuyến nghị Off).".into());
                }
                if get("standalone_rtao").as_deref() == Some("on") {
                    push("standalone_rtao", "on", "off", "warn", "vram_8gb_rtao", "GPU 8 GB: Standalone RTAO làm nặng GPU.".into());
                }
                if high_res && fg_val == "4x" {
                    push("frame_generation", "4x", "2x", "warn", "vram_8gb_fg4x", "GPU 8 GB ở ≥3440×1440: Frame Gen 4x tốn thêm bộ đệm khung hình, dễ tràn VRAM sang RAM và tụt 10–12 FPS trong nhà/nhiệm vụ (khuyến nghị 2x).".into());
                } else if qhd_plus && matches!(fg_val.as_str(), "3x" | "4x") {
                    push("frame_generation", &fg_val, "2x", "warn", "vram_8gb_fg3x_uw", "GPU 8 GB ở ≥2560×1080: Frame Gen 3x/4x tốn thêm bộ đệm khung hình, dễ đẩy VRAM sang RAM và tụt 10–12 FPS trong nhà/nhiệm vụ (khuyến nghị 2x).".into());
                }
                if let Some(up) = get("upscaler_mode") {
                    let over = if high_res {
                        matches!(up.as_str(), "native" | "ultra quality" | "quality" | "balanced")
                    } else if qhd_plus {
                        matches!(up.as_str(), "native" | "ultra quality" | "quality")
                    } else {
                        false
                    };
                    if over {
                        let rec = if high_res { "performance" } else { "balanced" };
                        push("upscaler_mode", &up, rec, "warn", "vram_8gb_upscale", format!("GPU 8 GB ở độ phân giải cao: '{up}' dễ tràn VRAM (khuyến nghị '{rec}')."));
                    }
                }
            }
            VramTier::Gb10 => {
                if get("ray_reconstruction").as_deref() == Some("on") {
                    push("ray_reconstruction", "on", "off", "warn", "vram_10gb_rr", "GPU 10 GB: Ray Reconstruction dễ gây áp lực VRAM ở độ phân giải cao.".into());
                }
                if nr_on {
                    push("neural_rendering", nr_cur, "off", "warn", "vram_10gb_nr", "GPU 10 GB: DLSS 5 Neural Rendering có thể bị đẩy ra RAM và tụt FPS.".into());
                }
                if get("path_tracing").as_deref() == Some("full") {
                    push("path_tracing", "full", "lite", "warn", "vram_10gb_pt", "GPU 10 GB: Path Tracing Full ngốn mạnh VRAM/GPU (khuyến nghị Lite hoặc Off).".into());
                }
                if get("standalone_rtao").as_deref() == Some("on") {
                    push("standalone_rtao", "on", "off", "warn", "vram_10gb_rtao", "GPU 10 GB: Standalone RTAO làm giảm mạnh FPS cơ sở.".into());
                }
                if high_res {
                    if let Some(up) = get("upscaler_mode").filter(|v| matches!(v.as_str(), "native" | "ultra quality")) {
                        push("upscaler_mode", &up, "quality", "warn", "vram_10gb_upscale", format!("GPU 10 GB ở ≥3440×1440: '{up}' rất dễ tràn VRAM (khuyến nghị 'quality')."));
                    }
                }
            }
            VramTier::Gb12 => {
                if high_res {
                    if let Some(up) = get("upscaler_mode").filter(|v| matches!(v.as_str(), "native" | "ultra quality")) {
                        push("upscaler_mode", &up, "quality", "warn", "vram_12gb_upscale", format!("GPU 12 GB ở ≥3440×1440: '{up}' dễ tràn ngân sách 10 GiB DXGI, tụt 20–30% FPS gốc và có thể rơi về 3–8 FPS (khuyến nghị 'quality')."));
                    }
                }
                if get("path_tracing").as_deref() == Some("full") {
                    push("path_tracing", "full", "off", "warn", "vram_12gb_pt", "GPU 12 GB: Path Tracing Full ở độ phân giải cao làm tăng mạnh tải GPU và áp lực bộ nhớ (khuyến nghị Lite hoặc Off).".into());
                }
                if get("standalone_rtao").as_deref() == Some("on") {
                    let pt_active = matches!(get("path_tracing").as_deref(), Some("lite" | "full"));
                    if pt_active {
                        push("standalone_rtao", "on", "off", "info", "vram_12gb_rtao_paused", "Standalone RTAO đang tạm dừng tự động vì Path Tracing đang bật (không cộng dồn tải GPU/VRAM).".into());
                    } else {
                        push("standalone_rtao", "on", "off", "warn", "vram_12gb_rtao", "GPU 12 GB: Standalone RTAO cộng thêm tải lớn lên GPU khi chạy cùng Ray Tracing.".into());
                    }
                }
                if nr_on {
                    let msg = if nr_cur == "force on" {
                        "GPU 12 GB: đang BẮT BUỘC BẬT DLSS 5 (force on) — cơ chế tự bảo vệ VRAM đã tắt, dễ tụt mạnh FPS hoặc tràn bộ nhớ sang RAM."
                    } else {
                        "GPU 12 GB: DLSS 5 Neural Rendering có thể tự tạm dừng hoặc tụt FPS khi budget VRAM dưới 10 GiB."
                    };
                    push("neural_rendering", nr_cur, "off", "warn", "vram_12gb_nr", msg.into());
                }
            }
            VramTier::Gb16 | VramTier::Gb24Plus | VramTier::Unknown => {}
        }

        if matches!(tier, VramTier::Gb4 | VramTier::Gb6 | VramTier::Gb8 | VramTier::Gb10 | VramTier::Gb12) {
            if get("full_reflections").as_deref() == Some("on") {
                push(
                    "full_reflections",
                    "on",
                    "off",
                    "warn",
                    "heavy_full_reflections",
                    "Phản chiếu RT đầy đủ (full_reflections) rất nặng GPU & BVH trên card ≤12 GB, dễ tụt FPS cơ sở 10–25% (khuyến nghị Tắt).".into(),
                );
            }
            if ctx.rt_far_objects {
                push(
                    "rtFarObjects",
                    "on",
                    "off",
                    "warn",
                    "heavy_rt_far_objects",
                    "Vật thể động trong phản chiếu RT xa (rtFarObjects) làm tăng mạnh chi phí BVH/CPU mỗi khung hình (khuyến nghị Tắt trên ≤12 GB).".into(),
                );
            }
        }
    }

    // Cross-tier non-blocking warnings for latency, heavy combos, RAM spill, and color tint.
    if ctx.optiscaler_xefg && ctx.optiscaler_blocked_file.is_some() {
        let blocker = ctx.optiscaler_blocked_file.as_deref().unwrap_or("dxgi.dll");
        push(
            "optiscalerXefg",
            "on",
            "off",
            "warn",
            "optiscaler_blocked_dxgi",
            format!("OptiScaler bị chặn bởi file lạ chưa rõ nguồn ({blocker}). Hãy sao lưu & kích hoạt lại OptiScaler để chạy XeFG 2x–6x."),
        );
    } else if ctx.optiscaler_xefg && !ctx.optiscaler_ready {
        push(
            "optiscalerXefg",
            "on",
            "off",
            "warn",
            "optiscaler_missing_runtimes",
            "OptiScaler + dlssg-to-xefg đang bật nhưng thiếu gói lõi (OptiScaler, dlssg-to-xefg hoặc Intel XeSS). Hãy mở tab Lõi để cài đủ 3 gói nếu không game sẽ chỉ chạy FG gốc.".into(),
        );
    }
    let opti_high = ctx.optiscaler_xefg && ctx.optiscaler_mult >= 3;
    if opti_high {
        let cur = format!("{}x", ctx.optiscaler_mult);
        push(
            "optiscalerXefgMultiplier",
            &cur,
            "2x",
            "warn",
            "optiscaler_high_mult_latency",
            format!("OptiScaler XeFG {}x: nếu cấu hình máy không đáp ứng tốt (FPS gốc thấp) sẽ rất dễ bị bóng mờ (ghosting), nhòe vật thể chuyển động và tăng độ trễ chuột (khuyến nghị 2x–3x nếu thấy nhòe).", ctx.optiscaler_mult),
        );
    }
    let pt_val = get("path_tracing").unwrap_or_default();
    if pt_val == "full" && (matches!(fg_val.as_str(), "3x" | "4x") || opti_high) {
        push(
            "path_tracing",
            "full",
            "lite",
            "warn",
            "pt_full_high_fg_latency",
            "Path Tracing Full kết hợp Frame Gen 3x+ làm giảm FPS gốc và đẩy độ trễ đầu vào lên ~90–150 ms (khuyến nghị PT Lite/Off hoặc FG 2x để phản hồi nhanh hơn).".into(),
        );
    }
    if nr_on && matches!(pt_val.as_str(), "lite" | "full") {
        push(
            "neural_rendering",
            nr_cur,
            "off",
            "warn",
            "nr_plus_pt_heavy",
            "Bật đồng thời DLSS 5 Neural Rendering và Path Tracing ngốn rất nặng GPU/VRAM (dễ tụt FPS gốc và gây giật khựng).".into(),
        );
    }
    if ctx.ram_bytes > 0
        && ctx.ram_bytes <= (17u64 << 30)
        && matches!(tier_for_ram, VramTier::Gb4 | VramTier::Gb6 | VramTier::Gb8)
        && matches!(fg_val.as_str(), "3x" | "4x")
    {
        push(
            "frame_generation",
            &fg_val,
            "2x",
            "warn",
            "ram_16gb_vram_spill",
            "Máy ≤16 GB RAM + GPU ≤8 GB VRAM: bật FG 3x/4x dễ tràn sang bộ nhớ chia sẻ gây giật mạnh khi tải khu vực mới (khuyến nghị 2x).".into(),
        );
    }
    if get("color_preset").is_some_and(|p| !p.is_empty() && p != "default")
        && get("yellow_filter")
            .and_then(|v| v.trim_end_matches('%').parse::<u32>().ok())
            .is_some_and(|pct| pct >= 50)
    {
        let cur = existing.get("yellow_filter").map(String::as_str).unwrap_or("100%");
        push(
            "yellow_filter",
            cur,
            "0%",
            "info",
            "yellow_filter_overrides_preset",
            "Ám vàng gốc của game đang ở mức cao — hãy kéo về 0% nếu muốn màu trắng sáng chuẩn NCG/NVE.".into(),
        );
    }
    if fg_val == "4x" && !out.iter().any(|w| w.key == "frame_generation") {
        out.push(SettingWarning {
            key: "frame_generation".into(),
            current: "4x".into(),
            recommended: "2x".into(),
            severity: "warn",
            code: "fg_4x_ghosting",
            message: "Frame Generation 4x chèn 3 khung hình ảo mỗi khung thật — nếu cấu hình máy không đáp ứng tốt (FPS gốc thấp) sẽ dễ bị bóng mờ (ghosting) và tăng độ trễ chuột (khuyến nghị 2x–3x nếu thấy nhòe).".into(),
        });
    }
    out
}

pub fn enforce_safe_title_settings(
    data_dir: &Path,
    resolution: &str,
) -> Result<Vec<(&'static str, &'static str)>> {
    enforce_safe_title_settings_with_res(
        data_dir,
        detect_gpu(),
        resolution,
        crate::hardware::primary_display(),
    )
}

/// Applies one-click heavy RT/Upscale optimizations for VRAM-constrained or ultrawide setups,
/// backing up `settings.ini` before writing. Returns the updated values and changed labels.
pub fn optimize_heavy_rt_settings(
    data_dir: &Path,
    config: &mut crate::config::Config,
    vram_bytes: u64,
    resolution: &str,
) -> Result<(Values, Vec<String>)> {
    let tier = VramTier::from_bytes(vram_bytes);
    let high_res = is_high_res_display(resolution, crate::hardware::primary_display());
    let existing = load(data_dir).unwrap_or_default();
    let get = |k: &str| existing.get(k).map(|s| s.trim().to_ascii_lowercase());
    let mut updates = Values::new();
    let mut changes = Vec::new();

    if get("full_reflections").as_deref() == Some("on") {
        updates.insert("full_reflections".into(), "off".into());
        changes.push("full_reflections: on → off".into());
    }
    if config.launch.rt_far_objects {
        config.launch.rt_far_objects = false;
        changes.push("rtFarObjects: on → off".into());
    }
    if let Some(up) = get("upscaler_mode")
        && matches!(up.as_str(), "native" | "ultra quality")
    {
        let target = if matches!(tier, VramTier::Gb4 | VramTier::Gb6 | VramTier::Gb8) {
            "balanced"
        } else {
            "quality"
        };
        updates.insert("upscaler_mode".into(), target.into());
        changes.push(format!("upscaler_mode: {up} → {target}"));
    }
    if let Some(ts) = get("texture_streaming_quality") {
        if matches!(tier, VramTier::Gb4 | VramTier::Gb6 | VramTier::Gb8) && ts != "low" {
            updates.insert("texture_streaming_quality".into(), "low".into());
            changes.push(format!("texture_streaming_quality: {ts} → low"));
        } else if matches!(tier, VramTier::Gb10 | VramTier::Gb12)
            && high_res
            && matches!(ts.as_str(), "high" | "ultra")
        {
            updates.insert("texture_streaming_quality".into(), "medium".into());
            changes.push(format!("texture_streaming_quality: {ts} → medium"));
        }
    }

    let saved = if updates.is_empty() {
        existing
    } else {
        backup_and_write(data_dir, |text| rewrite(text, &updates))?
    };
    Ok((saved, changes))
}

pub fn apply_hardware_profile(
    data_dir: &Path,
    config: &mut crate::config::Config,
    profile_id: &str,
) -> Result<(Values, &'static str)> {
    apply_hardware_profile_for(data_dir, config, profile_id, detect_gpu())
}

fn comment_only(line: &str) -> Option<String> {
    let (_, value) = line.split_once('=')?;
    let i = value.find([';', '#'])?;
    let leading = &line[..line.len() - line.trim_start().len()];
    Some(format!("{leading}{}", &value[i..]))
}

fn rewrite(text: &str, changes: &Values) -> Result<String> {
    let all_defs: Vec<FileSetting> = file_settings().collect();
    let defs: HashMap<_, _> = all_defs.iter().map(|def| (def.key, def)).collect();
    for (key, value) in changes {
        let def = defs
            .get(key.as_str())
            .with_context(|| format!("Unknown setting {key}"))?;
        ensure!(!def.at_launch, "{key} is a launch setting");
        ensure!(
            value == DEFAULT || def.has(value),
            "Invalid value for {}",
            def.label
        );
    }

    let (bom, source) = text
        .strip_prefix('\u{feff}')
        .map_or(("", text), |source| ("\u{feff}", source));
    let newline = if source.contains("\r\n") || source.is_empty() {
        "\r\n"
    } else {
        "\n"
    };
    let lines: Vec<_> = source.lines().collect();
    let last: HashMap<_, _> = lines
        .iter()
        .enumerate()
        .filter_map(|(i, line)| entry(line).map(|(key, _)| (key, i)))
        .collect();
    let mut explicit_defaults = HashSet::new();
    for (key, value) in lines.iter().filter_map(|line| entry(line)) {
        if let Some(def) = defs.get(key)
            && let Some(parsed) = parse_value(def, value)
        {
            if parsed == DEFAULT {
                explicit_defaults.insert(key);
            } else {
                explicit_defaults.remove(key);
            }
        }
    }
    let mut written = HashSet::new();
    let mut out = Vec::with_capacity(lines.len() + changes.len());
    for (i, line) in lines.into_iter().enumerate() {
        let Some((key, value)) = entry(line) else {
            out.push(line.to_owned());
            continue;
        };
        let Some(def) = defs.get(key) else {
            out.push(line.to_owned());
            continue;
        };
        if let Some(new) = changes.get(key) {
            if new != DEFAULT && last.get(key) == Some(&i) {
                let (prefix, value) = line.split_once('=').unwrap();
                let after_indent = value.trim_start();
                let whitespace = &value[..value.len() - after_indent.len()];
                let suffix = after_indent.find([';', '#']).map_or("", |pos| {
                    let start = after_indent[..pos].trim_end().len();
                    &after_indent[start..]
                });
                let suffix = if suffix.starts_with([';', '#']) {
                    format!(" {suffix}")
                } else {
                    suffix.to_owned()
                };
                out.push(format!("{prefix}={whitespace}{new}{suffix}"));
                written.insert(key);
            } else if let Some(comment) = comment_only(line) {
                out.push(comment);
            }
        } else if def.at_launch
            || explicit_defaults.contains(key)
            || value.eq_ignore_ascii_case(DEFAULT)
        {
            if let Some(comment) = comment_only(line) {
                out.push(comment);
            }
        } else {
            out.push(line.to_owned());
        }
    }

    for (page, section) in [(Page::Picture, "picture"), (Page::Untested, "untested")] {
        let additions: Vec<_> = all_defs
            .iter()
            .filter_map(|def| {
                let value = changes.get(def.key)?;
                (def.page == page && value != DEFAULT && !written.contains(def.key))
                    .then(|| format!("{} = {value}", def.key))
            })
            .collect();
        if additions.is_empty() {
            continue;
        }
        let header = format!("[{section}]");
        if let Some(start) = out
            .iter()
            .rposition(|line| line.trim().eq_ignore_ascii_case(&header))
        {
            let end = out[start + 1..]
                .iter()
                .position(|line| line.trim_start().starts_with('['))
                .map_or(out.len(), |next| start + 1 + next);
            let after = (start + 1..end)
                .rev()
                .find(|i| entry(&out[*i]).is_some())
                .unwrap_or(start);
            out.splice(after + 1..after + 1, additions);
        } else {
            if out.last().is_some_and(|line| !line.is_empty()) {
                out.push(String::new());
            }
            out.push(header);
            out.extend(additions);
        }
    }

    if out.is_empty() {
        return Ok(bom.to_owned());
    }
    Ok(format!("{bom}{}{newline}", out.join(newline)))
}

pub fn save(data_dir: &Path, changes: &Values) -> Result<Values> {
    let path = path(data_dir);
    let before = read_optional(&path)?;
    let after = rewrite(&before, changes)?;
    if before != after || !path.exists() {
        atomic_write(&path, after.as_bytes())?;
    }
    Ok(parse(&after))
}

#[cfg(test)]
mod tests {
    #[test]
    fn console_presets_reset_quality_and_keep_display_choices() {
        let values = console_values("series-s");
        assert_eq!(values["upscaler_mode"], "balanced");
        assert_eq!(values["ray_reconstruction"], "off");
        assert_eq!(values["vehicle_max_texture_quality"], DEFAULT);
        assert_eq!(values["bvh_quality"], DEFAULT);
        let x = console_values("series-x");
        assert_eq!(x["upscaler_mode"], "quality");
        assert_eq!(x["ray_reconstruction"], DEFAULT);
        assert_eq!(x["vehicle_max_texture_quality"], "ultra");
        assert_eq!(x["bvh_quality"], DEFAULT);
        for key in PLAYERS_OWN.iter().chain(&["upscaler"]) {
            assert!(!values.contains_key(*key) && !x.contains_key(*key), "{key}");
        }
        // Every key and value is one rewrite accepts, and the three presets differ.
        rewrite("", &values).unwrap();
        rewrite("", &x).unwrap();
        assert_ne!(parse(&rewrite("", &x).unwrap()), parse(&rewrite("", &ps5_pro_values()).unwrap()));
        // Merged into a player's file: quality overrides go, other lines stay.
        let before = "hdr = on\r\nbvh_quality = ultra\r\nupscaler_mode = quality\r\n";
        let after = parse(&rewrite(before, &values).unwrap());
        assert_eq!(after.get("hdr").map(String::as_str), Some("on"));
        assert_eq!(after.get("upscaler_mode").map(String::as_str), Some("balanced"));
        assert!(after.get("bvh_quality").is_none_or(|v| v == DEFAULT));
        assert!(series_x_for_vram(12 << 30) && series_x_for_vram(11 << 30));
        assert!(!series_x_for_vram(10 << 30) && !series_x_for_vram(8 << 30) && !series_x_for_vram(0));
    }

    use super::*;

    fn make_gpu(vendor_id: u32, vram_bytes: u64, name: &str) -> GpuPresetProfile {
        GpuPresetProfile {
            vendor_id,
            vram_bytes,
            name: name.into(),
        }
    }

    #[test]
    fn all_four_hardware_profiles_validate_and_round_trip() {
        let gpu_nv_16 = Some(make_gpu(VENDOR_NVIDIA, 16 << 30, "NVIDIA GeForce RTX 4080"));
        let gpu_nv_8 = Some(make_gpu(VENDOR_NVIDIA, 8 << 30, "NVIDIA GeForce RTX 3070"));
        for id in ["low", "medium", "ps5_pro", "ultra"] {
            for gpu in [&gpu_nv_8, &gpu_nv_16, &None] {
                let (vals, console) = hardware_profile_values_for(id, gpu.clone()).unwrap();
                assert!(matches!(console, "series-s" | "series-x"));
                assert_ne!(vals.get("global_illumination_quality").map(String::as_str), Some("ultra"), "{id}: GI ultra causes white fog");
                assert_eq!(vals.get("volumetrics_raymarch_resolution_unclamped").map(String::as_str), Some("off"), "{id}");
                assert_eq!(vals.get("tree_tessellation_enabled").map(String::as_str), Some("off"), "{id}");
                assert_eq!(vals.get("vrs_enabled").map(String::as_str), Some("off"), "{id}");
                assert_eq!(vals.get("directional_screen_space_shadow_quality").map(String::as_str), Some("0"), "{id}");
                let written = rewrite("", &vals).unwrap();
                let parsed = parse(&written);
                for (k, v) in &vals {
                    assert_eq!(parsed.get(k), Some(v), "{id} key {k} mismatch");
                }
            }
        }
    }

    #[test]
    fn nvidia_dlss_fg_detection_separates_rtx_20_30_from_40_50() {
        for supported in [
            "NVIDIA GeForce RTX 4060",
            "NVIDIA GeForce RTX 4070 SUPER",
            "NVIDIA GeForce RTX 4080 Laptop GPU",
            "NVIDIA GeForce RTX 4090",
            "NVIDIA GeForce RTX 5070 Ti",
            "NVIDIA GeForce RTX 5090",
            "NVIDIA RTX 4000 Ada Generation",
            "NVIDIA RTX 2000 Ada Generation",
            "NVIDIA RTX PRO 6000 Blackwell",
        ] {
            assert!(nvidia_supports_dlss_fg(supported), "expected DLSS FG support for {supported}");
        }
        for unsupported in [
            "NVIDIA GeForce RTX 2060 SUPER",
            "NVIDIA GeForce RTX 2080 Ti",
            "NVIDIA GeForce RTX 3060 Laptop GPU",
            "NVIDIA GeForce RTX 3080 Ti",
            "NVIDIA GeForce RTX 3090 Ti",
            "NVIDIA GeForce GTX 1080 Ti",
            "NVIDIA TITAN RTX",
            "NVIDIA Quadro RTX 6000",
            "NVIDIA RTX A6000",
        ] {
            assert!(!nvidia_supports_dlss_fg(unsupported), "expected NO DLSS FG support for {unsupported}");
        }
    }

    #[test]
    fn apply_hardware_profile_guards_rtx_30_fg_and_preserves_cpu_profile() {
        let dir = tempfile::tempdir().unwrap();
        let rtx3080ti = Some(make_gpu(VENDOR_NVIDIA, 12 << 30, "NVIDIA GeForce RTX 3080 Ti"));
        let rtx4070s = Some(make_gpu(VENDOR_NVIDIA, 12 << 30, "NVIDIA GeForce RTX 4070 SUPER"));

        let mut cfg = crate::config::Config::default();
        cfg.launch.cpu_profile = "hybrid".into();
        cfg.launch.use_mfg_unlocker = true;

        for profile in ["low", "medium", "ps5_pro", "ultra"] {
            let (vals, _) = apply_hardware_profile_for(dir.path(), &mut cfg, profile, rtx3080ti.clone()).unwrap();
            assert_eq!(vals.get("upscaler").map(String::as_str), Some("dlss"), "{profile}");
            assert_eq!(vals.get("frame_generator").map(String::as_str), Some("xess"), "{profile} on RTX 3080 Ti must use XeSS FG");
            assert!(!cfg.launch.use_mfg_unlocker, "{profile} on RTX 3080 Ti must disable MFG-Unlocker");
            assert_eq!(cfg.launch.cpu_profile, "hybrid", "{profile} must preserve cpu_profile");
        }

        for profile in ["low", "medium", "ps5_pro", "ultra"] {
            let (vals, _) = apply_hardware_profile_for(dir.path(), &mut cfg, profile, rtx4070s.clone()).unwrap();
            assert_eq!(vals.get("upscaler").map(String::as_str), Some("dlss"), "{profile}");
            assert_eq!(vals.get("frame_generator").map(String::as_str), Some("dlss"), "{profile} on RTX 4070 SUPER uses DLSS FG");
            assert!(cfg.launch.use_mfg_unlocker, "{profile} on RTX 4070 SUPER keeps MFG-Unlocker enabled");
            assert_eq!(cfg.launch.cpu_profile, "hybrid", "{profile} must preserve cpu_profile");
        }
    }

    #[test]
    fn ps5_pro_preset_matches_title_choices_and_round_trips() {
        let changes = ps5_pro_values();
        assert_eq!(changes.len(), PS5_PRO_PRESET.len(), "duplicate preset key");
        assert!(!changes.contains_key("hdr"));
        assert_eq!(changes["global_illumination_quality"], "high");
        assert_eq!(changes["timecycle_quality"], "medium");
        assert_eq!(changes["volumetrics_quality"], "medium");
        assert_eq!(changes["volumetrics_lighting_quality"], "medium");
        assert!(!changes.contains_key("graphics_quality_preset"));
        assert_eq!(changes["draw_scale"], "100%");
        assert_eq!(changes["directional_screen_space_shadow_quality"], "0");
        assert_eq!(changes["local_shadow_quality"], "high");
        assert_eq!(changes["directional_shadow_quality"], "high");
        assert_eq!(changes["shadow_soft_shadows"], "high");
        assert_eq!(changes["async_compute_enabled"], "off");
        assert_eq!(changes["vrs_enabled"], "off");
        assert_eq!(changes["tree_tessellation_enabled"], "off");
        assert_eq!(changes["volumetrics_raymarch_resolution_unclamped"], "off");
        for &(key, value) in PS5_PRO_PRESET {
            let def = SETTINGS.iter().find(|def| def.key == key).unwrap();
            assert!(
                def.choices.iter().any(|choice| choice.text == value),
                "{key} = {value}"
            );
        }
        assert_eq!(parse(&rewrite("", &changes).unwrap()), changes);
    }

    #[test]
    fn ps5_pro_uses_dxgi_preference_and_recovers_from_display_order() {
        let integrated = make_gpu(VENDOR_INTEL, 0, "Intel UHD Graphics");
        let amd = make_gpu(VENDOR_AMD, 8 << 30, "AMD Radeon RX 6600 XT");
        let nv = make_gpu(VENDOR_NVIDIA, 16 << 30, "NVIDIA GeForce RTX 4080");
        assert_eq!(pick_gpu(&[], false), None);
        assert_eq!(pick_gpu(&[integrated.clone()], true), Some(integrated.clone()));
        assert_eq!(pick_gpu(&[integrated.clone(), amd.clone(), nv.clone()], true), Some(amd.clone()));
        assert_eq!(pick_gpu(&[integrated, amd, nv.clone()], false), Some(nv));
    }

    #[test]
    fn ps5_pro_replaces_stale_graphics_settings_at_vram_boundaries() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let stale = concat!(
            "[picture]\nhdr = on\nhdr_brightness = 100\nhdr_paper_white = 500\n",
            "hdr_peak_brightness = 4000\nhdr_black_level = 100\ngamma = 30\nexposure = 10\n",
            "neural_rendering = on\nupscaler = dlss\nray_reconstruction = on\n",
            "[untested]\nhdr = 1\nray_reconstruction = 1\ngraphics_quality_preset = 3\n",
            "global_illumination_quality = ultra\nvolumetrics_raymarch_resolution_unclamped = on\n",
        );
        for (vendor_id, vram_bytes, backend, rr, streaming) in [
            (VENDOR_NVIDIA, 0, "dlss", "off", "medium"),
            (VENDOR_NVIDIA, 10 << 30, "dlss", "off", "medium"),
            (VENDOR_NVIDIA, (11 << 30) - 1, "dlss", "off", "medium"),
            (VENDOR_NVIDIA, 11 << 30, "dlss", "on", "high"),
            (VENDOR_NVIDIA, 12 << 30, "dlss", "on", "high"),
            (VENDOR_INTEL, (14 << 30) - 1, "xess", "off", "high"),
            (VENDOR_AMD, 14 << 30, "fsr", "off", "high"),
            (0xffff, 16 << 30, "fsr", "off", "high"),
        ] {
            atomic_write(&path(dir), stale.as_bytes()).unwrap();
            let gpu = Some(make_gpu(vendor_id, vram_bytes, ""));
            let values = apply_ps5_pro_preset_for(dir, gpu.clone()).unwrap();
            assert_eq!(values, load(dir).unwrap());
            // The player's HDR with its calibration, gamma and exposure are kept.
            let screen =
                ["hdr", "hdr_peak_brightness", "hdr_black_level", "hdr_brightness", "hdr_paper_white", "gamma", "exposure"];
            let kept = parse(stale);
            for key in screen {
                assert_eq!(values.get(key), kept.get(key), "{key}");
            }
            let mut graphics = values.clone();
            graphics.retain(|key, _| !screen.contains(&key.as_str()));
            assert_eq!(graphics, ps5_pro_values_for(gpu));
            assert_eq!(values["upscaler"], backend);
            assert_eq!(values["frame_generator"], backend);
            assert_eq!(values["ray_reconstruction"], rr);
            assert_eq!(values["texture_streaming_quality"], streaming);
            assert_eq!(
                values["reflex"],
                if vendor_id == VENDOR_NVIDIA {
                    "on"
                } else {
                    "off"
                }
            );
            let text = read_optional(&path(dir)).unwrap();
            for key in graphics.keys() {
                assert_eq!(text.lines().filter_map(entry).filter(|(k, _)| k == key).count(), 1, "{key}");
            }
            assert!(!text.contains("neural_rendering = on"), "stale neural_rendering = on stayed");
            assert!(!text.contains("graphics_quality_preset"), "graphics_quality_preset");
            assert_eq!(fs::read(backup_path(dir)).unwrap(), stale.as_bytes());
        }
    }

    #[test]
    fn ps5_pro_preset_guards_upscaler_and_ray_reconstruction_by_gpu_and_vram() {
        let gib = 1024 * 1024 * 1024u64;
        // 16 GB RTX 40 NVIDIA keeps DLSS + DLSS FG + Ray Reconstruction
        let nv16 = ps5_pro_values_for(Some(make_gpu(VENDOR_NVIDIA, 16 * gib, "NVIDIA GeForce RTX 4080")));
        assert_eq!(nv16["draw_scale"], "100%");
        assert_eq!(nv16["upscaler"], "dlss");
        assert_eq!(nv16["frame_generator"], "dlss");
        assert_eq!(nv16["ray_reconstruction"], "on");

        // 12 GB RTX 3080 Ti keeps DLSS upscaler + Ray Reconstruction, switches frame_generator to XeSS
        let rtx3080ti = ps5_pro_values_for(Some(make_gpu(VENDOR_NVIDIA, 12 * gib, "NVIDIA GeForce RTX 3080 Ti")));
        assert_eq!(rtx3080ti["upscaler"], "dlss");
        assert_eq!(rtx3080ti["frame_generator"], "xess");
        assert_eq!(rtx3080ti["ray_reconstruction"], "on");

        // 8 GB RTX 3070 keeps DLSS upscaler, switches frame_generator to XeSS and turns Ray Reconstruction off
        let nv8 = ps5_pro_values_for(Some(make_gpu(VENDOR_NVIDIA, 8 * gib, "NVIDIA GeForce RTX 3070")));
        assert_eq!(nv8["upscaler"], "dlss");
        assert_eq!(nv8["frame_generator"], "xess");
        assert_eq!(nv8["ray_reconstruction"], "off");

        // AMD switches to FSR and turns Ray Reconstruction off
        let amd16 = ps5_pro_values_for(Some(make_gpu(VENDOR_AMD, 16 * gib, "AMD Radeon RX 7900 XTX")));
        assert_eq!(amd16["upscaler"], "fsr");
        assert_eq!(amd16["frame_generator"], "fsr");
        assert_eq!(amd16["ray_reconstruction"], "off");

        // Intel switches to XeSS and turns Ray Reconstruction off
        let intel12 = ps5_pro_values_for(Some(make_gpu(VENDOR_INTEL, 12 * gib, "Intel Arc B580")));
        assert_eq!(intel12["upscaler"], "xess");
        assert_eq!(intel12["frame_generator"], "xess");
        assert_eq!(intel12["ray_reconstruction"], "off");

        // Unknown / undetected GPU never forces Ray Reconstruction on blindly
        let unknown = ps5_pro_values_for(None);
        assert!(!unknown.contains_key("upscaler"));
        assert!(!unknown.contains_key("frame_generator"));
        assert_eq!(unknown["ray_reconstruction"], "off");
        assert_eq!(unknown["texture_streaming_quality"], "medium");
        assert_eq!(parse(&rewrite("", &unknown).unwrap()), unknown);
    }

    #[test]
    fn ps5_pro_has_max_ray_tracing_beside_ray_reconstruction() {
        let card = |vendor_id, vram_bytes| Some(make_gpu(vendor_id, vram_bytes, ""));
        for vram in [11 << 30, 16 << 30, 32 << 30] {
            let pro = ps5_pro_values_for(card(VENDOR_NVIDIA, vram));
            let picked = ["upscaler", "ray_reconstruction", "beer_rr"].map(|key| pro[key].as_str());
            assert_eq!(picked, ["dlss", "on", "on"]);
            assert!(pro.iter().all(|(key, value)| valid_choice(key, value)), "{pro:?}");
        }
        for gpu in [None, card(VENDOR_NVIDIA, 8 << 30), card(VENDOR_AMD, 24 << 30), card(VENDOR_INTEL, 16 << 30)] {
            let pro = ps5_pro_values_for(gpu);
            assert_eq!((pro["ray_reconstruction"].as_str(), pro["beer_rr"].as_str()), ("off", "off"));
        }
        for console in ["series-s", "series-x"] {
            assert_eq!(console_values(console)["beer_rr"], DEFAULT);
        }
    }

    #[test]
    fn ps5_pro_changes_graphics_options_only() {
        let nv16 = Some(make_gpu(VENDOR_NVIDIA, 16 << 30, "NVIDIA GeForce RTX 4080"));
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        // One line for every option that is no graphics quality, none of them the preset's own.
        let own: Values = SETTINGS
            .iter()
            .filter(|def| !def.ini_only() && !def.at_launch())
            .filter(|def| def.page == Page::Picture && !PICTURE_QUALITY.contains(&def.key))
            .map(|def| {
                let preset = PS5_PRO_PRESET.iter().find(|(key, _)| *key == def.key).map(|&(_, value)| value);
                let choice = def
                    .choices
                    .iter()
                    .find(|choice| Some(choice.text) != preset && choice.text != DEFAULT)
                    .or_else(|| def.choices.iter().find(|choice| Some(choice.text) != preset))
                    .unwrap();
                (def.key.into(), choice.text.into())
            })
            .collect();
        for key in PLAYERS_OWN.iter().chain(&["hdr", "dark_edges", "vignette", "depth_of_field", "crowd_density"]) {
            assert!(own.contains_key(*key), "{key}");
        }
        let mut before = own.clone();
        before.extend([("tree_quality", "high"), ("upscaler", "fsr")].map(|(key, value)| (key.into(), value.into())));
        atomic_write(&path(dir), rewrite("; mine\r\nnewer_key = 1\r\n", &before).unwrap().as_bytes()).unwrap();
        let applied = apply_ps5_pro_preset_for(dir, nv16.clone()).unwrap();
        for (key, value) in &own {
            assert_eq!(applied.get(key), Some(value), "{key} is the player's");
        }
        for (key, value) in ps5_pro_values_for(nv16.clone()) {
            assert!(PLAYERS_OWN.contains(&key.as_str()) || applied[&key] == value, "{key}");
        }
        assert!(!applied.contains_key("tree_quality"), "a graphics quality the preset does not name");
        let text = read_optional(&path(dir)).unwrap();
        assert!(text.contains("; mine") && text.contains("newer_key = 1"));
        // A player without choices of their own gets the preset's: 60 FPS, Reflex on.
        atomic_write(&path(dir), b"").unwrap();
        assert_eq!(apply_ps5_pro_preset_for(dir, nv16.clone()).unwrap(), ps5_pro_values_for(nv16));
        assert!(ps5_pro_preset_values().unwrap().keys().all(|key| !PLAYERS_OWN.contains(&key.as_str())));
    }

    #[test]
    fn ps5_pro_preset_replaces_overrides_and_restores_exact_bytes() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let original = concat!(
            "\u{feff}; custom settings\r\n[picture]\r\nhdr = on ; keep this\n",
            "frame_rate = 30\r\n[untested]\r\nalpha_transmission = ultra\r\n",
            "volumetrics_raymarch_resolution_unclamped = on\r\n",
            "unknown_key = untouched",
        );
        atomic_write(&path(dir), original.as_bytes()).unwrap();
        let backup = dir.join("7952987A/settings-old.ini");
        atomic_write(&backup, b"older backup").unwrap();
        let nv16 = Some(make_gpu(VENDOR_NVIDIA, 16 * 1024 * 1024 * 1024, "NVIDIA GeForce RTX 4080"));
        // The player's HDR and frame rate, and every line that is no graphics option, are kept.
        let mut expected = ps5_pro_values_for(nv16.clone());
        expected.extend([("hdr", "on"), ("frame_rate", "30")].map(|(key, value)| (key.into(), value.into())));
        assert_eq!(apply_ps5_pro_preset_for(dir, nv16).unwrap(), expected);
        assert!(has_settings_backup(dir).unwrap());
        assert_eq!(fs::read(&backup).unwrap(), original.as_bytes());
        let text = fs::read_to_string(path(dir)).unwrap();
        for line in ["; custom settings", "hdr = on ; keep this", "unknown_key = untouched"] {
            assert!(text.contains(line), "{line}");
        }
        assert!(!text.contains("alpha_transmission"));
        let (picture, untested) = text.split_once("[untested]").unwrap();
        for (key, value) in &expected {
            let def = SETTINGS.iter().find(|def| def.key == key).unwrap();
            let section = if def.page == Page::Picture { picture } else { untested };
            assert!(section.lines().filter_map(entry).any(|line| line == (key.as_str(), value.as_str())), "{key}");
        }

        assert_eq!(restore_settings_backup(dir).unwrap(), parse(original));
        assert_eq!(fs::read(path(dir)).unwrap(), original.as_bytes());
        assert!(!backup.exists());
        assert!(!has_settings_backup(dir).unwrap());
    }

    #[test]
    fn presets_put_the_native_rr_model_back_and_restore_brings_it_again() {
        let dir = tempfile::tempdir().unwrap();
        let file = path(dir.path());
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let own = "[picture]\r\nrr_preset = f ; sharper\r\nhdr = on\r\n";
        for console in [None, Some("series-s"), Some("series-x")] {
            fs::write(&file, own).unwrap();
            match console {
                Some(console) => apply_console_preset(dir.path(), console),
                None => apply_ps5_pro_preset_for(dir.path(), None),
            }
            .unwrap();
            let text = fs::read_to_string(&file).unwrap();
            assert!(!text.contains("rr_preset"), "{console:?}: {text}");
            assert!(text.contains("; sharper\r\n") && text.contains("hdr = on\r\n"), "{console:?}: {text}");
            restore_settings_backup(dir.path()).unwrap();
            assert_eq!(fs::read_to_string(&file).unwrap(), own);
        }
        // Any other change leaves it alone.
        save(dir.path(), &Values::from([("hdr".into(), "off".into())])).unwrap();
        assert!(fs::read_to_string(&file).unwrap().contains("rr_preset = f ; sharper\r\n"));
    }

    #[test]
    fn ps5_pro_preset_restores_defaults_when_no_settings_existed() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        assert!(!has_settings_backup(dir).unwrap());
        apply_ps5_pro_preset(dir).unwrap();
        assert!(has_settings_backup(dir).unwrap());
        assert!(fs::read(backup_path(dir)).unwrap().is_empty());
        assert!(restore_settings_backup(dir).unwrap().is_empty());
        assert!(fs::read(path(dir)).unwrap().is_empty());
        assert!(!has_settings_backup(dir).unwrap());
    }

    #[test]
    fn ps5_pro_preset_leaves_settings_intact_if_backup_fails() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        atomic_write(&path(dir), b"original").unwrap();
        assert!(restore_settings_backup(dir).is_err());
        fs::create_dir(backup_path(dir)).unwrap();
        assert!(apply_ps5_pro_preset(dir).is_err());
        assert_eq!(fs::read(path(dir)).unwrap(), b"original");
    }

    #[test]
    fn failed_restore_keeps_the_backup() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        atomic_write(&backup_path(dir), b"original").unwrap();
        fs::create_dir(path(dir)).unwrap();
        assert!(restore_settings_backup(dir).is_err());
        assert_eq!(fs::read(backup_path(dir)).unwrap(), b"original");
    }

    #[test]
    fn upscaler_mode_native_loads_by_text_and_number() {
        for line in ["upscaler_mode = native\r\n", "upscaler_mode = 1.0\r\n"] {
            let temp = tempfile::tempdir().unwrap();
            let text = format!("[picture]\r\n{line}");
            atomic_write(&path(temp.path()), text.as_bytes()).unwrap();
            assert_eq!(load(temp.path()).unwrap()["upscaler_mode"], "native", "{line}");
        }
    }

    #[test]
    fn round_trip_preserves_comments_sections_and_f10_edits() {
        let temp = tempfile::tempdir().unwrap();
        let original = concat!(
            "\u{feff}; header\r\n[picture]\r\n",
            "frame_rate = 40 ; cap\r\n",
            "frame_rate = 60 # active\r\n",
            "resolution = 1280x720 ; launch only\r\n",
            "taa = default ; existing note\r\n",
            "upscaler_mode = 0.5\r\n",
            "newer_key = setting\r\n",
            "[untested]\r\n",
            "water_quality = high\r\n",
        );
        atomic_write(&path(temp.path()), original.as_bytes()).unwrap();
        assert_eq!(load(temp.path()).unwrap()["upscaler_mode"], "performance");
        let edits = Values::from([
            ("frame_rate".into(), "30".into()),
            ("motion_blur".into(), "off".into()),
            ("vehicle_hd_count".into(), "4".into()),
        ]);
        let loaded = save(temp.path(), &edits).unwrap();
        let updated = fs::read_to_string(path(temp.path())).unwrap();
        assert!(updated.starts_with("\u{feff}; header\r\n[picture]"));
        for comment in ["; cap", "# active", "; launch only", "; existing note"] {
            assert!(updated.contains(comment));
        }
        assert!(updated.contains("newer_key = setting"));
        assert_eq!(loaded["water_quality"], "high");
        assert_eq!(loaded["frame_rate"], "30");
        assert_eq!(loaded, load(temp.path()).unwrap());
        assert!(!updated.contains("resolution ="));
        assert!(!updated.contains(" = default"));
        assert_eq!(rewrite(&updated, &edits).unwrap(), updated);
    }

    #[test]
    fn removing_a_default_override_does_not_reactivate_a_duplicate() {
        let text = "taa = 1\ntaa = default\n";
        let cleaned = rewrite(text, &Values::new()).unwrap();
        assert!(parse(&cleaned).is_empty());
    }

    #[test]
    fn screen_effect_toggles_round_trip_through_settings_ini() {
        let temp = tempfile::tempdir().unwrap();
        let edits = Values::from([
            ("depth_of_field".into(), "off".into()),
            ("vignette".into(), "off".into()),
            ("aim_vignette".into(), "off".into()),
            ("dark_edges".into(), "off".into()),
            ("heat_haze".into(), "off".into()),
        ]);
        let loaded = save(temp.path(), &edits).unwrap();
        for key in ["depth_of_field", "vignette", "aim_vignette", "dark_edges", "heat_haze"] {
            assert_eq!(loaded.get(key).map(String::as_str), Some("off"), "{key}");
        }
        assert!(rewrite("", &Values::from([("resolution".into(), "1920x1080".into())])).is_err());
    }

    #[test]
    fn apply_hardware_profile_tunes_new_visual_options_by_nvidia_vram() {
        let gpu_8g = Some(GpuPresetProfile { vendor_id: VENDOR_NVIDIA, vram_bytes: 8 << 30, name: "NVIDIA GeForce RTX 4060".into() });
        let gpu_12g = Some(GpuPresetProfile { vendor_id: VENDOR_NVIDIA, vram_bytes: 12 << 30, name: "NVIDIA GeForce RTX 4070 SUPER".into() });
        let gpu_16g = Some(GpuPresetProfile { vendor_id: VENDOR_NVIDIA, vram_bytes: 16 << 30, name: "NVIDIA GeForce RTX 4080".into() });
        for (profile, gpu, expected_raw, expected_rt, expected_aniso) in [
            ("low", gpu_16g.clone(), "off", "off", true),
            ("medium", gpu_16g.clone(), "off", "off", true),
            ("ps5_pro", gpu_8g.clone(), "off", "off", true),
            ("ps5_pro", gpu_12g.clone(), "sun", "off", true),
            ("ultra", gpu_8g, "off", "off", true),
            ("ultra", gpu_12g, "sun", "off", true),
            ("ultra", gpu_16g, "both", "crisp", true),
        ] {
            let temp = tempfile::tempdir().unwrap();
            let mut config = crate::config::Config::default();
            config.launch.cpu_profile = "hybrid".into();
            config.launch.perf_telemetry = "standard".into();
            config.launch.lighting_split = "on".into();
            config.launch.async_bvh_builds = "off".into();
            config.launch.rcas_tiled = false;
            config.launch.sun_leaf_shadows = false;
            apply_hardware_profile_for(temp.path(), &mut config, profile, gpu).unwrap();
            assert_eq!(config.launch.raw_shadows, expected_raw, "{profile}");
            assert_eq!(config.launch.rt_ultra, expected_rt, "{profile}");
            assert_eq!(config.launch.aniso_all, expected_aniso, "{profile}");
            assert!(config.launch.rcas_tiled, "{profile}");
            assert!(config.launch.sun_leaf_shadows, "{profile}");
            assert_eq!(config.launch.cpu_profile, "hybrid", "{profile}");
            assert_eq!(config.launch.perf_telemetry, "standard", "{profile}");
            assert_eq!(config.launch.lighting_split, "on", "{profile}");
            assert_eq!(config.launch.async_bvh_builds, "off", "{profile}");
        }
    }

    #[test]
    fn apply_hardware_profile_persists_profile_id_and_preserves_dlss5_on_high_vram_rtx() {
        let rtx4090 = Some(GpuPresetProfile {
            vendor_id: VENDOR_NVIDIA,
            vram_bytes: 24 << 30,
            name: "NVIDIA GeForce RTX 4090".into(),
        });
        for profile in ["ps5_pro", "ultra"] {
            let temp = tempfile::tempdir().unwrap();
            let initial = Values::from([
                ("neural_rendering".into(), "on".into()),
                ("neural_rendering_scale".into(), "75%".into()),
            ]);
            save(temp.path(), &initial).unwrap();
            let mut config = crate::config::Config::default();
            let (saved, _) = apply_hardware_profile_for(temp.path(), &mut config, profile, rtx4090.clone()).unwrap();
            assert_eq!(config.hardware_profile, profile);
            let round_trip: crate::config::Config =
                serde_json::from_slice(&serde_json::to_vec(&config).unwrap()).unwrap();
            assert_eq!(round_trip.hardware_profile, profile);
            assert_eq!(saved.get("neural_rendering").map(String::as_str), Some("on"), "{profile}");
            assert_eq!(saved.get("neural_rendering_scale").map(String::as_str), Some("75%"), "{profile}");
        }

        let temp = tempfile::tempdir().unwrap();
        let initial = Values::from([
            ("neural_rendering".into(), "on".into()),
            ("neural_rendering_scale".into(), "75%".into()),
        ]);
        save(temp.path(), &initial).unwrap();
        let mut config = crate::config::Config::default();
        let (saved, _) = apply_hardware_profile_for(temp.path(), &mut config, "low", rtx4090).unwrap();
        assert_eq!(config.hardware_profile, "low");
        assert!(!saved.contains_key("neural_rendering"));
    }

    #[test]
    fn ps5_pro_and_ultra_guard_12gb_vram_against_downtown_overflow() {
        let rtx3080ti = Some(make_gpu(VENDOR_NVIDIA, 12 << 30, "NVIDIA GeForce RTX 3080 Ti"));
        let rtx3070 = Some(make_gpu(VENDOR_NVIDIA, 8 << 30, "NVIDIA GeForce RTX 3070"));
        let rtx4080 = Some(make_gpu(VENDOR_NVIDIA, 16 << 30, "NVIDIA GeForce RTX 4080"));

        // 12 GB RTX 3080 Ti on PS5 Pro (1080p): bvh + ped/vehicle textures capped at high, 4608 MiB stream.
        // High-res (>=3440x1440) lowers streaming to medium & disables full_reflections (tested separately).
        let temp = tempfile::tempdir().unwrap();
        let mut cfg = crate::config::Config::default();
        let (vals, _) = apply_hardware_profile_with_display(
            temp.path(),
            &mut cfg,
            "ps5_pro",
            rtx3080ti.clone(),
            Some((1920, 1080)),
        )
        .unwrap();
        assert_eq!(vals["bvh_quality"], "high");
        assert_eq!(vals["ped_max_texture_quality"], "high");
        assert_eq!(vals["ped_prop_max_texture_quality"], "high");
        assert_eq!(vals["vehicle_max_texture_quality"], "high");
        assert_eq!(vals["texture_streaming_quality"], "high");
        assert_eq!(vals["upscaler_sharpening"], "0.4");
        assert_eq!(cfg.launch.stream_budget, Some(4608));
        assert_eq!(cfg.launch.card_budget, None);
        assert_eq!(cfg.launch.kept_mips_mb, Some(256));
        assert_eq!(cfg.launch.texture_policy.as_deref(), Some("vram"));

        // 12 GB RTX 3080 Ti on Ultra also stays bounded (no 2048 MiB kept-mips or 6-HD-car explosion).
        let (ultra12, _) = apply_hardware_profile_for(temp.path(), &mut cfg, "ultra", rtx3080ti).unwrap();
        assert_eq!(ultra12["bvh_quality"], "high");
        assert_eq!(ultra12["vehicle_hd_count"], "2");
        assert_eq!(cfg.launch.stream_budget, Some(4608));
        assert_eq!(cfg.launch.card_budget, None);
        assert_eq!(cfg.launch.kept_mips_mb, Some(512));

        // 8 GB card on PS5 Pro gets tighter 3328 MiB streaming / live DXGI card budget / 192 MiB kept-mips.
        cfg.launch.resolution = "1920x1080".into();
        apply_hardware_profile_for(temp.path(), &mut cfg, "ps5_pro", rtx3070).unwrap();
        assert_eq!(cfg.launch.stream_budget, Some(3328));
        assert_eq!(cfg.launch.card_budget, None);
        assert_eq!(cfg.launch.kept_mips_mb, Some(192));

        // 16 GB card keeps ultra textures/BVH, 4 HD cars on PS5 Pro, 1024/1536 MiB kept-mips.
        let (pro16, _) = apply_hardware_profile_for(temp.path(), &mut cfg, "ps5_pro", rtx4080.clone()).unwrap();
        assert_eq!(pro16["bvh_quality"], "ultra");
        assert_eq!(pro16["vehicle_max_texture_quality"], "ultra");
        assert_eq!(pro16["vehicle_hd_count"], "4");
        assert_eq!(cfg.launch.stream_budget, None);
        assert_eq!(cfg.launch.kept_mips_mb, Some(1024));
        assert_eq!(cfg.launch.texture_policy, None);

        let (ultra16, _) = apply_hardware_profile_for(temp.path(), &mut cfg, "ultra", rtx4080).unwrap();
        assert_eq!(ultra16["bvh_quality"], "ultra");
        assert_eq!(ultra16["vehicle_hd_count"], "6");
        assert_eq!(cfg.launch.stream_budget, None);
        assert_eq!(cfg.launch.kept_mips_mb, Some(1536));
    }

    #[test]
    fn low_vram_6gb_and_8gb_guards_prevent_overflow_across_all_profiles() {
        let rtx3060m_6g = Some(make_gpu(VENDOR_NVIDIA, 6 << 30, "NVIDIA GeForce RTX 3060 Laptop GPU"));
        let rtx4060_8g = Some(make_gpu(VENDOR_NVIDIA, 8 << 30, "NVIDIA GeForce RTX 4060"));
        let rtx3080_10g = Some(make_gpu(VENDOR_NVIDIA, 10 << 30, "NVIDIA GeForce RTX 3080"));
        let temp = tempfile::tempdir().unwrap();

        // 6 GB GPU: always series-s, 1536 MiB stream cap, 64 MiB kept-mips,
        // medium textures (1 level down mip), 0 HD vehicles, performance upscaler, and every key valid across all 4 profiles.
        for profile in ["low", "medium", "ps5_pro", "ultra"] {
            let mut cfg = crate::config::Config::default();
            let (vals, console) = apply_hardware_profile_for(temp.path(), &mut cfg, profile, rtx3060m_6g.clone()).unwrap();
            assert_eq!(console, "series-s", "6GB {profile}");
            assert_eq!(cfg.launch.console, "series-s", "6GB {profile}");
            assert_eq!(cfg.launch.stream_budget, Some(1536), "6GB {profile}");
            assert_eq!(cfg.launch.card_budget, None, "6GB {profile}");
            assert_eq!(cfg.launch.kept_mips_mb, Some(64), "6GB {profile}");
            assert_eq!(cfg.launch.texture_policy.as_deref(), Some("vram"), "6GB {profile}");
            assert!(!cfg.launch.use_mfg_unlocker, "RTX 3060 Laptop must not enable MFGUnlocker");
            assert_eq!(vals["texture_detail"], "1 level down", "6GB {profile}");
            assert_eq!(vals["texture_streaming_quality"], "low", "6GB {profile}");
            assert_eq!(vals["texture_quality"], "medium", "6GB {profile}");
            assert_eq!(vals["vehicle_hd_count"], "0", "6GB {profile}");
            assert_eq!(vals["upscaler_mode"], "performance", "6GB {profile}");
            assert_eq!(vals["ray_reconstruction"], "off", "6GB {profile}");
            assert_eq!(vals["water_reflection_res_x"], "256", "6GB {profile}");
            assert_eq!(vals["water_reflection_res_y"], "128", "6GB {profile}");
            assert!(
                vals.iter().all(|(k, v)| valid_choice(k, v)),
                "6GB {profile} wrote an invalid choice: {vals:?}"
            );
        }

        // 8 GB GPU: series-s across profiles, tight 3072/3328 MiB stream & 6656 MiB card caps,
        // 192 MiB kept-mips, no ultra ped/vehicle textures, 1 HD vehicle, RR off.
        for (profile, expected_stream, expected_kept) in [
            ("low", 3072u64, 192u64),
            ("medium", 3328, 192),
            ("ps5_pro", 3328, 192),
            ("ultra", 3328, 192),
        ] {
            let mut cfg = crate::config::Config::default();
            cfg.launch.resolution = "1920x1080".into();
            let (vals, console) = apply_hardware_profile_for(temp.path(), &mut cfg, profile, rtx4060_8g.clone()).unwrap();
            assert_eq!(console, "series-s", "8GB {profile}");
            assert_eq!(cfg.launch.stream_budget, Some(expected_stream), "8GB {profile}");
            assert_eq!(cfg.launch.card_budget, None, "8GB {profile}");
            assert_eq!(cfg.launch.kept_mips_mb, Some(expected_kept), "8GB {profile}");
            assert_eq!(cfg.launch.texture_policy.as_deref(), Some("vram"), "8GB {profile}");
            assert_eq!(vals["texture_streaming_quality"], "low", "8GB {profile}");
            assert_eq!(vals["ped_max_texture_quality"], "high", "8GB {profile}");
            assert_eq!(vals["vehicle_max_texture_quality"], "high", "8GB {profile}");
            assert_eq!(vals["vehicle_hd_count"], "1", "8GB {profile}");
            assert_eq!(vals["ray_reconstruction"], "off", "8GB {profile}");
            assert!(
                vals.iter().all(|(k, v)| valid_choice(k, v)),
                "8GB {profile} wrote an invalid choice: {vals:?}"
            );
        }

        // 10 GB GPU on Medium/PS5 Pro keeps series-x with bounded 4096 MiB stream, 8704 MiB card & 256 MiB kept-mips.
        for profile in ["medium", "ps5_pro"] {
            let mut cfg = crate::config::Config::default();
            let (vals, console) = apply_hardware_profile_for(temp.path(), &mut cfg, profile, rtx3080_10g.clone()).unwrap();
            assert_eq!(console, "series-x", "10GB {profile}");
            assert_eq!(cfg.launch.stream_budget, Some(4096), "10GB {profile}");
            assert_eq!(cfg.launch.card_budget, None, "10GB {profile}");
            assert_eq!(cfg.launch.kept_mips_mb, Some(256), "10GB {profile}");
            assert_eq!(vals["ray_reconstruction"], "off", "10GB {profile}");
        }
    }

    #[test]
    fn vram_tier_matrix_passes_dxgi_budget_benchmark() {
        let cases = [
            (VramTier::Gb6, "NVIDIA GeForce RTX 3060 Laptop GPU", 6u64 << 30, 4895u64 << 20, "1920x1080", false, "xess"),
            (VramTier::Gb8, "NVIDIA GeForce RTX 5060", 8u64 << 30, 7168u64 << 20, "1920x1080", false, "dlss"),
            (VramTier::Gb10, "NVIDIA GeForce RTX 3080", 10u64 << 30, 9100u64 << 20, "2560x1440", false, "xess"),
            (VramTier::Gb12, "NVIDIA GeForce RTX 3080 Ti", 12u64 << 30, 11100u64 << 20, "3440x1440", false, "xess"),
            (VramTier::Gb16, "NVIDIA GeForce RTX 4080", 16u64 << 30, 15100u64 << 20, "3440x1440", true, "dlss"),
            (VramTier::Gb24Plus, "NVIDIA GeForce RTX 4090", 24u64 << 30, 22900u64 << 20, "3840x2160", true, "dlss"),
        ];
        let mut estimates = Vec::new();
        for (expected_tier, name, vram_bytes, dxgi_budget, res, expected_mfg, expected_fg) in cases {
            let tier = VramTier::from_bytes(vram_bytes);
            assert_eq!(tier, expected_tier, "{name}");
            let rec = tier.recommended_profile();
            let temp = tempfile::tempdir().unwrap();
            let mut cfg = crate::config::Config::default();
            cfg.launch.resolution = res.into();
            let gpu = Some(make_gpu(VENDOR_NVIDIA, vram_bytes, name));
            let (vals, _) = apply_hardware_profile_for(temp.path(), &mut cfg, rec, gpu).unwrap();
            assert_eq!(cfg.launch.use_mfg_unlocker, expected_mfg, "{name} mfg");
            assert_eq!(vals.get("frame_generator").map(String::as_str), Some(expected_fg), "{name} fg");
            assert!(
                vals.iter().all(|(k, v)| valid_choice(k, v)),
                "{name} produced invalid value"
            );

            let hw = crate::hardware::Hardware {
                gpu: Some(name.into()),
                display_width: Some(3440),
                display_height: Some(1440),
                estimated_vram_mib: None,
                vendor_id: Some(VENDOR_NVIDIA),
                vram_bytes: Some(vram_bytes as usize),
                vram_budget_bytes: Some(dxgi_budget),
                ram_bytes: Some(32u64 << 30),
                logical_cores: 16,
                os: "Windows 11".into(),
                cpu: crate::cpu_profile::detect(),
                cpu_auto: crate::cpu_profile::auto_choice(&crate::cpu_profile::detect()),
                cpu_profiles: Vec::new(),
            };
            let est = crate::budget::estimate(&hw, &cfg, &vals);
            let budget_mib = (dxgi_budget >> 20) as i64;
            println!(
                "VRAM BENCH | {name:<32} | tier={tier:?} | rec={rec:<7} | res={res:<9} | est={est:>5} MiB / dxgi={budget_mib:>5} MiB | stream={:?} card={:?} kept={:?}",
                cfg.launch.stream_budget, cfg.launch.card_budget, cfg.launch.kept_mips_mb
            );
            // Every tier above 6 GB must fit comfortably under its DXGI budget in the conservative model.
            if tier != VramTier::Gb6 {
                assert!(
                    est <= budget_mib,
                    "{name} ({rec} @ {res}) estimated {est} MiB > DXGI budget {budget_mib} MiB"
                );
            }
            estimates.push((name, est, budget_mib));
        }
        // Strictly non-decreasing visual footprint from 6 GB -> 24+ GB.
        for pair in estimates.windows(2) {
            assert!(
                pair[0].1 <= pair[1].1,
                "Expected monotonic VRAM scaling: {} ({}) <= {} ({})",
                pair[0].0,
                pair[0].1,
                pair[1].0,
                pair[1].1
            );
        }
    }

    #[test]
    fn mfg_unlocker_is_restricted_to_rtx_40_ada_only() {
        assert!(!nvidia_needs_mfg_unlocker("NVIDIA GeForce RTX 5060"));
        assert!(!nvidia_needs_mfg_unlocker("NVIDIA GeForce RTX 5090"));
        assert!(!nvidia_needs_mfg_unlocker("NVIDIA GeForce RTX 5000 Blackwell"));
        assert!(nvidia_needs_mfg_unlocker("NVIDIA GeForce RTX 4070 SUPER"));
        assert!(nvidia_needs_mfg_unlocker("NVIDIA GeForce RTX 4090"));
        assert!(nvidia_needs_mfg_unlocker("NVIDIA RTX 4000 Ada Generation"));
        assert!(!nvidia_needs_mfg_unlocker("NVIDIA GeForce RTX 3060 Laptop GPU"));
        assert!(!nvidia_needs_mfg_unlocker("NVIDIA GeForce RTX 3080 Ti"));
        assert!(!nvidia_needs_mfg_unlocker("NVIDIA GeForce GTX 1080 Ti"));
        assert!(!nvidia_needs_mfg_unlocker(""));
        // RTX 50 still supports native DLSS FG even though it skips MFGUnlocker.dll.
        assert!(nvidia_supports_dlss_fg("NVIDIA GeForce RTX 5060"));
        assert!(nvidia_supports_dlss_fg("NVIDIA GeForce RTX 5090"));
        assert!(nvidia_supports_dlss_fg("NVIDIA GeForce RTX 4070 SUPER"));
        assert!(!nvidia_supports_dlss_fg("NVIDIA GeForce RTX 3060 Laptop GPU"));
    }

    #[test]
    fn enforce_safe_title_settings_keeps_user_choices_and_emits_warnings() {
        let temp = tempfile::tempdir().unwrap();
        let dirty = concat!(
            "[picture]\r\n",
            "full_reflections = on\r\n",
            "color_filter = off\r\n",
            "async_compute_enabled = on\r\n",
            "frame_rate = 30\r\n",
            "frame_generator = dlss\r\n",
            "frame_generation = 3x\r\n",
            "upscaler_mode = quality\r\n",
            "texture_quality = ultra\r\n",
            "neural_rendering = on\r\n",
            "ray_reconstruction = on\r\n",
        );
        atomic_write(&path(temp.path()), dirty.as_bytes()).unwrap();
        let gpu = Some(make_gpu(
            VENDOR_NVIDIA,
            6 << 30,
            "NVIDIA GeForce RTX 3060 Laptop GPU",
        ));
        let healed = enforce_safe_title_settings_for(temp.path(), gpu.clone()).unwrap();
        assert!(!healed.is_empty());
        assert!(has_settings_backup(temp.path()).unwrap());
        assert_eq!(fs::read_to_string(backup_path(temp.path())).unwrap(), dirty);

        let after = load(temp.path()).unwrap();
        // Hard deadlock fix + missing defaults only:
        assert_eq!(after["async_compute_enabled"], "off");
        assert_eq!(after["reflex"], "on");
        assert_eq!(after["upscaler"], "dlss");
        // User choices are NEVER silently overwritten on RTX:
        assert_eq!(after["frame_rate"], "30");
        assert_eq!(after["frame_generator"], "dlss");
        assert_eq!(after["frame_generation"], "3x");
        assert_eq!(after["texture_quality"], "ultra");
        assert_eq!(after["ray_reconstruction"], "on");
        assert_eq!(after["neural_rendering"], "on");
        assert_eq!(after["upscaler_mode"], "quality");

        let warnings = audit_title_settings_warnings(&after, gpu.as_ref(), "1920x1080", None);
        assert!(warnings.iter().any(|w| w.code == "sm86_int8_fg"));
        assert!(warnings.iter().any(|w| w.key == "texture_quality"));
        assert!(warnings.iter().any(|w| w.key == "ray_reconstruction"));
        assert!(warnings.iter().any(|w| w.key == "neural_rendering"));
        assert!(warnings.iter().any(|w| w.key == "upscaler_mode"));
    }

    #[test]
    fn enforce_safe_disables_frame_warp_with_fg_and_warns_high_res_12gb() {
        let temp = tempfile::tempdir().unwrap();
        let ini = concat!(
            "frame_generation = 2x\r\n",
            "frame_warp = on\r\n",
            "upscaler_mode = native\r\n",
            "neural_rendering = on\r\n",
            "path_tracing = full\r\n",
            "standalone_rtao = on\r\n",
        );
        atomic_write(&path(temp.path()), ini.as_bytes()).unwrap();
        let gpu_12 = Some(make_gpu(VENDOR_NVIDIA, 12 << 30, "NVIDIA GeForce RTX 4070 SUPER"));
        enforce_safe_title_settings_with_res(temp.path(), gpu_12.clone(), "3440x1440", None).unwrap();
        let after = load(temp.path()).unwrap();
        assert_eq!(after["frame_warp"], "off");
        assert_eq!(after["upscaler_mode"], "native");
        assert_eq!(after["neural_rendering"], "on");
        assert_eq!(after["path_tracing"], "full");
        assert_eq!(after["standalone_rtao"], "on");
        let warns_12 = audit_title_settings_warnings(&after, gpu_12.as_ref(), "3440x1440", None);
        assert!(warns_12.iter().any(|w| w.code == "vram_12gb_upscale"));
        assert!(warns_12.iter().any(|w| w.code == "vram_12gb_pt" && !w.message.contains("45–50")));
        assert!(warns_12.iter().any(|w| w.code == "vram_12gb_rtao_paused" && w.severity == "info"));
        assert!(warns_12.iter().any(|w| w.code == "vram_12gb_nr"));

        // When Path Tracing is off, Standalone RTAO emits the active warning instead of paused info.
        let mut rtao_only = after.clone();
        rtao_only.insert("path_tracing".into(), "off".into());
        let warns_rtao = audit_title_settings_warnings(&rtao_only, gpu_12.as_ref(), "3440x1440", None);
        assert!(warns_rtao.iter().any(|w| w.code == "vram_12gb_rtao" && w.severity == "warn"));

        // 10 GB preserves user choice but warns.
        let gpu_10 = Some(make_gpu(VENDOR_NVIDIA, 10 << 30, "NVIDIA GeForce RTX 3080"));
        atomic_write(&path(temp.path()), "neural_rendering = on\r\n".as_bytes()).unwrap();
        enforce_safe_title_settings_with_res(temp.path(), gpu_10.clone(), "1920x1080", None).unwrap();
        let a10 = load(temp.path()).unwrap();
        assert_eq!(a10["neural_rendering"], "on");
        assert!(audit_title_settings_warnings(&a10, gpu_10.as_ref(), "1920x1080", None).iter().any(|w| w.code == "vram_10gb_nr"));

        // 24 GB at 3840x2160 keeps upscaler_mode untouched with zero VRAM warnings.
        let gpu_24 = Some(make_gpu(VENDOR_NVIDIA, 24 << 30, "NVIDIA GeForce RTX 4090"));
        atomic_write(&path(temp.path()), "upscaler_mode = native\r\n".as_bytes()).unwrap();
        enforce_safe_title_settings_with_res(temp.path(), gpu_24.clone(), "3840x2160", None).unwrap();
        let a24 = load(temp.path()).unwrap();
        assert_eq!(a24["upscaler_mode"], "native");
        assert!(audit_title_settings_warnings(&a24, gpu_24.as_ref(), "3840x2160", None).is_empty());
    }

    #[test]
    fn gpu_capabilities_distinguish_gtx_turing_ampere_ada_blackwell() {
        assert!(!nvidia_supports_dlss("NVIDIA GeForce GTX 1060 6GB"));
        assert!(!nvidia_supports_dlss("NVIDIA GeForce GTX 1660 SUPER"));
        assert!(nvidia_supports_dlss("NVIDIA GeForce RTX 2060"));
        assert!(nvidia_supports_dlss("NVIDIA GeForce RTX 3080"));
        assert!(nvidia_supports_dlss("NVIDIA GeForce RTX 4070 SUPER"));
        assert!(nvidia_supports_dlss("NVIDIA GeForce RTX 5060"));
        assert!(nvidia_supports_dlss("NVIDIA TITAN RTX"));

        assert!(nvidia_supports_sm86_int8("NVIDIA GeForce RTX 3060 Laptop GPU"));
        assert!(nvidia_supports_sm86_int8("NVIDIA GeForce RTX 3080"));
        assert!(nvidia_supports_sm86_int8("NVIDIA GeForce RTX 3080 Ti"));
        assert!(nvidia_supports_sm86_int8("NVIDIA RTX A5000"));
        assert!(!nvidia_supports_sm86_int8("NVIDIA GeForce RTX 2080 Ti"));
        assert!(!nvidia_supports_sm86_int8("NVIDIA GeForce RTX 2060"));
        assert!(!nvidia_supports_sm86_int8("NVIDIA GeForce RTX 4080 SUPER"));
        assert!(!nvidia_supports_sm86_int8("NVIDIA GeForce RTX 5060"));
        assert!(!nvidia_supports_sm86_int8("NVIDIA GeForce GTX 1660 SUPER"));
    }

    #[test]
    fn vram_4gb_tier_and_8gb_ultrawide_presets_warn_and_gtx_fsr_guard() {
        let rtx3050_4g = Some(make_gpu(VENDOR_NVIDIA, 4 << 30, "NVIDIA GeForce RTX 3050 Laptop GPU"));
        assert_eq!(VramTier::from_bytes(4 << 30), VramTier::Gb4);
        assert_eq!(VramTier::Gb4.recommended_profile(), "low");
        let temp = tempfile::tempdir().unwrap();
        for profile in ["low", "medium", "ps5_pro", "ultra"] {
            let mut cfg = crate::config::Config::default();
            let (vals, console) = apply_hardware_profile_for(temp.path(), &mut cfg, profile, rtx3050_4g.clone()).unwrap();
            assert_eq!(console, "series-s");
            assert_eq!(cfg.launch.stream_budget, Some(1024));
            assert_eq!(cfg.launch.card_budget, None);
            assert_eq!(cfg.launch.kept_mips_mb, Some(32));
            assert_eq!(vals["texture_quality"], "low");
            assert_eq!(vals["upscaler_mode"], "ultra performance");
            assert!(vals.iter().all(|(k, v)| valid_choice(k, v)), "4GB {profile}: {vals:?}");
        }
        atomic_write(&path(temp.path()), "upscaler_mode = performance\r\n".as_bytes()).unwrap();
        enforce_safe_title_settings_with_res(temp.path(), rtx3050_4g.clone(), "1920x1080", None).unwrap();
        let a4 = load(temp.path()).unwrap();
        assert_eq!(a4["upscaler_mode"], "performance");
        assert!(audit_title_settings_warnings(&a4, rtx3050_4g.as_ref(), "1920x1080", None).iter().any(|w| w.code == "vram_4gb_upscale"));

        let rtx5060_8g = Some(make_gpu(VENDOR_NVIDIA, 8 << 30, "NVIDIA GeForce RTX 5060"));
        let mut uw_cfg = crate::config::Config::default();
        uw_cfg.launch.resolution = "3440x1440".into();
        let (uw_vals, _) = apply_hardware_profile_with_display(
            temp.path(),
            &mut uw_cfg,
            "medium",
            rtx5060_8g.clone(),
            None,
        )
        .unwrap();
        assert_eq!(uw_cfg.launch.stream_budget, Some(2200));
        assert_eq!(uw_vals["texture_quality"], "medium");
        assert_eq!(uw_vals["upscaler_mode"], "performance");
        assert_eq!(uw_vals["frame_generation"], "2x");
        assert_eq!(uw_vals["upscaler_sharpening"], "0.3");

        let mut auto_uw_cfg = crate::config::Config::default();
        auto_uw_cfg.launch.resolution = DEFAULT.into();
        let (auto_uw_vals, _) = apply_hardware_profile_with_display(
            temp.path(),
            &mut auto_uw_cfg,
            "ps5_pro",
            rtx5060_8g.clone(),
            Some((3440, 1440)),
        )
        .unwrap();
        assert_eq!(auto_uw_cfg.launch.stream_budget, Some(2200));
        assert_eq!(auto_uw_vals["texture_quality"], "medium");
        assert_eq!(auto_uw_vals["upscaler_mode"], "performance");
        assert!(
            matches!(auto_uw_vals["frame_generation"].as_str(), "off" | "2x"),
            "expected off or 2x on 8GB auto ultrawide ps5_pro, got {}",
            auto_uw_vals["frame_generation"]
        );

        let mut cfg_2560 = crate::config::Config::default();
        cfg_2560.launch.resolution = "2560x1080".into();
        let (vals_2560, _) = apply_hardware_profile_with_display(
            temp.path(),
            &mut cfg_2560,
            "medium",
            rtx5060_8g.clone(),
            Some((3440, 1440)),
        )
        .unwrap();
        assert_eq!(cfg_2560.launch.stream_budget, Some(2400));
        assert!(
            matches!(vals_2560["frame_generation"].as_str(), "off" | "2x"),
            "expected off or 2x on 8GB 2560x1080 medium, got {}",
            vals_2560["frame_generation"]
        );
        assert_eq!(vals_2560["upscaler_sharpening"], "0.3");
        assert_eq!(vals_2560["texture_quality"], "high");

        atomic_write(&path(temp.path()), "texture_quality = high\r\nupscaler_mode = quality\r\nframe_generation = 4x\r\n".as_bytes()).unwrap();
        enforce_safe_title_settings_with_res(temp.path(), rtx5060_8g.clone(), "3440x1440", None).unwrap();
        let uw_after = load(temp.path()).unwrap();
        assert_eq!(uw_after["texture_quality"], "high");
        assert_eq!(uw_after["upscaler_mode"], "quality");
        assert_eq!(uw_after["frame_generation"], "4x");
        let uw_warns = audit_title_settings_warnings(&uw_after, rtx5060_8g.as_ref(), "3440x1440", None);
        assert!(uw_warns.iter().any(|w| w.code == "vram_8gb_upscale"));
        assert!(uw_warns.iter().any(|w| w.code == "vram_8gb_fg4x"));

        // Non-RTX GTX still gets repaired because hardware literally lacks Tensor Cores.
        let gtx1660s = Some(make_gpu(VENDOR_NVIDIA, 6 << 30, "NVIDIA GeForce GTX 1660 SUPER"));
        let mut cfg = crate::config::Config::default();
        let (vals, _) = apply_hardware_profile_for(temp.path(), &mut cfg, "low", gtx1660s.clone()).unwrap();
        assert_eq!(vals["upscaler"], "fsr");
        assert_eq!(vals["frame_generator"], "fsr");
        atomic_write(&path(temp.path()), "upscaler = dlss\r\nframe_generator = dlss\r\nray_reconstruction = on\r\n".as_bytes()).unwrap();
        enforce_safe_title_settings_with_res(temp.path(), gtx1660s, "1920x1080", None).unwrap();
        let after = load(temp.path()).unwrap();
        assert_eq!(after["upscaler"], "fsr");
        assert_eq!(after["frame_generator"], "fsr");
        assert_eq!(after["ray_reconstruction"], "off");
    }

    #[test]
    fn safe_resolution_clamps_4gb_and_6gb_and_warns_texture_detail_override() {
        assert_eq!(
            safe_resolution_for_vram("2560x1600", 6 << 30, None).as_deref(),
            Some("1920x1200")
        );
        assert_eq!(
            safe_resolution_for_vram("2560x1440", 6 << 30, None).as_deref(),
            Some("1920x1080")
        );
        assert_eq!(safe_resolution_for_vram("1920x1200", 6 << 30, None), None);
        assert_eq!(
            safe_resolution_for_vram("default", 6 << 30, Some((2560, 1600))).as_deref(),
            Some("1920x1200")
        );
        assert_eq!(
            safe_resolution_for_vram("1920x1080", 4 << 30, None).as_deref(),
            Some("1280x720")
        );
        assert_eq!(
            safe_resolution_for_vram("2560x1600", 4 << 30, None).as_deref(),
            Some("1440x900")
        );
        assert_eq!(safe_resolution_for_vram("2560x1440", 8 << 30, None), None);

        let temp = tempfile::tempdir().unwrap();
        let rtx4050_6g = Some(make_gpu(VENDOR_NVIDIA, 6 << 30, "NVIDIA GeForce RTX 4050 Laptop GPU"));
        atomic_write(&path(temp.path()), "texture_detail = full\r\nupscaler_mode = quality\r\n".as_bytes()).unwrap();
        enforce_safe_title_settings_with_res(temp.path(), rtx4050_6g.clone(), "2560x1600", None).unwrap();
        let after_qhd = load(temp.path()).unwrap();
        assert_eq!(after_qhd["texture_detail"], "full");
        assert_eq!(after_qhd["upscaler_mode"], "quality");
        let qhd_warns = audit_title_settings_warnings(&after_qhd, rtx4050_6g.as_ref(), "2560x1600", None);
        assert!(qhd_warns.iter().any(|w| w.code == "vram_6gb_tex_detail"));
        assert!(qhd_warns.iter().any(|w| w.code == "vram_6gb_upscale"));
    }

    #[test]
    fn extra_settings_persist_through_rewrite_and_load() {
        let temp = tempfile::tempdir().unwrap();
        let changes = Values::from([
            ("path_tracing".into(), "full".into()),
            ("standalone_rtao".into(), "on".into()),
            ("sharper_textures".into(), "on".into()),
        ]);
        let saved = save(temp.path(), &changes).unwrap();
        assert_eq!(saved.get("path_tracing").map(String::as_str), Some("full"));
        assert_eq!(saved.get("standalone_rtao").map(String::as_str), Some("on"));
        assert_eq!(saved.get("sharper_textures").map(String::as_str), Some("on"));

        let reloaded = load(temp.path()).unwrap();
        assert_eq!(reloaded.get("path_tracing").map(String::as_str), Some("full"));
        assert_eq!(reloaded.get("standalone_rtao").map(String::as_str), Some("on"));
        assert_eq!(reloaded.get("sharper_textures").map(String::as_str), Some("on"));
    }

    #[test]
    fn audit_context_emits_non_blocking_latency_uw_ram_and_yellow_filter_warnings() {
        let gpu_8g = make_gpu(VENDOR_NVIDIA, 8 << 30, "NVIDIA GeForce RTX 5060");
        let vals = Values::from([
            ("frame_generation".into(), "3x".into()),
            ("path_tracing".into(), "full".into()),
            ("neural_rendering".into(), "on".into()),
            ("color_preset".into(), "nve_crystal".into()),
            ("yellow_filter".into(), "95%".into()),
        ]);
        let ctx = AuditContext {
            optiscaler_xefg: true,
            optiscaler_mult: 6,
            optiscaler_ready: true,
            optiscaler_blocked_file: None,
            ram_bytes: 16u64 << 30,
            rt_far_objects: false,
            engine: "native".into(),
        };
        let warns = audit_title_settings_warnings_with_context(
            &vals,
            Some(&gpu_8g),
            "2560x1080",
            None,
            ctx.clone(),
        );
        for expected in [
            "vram_8gb_fg3x_uw",
            "optiscaler_high_mult_latency",
            "pt_full_high_fg_latency",
            "nr_plus_pt_heavy",
            "ram_16gb_vram_spill",
            "yellow_filter_overrides_preset",
        ] {
            assert!(
                warns.iter().any(|w| w.code == expected),
                "missing warning {expected} in {warns:?}"
            );
        }
        // Cross-tier warnings still fire even without GPU detection.
        let no_gpu = audit_title_settings_warnings_with_context(&vals, None, "1920x1080", None, ctx.clone());
        assert!(no_gpu.iter().any(|w| w.code == "optiscaler_high_mult_latency"));
        assert!(no_gpu.iter().any(|w| w.code == "pt_full_high_fg_latency"));
        assert!(no_gpu.iter().any(|w| w.code == "nr_plus_pt_heavy"));
        assert!(no_gpu.iter().any(|w| w.code == "yellow_filter_overrides_preset"));

        let missing_opti = audit_title_settings_warnings_with_context(
            &vals,
            None,
            "1920x1080",
            None,
            AuditContext {
                optiscaler_ready: false,
                ..ctx.clone()
            },
        );
        assert!(
            missing_opti.iter().any(|w| w.code == "optiscaler_missing_runtimes"),
            "expected optiscaler_missing_runtimes in {missing_opti:?}"
        );

        let blocked_opti = audit_title_settings_warnings_with_context(
            &vals,
            None,
            "1920x1080",
            None,
            AuditContext {
                optiscaler_ready: false,
                optiscaler_blocked_file: Some(r"E:\game\native\dxgi.dll".into()),
                ..ctx
            },
        );
        assert!(
            blocked_opti.iter().any(|w| w.code == "optiscaler_blocked_dxgi"),
            "expected optiscaler_blocked_dxgi in {blocked_opti:?}"
        );
    }

    #[test]
    fn force_on_nr_and_heavy_rt_warnings_and_optimizer_behave_correctly() {
        let temp = tempfile::tempdir().unwrap();
        let gpu_12g = make_gpu(VENDOR_NVIDIA, 12 << 30, "NVIDIA GeForce RTX 4070 SUPER");
        let vals = Values::from([
            ("neural_rendering".into(), "force on".into()),
            ("path_tracing".into(), "lite".into()),
            ("full_reflections".into(), "on".into()),
            ("upscaler_mode".into(), "ultra quality".into()),
            ("texture_streaming_quality".into(), "high".into()),
        ]);
        let warns = audit_title_settings_warnings_with_context(
            &vals,
            Some(&gpu_12g),
            "3440x1440",
            None,
            AuditContext {
                rt_far_objects: true,
                engine: "native".into(),
                ..AuditContext::default()
            },
        );
        for code in [
            "vram_12gb_nr",
            "nr_plus_pt_heavy",
            "heavy_full_reflections",
            "heavy_rt_far_objects",
            "vram_12gb_upscale",
        ] {
            assert!(warns.iter().any(|w| w.code == code), "missing {code} in {warns:?}");
        }
        assert!(
            warns.iter().find(|w| w.code == "vram_12gb_nr").is_some_and(|w| w.current == "force on" && w.message.contains("force on"))
        );

        let gpu_8g = make_gpu(VENDOR_NVIDIA, 8 << 30, "NVIDIA GeForce RTX 3070");
        let classic_vals = Values::from([("texture_detail".into(), "full".into())]);
        let classic_warns = audit_title_settings_warnings_with_context(
            &classic_vals,
            Some(&gpu_8g),
            "2560x1440",
            None,
            AuditContext {
                engine: "classic".into(),
                ..AuditContext::default()
            },
        );
        assert!(classic_warns.iter().any(|w| w.code == "classic_8gb_texture_detail_full"));

        // Verify optimize_heavy_rt_settings writes backup and updates all heavy flags.
        atomic_write(
            &path(temp.path()),
            "full_reflections = on\r\nupscaler_mode = ultra quality\r\ntexture_streaming_quality = high\r\n".as_bytes(),
        )
        .unwrap();
        let mut cfg = crate::config::Config::default();
        cfg.launch.rt_far_objects = true;
        let (after, changes) = optimize_heavy_rt_settings(temp.path(), &mut cfg, 12 << 30, "3440x1440").unwrap();
        assert_eq!(after["full_reflections"], "off");
        assert_eq!(after["upscaler_mode"], "quality");
        assert_eq!(after["texture_streaming_quality"], "medium");
        assert!(!cfg.launch.rt_far_objects);
        assert_eq!(changes.len(), 4);
        assert!(has_settings_backup(temp.path()).unwrap());

        // 12GB ultrawide ps5_pro profile turns off full_reflections & rt_far_objects, sets streaming medium.
        let mut cfg12 = crate::config::Config::default();
        cfg12.launch.resolution = "3440x1440".into();
        cfg12.launch.rt_far_objects = true;
        let (pvals, _) = apply_hardware_profile_with_display(
            temp.path(),
            &mut cfg12,
            "ps5_pro",
            Some(gpu_12g),
            None,
        )
        .unwrap();
        assert_eq!(pvals["full_reflections"], "off");
        assert_eq!(pvals["texture_streaming_quality"], "medium");
        assert_eq!(pvals["upscaler_mode"], "quality");
        assert!(!cfg12.launch.rt_far_objects);

        // FG 4x emits ghosting warning on 12 GB+ GPUs where no VRAM-tier FG warning fired.
        let fg4_warns = audit_title_settings_warnings_with_context(
            &Values::from([("frame_generation".into(), "4x".into())]),
            Some(&make_gpu(VENDOR_NVIDIA, 16 << 30, "NVIDIA GeForce RTX 4080")),
            "2560x1440",
            None,
            AuditContext::default(),
        );
        assert!(fg4_warns.iter().any(|w| w.code == "fg_4x_ghosting"), "expected fg_4x_ghosting in {fg4_warns:?}");
    }
}
