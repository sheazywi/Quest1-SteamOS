//! GPU clock and CPU frequency policy behind the SteamOSManager1 D-Bus properties.
use serde_json::Value;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub const LEVELS: [&str; 4] = ["auto", "low", "high", "manual"];
const GPU: &str = "class/kgsl/kgsl-3d0/devfreq";
/// MHz values used when the kernel does not list available GPU frequencies.
const DEFAULT_FREQS_MHZ: [u32; 7] = [257, 342, 414, 515, 596, 670, 710];
const DEFAULT_GPU_MIN_MHZ: u64 = 257;

#[derive(Clone)]
pub struct Policy {
    root: PathBuf,
    freqs: Vec<u32>,
    profile: Value,
    pub min: u32,
    pub max: u32,
    pub manual: u32,
    pub level: String,
    pub dirty: bool,
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

impl Policy {
    pub fn new(root: PathBuf, config: Value) -> Self {
        let mut freqs: Vec<u32> = read(&root.join(GPU).join("available_frequencies"))
            .split_whitespace()
            .filter_map(|f| f.parse::<u32>().ok())
            .map(|f| f / 1_000_000)
            .filter(|f| *f > 0)
            .collect();
        if freqs.is_empty() {
            freqs = DEFAULT_FREQS_MHZ.to_vec()
        }
        freqs.sort_unstable();
        let max = *freqs.last().unwrap();
        let min = config["gpu_auto_min_mhz"]
            .as_u64()
            .unwrap_or(DEFAULT_GPU_MIN_MHZ)
            .clamp(freqs[0] as u64, max as u64) as u32;
        let name = config["default_profile"].as_str().unwrap_or("Performance");
        let profile = if config["profiles"].is_object() {
            config["profiles"][name].clone()
        } else {
            match name {
                "Balanced" => serde_json::json!({"gpu_max_mhz":596,"cpu4":1958400}),
                "Powersave" => serde_json::json!({"gpu_max_mhz":515,"cpu0":1478400,"cpu4":1574400}),
                _ => Value::Null,
            }
        };
        Self {
            root,
            freqs,
            profile,
            min,
            max,
            manual: max,
            level: "auto".into(),
            dirty: false,
        }
    }
    /// Snaps a requested MHz value to the nearest supported frequency in `[min, max]`.
    pub fn snap(&self, requested: u32) -> u32 {
        let mhz = requested.clamp(self.min, self.max);
        self.freqs
            .iter()
            .copied()
            .filter(|f| *f >= self.min)
            .min_by_key(|f| f.abs_diff(mhz))
            .unwrap_or(self.max)
    }
    /// The (min, max) GPU frequencies in MHz that the current level asks for.
    fn range(&self) -> (u32, u32) {
        let cap = self.profile["gpu_max_mhz"]
            .as_u64()
            .filter(|c| *c > 0)
            .unwrap_or(self.max as u64)
            .clamp(self.min as u64, self.max as u64) as u32;
        match self.level.as_str() {
            "manual" => (self.manual, self.manual),
            "low" => (self.min, self.min),
            "high" => (cap, cap),
            _ => (self.min, self.snap(cap)),
        }
    }
    fn apply(&self) -> io::Result<()> {
        let (lo, hi) = self.range();
        let gpu = self.root.join(GPU);
        let min_path = gpu.join("min_freq");
        let max_path = gpu.join("max_freq");
        let current_min = read(&min_path).trim().parse::<u64>().unwrap_or(0);
        // The kernel rejects a new min above the current max (and vice versa), so write
        // max first, unless the current min is above the new max.
        let mut bounds = [(max_path, hi), (min_path, lo)];
        if current_min > hi as u64 * 1_000_000 {
            bounds.reverse()
        }
        for (file, freq_mhz) in bounds {
            fs::write(file, (freq_mhz as u64 * 1_000_000).to_string())?;
        }
        for cpu in ["cpu0", "cpu4"] {
            let dir = self
                .root
                .join("devices/system/cpu")
                .join(cpu)
                .join("cpufreq");
            if let Some(freq) = self.profile[cpu]
                .as_u64()
                .filter(|v| *v > 0)
                .or_else(|| read(&dir.join("cpuinfo_max_freq")).trim().parse().ok())
            {
                fs::write(dir.join("scaling_max_freq"), freq.to_string())?;
            }
        }
        Ok(())
    }
    /// Applies a change on a copy first; on failure restores the old setting.
    pub fn change(&mut self, update: impl FnOnce(&mut Self)) -> io::Result<()> {
        let mut next = self.clone();
        update(&mut next);
        if let Err(e) = next.apply() {
            if let Err(err) = self.apply() {
                eprintln!("clock recovery failed: {err}");
                self.dirty = true;
            }
            return Err(e);
        }
        next.dirty = true;
        *self = next;
        Ok(())
    }
    pub fn reset(&mut self) -> io::Result<()> {
        if self.dirty {
            self.level = "auto".into();
            self.apply()?;
            self.dirty = false
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transitions() {
        let root = std::env::temp_dir().join(format!("manager-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let gpu = root.join(GPU);
        fs::create_dir_all(&gpu).unwrap();
        let big = root.join("devices/system/cpu/cpu4/cpufreq");
        fs::create_dir_all(&big).unwrap();
        fs::write(
            gpu.join("available_frequencies"),
            "710000000 596000000 414000000 342000000 257000000",
        )
        .unwrap();
        let mut p = Policy::new(
            root.clone(),
            serde_json::json!({"default_profile":"Balanced"}),
        );
        p.reset().unwrap();
        assert!(!gpu.join("min_freq").exists());
        assert_eq!(p.snap(378), 342);
        assert_eq!(p.snap(0), 257);
        assert_eq!(p.snap(u32::MAX), 710);
        for (mode, want) in [
            ("high", (596, 596)),
            ("manual", (710, 710)),
            ("low", (257, 257)),
            ("auto", (257, 596)),
        ] {
            p.change(|p| p.level = mode.into()).unwrap();
            assert_eq!(p.range(), want);
        }
        p.change(|p| p.level = "manual".into()).unwrap();
        p.reset().unwrap();
        assert_eq!(read(&gpu.join("min_freq")), "257000000");
        assert_eq!(read(&gpu.join("max_freq")), "596000000");
        assert_eq!(read(&big.join("scaling_max_freq")), "1958400");
        fs::remove_dir_all(root).unwrap();
    }
}
