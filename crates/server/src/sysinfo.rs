//! What the server runs on (PRD 6.1 P2/P4): CPU quota from cgroups, CPU
//! model and SIMD flags, architecture, build mode. Used to pick the thread
//! count and to explain a slow server.

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct SysInfo {
    pub arch: &'static str,
    pub release_build: bool,
    pub cpus: usize,
    /// CPU quota in cores from cgroup cpu.max / cfs_quota (None: unlimited).
    pub cpu_quota: Option<f32>,
    pub cpu_model: String,
    /// SIMD features the speech models use: avx2, fma, avx512f / asimd.
    pub simd: Vec<String>,
    pub warnings: Vec<String>,
}

/// Cores allowed by the cgroup CPU quota, if one is set.
pub fn cpu_quota() -> Option<f32> {
    let read = |p: &str| std::fs::read_to_string(p).ok();
    // cgroup v2: our own cgroup's cpu.max ("max 100000" or "200000 100000").
    if let Some(cg) = read("/proc/self/cgroup") {
        for line in cg.lines() {
            if let Some(path) = line.strip_prefix("0::") {
                for dir in [format!("/sys/fs/cgroup{path}"), "/sys/fs/cgroup".to_string()] {
                    if let Some(v) = read(&format!("{dir}/cpu.max")) {
                        let mut it = v.split_whitespace();
                        return match (it.next(), it.next().and_then(|p| p.parse::<f32>().ok())) {
                            (Some("max"), _) | (None, _) => None,
                            (Some(q), Some(p)) => q.parse::<f32>().ok().map(|q| q / p),
                            _ => None,
                        };
                    }
                }
            }
        }
    }
    // cgroup v1.
    let q = read("/sys/fs/cgroup/cpu/cpu.cfs_quota_us")?.trim().parse::<f32>().ok()?;
    let p = read("/sys/fs/cgroup/cpu/cpu.cfs_period_us")?.trim().parse::<f32>().ok()?;
    (q > 0.0 && p > 0.0).then_some(q / p)
}

/// Whole cores the process may use: the smaller of CPUs and the quota.
pub fn usable_cores() -> usize {
    let cpus = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    match cpu_quota() {
        Some(q) => (q.floor() as usize).clamp(1, cpus),
        None => cpus,
    }
}

pub fn info() -> SysInfo {
    let cpuinfo = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    let field = |k: &str| {
        cpuinfo
            .lines()
            .find(|l| l.starts_with(k))
            .and_then(|l| l.split_once(':'))
            .map(|x| x.1.trim().to_string())
            .unwrap_or_default()
    };
    let mut cpu_model = field("model name");
    if cpu_model.is_empty() {
        cpu_model = field("CPU part");
    }
    let flags = format!("{} {}", field("flags"), field("Features"));
    let flags: Vec<&str> = flags.split_whitespace().collect();
    let simd: Vec<String> =
        ["avx2", "fma", "avx512f", "avx512_vnni", "asimd", "asimddp"].iter().filter(|f| flags.contains(f)).map(|f| f.to_string()).collect();
    let arch = std::env::consts::ARCH;
    let release_build = !cfg!(debug_assertions);
    let mut warnings = Vec::new();
    if !release_build {
        warnings.push("debug build: build with `cargo build --release` (much faster)".to_string());
    }
    if arch == "x86_64" && !cpuinfo.is_empty() && !simd.iter().any(|f| f == "avx2") {
        warnings.push("CPU reports no AVX2: the speech models run several times slower; choose a VPS plan with a newer CPU or use MRA_ASR=cloud".to_string());
    }
    if cpu_model.to_lowercase().contains("qemu") || cpu_model.to_lowercase().contains("virtual cpu") {
        warnings.push(format!("generic virtual CPU \"{cpu_model}\": the host may hide SIMD features (ask the provider for host CPU passthrough)"));
    }
    SysInfo {
        arch,
        release_build,
        cpus: std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1),
        cpu_quota: cpu_quota(),
        cpu_model,
        simd,
        warnings,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn info_runs() {
        let i = super::info();
        assert!(i.cpus >= 1);
        assert!(super::usable_cores() >= 1);
    }
}
