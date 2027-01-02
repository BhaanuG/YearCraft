//! Local, privacy-first PNG Auto-Rig & 2D Limb Animation Engine.
//!
//! Runs 100% inside the browser (zero external APIs, zero server uploads).
//! Analyzes pixel silhouettes from uploaded PNG/JPG/WebP/SVG images to detect
//! head, torso, arms, and legs, suggests fitting actions, and renders
//! articulated limb motion onto an HTML5 `<canvas>` with optional user-adjustable
//! joint sliders.

use serde::{Deserialize, Serialize};

/// Stored offsets are relative to the fixed landing point on the 100 × 100 pad.
pub(crate) fn path_points(raw: &str) -> Option<[(i32, i32); 2]> {
    fn point(s: &str) -> Option<(i32, i32)> {
        let (x, y) = s.split_once(',')?;
        let x = x.strip_suffix("vw")?.parse::<i32>().ok()?.checked_add(88)?;
        let y = y.strip_suffix("vh")?.parse::<i32>().ok()?.checked_add(86)?;
        ((0..=100).contains(&x) && (0..=100).contains(&y)).then_some((x, y))
    }
    let (a, b) = raw.split_once('|')?;
    Some([point(a)?, point(b)?])
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RigArchetype {
    Biped,
    RoundMascot,
    WideQuadruped,
    Winged,
}

impl RigArchetype {
    pub fn label(self) -> &'static str {
        match self {
            Self::Biped => "Biped character",
            Self::RoundMascot => "Round mascot",
            Self::WideQuadruped => "Wide / quadruped",
            Self::Winged => "Winged / flying",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RigAction {
    Walk,
    Wave,
    Jump,
    Celebrate,
    Glide,
    Idle,
}

impl RigAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Walk => "walk",
            Self::Wave => "wave",
            Self::Jump => "jump",
            Self::Celebrate => "celebrate",
            Self::Glide => "glide",
            Self::Idle => "idle",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s {
            "walk" => Self::Walk,
            "wave" => Self::Wave,
            "jump" => Self::Jump,
            "celebrate" => Self::Celebrate,
            "glide" => Self::Glide,
            _ => Self::Idle,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Walk => "Walk cycle",
            Self::Wave => "Wave hello",
            Self::Jump => "Joyful jump",
            Self::Celebrate => "Celebrate",
            Self::Glide => "Wing glide",
            Self::Idle => "Breathe idle",
        }
    }

    pub const ALL: [Self; 6] = [
        Self::Walk,
        Self::Wave,
        Self::Jump,
        Self::Celebrate,
        Self::Glide,
        Self::Idle,
    ];
}

/// Normalized joint rig inside the tight silhouette bounding box (`0.0..=1.0`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RigJoints {
    /// Bounding box inside the original image (normalized `0.0..=1.0`).
    pub box_x: f32,
    pub box_y: f32,
    pub box_w: f32,
    pub box_h: f32,
    /// Horizontal center of mass inside the bounding box.
    pub center_x: f32,
    /// Vertical split between head and torso inside the bounding box.
    pub neck_y: f32,
    /// Vertical shoulder pivot inside the bounding box.
    pub shoulder_y: f32,
    /// Vertical split between torso and legs inside the bounding box.
    pub hip_y: f32,
    /// Left/right shoulder X positions flanking the torso core.
    pub arm_left_x: f32,
    pub arm_right_x: f32,
    /// Whether distinct lateral arms/wings were detected.
    pub has_arms: bool,
    /// Whether distinct split legs were detected.
    pub has_legs: bool,
    /// Whether a flat corner background was removed during analysis.
    pub bg_keyed: bool,
    pub archetype: RigArchetype,
    pub confidence: String,
    pub summary: String,
}

impl Default for RigJoints {
    fn default() -> Self {
        Self {
            box_x: 0.0,
            box_y: 0.0,
            box_w: 1.0,
            box_h: 1.0,
            center_x: 0.5,
            neck_y: 0.36,
            shoulder_y: 0.42,
            hip_y: 0.72,
            arm_left_x: 0.28,
            arm_right_x: 0.72,
            has_arms: true,
            has_legs: true,
            bg_keyed: false,
            archetype: RigArchetype::Biped,
            confidence: "default".into(),
            summary: "Default biped rig ready — adjust pins if needed.".into(),
        }
    }
}

/// Suggest context-appropriate limb animations from the detected anatomy.
pub fn suggested_actions(rig: &RigJoints) -> Vec<(RigAction, &'static str)> {
    match rig.archetype {
        RigArchetype::Biped => vec![
            (RigAction::Walk, "Walk + swing arms"),
            (RigAction::Wave, "Wave & notify"),
            (RigAction::Celebrate, "Arms-up celebrate"),
            (RigAction::Jump, "Jump & bounce"),
            (RigAction::Idle, "Gentle breathe"),
        ],
        RigArchetype::Winged => vec![
            (RigAction::Glide, "Flap & glide"),
            (RigAction::Jump, "Lift off"),
            (RigAction::Wave, "Wing wave"),
            (RigAction::Idle, "Hover breathe"),
        ],
        RigArchetype::WideQuadruped => vec![
            (RigAction::Walk, "Strut walk"),
            (RigAction::Jump, "Hop forward"),
            (RigAction::Idle, "Calm breathe"),
        ],
        RigArchetype::RoundMascot => vec![
            (RigAction::Jump, "Squash & hop"),
            (RigAction::Celebrate, "Happy wiggle"),
            (RigAction::Idle, "Soft breathe"),
            (RigAction::Walk, "Waddle step"),
        ],
    }
}

/// Analyze a boolean silhouette mask (row-major `width * height`) into a normalized `RigJoints`.
pub fn analyze_silhouette(alpha_mask: &[bool], width: usize, height: usize) -> Option<RigJoints> {
    if width == 0 || height == 0 || alpha_mask.len() < width * height {
        return None;
    }

    let mut min_x = width;
    let mut max_x = 0usize;
    let mut min_y = height;
    let mut max_y = 0usize;
    let mut total_px = 0usize;
    let mut sum_x = 0usize;

    for y in 0..height {
        let row = y * width;
        for x in 0..width {
            if alpha_mask[row + x] {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
                sum_x += x;
                total_px += 1;
            }
        }
    }

    if total_px < 12 || max_x <= min_x || max_y <= min_y {
        return None;
    }

    let bw = (max_x - min_x + 1) as f32;
    let bh = (max_y - min_y + 1) as f32;
    let b_h_usize = max_y - min_y + 1;
    let b_w_usize = max_x - min_x + 1;

    // Row-by-row filled span width (rightmost - leftmost + 1) and internal gap detection.
    let mut spans = vec![0.0_f32; b_h_usize];
    let mut fill_ratios = vec![0.0_f32; b_h_usize];
    let mut split_leg_rows = 0usize;
    let mut first_split_row: Option<usize> = None;

    for dy in 0..b_h_usize {
        let y = min_y + dy;
        let row = y * width;
        let mut r_min = b_w_usize;
        let mut r_max = 0usize;
        let mut filled = 0usize;
        for dx in 0..b_w_usize {
            if alpha_mask[row + min_x + dx] {
                r_min = r_min.min(dx);
                r_max = r_max.max(dx);
                filled += 1;
            }
        }
        if filled > 0 && r_max > r_min {
            let span = (r_max - r_min + 1) as f32;
            spans[dy] = span / bw;
            fill_ratios[dy] = filled as f32 / span;

            // Check for a genuine gap between left and right legs in the bottom 40%.
            if dy >= (b_h_usize * 58) / 100 && dy <= (b_h_usize * 95) / 100 {
                let mid_lo = r_min + (r_max - r_min) / 3;
                let mid_hi = r_min + ((r_max - r_min) * 2) / 3;
                let mut has_gap = false;
                for gx in mid_lo..=mid_hi {
                    if !alpha_mask[row + min_x + gx] {
                        has_gap = true;
                        break;
                    }
                }
                if has_gap && fill_ratios[dy] < 0.88 {
                    split_leg_rows += 1;
                    if first_split_row.is_none() {
                        first_split_row = Some(dy);
                    }
                }
            }
        }
    }

    // Find neck pinch: minimum span between 20% and 48% height.
    let neck_lo = (b_h_usize * 20) / 100;
    let neck_hi = ((b_h_usize * 48) / 100).max(neck_lo + 1).min(b_h_usize);
    let mut neck_idx = (b_h_usize * 34) / 100;
    let mut neck_span = f32::MAX;
    for (dy, &s) in spans.iter().enumerate().take(neck_hi).skip(neck_lo) {
        if s > 0.05 && s < neck_span {
            neck_span = s;
            neck_idx = dy;
        }
    }

    // Compare head peak width vs upper/mid torso width.
    let head_end = neck_idx.max(1);
    let head_max = spans[..head_end].iter().copied().fold(0.0_f32, f32::max);

    let arm_lo = neck_idx.min(b_h_usize.saturating_sub(1));
    let arm_hi = ((b_h_usize * 72) / 100).max(arm_lo + 1).min(b_h_usize);
    let torso_max = spans[arm_lo..arm_hi]
        .iter()
        .copied()
        .fold(0.0_f32, f32::max);

    let hip_lo = ((b_h_usize * 58) / 100).min(b_h_usize.saturating_sub(1));
    let hip_hi = ((b_h_usize * 82) / 100).max(hip_lo + 1).min(b_h_usize);
    let lower_avg = {
        let slice = &spans[hip_lo..hip_hi];
        if slice.is_empty() {
            0.0
        } else {
            slice.iter().sum::<f32>() / slice.len() as f32
        }
    };

    // Detect limbs from silhouette geometry.
    let min_leg_rows = (b_h_usize / 20).max(2);
    let has_legs = split_leg_rows >= min_leg_rows;
    let has_neck_pinch = neck_span < head_max * 0.85 && neck_span < torso_max * 0.80;
    let has_arms = torso_max >= 0.68 && (has_neck_pinch || torso_max - lower_avg >= 0.24);

    let hip_y = if let Some(split_dy) = first_split_row {
        ((split_dy as f32) / bh).clamp(0.56, 0.80)
    } else {
        0.72
    };
    let neck_y = ((neck_idx as f32) / bh).clamp(0.22, 0.46);
    let shoulder_y = (neck_y + 0.06).clamp(0.28, hip_y - 0.12);
    let center_x = (((sum_x as f32 / total_px as f32) - min_x as f32) / bw).clamp(0.32, 0.68);
    let arm_left_x = (center_x - 0.22).clamp(0.14, 0.42);
    let arm_right_x = (center_x + 0.22).clamp(0.58, 0.86);

    let aspect = bw / bh;
    let archetype = if torso_max >= 0.86 && head_max < 0.58 && aspect >= 1.15 && !has_legs {
        RigArchetype::Winged
    } else if has_legs || (has_arms && has_neck_pinch) {
        RigArchetype::Biped
    } else if aspect >= 1.25 {
        RigArchetype::WideQuadruped
    } else {
        RigArchetype::RoundMascot
    };

    let (confidence, summary) = match archetype {
        RigArchetype::Biped if has_arms && has_legs => (
            "high".into(),
            "Detected head, torso, 2 arms & 2 legs (Biped).".into(),
        ),
        RigArchetype::Biped if has_legs => (
            "medium".into(),
            "Detected head, torso & 2 legs — adjust arm pins if needed.".into(),
        ),
        RigArchetype::Biped => (
            "medium".into(),
            "Detected head, torso & 2 arms (Biped).".into(),
        ),
        RigArchetype::Winged => (
            "high".into(),
            "Detected wide upper span (Winged) — ready to flap & glide.".into(),
        ),
        RigArchetype::WideQuadruped => (
            "medium".into(),
            "Detected wide body silhouette — strut & hop animations ready.".into(),
        ),
        RigArchetype::RoundMascot => (
            "basic".into(),
            "Compact silhouette detected — squash, hop & wiggle animations ready.".into(),
        ),
    };

    Some(RigJoints {
        box_x: (min_x as f32) / (width as f32),
        box_y: (min_y as f32) / (height as f32),
        box_w: bw / (width as f32),
        box_h: bh / (height as f32),
        center_x,
        neck_y,
        shoulder_y,
        hip_y,
        arm_left_x,
        arm_right_x,
        has_arms,
        has_legs,
        bg_keyed: false,
        archetype,
        confidence,
        summary,
    })
}

/// Build an alpha mask from RGBA pixel data. If corners are opaque and uniform,
/// automatically keys out pixels close to that flat background color.
pub fn rgba_to_silhouette_mask(rgba: &[u8], width: usize, height: usize) -> (Vec<bool>, bool) {
    let px_count = width * height;
    if rgba.len() < px_count * 4 || px_count == 0 {
        return (vec![], false);
    }

    // Check if the image already has transparency.
    let mut transparent_count = 0usize;
    for i in 0..px_count {
        if rgba[i * 4 + 3] < 40 {
            transparent_count += 1;
        }
    }
    let has_alpha = transparent_count > px_count / 25;

    if has_alpha {
        let mask = (0..px_count).map(|i| rgba[i * 4 + 3] >= 40).collect();
        return (mask, false);
    }

    // Otherwise sample the 4 corners and check if they share a flat solid background.
    let sample = |x: usize, y: usize| -> [i32; 3] {
        let idx = (y * width + x) * 4;
        [rgba[idx] as i32, rgba[idx + 1] as i32, rgba[idx + 2] as i32]
    };
    let c0 = sample(0, 0);
    let c1 = sample(width.saturating_sub(1), 0);
    let c2 = sample(0, height.saturating_sub(1));
    let c3 = sample(width.saturating_sub(1), height.saturating_sub(1));
    let dist = |a: [i32; 3], b: [i32; 3]| -> i32 {
        (a[0] - b[0]).abs() + (a[1] - b[1]).abs() + (a[2] - b[2]).abs()
    };
    let avg = [
        (c0[0] + c1[0] + c2[0] + c3[0]) / 4,
        (c0[1] + c1[1] + c2[1] + c3[1]) / 4,
        (c0[2] + c1[2] + c2[2] + c3[2]) / 4,
    ];
    let uniform_bg =
        dist(c0, avg) < 42 && dist(c1, avg) < 42 && dist(c2, avg) < 42 && dist(c3, avg) < 42;

    if uniform_bg {
        let mask = (0..px_count)
            .map(|i| {
                let px = [
                    rgba[i * 4] as i32,
                    rgba[i * 4 + 1] as i32,
                    rgba[i * 4 + 2] as i32,
                ];
                dist(px, avg) > 48
            })
            .collect();
        (mask, true)
    } else {
        (vec![true; px_count], false)
    }
}

#[cfg(feature = "hydrate")]
pub fn analyze_image_data_url(data_url: String, on_done: impl Fn(Option<RigJoints>) + 'static) {
    use wasm_bindgen::{closure::Closure, JsCast};

    let Some(win) = web_sys::window() else {
        on_done(None);
        return;
    };
    let Some(doc) = win.document() else {
        on_done(None);
        return;
    };
    let Ok(img) = web_sys::HtmlImageElement::new() else {
        on_done(None);
        return;
    };
    let img_clone = img.clone();
    let doc_clone = doc.clone();
    let onload = Closure::once_into_js(move || {
        let nat_w = img_clone.natural_width().max(1);
        let nat_h = img_clone.natural_height().max(1);
        let max_dim = 128_u32;
        let scale = (max_dim as f32 / nat_w.max(nat_h) as f32).min(1.0);
        let cw = ((nat_w as f32 * scale).round() as u32).max(16);
        let ch = ((nat_h as f32 * scale).round() as u32).max(16);

        let Ok(el) = doc_clone.create_element("canvas") else {
            on_done(None);
            return;
        };
        let Ok(canvas) = el.dyn_into::<web_sys::HtmlCanvasElement>() else {
            on_done(None);
            return;
        };
        canvas.set_width(cw);
        canvas.set_height(ch);
        let Ok(Some(ctx_obj)) = canvas.get_context("2d") else {
            on_done(None);
            return;
        };
        let Ok(ctx) = ctx_obj.dyn_into::<web_sys::CanvasRenderingContext2d>() else {
            on_done(None);
            return;
        };
        let _ = ctx.clear_rect(0.0, 0.0, cw as f64, ch as f64);
        if ctx
            .draw_image_with_html_image_element_and_dw_and_dh(
                &img_clone, 0.0, 0.0, cw as f64, ch as f64,
            )
            .is_err()
        {
            on_done(None);
            return;
        }
        let Ok(image_data) = ctx.get_image_data(0.0, 0.0, cw as f64, ch as f64) else {
            on_done(None);
            return;
        };
        let bytes = image_data.data().0;
        let (mask, bg_keyed) = rgba_to_silhouette_mask(&bytes, cw as usize, ch as usize);
        let result = analyze_silhouette(&mask, cw as usize, ch as usize).map(|mut r| {
            r.bg_keyed = bg_keyed;
            r
        });
        on_done(result);
    });
    img.set_onload(Some(onload.unchecked_ref()));
    img.set_src(&data_url);
}

#[cfg(feature = "hydrate")]
pub fn render_rigged_frame(
    canvas: &web_sys::HtmlCanvasElement,
    img: &web_sys::HtmlImageElement,
    rig: &RigJoints,
    action: RigAction,
    phase: f64,
    show_pins: bool,
) {
    use wasm_bindgen::JsCast;
    let Ok(Some(ctx_obj)) = canvas.get_context("2d") else {
        return;
    };
    let Ok(ctx) = ctx_obj.dyn_into::<web_sys::CanvasRenderingContext2d>() else {
        return;
    };

    let cw = canvas.width() as f64;
    let ch = canvas.height() as f64;
    let _ = ctx.clear_rect(0.0, 0.0, cw, ch);

    let nat_w = img.natural_width().max(1) as f64;
    let nat_h = img.natural_height().max(1) as f64;

    // Crop source to the tight silhouette bounding box.
    let bx = rig.box_x as f64 * nat_w;
    let by = rig.box_y as f64 * nat_h;
    let bw = (rig.box_w as f64 * nat_w).max(1.0);
    let bh = (rig.box_h as f64 * nat_h).max(1.0);

    // Fit nicely inside the canvas with breathing room for arm/leg swings.
    let pad = 0.72;
    let fit = (cw * pad / bw).min(ch * pad / bh);
    let dw = bw * fit;
    let dh = bh * fit;
    let ox = (cw - dw) * 0.5;
    let oy = (ch - dh) * 0.5 + ch * 0.04;

    // Compute motion parameters per action.
    let s = phase.sin();
    let s2 = (phase * 2.0).sin();
    let (body_y, scale_x, scale_y, head_rot, l_arm_rot, r_arm_rot, l_leg_rot, r_leg_rot) =
        match action {
            RigAction::Walk => (
                -(s2.abs()) * dh * 0.05,
                1.0,
                1.0,
                s * 0.06,
                -s * 0.44,
                s * 0.44,
                s * 0.36,
                -s * 0.36,
            ),
            RigAction::Wave => (
                s.abs() * dh * 0.015,
                1.0,
                1.0,
                0.08 + s * 0.05,
                0.08 * s,
                -1.85 + (phase * 2.0).sin() * 0.38,
                0.0,
                0.0,
            ),
            RigAction::Jump => {
                let lift = s.max(0.0);
                let sq = (-s).max(0.0);
                (
                    -lift * dh * 0.22,
                    1.0 + sq * 0.10 - lift * 0.05,
                    1.0 - sq * 0.10 + lift * 0.06,
                    -lift * 0.08,
                    -lift * 0.72,
                    lift * 0.72,
                    lift * 0.28,
                    -lift * 0.28,
                )
            }
            RigAction::Celebrate => (
                -(s2.abs()) * dh * 0.08,
                1.0 + s2 * 0.03,
                1.0 - s2 * 0.03,
                s * 0.09,
                -1.15 - s * 0.35,
                1.15 + s * 0.35,
                s * 0.16,
                -s * 0.16,
            ),
            RigAction::Glide => (
                s * dh * 0.08,
                1.0,
                1.0,
                s * 0.04,
                -0.25 + s2 * 0.45,
                0.25 - s2 * 0.45,
                0.08,
                -0.08,
            ),
            RigAction::Idle => (
                s * dh * 0.015,
                1.0 + s * 0.025,
                1.0 - s * 0.015,
                s * 0.035,
                0.06 * s,
                -0.06 * s,
                0.0,
                0.0,
            ),
        };

    // Normalized slice boundaries.
    let neck_y = rig.neck_y.clamp(0.18, 0.50) as f64;
    let shoulder_y = rig.shoulder_y.clamp(neck_y as f32 + 0.02, 0.65) as f64;
    let hip_y = rig.hip_y.clamp(shoulder_y as f32 + 0.12, 0.86) as f64;
    let arm_lx = rig.arm_left_x.clamp(0.10, 0.44) as f64;
    let arm_rx = rig.arm_right_x.clamp(0.56, 0.90) as f64;
    let cx = rig.center_x.clamp(0.30, 0.70) as f64;

    // Helper: draw a normalized slice rotated around a pivot inside the bbox.
    let draw_part =
        |rx: f64, ry: f64, rw: f64, rh: f64, px: f64, py: f64, rot: f64, sx_f: f64, sy_f: f64| {
            if rw <= 0.005 || rh <= 0.005 {
                return;
            }
            let sx = bx + rx * bw;
            let sy = by + ry * bh;
            let sw = rw * bw;
            let sh = rh * bh;
            let dx = ox + px * dw;
            let dy = oy + py * dh + body_y;
            let _ = ctx.save();
            let _ = ctx.translate(dx, dy);
            let _ = ctx.rotate(rot);
            let _ = ctx.scale(sx_f, sy_f);
            let _ = ctx
                .draw_image_with_html_image_element_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(
                    img,
                    sx,
                    sy,
                    sw,
                    sh,
                    (rx - px) * dw,
                    (ry - py) * dh,
                    rw * dw,
                    rh * dh,
                );
            let _ = ctx.restore();
        };

    // Draw articulated back-to-front: legs -> arms -> torso -> head.
    let leg_overlap = 0.03;
    if rig.has_legs {
        draw_part(
            0.0,
            hip_y - leg_overlap,
            cx,
            1.0 - hip_y + leg_overlap,
            (cx - 0.14).max(0.18),
            hip_y,
            l_leg_rot,
            scale_x,
            scale_y,
        );
        draw_part(
            cx,
            hip_y - leg_overlap,
            1.0 - cx,
            1.0 - hip_y + leg_overlap,
            (cx + 0.14).min(0.82),
            hip_y,
            r_leg_rot,
            scale_x,
            scale_y,
        );
    } else {
        draw_part(
            0.0,
            hip_y - 0.02,
            1.0,
            1.02 - hip_y,
            cx,
            hip_y,
            0.0,
            scale_x,
            scale_y,
        );
    }

    if rig.has_arms {
        let arm_top = (neck_y - 0.02).max(0.0);
        let arm_h = (hip_y - arm_top + 0.04).min(1.0 - arm_top);
        draw_part(
            0.0,
            arm_top,
            arm_lx + 0.05,
            arm_h,
            arm_lx,
            shoulder_y,
            l_arm_rot,
            scale_x,
            scale_y,
        );
        draw_part(
            arm_rx - 0.05,
            arm_top,
            1.0 - (arm_rx - 0.05),
            arm_h,
            arm_rx,
            shoulder_y,
            r_arm_rot,
            scale_x,
            scale_y,
        );
        draw_part(
            arm_lx,
            neck_y - 0.02,
            arm_rx - arm_lx,
            hip_y - neck_y + 0.05,
            cx,
            (neck_y + hip_y) * 0.5,
            0.0,
            scale_x,
            scale_y,
        );
    } else {
        draw_part(
            0.0,
            neck_y - 0.02,
            1.0,
            hip_y - neck_y + 0.05,
            cx,
            (neck_y + hip_y) * 0.5,
            0.0,
            scale_x,
            scale_y,
        );
    }

    // Head on top, pivoting at neck center.
    draw_part(
        0.0,
        0.0,
        1.0,
        neck_y + 0.04,
        cx,
        neck_y,
        head_rot,
        scale_x,
        scale_y,
    );

    // Optional visible skeleton pins so users can tune joints cleanly.
    if show_pins {
        let dot = |px: f64, py: f64, color: &str| {
            let _ = ctx.begin_path();
            let _ = ctx.arc(
                ox + px * dw,
                oy + py * dh + body_y,
                3.8,
                0.0,
                std::f64::consts::TAU,
            );
            ctx.set_fill_style_str(color);
            ctx.fill();
            ctx.set_stroke_style_str("#ffffff");
            ctx.set_line_width(1.2);
            ctx.stroke();
        };
        ctx.set_stroke_style_str("rgba(45,90,67,0.75)");
        ctx.set_line_width(1.5);
        // Spine
        let _ = ctx.begin_path();
        ctx.move_to(ox + cx * dw, oy + neck_y * dh + body_y);
        ctx.line_to(ox + cx * dw, oy + hip_y * dh + body_y);
        ctx.stroke();
        // Shoulders
        if rig.has_arms {
            let _ = ctx.begin_path();
            ctx.move_to(ox + arm_lx * dw, oy + shoulder_y * dh + body_y);
            ctx.line_to(ox + arm_rx * dw, oy + shoulder_y * dh + body_y);
            ctx.stroke();
            dot(arm_lx, shoulder_y, "#2d5a43");
            dot(arm_rx, shoulder_y, "#2d5a43");
        }
        dot(cx, neck_y, "#b4533c");
        if rig.has_legs {
            dot((cx - 0.14).max(0.18), hip_y, "#2f5e7e");
            dot((cx + 0.14).min(0.82), hip_y, "#2f5e7e");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_offsets_restore_only_valid_coordinates() {
        assert_eq!(
            path_points("-74vw,-72vh|-30vw,-64vh"),
            Some([(14, 14), (58, 22)])
        );
        assert_eq!(
            path_points("-6vw,-70vh|4vw,-34vh"),
            Some([(82, 16), (92, 52)])
        );
        for raw in [
            "0vw,0vh",
            "0vw,0vh|1vw,2vh;color:red",
            "2147483647vw,0vh|1vw,2vh",
            "0vw,0vh|1vw,15vh",
        ] {
            assert_eq!(path_points(raw), None);
        }
    }

    fn draw_rect(mask: &mut [bool], w: usize, x0: usize, y0: usize, x1: usize, y1: usize) {
        for y in y0..y1 {
            for x in x0..x1 {
                mask[y * w + x] = true;
            }
        }
    }

    #[test]
    fn detects_biped_head_arms_and_legs() {
        let (w, h) = (64, 64);
        let mut mask = vec![false; w * h];
        // Head
        draw_rect(&mut mask, w, 24, 6, 40, 22);
        // Narrow neck
        draw_rect(&mut mask, w, 29, 22, 35, 25);
        // Torso + outstretched arms
        draw_rect(&mut mask, w, 10, 25, 54, 34);
        draw_rect(&mut mask, w, 22, 34, 42, 42);
        // Split legs
        draw_rect(&mut mask, w, 22, 42, 29, 60);
        draw_rect(&mut mask, w, 35, 42, 42, 60);

        let rig = analyze_silhouette(&mask, w, h).expect("biped detected");
        assert_eq!(rig.archetype, RigArchetype::Biped);
        assert!(rig.has_arms);
        assert!(rig.has_legs);
        assert!(rig.neck_y > 0.25 && rig.neck_y < 0.45);
        assert!(rig.hip_y > 0.58 && rig.hip_y < 0.76);
        let acts = suggested_actions(&rig);
        assert!(acts.iter().any(|(a, _)| *a == RigAction::Walk));
        assert!(acts.iter().any(|(a, _)| *a == RigAction::Wave));
    }

    #[test]
    fn detects_round_mascot_without_legs() {
        let (w, h) = (64, 64);
        let mut mask = vec![false; w * h];
        for y in 16..48 {
            for x in 16..48 {
                let dx = x as i32 - 32;
                let dy = y as i32 - 32;
                if dx * dx + dy * dy <= 15 * 15 {
                    mask[y * w + x] = true;
                }
            }
        }
        let rig = analyze_silhouette(&mask, w, h).expect("mascot detected");
        assert_eq!(rig.archetype, RigArchetype::RoundMascot);
        assert!(!rig.has_legs);
        let acts = suggested_actions(&rig);
        assert!(acts.iter().any(|(a, _)| *a == RigAction::Jump));
    }

    #[test]
    fn detects_empty_mask_as_none() {
        let mask = vec![false; 32 * 32];
        assert!(analyze_silhouette(&mask, 32, 32).is_none());
    }

    #[test]
    fn keys_out_uniform_solid_corner_background() {
        let (w, h) = (10, 10);
        let mut rgba = vec![255u8; w * h * 4]; // Solid white background
        for y in 3..7 {
            for x in 3..7 {
                let i = (y * w + x) * 4;
                rgba[i] = 20;
                rgba[i + 1] = 40;
                rgba[i + 2] = 60;
            }
        }
        let (mask, keyed) = rgba_to_silhouette_mask(&rgba, w, h);
        assert!(keyed);
        assert!(!mask[0]); // corner background removed
        assert!(mask[4 * w + 4]); // subject kept
    }

    #[test]
    fn detects_winged_silhouette_and_suggests_glide() {
        let (w, h) = (80, 64);
        let mut mask = vec![false; w * h];
        // Small head
        draw_rect(&mut mask, w, 34, 8, 46, 20);
        // Wide outstretched wings
        draw_rect(&mut mask, w, 4, 22, 76, 38);
        // Tapered tail (no split legs)
        draw_rect(&mut mask, w, 30, 38, 50, 52);

        let rig = analyze_silhouette(&mask, w, h).expect("winged detected");
        assert_eq!(rig.archetype, RigArchetype::Winged);
        assert!(!rig.has_legs);
        assert!(suggested_actions(&rig)
            .iter()
            .any(|(a, _)| *a == RigAction::Glide));
    }

    #[test]
    fn detects_wide_quadruped_silhouette() {
        let (w, h) = (80, 64);
        let mut mask = vec![false; w * h];
        // Solid wide horizontal body with no neck pinch and no deep center split
        draw_rect(&mut mask, w, 8, 18, 72, 48);

        let rig = analyze_silhouette(&mask, w, h).expect("wide body detected");
        assert_eq!(rig.archetype, RigArchetype::WideQuadruped);
        assert!(suggested_actions(&rig)
            .iter()
            .any(|(a, _)| *a == RigAction::Walk));
    }

    #[test]
    fn falls_back_gracefully_for_overlapping_no_separation_blob() {
        let (w, h) = (64, 64);
        let mut mask = vec![false; w * h];
        // Solid square representing fully overlapping limbs with no clear gaps
        draw_rect(&mut mask, w, 16, 12, 48, 52);

        let rig = analyze_silhouette(&mask, w, h).expect("blob detected");
        assert_eq!(rig.archetype, RigArchetype::RoundMascot);
        assert_eq!(rig.confidence, "basic");
        assert!(!rig.has_arms);
        assert!(!rig.has_legs);
    }
}
