use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::backends::BackendInventory;
use crate::manifest::{PackageManifest, compare_versions, is_safe_id};
use crate::verify::{self, VerificationReport};

#[derive(Debug, Clone)]
pub struct StorePaths {
    pub root: PathBuf,
    pub repo_dir: PathBuf,
    pub trusted_catalog: PathBuf,
    pub db_dir: PathBuf,
    pub installed_dir: PathBuf,
    pub staging_dir: PathBuf,
    pub snapshots_dir: PathBuf,
    pub apps_dir: PathBuf,
    pub desktop_dir: PathBuf,
    pub history_file: PathBuf,
    pub defaults_file: PathBuf,
    pub perms_file: PathBuf,
    pub autostart_file: PathBuf,
    pub txn_lock: PathBuf,
}

impl StorePaths {
    pub fn from_root(root: impl AsRef<Path>) -> Self {
        let root = root.as_ref().to_path_buf();
        let db_dir = root.join("var/lib/xeno-pkg");
        Self {
            repo_dir: root.join("etc/xeno/repo"),
            trusted_catalog: root.join("etc/xeno/trusted-repo.sha256"),
            installed_dir: db_dir.join("installed"),
            staging_dir: db_dir.join("staging"),
            snapshots_dir: db_dir.join("snapshots"),
            history_file: db_dir.join("history.log"),
            defaults_file: root.join("etc/xeno/apps/defaults.conf"),
            perms_file: root.join("etc/xeno/apps/permissions.conf"),
            autostart_file: root.join("etc/xeno/apps/autostart.conf"),
            txn_lock: db_dir.join(".txn-in-progress"),
            apps_dir: root.join("usr/local/share/xeno-apps"),
            desktop_dir: root.join("usr/share/applications"),
            db_dir,
            root,
        }
    }

    pub fn ensure_dirs(&self) -> Result<(), String> {
        for d in [
            &self.db_dir,
            &self.installed_dir,
            &self.staging_dir,
            &self.snapshots_dir,
            &self.apps_dir,
            &self.desktop_dir,
            self.defaults_file.parent().unwrap_or(&self.root),
        ] {
            fs::create_dir_all(d).map_err(|e| format!("mkdir {}: {e}", d.display()))?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct CatalogEntry {
    pub manifest: PackageManifest,
    pub manifest_path: PathBuf,
    pub payload_path: PathBuf,
    pub installed_version: Option<String>,
    pub update_available: bool,
    pub can_rollback: bool,
}

#[derive(Debug, Clone)]
pub struct StorageReport {
    pub installed_count: usize,
    pub installed_kb: u64,
    pub snapshots_kb: u64,
    pub staging_kb: u64,
}

pub struct PackageStore {
    pub paths: StorePaths,
    pub backends: BackendInventory,
}

fn dir_size_bytes(dir: &Path) -> u64 {
    let mut total = 0u64;
    if let Ok(rd) = fs::read_dir(dir) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_dir() {
                total += dir_size_bytes(&p);
            } else if let Ok(m) = fs::metadata(&p) {
                total += m.len();
            }
        }
    }
    total
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

impl PackageStore {
    pub fn open_system() -> Self {
        Self {
            paths: StorePaths::from_root("/"),
            backends: BackendInventory::probe(),
        }
    }

    pub fn open_root(root: impl AsRef<Path>) -> Self {
        Self {
            paths: StorePaths::from_root(root),
            backends: BackendInventory::probe(),
        }
    }

    fn append_history(&self, action: &str, id: &str, version: &str, note: &str) {
        let _ = self.paths.ensure_dirs();
        let line = format!("{}|{}|{}|{}|{}\n", now_secs(), action, id, version, note.replace(['\n', '|'], " "));
        use std::io::Write;
        if let Ok(mut f) = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.paths.history_file)
        {
            let _ = f.write_all(line.as_bytes());
        }
    }

    pub fn history(&self) -> Vec<String> {
        let Ok(raw) = fs::read_to_string(&self.paths.history_file) else {
            return Vec::new();
        };
        raw.lines().rev().take(40).map(String::from).collect()
    }

    /// Clean up any stale interrupted transaction marker and partial staging files.
    pub fn recover_interrupted(&self) -> Result<usize, String> {
        let mut cleaned = 0usize;
        if self.paths.txn_lock.exists() {
            fs::remove_file(&self.paths.txn_lock).map_err(|e| e.to_string())?;
            cleaned += 1;
        }
        if let Ok(rd) = fs::read_dir(&self.paths.staging_dir) {
            for e in rd.flatten() {
                let p = e.path();
                let _ = if p.is_dir() {
                    fs::remove_dir_all(&p)
                } else {
                    fs::remove_file(&p)
                };
                cleaned += 1;
            }
        }
        if cleaned > 0 {
            self.append_history("recover", "system", "-", &format!("cleaned {cleaned} stale item(s)"));
        }
        Ok(cleaned)
    }

    pub fn list_installed(&self) -> BTreeMap<String, PackageManifest> {
        let mut map = BTreeMap::new();
        let Ok(rd) = fs::read_dir(&self.paths.installed_dir) else {
            return map;
        };
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().and_then(|s| s.to_str()) != Some("manifest") {
                continue;
            }
            if let Ok(raw) = fs::read_to_string(&p)
                && let Ok(m) = PackageManifest::parse(&raw)
            {
                map.insert(m.id.clone(), m);
            }
        }
        map
    }

    /// List all repository manifests keeping the highest version per package id.
    pub fn list_repo(&self) -> BTreeMap<String, (PackageManifest, PathBuf, PathBuf)> {
        let mut map: BTreeMap<String, (PackageManifest, PathBuf, PathBuf)> = BTreeMap::new();
        let Ok(rd) = fs::read_dir(&self.paths.repo_dir) else {
            return map;
        };
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().and_then(|s| s.to_str()) != Some("manifest") {
                continue;
            }
            let Ok(raw) = fs::read_to_string(&p) else { continue };
            let Ok(m) = PackageManifest::parse(&raw) else { continue };
            let payload_path = self.paths.repo_dir.join(&m.payload);
            let replace = match map.get(&m.id) {
                None => true,
                Some((existing, _, _)) => {
                    compare_versions(&m.version, &existing.version) == std::cmp::Ordering::Greater
                }
            };
            if replace {
                map.insert(m.id.clone(), (m, p, payload_path));
            }
        }
        map
    }

    pub fn catalog(&self) -> Vec<CatalogEntry> {
        let installed = self.list_installed();
        let repo = self.list_repo();
        let mut out = Vec::new();

        for (id, (rm, mp, pp)) in repo {
            let inst_ver = installed.get(&id).map(|m| m.version.clone());
            let upd = inst_ver
                .as_deref()
                .is_some_and(|iv| compare_versions(&rm.version, iv) == std::cmp::Ordering::Greater);
            let has_snap = self.paths.snapshots_dir.join(&id).is_dir();
            out.push(CatalogEntry {
                manifest: rm,
                manifest_path: mp,
                payload_path: pp,
                installed_version: inst_ver,
                update_available: upd,
                can_rollback: has_snap,
            });
        }
        // Include locally installed packages no longer present in repo
        for (id, im) in installed {
            if !out.iter().any(|c| c.manifest.id == id) {
                let has_snap = self.paths.snapshots_dir.join(&id).is_dir();
                let payload_path = self.paths.apps_dir.join(&id).join(&im.payload);
                out.push(CatalogEntry {
                    manifest_path: self.paths.installed_dir.join(format!("{id}.manifest")),
                    payload_path,
                    installed_version: Some(im.version.clone()),
                    update_available: false,
                    can_rollback: has_snap,
                    manifest: im,
                });
            }
        }
        out.sort_by(|a, b| a.manifest.name.cmp(&b.manifest.name));
        out
    }

    pub fn search(&self, query: &str) -> Vec<CatalogEntry> {
        let q = query.trim().to_ascii_lowercase();
        self.catalog()
            .into_iter()
            .filter(|e| {
                q.is_empty()
                    || e.manifest.id.to_ascii_lowercase().contains(&q)
                    || e.manifest.name.to_ascii_lowercase().contains(&q)
                    || e.manifest.category.to_ascii_lowercase().contains(&q)
                    || e.manifest.description.to_ascii_lowercase().contains(&q)
            })
            .collect()
    }

    pub fn available_updates(&self) -> Vec<CatalogEntry> {
        self.catalog()
            .into_iter()
            .filter(|e| e.update_available)
            .collect()
    }

    /// Resolve dependencies recursively in install order, detecting missing packages and cycles.
    pub fn resolve_dependencies(&self, id: &str) -> Result<Vec<String>, String> {
        let repo = self.list_repo();
        let installed = self.list_installed();
        let mut order = Vec::new();
        let mut visiting = BTreeSet::new();
        let mut visited = BTreeSet::new();

        fn visit(
            pkg: &str,
            repo: &BTreeMap<String, (PackageManifest, PathBuf, PathBuf)>,
            installed: &BTreeMap<String, PackageManifest>,
            visiting: &mut BTreeSet<String>,
            visited: &mut BTreeSet<String>,
            order: &mut Vec<String>,
        ) -> Result<(), String> {
            if visited.contains(pkg) {
                return Ok(());
            }
            if !visiting.insert(pkg.to_string()) {
                return Err(format!("dependency cycle detected involving '{pkg}'"));
            }
            let manifest = repo
                .get(pkg)
                .map(|(m, _, _)| m)
                .or_else(|| installed.get(pkg))
                .ok_or_else(|| format!("missing dependency '{pkg}'"))?;
            for dep in &manifest.deps {
                visit(dep, repo, installed, visiting, visited, order)?;
            }
            visiting.remove(pkg);
            visited.insert(pkg.to_string());
            order.push(pkg.to_string());
            Ok(())
        }

        visit(id, &repo, &installed, &mut visiting, &mut visited, &mut order)?;
        Ok(order)
    }

    pub fn verify(&self, id: &str) -> Result<VerificationReport, String> {
        let repo = self.list_repo();
        let (manifest, _, payload_path) = repo
            .get(id)
            .ok_or_else(|| format!("package '{id}' not found in repository"))?;
        Ok(verify::verify_package(
            manifest,
            payload_path,
            &self.paths.trusted_catalog,
            &self.backends,
        ))
    }

    /// Transactional install (also used by `update`) with SHA-256 verification, staging,
    /// snapshot preservation for rollback, `.desktop` launcher integration, and journal cleanup.
    pub fn install(&self, id: &str) -> Result<String, String> {
        if !is_safe_id(id) {
            return Err(format!("invalid package id '{id}'"));
        }
        self.paths.ensure_dirs()?;
        let _ = self.recover_interrupted();

        let order = self.resolve_dependencies(id)?;
        let repo = self.list_repo();
        let installed = self.list_installed();
        let mut actions = Vec::new();

        for pkg_id in order {
            let Some((manifest, _, payload_path)) = repo.get(&pkg_id) else {
                // Already installed dependency with no repo entry.
                continue;
            };
            if let Some(cur) = installed.get(&pkg_id)
                && compare_versions(&manifest.version, &cur.version) != std::cmp::Ordering::Greater
                && pkg_id != id
            {
                continue;
            }
            if !payload_path.is_file() {
                return Err(format!("payload missing for '{pkg_id}': {}", payload_path.display()));
            }
            let report = verify::verify_package(
                manifest,
                payload_path,
                &self.paths.trusted_catalog,
                &self.backends,
            );
            if !report.passed() {
                self.append_history("verify-fail", &pkg_id, &manifest.version, &report.detail);
                return Err(format!("verification failed for '{pkg_id}': {}", report.detail));
            }

            // Begin transactional staging
            fs::write(&self.paths.txn_lock, format!("{pkg_id}@{}\n", manifest.version))
                .map_err(|e| format!("write txn lock: {e}"))?;

            let stage_dir = self.paths.staging_dir.join(&pkg_id);
            if stage_dir.exists() {
                let _ = fs::remove_dir_all(&stage_dir);
            }
            fs::create_dir_all(&stage_dir).map_err(|e| format!("stage mkdir: {e}"))?;
            let staged_payload = stage_dir.join(
                payload_path
                    .file_name()
                    .ok_or_else(|| "invalid payload filename".to_string())?,
            );
            fs::copy(payload_path, &staged_payload).map_err(|e| format!("stage copy: {e}"))?;

            // Save snapshot of previous installed version for rollback
            let target_dir = self.paths.apps_dir.join(&pkg_id);
            let inst_manifest_path = self.paths.installed_dir.join(format!("{pkg_id}.manifest"));
            let is_update = inst_manifest_path.exists() && target_dir.exists();
            if is_update {
                let snap_dir = self.paths.snapshots_dir.join(&pkg_id);
                if snap_dir.exists() {
                    let _ = fs::remove_dir_all(&snap_dir);
                }
                fs::create_dir_all(&snap_dir).map_err(|e| format!("snap mkdir: {e}"))?;
                fs::copy(&inst_manifest_path, snap_dir.join("prev.manifest"))
                    .map_err(|e| format!("snap manifest: {e}"))?;
                if let Ok(rd) = fs::read_dir(&target_dir) {
                    for e in rd.flatten() {
                        if e.path().is_file() {
                            let _ = fs::copy(e.path(), snap_dir.join(e.file_name()));
                        }
                    }
                }
            }

            // Commit staged payload atomically into apps_dir
            if target_dir.exists() {
                let _ = fs::remove_dir_all(&target_dir);
            }
            fs::rename(&stage_dir, &target_dir).map_err(|e| format!("commit rename: {e}"))?;

            // Persist installed manifest + desktop launcher entry + permissions record
            fs::write(&inst_manifest_path, manifest.to_manifest_text())
                .map_err(|e| format!("write installed manifest: {e}"))?;
            fs::write(
                self.paths.desktop_dir.join(format!("{pkg_id}.desktop")),
                manifest.to_desktop_entry(),
            )
            .map_err(|e| format!("write desktop entry: {e}"))?;

            self.set_permissions(&pkg_id, &manifest.permissions)?;
            if manifest.autostart {
                self.set_autostart(&pkg_id, true)?;
            }

            let _ = fs::remove_file(&self.paths.txn_lock);
            let act = if is_update { "update" } else { "install" };
            self.append_history(act, &pkg_id, &manifest.version, &report.detail);
            actions.push(format!("{act} {pkg_id}@{}", manifest.version));
        }

        if actions.is_empty() {
            Ok(format!("{id} already up to date"))
        } else {
            Ok(actions.join(", "))
        }
    }

    pub fn remove(&self, id: &str, force: bool) -> Result<String, String> {
        let installed = self.list_installed();
        let Some(pkg) = installed.get(id) else {
            return Err(format!("package '{id}' is not installed"));
        };
        if !force {
            let rdeps: Vec<String> = installed
                .values()
                .filter(|other| other.id != id && other.deps.iter().any(|d| d == id))
                .map(|m| m.id.clone())
                .collect();
            if !rdeps.is_empty() {
                return Err(format!(
                    "cannot remove '{id}': required by {}",
                    rdeps.join(", ")
                ));
            }
        }
        let target_dir = self.paths.apps_dir.join(id);
        if target_dir.exists() {
            fs::remove_dir_all(&target_dir).map_err(|e| format!("remove payload: {e}"))?;
        }
        let _ = fs::remove_file(self.paths.installed_dir.join(format!("{id}.manifest")));
        let _ = fs::remove_file(self.paths.desktop_dir.join(format!("{id}.desktop")));
        let _ = self.set_autostart(id, false);
        self.clear_permissions(id);
        self.append_history("remove", id, &pkg.version, "cleaned payload, desktop entry, autostart");
        Ok(format!("removed {id}@{}", pkg.version))
    }

    pub fn rollback(&self, id: &str) -> Result<String, String> {
        let snap_dir = self.paths.snapshots_dir.join(id);
        let prev_manifest_path = snap_dir.join("prev.manifest");
        if !prev_manifest_path.is_file() {
            return Err(format!("no rollback snapshot available for '{id}'"));
        }
        let raw = fs::read_to_string(&prev_manifest_path).map_err(|e| e.to_string())?;
        let prev = PackageManifest::parse(&raw).map_err(|e| e.to_string())?;
        let target_dir = self.paths.apps_dir.join(id);
        if target_dir.exists() {
            let _ = fs::remove_dir_all(&target_dir);
        }
        fs::create_dir_all(&target_dir).map_err(|e| e.to_string())?;
        for e in fs::read_dir(&snap_dir).map_err(|e| e.to_string())?.flatten() {
            let name = e.file_name();
            if name != "prev.manifest" && e.path().is_file() {
                fs::copy(e.path(), target_dir.join(name)).map_err(|e| e.to_string())?;
            }
        }
        fs::write(
            self.paths.installed_dir.join(format!("{id}.manifest")),
            prev.to_manifest_text(),
        )
        .map_err(|e| e.to_string())?;
        fs::write(
            self.paths.desktop_dir.join(format!("{id}.desktop")),
            prev.to_desktop_entry(),
        )
        .map_err(|e| e.to_string())?;
        let _ = fs::remove_dir_all(&snap_dir);
        self.append_history("rollback", id, &prev.version, "restored snapshot");
        Ok(format!("rolled back {id} to {}", prev.version))
    }

    pub fn read_kv_map(path: &Path) -> BTreeMap<String, String> {
        let mut map = BTreeMap::new();
        if let Ok(raw) = fs::read_to_string(path) {
            for line in raw.lines() {
                if let Some((k, v)) = line.split_once('=') {
                    let k = k.trim();
                    if !k.is_empty() {
                        map.insert(k.to_string(), v.trim().to_string());
                    }
                }
            }
        }
        map
    }

    fn write_kv_map(path: &Path, map: &BTreeMap<String, String>) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let body = map
            .iter()
            .map(|(k, v)| format!("{k}={v}\n"))
            .collect::<String>();
        fs::write(path, body).map_err(|e| e.to_string())
    }

    pub fn set_default_app(&self, role: &str, app_id: &str) -> Result<(), String> {
        if !is_safe_id(role) || !is_safe_id(app_id) {
            return Err("invalid role or app id".into());
        }
        let mut map = Self::read_kv_map(&self.paths.defaults_file);
        map.insert(role.to_string(), app_id.to_string());
        Self::write_kv_map(&self.paths.defaults_file, &map)
    }

    pub fn defaults(&self) -> BTreeMap<String, String> {
        Self::read_kv_map(&self.paths.defaults_file)
    }

    pub fn set_permissions(&self, id: &str, perms: &[String]) -> Result<(), String> {
        let mut map = Self::read_kv_map(&self.paths.perms_file);
        map.insert(id.to_string(), perms.join(","));
        Self::write_kv_map(&self.paths.perms_file, &map)
    }

    fn clear_permissions(&self, id: &str) {
        let mut map = Self::read_kv_map(&self.paths.perms_file);
        map.remove(id);
        let _ = Self::write_kv_map(&self.paths.perms_file, &map);
    }

    pub fn permissions_for(&self, id: &str) -> Vec<String> {
        Self::read_kv_map(&self.paths.perms_file)
            .get(id)
            .map(|s| s.split(',').filter(|x| !x.is_empty()).map(String::from).collect())
            .unwrap_or_default()
    }

    pub fn set_autostart(&self, id: &str, enabled: bool) -> Result<(), String> {
        let mut map = Self::read_kv_map(&self.paths.autostart_file);
        if enabled {
            map.insert(id.to_string(), "enabled".into());
        } else {
            map.remove(id);
        }
        Self::write_kv_map(&self.paths.autostart_file, &map)
    }

    pub fn autostart_apps(&self) -> Vec<String> {
        Self::read_kv_map(&self.paths.autostart_file).into_keys().collect()
    }

    pub fn storage_report(&self) -> StorageReport {
        StorageReport {
            installed_count: self.list_installed().len(),
            installed_kb: dir_size_bytes(&self.paths.apps_dir) / 1024,
            snapshots_kb: dir_size_bytes(&self.paths.snapshots_dir) / 1024,
            staging_kb: dir_size_bytes(&self.paths.staging_dir) / 1024,
        }
    }

    /// Build a safe sandbox command line descriptor (uses bubblewrap `bwrap` when present).
    pub fn sandbox_command_preview(&self, id: &str, bin: &str) -> Vec<String> {
        let perms = self.permissions_for(id);
        let allow_net = perms.iter().any(|p| p == "network");
        if self.backends.bwrap.is_some() {
            let mut args = vec![
                "bwrap".into(),
                "--ro-bind".into(), "/usr".into(), "/usr".into(),
                "--ro-bind".into(), "/lib".into(), "/lib".into(),
                "--proc".into(), "/proc".into(),
                "--dev".into(), "/dev".into(),
                "--tmpfs".into(), "/tmp".into(),
                "--unshare-pid".into(),
                "--die-with-parent".into(),
            ];
            if !allow_net {
                args.push("--unshare-net".into());
            }
            args.push(bin.into());
            args
        } else {
            vec![bin.into()]
        }
    }
}
