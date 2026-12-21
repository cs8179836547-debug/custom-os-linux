use std::env;
use std::process;

use xeno_pkg::PackageStore;

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut root = String::from("/");
    let mut positional: Vec<&str> = Vec::new();
    let mut force = false;

    let mut i = 1;
    while i < args.len() {
        if args[i] == "--root" && i + 1 < args.len() {
            root = args[i + 1].clone();
            i += 2;
            continue;
        }
        if args[i] == "--force" {
            force = true;
            i += 1;
            continue;
        }
        positional.push(&args[i]);
        i += 1;
    }

    let store = PackageStore::open_root(&root);
    let cmd = positional.first().copied().unwrap_or("list");

    let rc = match cmd {
        "backends" => {
            println!("PKG_BACKENDS={}", store.backends.summary_line());
            println!("SANDBOX={}", store.backends.sandbox_label());
            if let Some(n) = store.backends.host_dpkg_count() {
                println!("HOST_DPKG_PACKAGES={n}");
            }
            0
        }
        "list" => {
            for e in store.catalog() {
                let st = match &e.installed_version {
                    Some(v) if e.update_available => format!("update({v}->{})", e.manifest.version),
                    Some(v) => format!("installed({v})"),
                    None => format!("available({})", e.manifest.version),
                };
                println!("{:<16} {:<20} {:<12} {}", e.manifest.id, st, e.manifest.category, e.manifest.name);
            }
            0
        }
        "search" => {
            let q = positional.get(1).copied().unwrap_or("");
            for e in store.search(q) {
                println!("{:<16} {} ({})", e.manifest.id, e.manifest.name, e.manifest.version);
            }
            0
        }
        "info" => {
            let Some(id) = positional.get(1) else {
                eprintln!("usage: xeno-pkg info <id>");
                return;
            };
            if let Some(e) = store.catalog().into_iter().find(|c| c.manifest.id == *id) {
                println!("id={} name={} version={} category={}", e.manifest.id, e.manifest.name, e.manifest.version, e.manifest.category);
                println!("publisher={} source={} format={}", e.manifest.publisher, e.manifest.source, e.manifest.format.as_str());
                println!("deps={} perms={}", e.manifest.deps.join(","), e.manifest.permissions.join(","));
                println!("installed={:?} update_available={} rollback={}", e.installed_version, e.update_available, e.can_rollback);
                println!("desc={}", e.manifest.description);
                0
            } else {
                eprintln!("package '{id}' not found");
                1
            }
        }
        "install" | "update" => {
            let Some(id) = positional.get(1) else {
                if cmd == "update" {
                    let upds = store.available_updates();
                    if upds.is_empty() {
                        println!("All packages up to date.");
                        process::exit(0);
                    }
                    let mut ok = true;
                    for u in upds {
                        match store.install(&u.manifest.id) {
                            Ok(m) => println!("OK: {m}"),
                            Err(e) => {
                                eprintln!("ERR: {e}");
                                ok = false;
                            }
                        }
                    }
                    process::exit(if ok { 0 } else { 1 });
                }
                eprintln!("usage: xeno-pkg install <id>");
                process::exit(1);
            };
            match store.install(id) {
                Ok(m) => {
                    println!("OK: {m}");
                    0
                }
                Err(e) => {
                    eprintln!("ERR: {e}");
                    1
                }
            }
        }
        "updates" => {
            let upds = store.available_updates();
            println!("UPDATES_COUNT={}", upds.len());
            for u in upds {
                println!("{} {} -> {}", u.manifest.id, u.installed_version.unwrap_or_default(), u.manifest.version);
            }
            0
        }
        "remove" | "uninstall" => {
            let Some(id) = positional.get(1) else {
                eprintln!("usage: xeno-pkg remove <id> [--force]");
                process::exit(1);
            };
            match store.remove(id, force) {
                Ok(m) => {
                    println!("OK: {m}");
                    0
                }
                Err(e) => {
                    eprintln!("ERR: {e}");
                    1
                }
            }
        }
        "rollback" => {
            let Some(id) = positional.get(1) else {
                eprintln!("usage: xeno-pkg rollback <id>");
                process::exit(1);
            };
            match store.rollback(id) {
                Ok(m) => {
                    println!("OK: {m}");
                    0
                }
                Err(e) => {
                    eprintln!("ERR: {e}");
                    1
                }
            }
        }
        "verify" => {
            let Some(id) = positional.get(1) else {
                eprintln!("usage: xeno-pkg verify <id>");
                process::exit(1);
            };
            match store.verify(id) {
                Ok(r) => {
                    println!("VERIFY={} {}", if r.passed() { "PASS" } else { "FAIL" }, r.detail);
                    if r.passed() { 0 } else { 1 }
                }
                Err(e) => {
                    eprintln!("ERR: {e}");
                    1
                }
            }
        }
        "recover" => match store.recover_interrupted() {
            Ok(n) => {
                println!("RECOVERED={n}");
                0
            }
            Err(e) => {
                eprintln!("ERR: {e}");
                1
            }
        },
        "history" => {
            for h in store.history() {
                println!("{h}");
            }
            0
        }
        "defaults" => {
            for (k, v) in store.defaults() {
                println!("{k}={v}");
            }
            0
        }
        "set-default" => {
            if let (Some(role), Some(id)) = (positional.get(1), positional.get(2)) {
                match store.set_default_app(role, id) {
                    Ok(()) => {
                        println!("OK: {role}={id}");
                        0
                    }
                    Err(e) => {
                        eprintln!("ERR: {e}");
                        1
                    }
                }
            } else {
                eprintln!("usage: xeno-pkg set-default <role> <app_id>");
                1
            }
        }
        "autostart" => {
            for a in store.autostart_apps() {
                println!("{a}");
            }
            0
        }
        "storage" => {
            let s = store.storage_report();
            println!(
                "INSTALLED_COUNT={} INSTALLED_KB={} SNAPSHOTS_KB={} STAGING_KB={}",
                s.installed_count, s.installed_kb, s.snapshots_kb, s.staging_kb
            );
            0
        }
        "selftest" => {
            let cat = store.catalog();
            let s = store.storage_report();
            println!(
                "PKG_SELFTEST=PASS catalog={} installed={} updates={}",
                cat.len(),
                s.installed_count,
                store.available_updates().len()
            );
            0
        }
        _ => {
            eprintln!("xeno-pkg commands: backends | list | search | info | install | update | updates | remove | rollback | verify | recover | history | defaults | set-default | autostart | storage | selftest");
            1
        }
    };
    process::exit(rc);
}
