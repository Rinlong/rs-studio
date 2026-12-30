//! Live F10 Color Studio tab (`color_studio.json`). Changes apply immediately and save atomically.

use rinphetamin_overlay::overlay::{Band, Panel, Row, Tone};

use super::menu::{
    BACK, COLUMNS, COLOR_PAGE, CONFIRM, DOWN, LABEL_AT, LEFT, Menu, RIGHT, UP, VALUE_AT, WHEN_AT, limiter_row, row, rule, span, title_bar,
};
use crate::settings::color_studio::{self, ColorStudio};

struct Item {
    label: &'static str,
    about: &'static str,
    get: fn(&ColorStudio) -> String,
    step: fn(&mut ColorStudio, f32),
    is_action: bool,
}

const ITEMS: &[Item] = &[
    Item {
        label: "Color Studio",
        about: "Master toggle for Lightroom / DaVinci 3-Way grading.",
        get: |s| if s.enabled { "On".into() } else { "Off".into() },
        step: |s, _| s.enabled = !s.enabled,
        is_action: true,
    },
    Item {
        label: "Master Strength",
        about: "Blends all Color Studio adjustments (0% to 150%).",
        get: |s| format!("{:.0}%", s.strength * 100.0),
        step: |s, d| s.strength = (s.strength + d * 0.05).clamp(0.0, 1.5),
        is_action: false,
    },
    Item {
        label: "Exposure (EV)",
        about: "Linear scene exposure shift before RenoDX HDR roll-off.",
        get: |s| format!("{:+.2} EV", s.exposure_ev),
        step: |s, d| s.exposure_ev = (s.exposure_ev + d * 0.05).clamp(-2.0, 2.0),
        is_action: false,
    },
    Item {
        label: "Contrast",
        about: "Filmic contrast around pivot.",
        get: |s| format!("{:+.0}%", s.contrast * 100.0),
        step: |s, d| s.contrast = (s.contrast + d * 0.05).clamp(-1.0, 1.0),
        is_action: false,
    },
    Item {
        label: "Highlights",
        about: "Recovers or lifts bright sky and sun regions.",
        get: |s| format!("{:+.0}%", s.highlights * 100.0),
        step: |s, d| s.highlights = (s.highlights + d * 0.05).clamp(-1.0, 1.0),
        is_action: false,
    },
    Item {
        label: "Shadows",
        about: "Opens up or deepens dark areas without crushing HUD.",
        get: |s| format!("{:+.0}%", s.shadows * 100.0),
        step: |s, d| s.shadows = (s.shadows + d * 0.05).clamp(-1.0, 1.0),
        is_action: false,
    },
    Item {
        label: "Temperature",
        about: "Cool blue (-) to warm amber (+).",
        get: |s| format!("{:+.0}%", s.temp * 100.0),
        step: |s, d| s.temp = (s.temp + d * 0.05).clamp(-1.0, 1.0),
        is_action: false,
    },
    Item {
        label: "Tint",
        about: "Green (-) to magenta (+) white balance shift.",
        get: |s| format!("{:+.0}%", s.tint * 100.0),
        step: |s, d| s.tint = (s.tint + d * 0.05).clamp(-1.0, 1.0),
        is_action: false,
    },
    Item {
        label: "Vibrance",
        about: "Skin-protected saturation boost for muted tones.",
        get: |s| format!("{:+.0}%", s.vibrance * 100.0),
        step: |s, d| s.vibrance = (s.vibrance + d * 0.05).clamp(-1.0, 1.0),
        is_action: false,
    },
    Item {
        label: "Saturation",
        about: "Global linear saturation adjustment.",
        get: |s| format!("{:+.0}%", s.saturation * 100.0),
        step: |s, d| s.saturation = (s.saturation + d * 0.05).clamp(-1.0, 1.0),
        is_action: false,
    },
    Item {
        label: "Clarity",
        about: "Local midtone micro-contrast (4-tap conditional).",
        get: |s| format!("{:+.0}%", s.clarity * 100.0),
        step: |s, d| s.clarity = (s.clarity + d * 0.05).clamp(-1.0, 1.0),
        is_action: false,
    },
    Item {
        label: "Halation",
        about: "Warm filmic highlight bloom glow.",
        get: |s| format!("{:.0}%", s.halation * 100.0),
        step: |s, d| s.halation = (s.halation + d * 0.05).clamp(0.0, 1.0),
        is_action: false,
    },
    Item {
        label: "Film Grain",
        about: "Temporal cinematic grain overlay.",
        get: |s| format!("{:.0}%", s.film_grain * 100.0),
        step: |s, d| s.film_grain = (s.film_grain + d * 0.05).clamp(0.0, 1.0),
        is_action: false,
    },
    Item {
        label: "Vignette",
        about: "Subtle lens corner darkening.",
        get: |s| format!("{:.0}%", s.vignette * 100.0),
        step: |s, d| s.vignette = (s.vignette + d * 0.05).clamp(0.0, 1.0),
        is_action: false,
    },
    Item {
        label: "Before / After Wipe",
        about: "0% off; >0% compares ungraded left vs graded right.",
        get: |s| if s.wipe <= 0.001 { "Off".into() } else { format!("{:.0}%", s.wipe * 100.0) },
        step: |s, d| s.wipe = (s.wipe + d * 0.05).clamp(0.0, 1.0),
        is_action: false,
    },
    Item {
        label: "Reset Color Studio",
        about: "Resets all Color Studio parameters to neutral default.",
        get: |_| "[Enter]".into(),
        step: |s, _| *s = ColorStudio::NEUTRAL,
        is_action: true,
    },
];

pub(super) fn count() -> usize {
    ITEMS.len()
}

impl Menu {
    pub(super) fn act_on_color(&mut self, act: u32) {
        let all = ITEMS.len();
        let at = self.cursor[COLOR_PAGE].min(all - 1);
        if self.edit.is_none() && self.moves(act, all) {
            return;
        }
        let item = &ITEMS[at];
        if act & BACK != 0 {
            if self.edit.is_some() {
                self.edit = None;
            } else {
                self.close(BACK);
            }
            return;
        }
        if item.is_action && act & CONFIRM != 0 {
            let step = item.step;
            color_studio::update_and_save(|s| step(s, 1.0));
            return;
        }
        if act & CONFIRM != 0 {
            self.edit = if self.edit.is_some() { None } else { Some(at) };
            return;
        }
        if self.edit.is_some() {
            let delta = if act & RIGHT != 0 {
                1.0
            } else if act & LEFT != 0 {
                -1.0
            } else {
                0.0
            };
            if delta != 0.0 {
                let step = item.step;
                color_studio::update_and_save(|s| {
                    s.enabled = true;
                    step(s, delta);
                });
            }
        } else if act & (UP | DOWN) != 0 {
            self.moves(act, all);
        }
    }

    pub(super) fn color_click(&mut self, n: usize, right: bool) {
        if n >= ITEMS.len() {
            return;
        }
        self.cursor[COLOR_PAGE] = n;
        let item = &ITEMS[n];
        let step = item.step;
        let delta = if right { -1.0 } else { 1.0 };
        color_studio::update_and_save(|s| {
            if !item.is_action {
                s.enabled = true;
            }
            step(s, delta);
        });
    }

    pub(super) fn color_panel(&mut self) -> Panel {
        let s = color_studio::current();
        let all = ITEMS.len();
        let at = self.cursor[COLOR_PAGE].min(all - 1);
        self.cursor[COLOR_PAGE] = at;
        let visible = super::menu::VISIBLE;
        self.top[COLOR_PAGE] = self.top[COLOR_PAGE].min(all.saturating_sub(visible));
        if at < self.top[COLOR_PAGE] {
            self.top[COLOR_PAGE] = at;
        } else if at >= self.top[COLOR_PAGE] + visible {
            self.top[COLOR_PAGE] = at + 1 - visible;
        }
        let top = self.top[COLOR_PAGE];
        let mut rows: Vec<Row> = vec![
            title_bar(COLOR_PAGE),
            limiter_row(),
            row(
                Band::Plain,
                vec![
                    span(1, "Live Color Studio (linear before RenoDX HDR).", Tone::Dim),
                    span(COLUMNS - 7, format!("{}/{all}", at + 1), Tone::Dim),
                ],
            ),
            rule(),
        ];
        for slot in 0..visible {
            let Some(i) = (top + slot < all).then_some(top + slot) else {
                rows.push(row(Band::Plain, Vec::new()));
                continue;
            };
            let item = &ITEMS[i];
            let selected = i == at;
            let val_text = if self.edit == Some(i) {
                format!("< {} >", (item.get)(&s))
            } else {
                (item.get)(&s)
            };
            rows.push(row(
                if selected { Band::Selected } else { Band::Plain },
                vec![
                    span(LABEL_AT, item.label, if selected { Tone::Heading } else { Tone::Text }),
                    span(VALUE_AT, val_text, Tone::Value),
                    span(WHEN_AT, "now", Tone::Now),
                ],
            ));
        }
        rows.push(rule());
        rows.push(row(Band::Plain, vec![span(1, ITEMS[at].about, Tone::Text)]));
        rows.push(row(
            Band::Plain,
            vec![span(1, "Full 3-Way Wheels & Split Toning available in Launcher -> Color Studio.", Tone::Dim)],
        ));
        rows.push(rule());
        rows.push(row(
            Band::Plain,
            vec![span(
                1,
                if self.edit.is_some() {
                    "Left/Right adjust   A/Enter done   B/Esc cancel"
                } else {
                    "Up/Down move   Left/Right page   A/Enter edit   F10 hide"
                },
                Tone::Dim,
            )],
        ));
        Panel { columns: COLUMNS, rows }
    }
}
