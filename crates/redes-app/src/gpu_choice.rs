//! Which view draws and on which adapter (F21-11): the GPU view by default, the CPU painter when
//! asked (`--cpu`, `REDES_GPU3D=0`) or when no adapter appears, and the warning for a machine
//! without a graphics card.
//!
//! Rune makes the device: on Windows it opens a DX12 instance alone (WARP, D3D12's software
//! adapter, comes with it) and picks the adapter by `WGPU_ADAPTER_NAME`, `WGPU_POWER_PREF` or the
//! display's GPU. The app only steers that pick through those variables; the backend is Rune's.

use crate::detail::DeviceClass;

pub const NO_GPU_WARNING: &str =
    "Este equipo no tiene tarjeta gráfica: los terrenos y redes grandes irán lentos.";

/// Seconds the window waits for Rune's GPU before it draws with the painter. Rune makes the device
/// after the first frame, on a thread; past this, it could not make one.
pub const NO_ADAPTER_AFTER_S: f64 = 20.0;

/// Whether the GPU view is wanted: always, unless `--cpu` or `REDES_GPU3D=0` ask for the painter.
/// `--gpu3d` and `REDES_GPU3D=1` are still accepted and change nothing.
pub fn gpu_view_wanted(args: &[String], gpu3d_env: Option<&str>) -> bool {
    if args.iter().any(|a| a == "--cpu") {
        return false;
    }
    if args.iter().any(|a| a == "--gpu3d") {
        return true;
    }
    gpu3d_env.is_none_or(|v| v.trim() != "0")
}

/// Rune takes the lowest-power adapter, or the one driving the display; a 3D viewer wants the
/// strongest one (discrete, then integrated), so the app asks for high performance unless the user
/// chose with Rune's own variables. Call before any thread starts.
pub fn prefer_strongest_adapter() {
    let chosen = |name| std::env::var_os(name).is_some_and(|v| !v.is_empty());
    if chosen("WGPU_POWER_PREF") || chosen("WGPU_ADAPTER_NAME") {
        return;
    }
    // SAFETY: called first thing in `main`, before Rune or the app start any thread.
    unsafe { std::env::set_var("WGPU_POWER_PREF", "high") };
}

/// The adapter that draws, as the «Rendimiento» line and the bench show it.
#[derive(Clone, Debug, PartialEq)]
pub struct AdapterSummary {
    pub name: String,
    pub class: DeviceClass,
    pub backend: String,
    pub max_buffer_size: u64,
    pub max_texture_2d: u32,
}

impl AdapterSummary {
    pub fn of(device: &wgpu::Device) -> AdapterSummary {
        AdapterSummary::from_info(&device.adapter_info(), &device.limits())
    }

    pub fn from_info(info: &wgpu::AdapterInfo, limits: &wgpu::Limits) -> AdapterSummary {
        AdapterSummary {
            name: info.name.clone(),
            class: DeviceClass::of(info.device_type),
            backend: backend_label(info.backend),
            max_buffer_size: limits.max_buffer_size,
            max_texture_2d: limits.max_texture_dimension_2d,
        }
    }

    /// «AMD Radeon(TM) Graphics · integrada · DX12 · búfer 256 MB · textura 16384 px»
    pub fn line(&self) -> String {
        format!(
            "{} · {} · {} · búfer {} MB · textura {} px",
            self.name,
            self.class.label(),
            self.backend,
            self.max_buffer_size / (1024 * 1024),
            self.max_texture_2d
        )
    }
}

fn backend_label(backend: wgpu::Backend) -> String {
    match backend {
        wgpu::Backend::Dx12 => "DX12".into(),
        wgpu::Backend::Vulkan => "Vulkan".into(),
        wgpu::Backend::Gl => "OpenGL".into(),
        wgpu::Backend::Metal => "Metal".into(),
        other => format!("{other:?}"),
    }
}

/// Where the GPU view stands.
#[derive(Clone, Debug, PartialEq)]
pub enum AdapterStatus {
    /// The painter was asked for: no adapter is looked for.
    NotWanted,
    /// The GPU view is wanted and Rune has not handed a device yet.
    Waiting,
    Found(AdapterSummary),
    /// No device came: the painter draws.
    Missing,
}

impl AdapterStatus {
    /// `Waiting` turns `Missing` once the window has waited [`NO_ADAPTER_AFTER_S`].
    pub fn after(self, seconds: f64) -> AdapterStatus {
        match self {
            AdapterStatus::Waiting if seconds >= NO_ADAPTER_AFTER_S => AdapterStatus::Missing,
            other => other,
        }
    }

    /// The warning a project opens with on a machine without a graphics card: a software adapter,
    /// or none at all.
    pub fn no_gpu_warning(&self) -> Option<&'static str> {
        match self {
            AdapterStatus::Found(a) if a.class == DeviceClass::Software => Some(NO_GPU_WARNING),
            AdapterStatus::Missing => Some(NO_GPU_WARNING),
            _ => None,
        }
    }

    /// The «Rendimiento» line: which adapter draws, or why the painter does.
    pub fn line(&self) -> String {
        match self {
            AdapterStatus::NotWanted => "Vista: pintor por CPU (pedida con --cpu)".into(),
            AdapterStatus::Waiting => "GPU: buscando adaptador…".into(),
            AdapterStatus::Found(a) => format!("GPU: {}", a.line()),
            AdapterStatus::Missing => "Vista: pintor por CPU (no hay adaptador gráfico)".into(),
        }
    }
}

/// An adapter as Rune hands it (wgpu's default limits), of the given type, for tests that need
/// one without a GPU.
#[cfg(test)]
pub(crate) fn fake_adapter(device_type: wgpu::DeviceType) -> AdapterSummary {
    let limits = wgpu::Limits::default();
    AdapterSummary {
        name: "Microsoft Basic Render Driver".into(),
        class: DeviceClass::of(device_type),
        backend: backend_label(wgpu::Backend::Dx12),
        max_buffer_size: limits.max_buffer_size,
        max_texture_2d: limits.max_texture_dimension_2d,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn adapter(device_type: wgpu::DeviceType) -> AdapterSummary {
        fake_adapter(device_type)
    }

    #[test]
    fn the_gpu_view_is_the_default() {
        assert!(gpu_view_wanted(&[], None));
        assert!(gpu_view_wanted(&args(&["--snap", "x.png"]), None));
        assert!(gpu_view_wanted(&[], Some("1")));
        assert!(gpu_view_wanted(&args(&["--gpu3d"]), Some("0")));
    }

    #[test]
    fn the_painter_is_asked_for_with_cpu_or_gpu3d_0() {
        assert!(!gpu_view_wanted(&args(&["--cpu"]), None));
        assert!(!gpu_view_wanted(&args(&["--cpu", "--gpu3d"]), None));
        assert!(!gpu_view_wanted(&[], Some("0")));
        assert!(!gpu_view_wanted(&[], Some(" 0 ")));
    }

    #[test]
    fn a_software_adapter_or_none_warns() {
        let warp = AdapterStatus::Found(adapter(wgpu::DeviceType::Cpu));
        assert_eq!(warp.no_gpu_warning(), Some(NO_GPU_WARNING));
        assert_eq!(
            AdapterStatus::Missing.no_gpu_warning(),
            Some(NO_GPU_WARNING)
        );
        for quiet in [
            AdapterStatus::Found(adapter(wgpu::DeviceType::IntegratedGpu)),
            AdapterStatus::Found(adapter(wgpu::DeviceType::DiscreteGpu)),
            AdapterStatus::Waiting,
            AdapterStatus::NotWanted,
        ] {
            assert_eq!(quiet.no_gpu_warning(), None, "{quiet:?}");
        }
    }

    #[test]
    fn waiting_too_long_means_no_adapter() {
        assert_eq!(AdapterStatus::Waiting.after(1.0), AdapterStatus::Waiting);
        assert_eq!(
            AdapterStatus::Waiting.after(NO_ADAPTER_AFTER_S),
            AdapterStatus::Missing
        );
        let found = AdapterStatus::Found(adapter(wgpu::DeviceType::IntegratedGpu));
        assert_eq!(found.clone().after(1e6), found);
        assert_eq!(
            AdapterStatus::NotWanted.after(1e6),
            AdapterStatus::NotWanted
        );
    }

    #[test]
    fn the_line_names_the_adapter_its_class_backend_and_limits() {
        let line = AdapterStatus::Found(adapter(wgpu::DeviceType::Cpu)).line();
        assert!(line.contains("Microsoft Basic Render Driver"), "{line}");
        assert!(line.contains("sin tarjeta gráfica"), "{line}");
        assert!(line.contains("DX12"), "{line}");
        assert!(line.contains("búfer 256 MB"), "{line}");
    }
}
