//! q1-manager: desktop-bus service `com.steampowered.SteamOSManager1` (GPU performance level and
//! manual GPU clock), the property Steam's "SteamOS Manager" seam reads and writes. Policy lives in
//! `policy.rs`.
mod policy;
use policy::{Policy, LEVELS};
use std::{
    collections::HashMap,
    env, fs,
    os::linux::net::SocketAddrExt,
    os::unix::net::{SocketAddr, UnixDatagram},
    sync::{Arc, Mutex},
};
use zbus::{
    blocking::{connection::Builder, MessageIterator},
    fdo, interface,
    zvariant::{ObjectPath, Value},
};

const NAME: &str = "com.steampowered.SteamOSManager1";
const PATH: &str = "/com/steampowered/SteamOSManager1";
const GPU: &str = "com.steampowered.SteamOSManager1.GpuPerformanceLevel1";
const CONFIG: &str = "/etc/quest1/steamos-manager.json";

#[derive(Clone)]
struct Manager(Arc<Mutex<Policy>>);

#[interface(name = "com.steampowered.SteamOSManager1.GpuPerformanceLevel1")]
impl Manager {
    #[zbus(property)]
    fn available_gpu_performance_levels(&self) -> Vec<&str> {
        LEVELS.to_vec()
    }
    #[zbus(property)]
    fn gpu_performance_level(&self) -> String {
        self.0.lock().unwrap().level.clone()
    }
    #[zbus(property)]
    fn set_gpu_performance_level(&mut self, value: String) -> fdo::Result<()> {
        if !LEVELS.contains(&value.as_str()) {
            return Err(fdo::Error::InvalidArgs("unknown GPU level".into()));
        }
        self.0
            .lock()
            .unwrap()
            .change(|p| p.level = value)
            .map_err(|e| fdo::Error::Failed(e.to_string()))
    }
    #[zbus(property)]
    fn manual_gpu_clock(&self) -> u32 {
        self.0.lock().unwrap().manual
    }
    #[zbus(property)]
    fn set_manual_gpu_clock(&mut self, value: u32) -> fdo::Result<()> {
        self.0
            .lock()
            .unwrap()
            .change(|p| p.manual = p.snap(value))
            .map_err(|e| fdo::Error::Failed(e.to_string()))
    }
    #[zbus(property)]
    fn manual_gpu_clock_min(&self) -> u32 {
        self.0.lock().unwrap().min
    }
    #[zbus(property)]
    fn manual_gpu_clock_max(&self) -> u32 {
        self.0.lock().unwrap().max
    }
}

/// `org.freedesktop.DBus.ObjectManager` view of the same properties.
struct Objects(Manager);

type Tree =
    HashMap<ObjectPath<'static>, HashMap<&'static str, HashMap<&'static str, Value<'static>>>>;

#[interface(name = "org.freedesktop.DBus.ObjectManager")]
impl Objects {
    fn get_managed_objects(&self) -> Tree {
        let policy = self.0 .0.lock().unwrap();
        let props = HashMap::from([
            (
                "AvailableGpuPerformanceLevels",
                Value::from(LEVELS.to_vec()),
            ),
            ("GpuPerformanceLevel", Value::from(policy.level.clone())),
            ("ManualGpuClock", Value::from(policy.manual)),
            ("ManualGpuClockMin", Value::from(policy.min)),
            ("ManualGpuClockMax", Value::from(policy.max)),
        ]);
        HashMap::from([(
            ObjectPath::from_static_str_unchecked(PATH),
            HashMap::from([(GPU, props)]),
        )])
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = fs::read(CONFIG)
        .ok()
        .and_then(|d| serde_json::from_slice(&d).ok())
        .unwrap_or_default();
    let manager = Manager(Arc::new(Mutex::new(Policy::new("/sys".into(), cfg))));
    let mut signals = signal_hook::iterator::Signals::new([
        signal_hook::consts::SIGTERM,
        signal_hook::consts::SIGINT,
    ])?;
    let mut builder = if env::var("QUEST1_SM_BUS").as_deref() == Ok("system") {
        Builder::system()?
    } else {
        Builder::session()?
    };
    builder = builder.serve_at(PATH, manager.clone())?;
    for path in ["/", "/com/steampowered", PATH] {
        builder = builder.serve_at(path, Objects(manager.clone()))?
    }
    let conn = builder.name(NAME)?.build()?;
    let handle = signals.handle();
    let mut stream = MessageIterator::from(&conn);
    std::thread::spawn(move || {
        while let Some(Ok(_)) = stream.next() {}
        handle.close();
    });
    // sd_notify READY=1 so systemd knows the bus name is up.
    if let Some(sock) = env::var_os("NOTIFY_SOCKET") {
        let socket = UnixDatagram::unbound()?;
        if let Some(addr) = sock.as_encoded_bytes().strip_prefix(b"@") {
            socket.send_to_addr(b"READY=1", &SocketAddr::from_abstract_name(addr)?)?;
        } else {
            socket.send_to(b"READY=1", sock)?;
        }
    }
    signals.forever().next();
    let _ = conn.close();
    manager.0.lock().unwrap().reset()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn properties() {
        let root = env::temp_dir().join(format!("q1-dbus-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let gpu = root.join("class/kgsl/kgsl-3d0/devfreq");
        fs::create_dir_all(&gpu).unwrap();
        let m = Manager(Arc::new(Mutex::new(Policy::new(
            root.clone(),
            serde_json::Value::Null,
        ))));
        let service = Builder::session()
            .unwrap()
            .serve_at(PATH, m.clone())
            .unwrap()
            .build()
            .unwrap();
        let client = zbus::blocking::Connection::session().unwrap();
        let proxy =
            zbus::blocking::Proxy::new(&client, service.unique_name().unwrap(), PATH, GPU).unwrap();
        assert!(proxy
            .set_property("GpuPerformanceLevel", "unknown")
            .is_err());
        assert!(!gpu.join("min_freq").exists());
        proxy.set_property("ManualGpuClock", 600u32).unwrap();
        proxy.set_property("GpuPerformanceLevel", "manual").unwrap();
        assert_eq!(
            fs::read_to_string(gpu.join("min_freq")).unwrap(),
            "596000000"
        );
        assert_eq!(
            fs::read_to_string(gpu.join("max_freq")).unwrap(),
            "596000000"
        );
        m.0.lock().unwrap().reset().unwrap();
        assert_eq!(
            fs::read_to_string(gpu.join("min_freq")).unwrap(),
            "257000000"
        );
        fs::remove_dir_all(root).unwrap();
    }
}
