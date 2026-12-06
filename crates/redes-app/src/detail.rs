//! Detail for the GPU the user has (F21-11): the starting level from the device class and its
//! limits, the manual override, and the controller that follows the measured frame time. Each
//! level's triangle budget and tolerance drive the terrain tiles and, since F21-12, the levels of
//! the network and the pieces too (`redes_core::scene_lod`).
//!
//! Only what is drawn changes: `z_at`, the profile, `validar`, quantities and exports keep reading
//! the full data (D21).

use redes_core::api;

/// How much of the terrain pyramid the GPU pass draws.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TerrainDetail {
    pub triangle_budget: usize,
    /// Largest screen error, in pixels, accepted before a tile is refined.
    pub tolerance_px: f64,
}

const fn detail(triangle_budget: usize, tolerance_px: f64) -> TerrainDetail {
    TerrainDetail {
        triangle_budget,
        tolerance_px,
    }
}

/// The levels the controller moves along, coarse to fine. `LEVELS[F21_06_LEVEL]` is the fixed cut
/// F21-06 drew on every device.
pub const LEVELS: [TerrainDetail; 7] = [
    detail(100_000, 4.0),
    detail(200_000, 3.0),
    detail(400_000, 2.5),
    detail(600_000, 2.0),
    detail(1_000_000, 1.5),
    detail(1_500_000, 1.25),
    detail(2_000_000, 1.0),
];
pub const F21_06_LEVEL: usize = 4;
const SOFTWARE_LEVEL: usize = 1;
const DISCRETE_LEVEL: usize = 6;

/// GPU bytes a selected terrain triangle takes in its tile buffers (13.5 MB for 1.03 M triangles
/// in docs/21 §4.16, rounded up).
const BYTES_PER_TRIANGLE: u64 = 16;

/// What kind of adapter draws: it sets where the detail starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceClass {
    /// No graphics card: WARP, llvmpipe and other adapters that run on the CPU.
    Software,
    Integrated,
    Discrete,
}

impl DeviceClass {
    pub fn of(device_type: wgpu::DeviceType) -> DeviceClass {
        match device_type {
            wgpu::DeviceType::Cpu => DeviceClass::Software,
            wgpu::DeviceType::DiscreteGpu => DeviceClass::Discrete,
            // A virtual or unknown adapter is taken for the modest kind.
            wgpu::DeviceType::IntegratedGpu
            | wgpu::DeviceType::VirtualGpu
            | wgpu::DeviceType::Other => DeviceClass::Integrated,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            DeviceClass::Software => "sin tarjeta gráfica (por software)",
            DeviceClass::Integrated => "integrada",
            DeviceClass::Discrete => "dedicada",
        }
    }

    fn class_level(self) -> usize {
        match self {
            DeviceClass::Software => SOFTWARE_LEVEL,
            DeviceClass::Integrated => F21_06_LEVEL,
            DeviceClass::Discrete => DISCRETE_LEVEL,
        }
    }
}

/// The level a device of `class` whose largest buffer is `max_buffer_size` starts at: its class's,
/// lowered until one selection takes at most a quarter of the tile cache that device gets.
pub fn starting_level(class: DeviceClass, max_buffer_size: u64) -> usize {
    let room = api::terreno::teselas::tile_cache_budget(max_buffer_size) / 4;
    let fits = LEVELS
        .iter()
        .rposition(|l| l.triangle_budget as u64 * BYTES_PER_TRIANGLE <= room)
        .unwrap_or(0);
    class.class_level().min(fits)
}

/// «Detalle: automático / bajo / medio / alto» (the UI chips and `REDES_DETALLE`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetailSetting {
    Auto,
    Low,
    Medium,
    High,
}

impl DetailSetting {
    pub const ALL: [DetailSetting; 4] = [
        DetailSetting::Auto,
        DetailSetting::Low,
        DetailSetting::Medium,
        DetailSetting::High,
    ];

    pub fn parse(text: &str) -> Option<DetailSetting> {
        match text.trim().to_lowercase().as_str() {
            "automatico" | "automático" | "auto" => Some(DetailSetting::Auto),
            "bajo" => Some(DetailSetting::Low),
            "medio" => Some(DetailSetting::Medium),
            "alto" => Some(DetailSetting::High),
            _ => None,
        }
    }

    /// The setting `REDES_DETALLE` asks for; automatic without it (or with a word it does not know).
    pub fn from_env() -> DetailSetting {
        std::env::var("REDES_DETALLE")
            .ok()
            .and_then(|v| DetailSetting::parse(&v))
            .unwrap_or(DetailSetting::Auto)
    }

    pub fn label(self) -> &'static str {
        match self {
            DetailSetting::Auto => "automático",
            DetailSetting::Low => "bajo",
            DetailSetting::Medium => "medio",
            DetailSetting::High => "alto",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            DetailSetting::Auto => "btn-detalle-auto",
            DetailSetting::Low => "btn-detalle-bajo",
            DetailSetting::Medium => "btn-detalle-medio",
            DetailSetting::High => "btn-detalle-alto",
        }
    }

    fn fixed_level(self) -> Option<usize> {
        match self {
            DetailSetting::Auto => None,
            DetailSetting::Low => Some(SOFTWARE_LEVEL),
            DetailSetting::Medium => Some(F21_06_LEVEL),
            DetailSetting::High => Some(DISCRETE_LEVEL),
        }
    }
}

/// Frames slower than this (under ~45 fps) count towards lowering the detail.
const SLOW_FRAME_MS: f64 = 22.0;
/// Frames at or under this hold 60 fps (a vsync'd window never goes much below 16.7 ms) and count
/// towards raising it. Between the two thresholds nothing is counted: that band is the hysteresis.
const STEADY_FRAME_MS: f64 = 17.5;
/// A gap this long is the window coming back from idle, not a frame.
const IDLE_GAP_MS: f64 = 1000.0;
const SLOW_STREAK: u32 = 8;
/// Raising waits much longer than lowering: a slow frame is felt, extra detail barely.
const STEADY_STREAK: u32 = 90;
/// Frames after a change that are not counted: the new tiles are still streaming in.
const SETTLE_FRAMES: u32 = 30;
/// How long a level that was too slow stays out of reach (~30 s at 60 fps).
const CEILING_FRAMES: u32 = 1800;

/// Follows the frame time and moves along [`LEVELS`] to hold about 60 fps.
#[derive(Clone, Debug, PartialEq)]
pub struct DetailController {
    level: usize,
    slow: u32,
    steady: u32,
    settle: u32,
    /// The level that was too slow, and for how many more frames it stays out of reach.
    ceiling: Option<(usize, u32)>,
}

impl DetailController {
    pub fn starting_at(level: usize) -> DetailController {
        DetailController {
            level: level.min(LEVELS.len() - 1),
            slow: 0,
            steady: 0,
            settle: 0,
            ceiling: None,
        }
    }

    pub fn level(&self) -> usize {
        self.level
    }

    /// Takes one frame's time; true when the level changed.
    pub fn observe(&mut self, frame_ms: f64) -> bool {
        if !(frame_ms > 0.0 && frame_ms < IDLE_GAP_MS) {
            return false;
        }
        self.age_ceiling();
        if self.settle > 0 {
            self.settle -= 1;
            return false;
        }
        if frame_ms > SLOW_FRAME_MS {
            self.slow += 1;
            self.steady = 0;
        } else if frame_ms <= STEADY_FRAME_MS {
            self.steady += 1;
            self.slow = 0;
        } else {
            self.slow = 0;
            self.steady = 0;
        }
        if self.slow >= SLOW_STREAK && self.level > 0 {
            self.ceiling = Some((self.level, CEILING_FRAMES));
            self.move_to(self.level - 1);
            return true;
        }
        if self.steady >= STEADY_STREAK && self.can_rise() {
            self.move_to(self.level + 1);
            return true;
        }
        false
    }

    fn can_rise(&self) -> bool {
        let next = self.level + 1;
        next < LEVELS.len() && self.ceiling.is_none_or(|(too_slow, _)| next < too_slow)
    }

    fn age_ceiling(&mut self) {
        if let Some((level, frames)) = self.ceiling {
            self.ceiling = (frames > 1).then_some((level, frames - 1));
        }
    }

    fn move_to(&mut self, level: usize) {
        self.level = level;
        self.slow = 0;
        self.steady = 0;
        self.settle = SETTLE_FRAMES;
    }
}

/// The detail of the app: the user's setting, and the controller for the automatic one.
#[derive(Clone, Debug, PartialEq)]
pub struct Detail {
    setting: DetailSetting,
    controller: DetailController,
}

impl Default for Detail {
    fn default() -> Self {
        Detail {
            setting: DetailSetting::Auto,
            controller: DetailController::starting_at(F21_06_LEVEL),
        }
    }
}

impl Detail {
    pub fn with_setting(setting: DetailSetting) -> Detail {
        Detail {
            setting,
            ..Detail::default()
        }
    }

    pub fn setting(&self) -> DetailSetting {
        self.setting
    }

    /// The level drawn now.
    pub fn level(&self) -> usize {
        self.setting
            .fixed_level()
            .unwrap_or(self.controller.level())
    }

    pub fn current(&self) -> TerrainDetail {
        LEVELS[self.level()]
    }

    /// The adapter is known: the automatic detail starts where its class and limits say.
    pub fn start_for(&mut self, class: DeviceClass, max_buffer_size: u64) {
        self.controller = DetailController::starting_at(starting_level(class, max_buffer_size));
    }

    pub fn choose(&mut self, setting: DetailSetting) {
        self.setting = setting;
    }

    /// One frame's time; the new detail when the automatic setting moved.
    pub fn observe(&mut self, frame_ms: f64) -> Option<TerrainDetail> {
        (self.setting == DetailSetting::Auto && self.controller.observe(frame_ms))
            .then(|| self.current())
    }

    /// «automático: medio (600 k triángulos, 2 px)» for the «Rendimiento» line.
    pub fn describe(&self) -> String {
        let d = self.current();
        let triangles = if d.triangle_budget >= 1_000_000 {
            format!("{} M", d.triangle_budget as f64 / 1e6)
        } else {
            format!("{} k", d.triangle_budget / 1000)
        };
        format!(
            "{}: {triangles} triángulos, {} px",
            self.setting.label(),
            d.tolerance_px
        )
        .replace('.', ",")
    }
}

/// «Piezas: 3 completas, 40 simplificadas, 19 800 en caja · tubos simplificados en 120 celdas»
/// for the «Rendimiento» line: what the network's levels are with this camera (F21-12).
pub fn describe_levels(plan: &redes_core::api::escena::pase3d::DrawPlan) -> String {
    use redes_core::api::escena::pase3d::{LOD_BOX, LOD_FULL, LOD_SIMPLE};
    let n = &plan.objects_per_lod;
    let mut line = format!(
        "Piezas: {} completas, {} simplificadas, {} en caja",
        thousands(n[LOD_FULL]),
        thousands(n[LOD_SIMPLE]),
        thousands(n[LOD_BOX])
    );
    if plan.coarse_batches > 0 {
        line += &format!(
            " · tubos simplificados en {} celdas",
            thousands(plan.coarse_batches)
        );
    }
    if plan.lowered_by_budget > 0 {
        line += &format!(
            " · {} esperan detalle (presupuesto)",
            thousands(plan.lowered_by_budget)
        );
    }
    line
}

/// 19800 → «19 800» (thin space between thousands, as the rest of the panel).
fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('\u{202f}');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const MB: u64 = 1024 * 1024;

    #[test]
    fn the_levels_are_described_in_spanish() {
        let plan = redes_core::api::escena::pase3d::DrawPlan {
            objects_per_lod: [19_800, 40, 3],
            coarse_batches: 120,
            lowered_by_budget: 2,
            ..Default::default()
        };
        assert_eq!(
            describe_levels(&plan),
            "Piezas: 3 completas, 40 simplificadas, 19\u{202f}800 en caja · tubos simplificados \
             en 120 celdas · 2 esperan detalle (presupuesto)"
        );
        let plain = redes_core::api::escena::pase3d::DrawPlan {
            objects_per_lod: [0, 0, 5],
            ..Default::default()
        };
        assert_eq!(
            describe_levels(&plain),
            "Piezas: 5 completas, 0 simplificadas, 0 en caja"
        );
    }

    #[test]
    fn the_device_type_gives_the_class() {
        assert_eq!(
            DeviceClass::of(wgpu::DeviceType::Cpu),
            DeviceClass::Software
        );
        assert_eq!(
            DeviceClass::of(wgpu::DeviceType::IntegratedGpu),
            DeviceClass::Integrated
        );
        assert_eq!(
            DeviceClass::of(wgpu::DeviceType::DiscreteGpu),
            DeviceClass::Discrete
        );
        assert_eq!(
            DeviceClass::of(wgpu::DeviceType::VirtualGpu),
            DeviceClass::Integrated
        );
        assert_eq!(
            DeviceClass::of(wgpu::DeviceType::Other),
            DeviceClass::Integrated
        );
    }

    /// With Rune's 256 MB buffers: no graphics card starts near 200 k triangles, the integrated
    /// GPU at F21-06's cut and the discrete one finer.
    #[test]
    fn each_class_starts_at_its_budget() {
        let rune = 256 * MB;
        let start = |c| LEVELS[starting_level(c, rune)];
        assert_eq!(start(DeviceClass::Software).triangle_budget, 200_000);
        assert_eq!(start(DeviceClass::Integrated), LEVELS[F21_06_LEVEL]);
        assert_eq!(start(DeviceClass::Integrated).triangle_budget, 1_000_000);
        assert_eq!(start(DeviceClass::Discrete).triangle_budget, 2_000_000);
        assert!(
            start(DeviceClass::Discrete).tolerance_px < start(DeviceClass::Software).tolerance_px
        );
    }

    /// A device with smaller buffers gets a smaller tile cache: the start drops so that one
    /// selection fits a quarter of it.
    #[test]
    fn reduced_limits_lower_the_start() {
        let small = 128 * MB;
        let level = starting_level(DeviceClass::Discrete, small);
        assert!(level < DISCRETE_LEVEL, "level {level}");
        let room = api::terreno::teselas::tile_cache_budget(small) / 4;
        assert!(LEVELS[level].triangle_budget as u64 * BYTES_PER_TRIANGLE <= room);
        assert_eq!(starting_level(DeviceClass::Software, small), SOFTWARE_LEVEL);
    }

    #[test]
    fn the_levels_go_from_coarse_to_fine() {
        for pair in LEVELS.windows(2) {
            assert!(pair[0].triangle_budget < pair[1].triangle_budget);
            assert!(pair[0].tolerance_px > pair[1].tolerance_px);
        }
        assert_eq!(
            LEVELS[F21_06_LEVEL],
            detail(
                api::terreno::teselas::TERRAIN_TRIANGLE_BUDGET,
                api::terreno::teselas::TERRAIN_TOLERANCE_PX
            )
        );
    }

    /// A machine where each level costs 5 ms more: from the finest level the controller comes
    /// down to the one that holds 60 fps and stays there.
    #[test]
    fn the_controller_converges_to_what_the_machine_holds() {
        let frame_ms = |level: usize| 4.0 + 5.0 * level as f64;
        let mut c = DetailController::starting_at(LEVELS.len() - 1);
        let mut changes = Vec::new();
        for frame in 0..6000 {
            if c.observe(frame_ms(c.level())) {
                changes.push((frame, c.level()));
            }
        }
        assert!(frame_ms(c.level()) <= SLOW_FRAME_MS, "level {}", c.level());
        assert!(c.level() >= 2, "not lower than needed: {}", c.level());
        let last = changes.last().map_or(0, |(f, _)| *f);
        let late = changes.iter().filter(|(f, _)| *f > 3000).count();
        assert!(late <= 2, "settled: {changes:?} (last change at {last})");
    }

    /// A fast machine climbs to the finest level.
    #[test]
    fn a_fast_machine_climbs_to_the_finest_level() {
        let mut c = DetailController::starting_at(SOFTWARE_LEVEL);
        for _ in 0..2000 {
            c.observe(16.6);
        }
        assert_eq!(c.level(), LEVELS.len() - 1);
    }

    /// Frames around the thresholds never move it: one slow frame among steady ones, or times
    /// inside the band between the thresholds.
    #[test]
    fn the_detail_does_not_flicker() {
        let mut c = DetailController::starting_at(F21_06_LEVEL);
        for i in 0..5000 {
            let ms = if i % 4 == 0 { 30.0 } else { 19.0 };
            assert!(!c.observe(ms), "frame {i}");
        }
        assert_eq!(c.level(), F21_06_LEVEL);
    }

    /// Hysteresis: a level that was too slow is not tried again right away, though the level
    /// below holds 60 fps; only after its ceiling expires.
    #[test]
    fn a_level_too_slow_is_not_retried_at_once() {
        let frame_ms = |level: usize| if level >= 4 { 25.0 } else { 16.0 };
        let mut c = DetailController::starting_at(4);
        let mut changes = 0;
        for _ in 0..(CEILING_FRAMES as usize - 100) {
            changes += usize::from(c.observe(frame_ms(c.level())));
        }
        assert_eq!(c.level(), 3);
        assert_eq!(changes, 1, "one drop, no retry");
        for _ in 0..400 {
            changes += usize::from(c.observe(frame_ms(c.level())));
        }
        assert_eq!(changes, 3, "after the ceiling: one retry and back down");
    }

    #[test]
    fn idle_gaps_are_not_frames() {
        let mut c = DetailController::starting_at(F21_06_LEVEL);
        for _ in 0..100 {
            assert!(!c.observe(5000.0));
            assert!(!c.observe(0.0));
        }
        assert_eq!(c.level(), F21_06_LEVEL);
    }

    #[test]
    fn a_manual_setting_fixes_the_level() {
        let mut d = Detail::with_setting(DetailSetting::Low);
        d.start_for(DeviceClass::Discrete, 256 * MB);
        assert_eq!(d.current().triangle_budget, 200_000);
        for _ in 0..500 {
            assert_eq!(d.observe(50.0), None);
        }
        d.choose(DetailSetting::High);
        assert_eq!(d.current(), LEVELS[DISCRETE_LEVEL]);
        d.choose(DetailSetting::Auto);
        assert_eq!(d.current(), LEVELS[DISCRETE_LEVEL]);
        let lowered = (0..100).find_map(|_| d.observe(50.0));
        assert_eq!(lowered, Some(LEVELS[DISCRETE_LEVEL - 1]));
    }

    #[test]
    fn the_detail_is_described_in_spanish() {
        let mut d = Detail::with_setting(DetailSetting::Low);
        assert_eq!(d.describe(), "bajo: 200 k triángulos, 3 px");
        d.start_for(DeviceClass::Discrete, 128 * MB);
        d.choose(DetailSetting::Auto);
        assert_eq!(d.describe(), "automático: 1 M triángulos, 1,5 px");
    }

    #[test]
    fn the_setting_is_read_in_spanish() {
        assert_eq!(
            DetailSetting::parse("Automático"),
            Some(DetailSetting::Auto)
        );
        assert_eq!(DetailSetting::parse("bajo"), Some(DetailSetting::Low));
        assert_eq!(DetailSetting::parse(" medio "), Some(DetailSetting::Medium));
        assert_eq!(DetailSetting::parse("ALTO"), Some(DetailSetting::High));
        assert_eq!(DetailSetting::parse("ultra"), None);
    }
}
