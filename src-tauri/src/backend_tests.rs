use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::win::apps::{cleanup_leftovers, list_apps, scan_app_leftovers};
use crate::win::types::Leftover;

#[test]
fn system_info_sane() {
    let si = crate::win::system::system_info();
    assert!(!si.hostname.is_empty());
    assert!(si.logical_cores > 0);
    assert!(si.physical_cores > 0);
    assert!(si.total_memory > 512 * 1024 * 1024);
    assert!(!si.cpu_name.is_empty());
    assert!(!si.os_name.is_empty());
    assert!(!si.os_build.is_empty());
    println!("system: {:?}", si);
}

#[test]
fn memory_stats_sane() {
    let m = crate::win::system::memory_stats();
    assert!(m.total > 0);
    assert!(m.used <= m.total);
    assert!((0.0..=100.0).contains(&m.used_pct));
    assert!(m.process_count > 30, "process_count={}", m.process_count);
    assert!(m.thread_count >= m.process_count);
    assert!(m.handle_count > 100);
    assert!(m.commit_total > 0);
    println!("memory: {:?}", m);
}

#[test]
fn processes_sampled_with_cpu_delta() {
    let si = crate::win::system::system_info();
    let mut s = crate::win::processes::ProcessSampler::new(si.logical_cores);
    let gpu = HashMap::new();
    let first = s.sample(&gpu);
    assert!(first.len() > 30);
    assert!(
        first
            .iter()
            .any(|p| p.pid == 4 && (p.name == "System" || p.name == "Система"))
    );

    // Burn CPU in this process to get a guaranteed non-zero delta.
    let t0 = Instant::now();
    let mut x: u64 = 1;
    while t0.elapsed() < Duration::from_millis(350) {
        x = x
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
    }
    std::hint::black_box(x);

    let second = s.sample(&gpu);
    let me = std::process::id();
    let mine = second
        .iter()
        .find(|p| p.pid == me)
        .expect("self process present");
    assert!(
        mine.cpu_pct > 0.0,
        "expected non-zero cpu for self, got {}",
        mine.cpu_pct
    );
    assert!(
        mine.memory > 1024 * 1024,
        "self memory too small: {}",
        mine.memory
    );
    assert!(mine.threads >= 1);
    assert!(mine.start_time_ms > 1_500_000_000_000);
    assert!(mine.working_set >= mine.memory || mine.private_bytes > 0);

    let total: f32 = second.iter().map(|p| p.cpu_pct).sum();
    assert!(
        total <= 150.0 * si.logical_cores as f32,
        "unreasonable total cpu {}",
        total
    );

    // Protected system processes must be rejected.
    assert!(crate::win::processes::kill_process(4, false).is_err());
    assert!(crate::win::processes::set_priority(0, "normal").is_err());
    assert!(crate::win::processes::set_priority(me, "definitely_bad").is_err());

    let d = crate::win::processes::process_details(me, &gpu).expect("details for self");
    assert!(d.path.is_some(), "path for self");
    assert!(d.cmdline.is_some(), "cmdline for self");
    assert!(d.user.is_some(), "user for self");
    assert_eq!(d.elevated, Some(crate::win::system::is_elevated()));
    assert!(
        d.arch == "x64" || d.arch == "ARM64" || d.arch == "x86",
        "arch={}",
        d.arch
    );
    assert!(d.threads >= 1 && d.handles > 0);
    println!(
        "self: cpu={:.2}% mem={} arch={} prio={} user={:?} elevated={:?}",
        mine.cpu_pct, mine.memory, d.arch, d.priority, d.user, d.elevated
    );
}

#[test]
fn perf_collector_two_samples() {
    let mut pc = crate::win::perf::PerfCollector::new();
    let a = pc.collect();
    let cores = crate::win::system::system_info().logical_cores as usize;
    assert_eq!(a.cpu.per_core.len(), cores);
    std::thread::sleep(Duration::from_millis(600));
    let b = pc.collect();
    assert!(
        (0.0..=100.0).contains(&b.cpu.total_pct),
        "total cpu {}",
        b.cpu.total_pct
    );
    for c in &b.cpu.per_core {
        assert!((0.0..=100.0).contains(c));
    }
    println!("cpu={:.2}% per-core={:?}", b.cpu.total_pct, b.cpu.per_core);
    println!("disks={:?}", b.disks);
    println!("network={:?}", b.network);
    println!("gpus={:?} available={}", b.gpus, b.gpu_available);
    assert!(!b.disks.is_empty(), "expected PDH PhysicalDisk counters");
    assert_eq!(b.disks[0].name, "_Total");
    assert!(
        !b.network.is_empty(),
        "expected at least one active network adapter"
    );
    for a in &b.network {
        assert!(
            !a.name.contains("Filter Driver")
                && !a.name.contains("QoS Packet Scheduler")
                && !a.name.contains("LightWeight Filter"),
            "filter driver leaked into adapters: {}",
            a.name
        );
    }
    for d in &b.disks {
        assert!((0.0..=100.0).contains(&d.active_pct));
        assert!(d.read_bps >= 0.0 && d.write_bps >= 0.0);
    }
    for g in &b.gpus {
        assert!((0.0..=100.0).contains(&g.utilization_pct));
    }
}

#[test]
fn services_enumerated() {
    let s = crate::win::services::list_services().expect("services enumerable");
    assert!(s.len() > 50, "services={}", s.len());
    assert!(
        s.len() < 3000,
        "too many services (duplicate pages?): {}",
        s.len()
    );
    let unique: std::collections::HashSet<&str> = s.iter().map(|x| x.name.as_str()).collect();
    assert_eq!(unique.len(), s.len(), "duplicate service names present");
    assert!(s.iter().any(|x| x.state == "running"));
    assert!(s.iter().any(|x| matches!(
        x.start_type.as_str(),
        "auto" | "auto_delayed" | "manual" | "disabled"
    )));
    assert!(
        crate::win::services::service_action("__nonexistent_service__", "start", None).is_err()
    );
    assert!(crate::win::services::service_action("Spooler", "bogus_action", None).is_err());
    let sample = s.iter().find(|x| x.name.eq_ignore_ascii_case("Spooler"));
    println!("services={} spooler={:?}", s.len(), sample);
}

#[test]
fn startup_enumerated() {
    let items = crate::win::startup::list_startup();
    println!("startup items: {}", items.len());
    for it in items.iter().take(5) {
        println!("  [{}] {} -> {}", it.source_label, it.name, it.command);
    }
    for it in &items {
        assert!(it.hive == "HKCU" || it.hive == "HKLM");
        assert!(it.location == "Run" || it.location == "StartupFolder");
        assert!(!it.name.is_empty());
    }
    assert!(crate::win::startup::set_startup_enabled("BAD", "Run", "x", false, true).is_err());
    assert!(
        crate::win::startup::set_startup_enabled("HKCU", "BadLocation", "x", false, true).is_err()
    );
}

#[test]
fn connections_and_users() {
    let c = crate::win::connections::list_connections();
    println!("connections: {}", c.len());
    assert!(!c.is_empty(), "expected some TCP/UDP sockets");
    for x in c.iter().take(6) {
        println!(
            "  {} v{} {} -> {:?} state={:?} pid={} proc={:?}",
            x.protocol, x.ip_version, x.local_addr, x.remote_addr, x.state, x.pid, x.process_name
        );
    }
    for x in &c {
        assert!(x.protocol == "TCP" || x.protocol == "UDP");
        assert!(x.ip_version == 4 || x.ip_version == 6);
    }
    let u = crate::win::users::list_users();
    println!("users: {:?}", u);
    // Headless CI runners may have no interactive user session (session 0 only).
    if std::env::var("CI").is_err() {
        assert!(!u.is_empty(), "expected current user session");
        assert!(u.iter().any(|s| !s.user.is_empty() && s.process_count > 0));
    }
}

#[test]
fn icons_extract() {
    let url = crate::win::icons::icon_data_url(r"C:\Windows\explorer.exe");
    assert!(url.is_some(), "explorer icon expected");
    let url = url.unwrap();
    assert!(url.starts_with("data:image/png;base64,"));
    assert!(url.len() > 200, "icon png too small: {}", url.len());
    assert!(crate::win::icons::icon_data_url(r"C:\definitely\missing\file.exe").is_none());
}

#[test]
fn i18n_switches_backend_messages() {
    crate::win::i18n::set_lang("en");
    assert!(crate::win::util::access_denied_hint().contains("Access denied"));
    let en_svc =
        crate::win::services::service_action("__nonexistent_service__", "start", None).unwrap_err();
    assert!(
        en_svc.message.contains("Access denied")
            || en_svc.message.to_lowercase().contains("service"),
        "en={}",
        en_svc.message
    );
    crate::win::i18n::set_lang("ru");
    assert!(crate::win::util::access_denied_hint().contains("Отказано в доступе"));
}

#[test]
fn typed_error_codes() {
    let e = crate::win::processes::kill_process(4, false).unwrap_err();
    assert_eq!(e.code, crate::win::error::INVALID_INPUT);
    assert!(!e.message.is_empty());
    let e2 = crate::win::processes::process_details(0xFFFF_FF00, &HashMap::new()).unwrap_err();
    assert_eq!(e2.code, crate::win::error::NOT_FOUND);
    let e3 = crate::win::processes::set_priority(4, "bogus").unwrap_err();
    assert_eq!(e3.code, crate::win::error::INVALID_INPUT);
}

#[test]
fn ecoqos_and_affinity_roundtrip() {
    let me = std::process::id();
    let gpu = HashMap::new();
    let before = crate::win::processes::process_details(me, &gpu).expect("details for self");
    let orig_eco = before.ecoqos_enabled;
    let orig_aff = before
        .affinity_cores
        .clone()
        .expect("affinity query should work for own process");
    assert!(!orig_aff.is_empty());

    crate::win::processes::set_ecoqos(me, true).expect("enable ecoqos");
    let d1 = crate::win::processes::process_details(me, &gpu).expect("details");
    assert_eq!(d1.ecoqos_enabled, Some(true));
    crate::win::processes::set_ecoqos(me, false).expect("disable ecoqos");
    let d2 = crate::win::processes::process_details(me, &gpu).expect("details");
    assert_eq!(d2.ecoqos_enabled, Some(false));

    crate::win::processes::set_affinity(me, &[0]).expect("set affinity");
    let d3 = crate::win::processes::process_details(me, &gpu).expect("details");
    assert_eq!(d3.affinity_cores, Some(vec![0]));
    crate::win::processes::set_affinity(me, &orig_aff).expect("restore affinity");
    let d4 = crate::win::processes::process_details(me, &gpu).expect("details");
    assert_eq!(d4.affinity_cores, Some(orig_aff.clone()));

    if let Some(e) = orig_eco {
        let _ = crate::win::processes::set_ecoqos(me, e);
    }

    assert!(crate::win::processes::set_affinity(me, &[]).is_err());
    assert!(crate::win::processes::set_affinity(me, &[200]).is_err());
    assert!(crate::win::processes::set_ecoqos(4, true).is_err());
}

#[test]
fn apps_listed_and_leftovers_safe() {
    let apps = list_apps();
    println!("installed apps: {}", apps.len());
    assert!(
        apps.len() > 5,
        "expected installed apps, got {}",
        apps.len()
    );
    for a in apps.iter().take(6) {
        println!(
            "  {} | {} | {} | {}",
            a.name, a.version, a.location_hint, a.size_bytes
        );
    }
    for a in &apps {
        assert!(!a.name.is_empty());
        assert!(matches!(a.hive.as_str(), "HKLM64" | "HKLM32" | "HKCU"));
    }

    // A fake app must not match anything.
    let fake = scan_app_leftovers(
        "HKCU",
        "{00000000-0000-0000-0000-000000000000}",
        "Zzq Xylophone Quux",
        "Zzq Frobnicator Ltd",
        "",
        "",
    );
    assert!(
        fake.is_empty(),
        "fake app matched leftovers: {:?}",
        fake.iter().map(|l| &l.path).collect::<Vec<_>>()
    );

    // Dangerous cleanup targets must be rejected.
    let reject = |l: Leftover| cleanup_leftovers(vec![l]).failed.len() == 1;
    assert!(reject(Leftover {
        kind: "dir".into(),
        path: r"C:\Windows".into(),
        ..Default::default()
    }));
    assert!(reject(Leftover {
        kind: "dir".into(),
        path: r"C:\Windows\System32".into(),
        ..Default::default()
    }));
    assert!(reject(Leftover {
        kind: "dir".into(),
        path: r"C:\".into(),
        ..Default::default()
    }));
    assert!(reject(Leftover {
        kind: "dir".into(),
        path: "../relative".into(),
        ..Default::default()
    }));
    assert!(reject(Leftover {
        kind: "dir".into(),
        path: r"C:\Program Files".into(),
        ..Default::default()
    }));
    assert!(reject(Leftover {
        kind: "file".into(),
        path: r"C:\Windows\win.ini".into(),
        ..Default::default()
    }));
    assert!(reject(Leftover {
        kind: "registry".into(),
        hive: "HKCU".into(),
        key_path: r"Software\Microsoft".into(),
        ..Default::default()
    }));
    assert!(reject(Leftover {
        kind: "registry".into(),
        hive: "HKLM".into(),
        key_path: r"Software\Microsoft\Windows\CurrentVersion\Uninstall".into(),
        ..Default::default()
    }));
    assert!(reject(Leftover {
        kind: "registry".into(),
        hive: "HKCU".into(),
        key_path: r"Software\Policies\Foo".into(),
        ..Default::default()
    }));

    // A safe leftover directory inside %TEMP% must be removed and measured.
    let tmp = std::env::temp_dir().join(format!("tp_cleanup_test_{}", std::process::id()));
    std::fs::create_dir_all(&tmp).unwrap();
    std::fs::write(tmp.join("a.txt"), b"hello world").unwrap();
    let report = cleanup_leftovers(vec![Leftover {
        kind: "dir".into(),
        path: tmp.to_string_lossy().to_string(),
        ..Default::default()
    }]);
    assert!(
        report.failed.is_empty(),
        "cleanup failed: {:?}",
        report.failed
    );
    assert_eq!(report.removed.len(), 1);
    assert!(report.freed_bytes >= 11);
    assert!(!tmp.exists());

    // Safe scratch registry key round-trip (HKCU only, no admin needed).
    let base = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    let test_path = format!(r"Software\TaskPilotCleanupTest_{}", std::process::id());
    let (k, _) = base.create_subkey(&test_path).unwrap();
    k.set_value("x", &1u32).unwrap();
    drop(k);
    let rep = cleanup_leftovers(vec![Leftover {
        kind: "registry".into(),
        hive: "HKCU".into(),
        key_path: test_path.clone(),
        ..Default::default()
    }]);
    assert!(
        rep.failed.is_empty(),
        "registry cleanup failed: {:?}",
        rep.failed
    );
    assert!(
        base.open_subkey(&test_path).is_err(),
        "registry key still exists"
    );
}
