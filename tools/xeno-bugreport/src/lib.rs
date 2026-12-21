//! Safe, privacy-preserving bug reporter and diagnostic collector for Xeno OS.
//! Zero `unsafe` code, zero external dependencies, strict secret redaction.

use std::fs;
use std::io;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Critical,
    High,
    Medium,
    Low,
}

impl Severity {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "critical" | "crit" | "p0" => Some(Self::Critical),
            "high" | "p1" => Some(Self::High),
            "medium" | "med" | "p2" => Some(Self::Medium),
            "low" | "p3" => Some(Self::Low),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Critical => "Critical",
            Self::High => "High",
            Self::Medium => "Medium",
            Self::Low => "Low",
        }
    }
}

#[derive(Debug, Clone)]
pub struct BugReportInput {
    pub title: String,
    pub severity: Severity,
    pub description: String,
    pub steps: String,
    pub expected: String,
    pub actual: String,
    pub include_diagnostics: bool,
    pub include_logs: bool,
}

/// Strictly redact credentials, password hashes, tokens, private keys, and sensitive paths.
pub fn redact_sensitive(input: &str) -> String {
    let mut out = Vec::new();
    let mut in_private_key = false;

    for line in input.lines() {
        let lower = line.to_ascii_lowercase();
        if line.contains("BEGIN ") && line.contains("PRIVATE KEY") {
            in_private_key = true;
            out.push("[REDACTED PRIVATE KEY BLOCK]".to_string());
            continue;
        }
        if in_private_key {
            if line.contains("END ") && line.contains("PRIVATE KEY") {
                in_private_key = false;
            }
            continue;
        }
        if lower.contains("shadow.db") && (line.contains("$y$") || line.contains("$6$")) {
            out.push("[REDACTED SHADOW ENTRY]".to_string());
            continue;
        }

        let mut cleaned = line.to_string();
        for marker in [
            "password=",
            "passwd=",
            "pass_hash=",
            "secret=",
            "token=",
            "api_key=",
            "private_key=",
            "authorization:",
            "cookie:",
        ] {
            if let Some(pos) = cleaned.to_ascii_lowercase().find(marker) {
                cleaned.truncate(pos + marker.len());
                cleaned.push_str("[REDACTED]");
            }
        }
        for hash_prefix in ["$y$", "$6$", "$5$", "$2b$", "$argon2"] {
            if let Some(pos) = cleaned.find(hash_prefix) {
                cleaned.truncate(pos);
                cleaned.push_str("[REDACTED_HASH]");
            }
        }
        out.push(cleaned);
    }
    out.join("\n")
}

fn read_first_line(path: &str) -> String {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| s.lines().next().map(|l| l.trim().to_string()))
        .unwrap_or_else(|| "unavailable".into())
}

fn read_os_version() -> String {
    let raw = fs::read_to_string("/etc/os-release").unwrap_or_default();
    let mut pretty = String::new();
    let mut ver = String::new();
    for l in raw.lines() {
        if let Some(v) = l.strip_prefix("PRETTY_NAME=") {
            pretty = v.trim_matches('"').to_string();
        } else if let Some(v) = l.strip_prefix("VERSION_ID=") {
            ver = v.trim_matches('"').to_string();
        }
    }
    if !pretty.is_empty() {
        pretty
    } else if !ver.is_empty() {
        format!("Xeno OS {ver}")
    } else {
        "Xeno OS (unknown version)".into()
    }
}

fn read_cpu_summary() -> String {
    let raw = fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    let mut model = String::new();
    let mut cores = 0usize;
    for l in raw.lines() {
        if l.starts_with("processor") {
            cores += 1;
        } else if model.is_empty() && l.starts_with("model name") {
            if let Some((_, v)) = l.split_once(':') {
                model = v.trim().to_string();
            }
        }
    }
    if model.is_empty() {
        format!("unknown CPU ({cores} logical cores)")
    } else {
        format!("{model} ({cores} logical cores)")
    }
}

fn read_mem_summary() -> String {
    let raw = fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let mut total_kb = 0u64;
    let mut avail_kb = 0u64;
    for l in raw.lines() {
        if let Some(v) = l.strip_prefix("MemTotal:") {
            total_kb = v.split_whitespace().next().and_then(|n| n.parse().ok()).unwrap_or(0);
        } else if let Some(v) = l.strip_prefix("MemAvailable:") {
            avail_kb = v.split_whitespace().next().and_then(|n| n.parse().ok()).unwrap_or(0);
        }
    }
    format!(
        "total={} MiB, available={} MiB",
        total_kb / 1024,
        avail_kb / 1024
    )
}

fn read_pci_drivers() -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(rd) = fs::read_dir("/sys/bus/pci/devices") {
        let mut entries: Vec<_> = rd.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries.into_iter().take(24) {
            let p = e.path();
            let slot = e.file_name().to_string_lossy().into_owned();
            let class = read_first_line(&p.join("class").to_string_lossy());
            let driver = fs::read_link(p.join("driver"))
                .ok()
                .and_then(|d| d.file_name().map(|n| n.to_string_lossy().into_owned()))
                .unwrap_or_else(|| "none".into());
            out.push(format!("{slot} class={class} driver={driver}"));
        }
    }
    out
}

fn read_service_states() -> Vec<String> {
    let mut out = Vec::new();
    let svc_dir = Path::new("/run/xeno/services");
    if let Ok(rd) = fs::read_dir(svc_dir) {
        let mut names = Vec::new();
        for e in rd.flatten() {
            let fname = e.file_name().to_string_lossy().into_owned();
            if let Some(base) = fname.strip_suffix(".state") {
                names.push(base.to_string());
            }
        }
        names.sort();
        for name in names {
            let st = read_first_line(&svc_dir.join(format!("{name}.state")).to_string_lossy());
            let pid_p = svc_dir.join(format!("{name}.pid"));
            let pid = if pid_p.exists() {
                read_first_line(&pid_p.to_string_lossy())
            } else {
                "-".into()
            };
            out.push(format!("{name}: state={st} pid={pid}"));
        }
    }
    if out.is_empty() {
        out.push("no /run/xeno/services/*.state entries found".into());
    }
    out
}

fn collect_bounded_logs(dir: &str, max_lines_per_file: usize) -> Vec<String> {
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir(dir) else {
        return vec![format!("log directory unavailable: {dir}")];
    };
    let mut files: Vec<_> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("log"))
        .collect();
    files.sort();
    for p in files.into_iter().take(6) {
        if let Ok(raw) = fs::read_to_string(&p) {
            let name = p.file_name().unwrap_or_default().to_string_lossy();
            let lines: Vec<&str> = raw.lines().collect();
            let start = lines.len().saturating_sub(max_lines_per_file);
            out.push(format!("--- {name} (last {} line(s)) ---", lines.len() - start));
            for l in &lines[start..] {
                out.push(redact_sensitive(l));
            }
        }
    }
    if out.is_empty() {
        out.push("no .log files found".into());
    }
    out
}

fn scan_crash_indicators(lines: &[String]) -> Vec<String> {
    lines
        .iter()
        .filter(|l| {
            let lo = l.to_ascii_lowercase();
            lo.contains("panic") || lo.contains("segfault") || lo.contains("oops:") || lo.contains("bug:")
        })
        .take(12)
        .cloned()
        .collect()
}

/// Generate a privacy-reviewed diagnostic bundle containing NO passwords, private files, or keys.
pub fn generate_diagnostics(include_logs: bool) -> String {
    let mut buf = String::new();
    buf.push_str("=== XENO OS DIAGNOSTIC REPORT (REVIEW BEFORE SHARING) ===\n");
    buf.push_str("Privacy notice: No passwords, shadow.db, /home files, or private keys are collected.\n\n");
    buf.push_str("[System]\n");
    buf.push_str(&format!("os={}\n", read_os_version()));
    buf.push_str(&format!("kernel={}\n", read_first_line("/proc/sys/kernel/osrelease")));
    buf.push_str(&format!("uptime_raw={}\n", read_first_line("/proc/uptime")));
    buf.push_str(&format!("boot_time_file={}\n", read_first_line("/run/xeno/boot_time.txt")));
    buf.push_str(&format!("build_manifest_present={}\n", Path::new("/etc/xeno/build-manifest.txt").exists()));
    buf.push_str(&format!("cpu={}\n", read_cpu_summary()));
    buf.push_str(&format!("memory={}\n\n", read_mem_summary()));

    buf.push_str("[Services]\n");
    for s in read_service_states() {
        buf.push_str(&format!("  {s}\n"));
    }
    buf.push('\n');

    buf.push_str("[PCI Drivers]\n");
    let pci = read_pci_drivers();
    if pci.is_empty() {
        buf.push_str("  unavailable\n");
    } else {
        for d in pci {
            buf.push_str(&format!("  {d}\n"));
        }
    }
    buf.push('\n');

    if include_logs {
        let log_lines = collect_bounded_logs("/var/log/xeno", 20);
        let crashes = scan_crash_indicators(&log_lines);
        buf.push_str("[Crash Indicators]\n");
        if crashes.is_empty() {
            buf.push_str("  none detected in scanned logs\n");
        } else {
            for c in crashes {
                buf.push_str(&format!("  {c}\n"));
            }
        }
        buf.push('\n');
        buf.push_str("[Bounded Service Logs]\n");
        for l in log_lines {
            buf.push_str(&format!("  {l}\n"));
        }
    } else {
        buf.push_str("[Logs]\n  omitted (pass --include-logs to include redacted tails of /var/log/xeno/*.log)\n");
    }
    buf.push_str("=== END DIAGNOSTIC REPORT ===\n");
    redact_sensitive(&buf)
}

/// Format a structured Markdown bug report suitable for review and filing in the issue tracker.
pub fn format_bug_report(input: &BugReportInput) -> String {
    let mut out = String::new();
    out.push_str("# Xeno OS Beta Bug Report\n\n");
    out.push_str("> **Privacy Notice:** Review every line below before sharing. ");
    out.push_str("Passwords, `/home` files, `shadow.db`, and private keys are never collected.\n\n");
    out.push_str(&format!("- **Title:** {}\n", redact_sensitive(&input.title)));
    out.push_str(&format!("- **Severity:** {}\n", input.severity.label()));
    out.push_str(&format!("- **System Version:** {}\n", read_os_version()));
    out.push_str(&format!("- **Kernel:** {}\n", read_first_line("/proc/sys/kernel/osrelease")));
    out.push_str(&format!("- **Hardware:** {} | {}\n\n", read_cpu_summary(), read_mem_summary()));
    out.push_str("## Description\n");
    out.push_str(&format!("{}\n\n", redact_sensitive(&input.description)));
    out.push_str("## Steps to Reproduce\n");
    out.push_str(&format!("{}\n\n", redact_sensitive(&input.steps)));
    out.push_str("## Expected Result\n");
    out.push_str(&format!("{}\n\n", redact_sensitive(&input.expected)));
    out.push_str("## Actual Result\n");
    out.push_str(&format!("{}\n", redact_sensitive(&input.actual)));
    if input.include_diagnostics {
        out.push_str("\n## Diagnostics (Redacted)\n```\n");
        out.push_str(&generate_diagnostics(input.include_logs));
        out.push_str("```\n");
    }
    out
}

pub fn write_report_file(path: &str, content: &str) -> io::Result<()> {
    if let Some(parent) = Path::new(path).parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, content)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_passwords_hashes_tokens_and_private_keys() {
        let sample = concat!(
            "user=alice\n",
            "password=SuperSecret123!\n",
            "pass_hash=$y$j9T$testsalt$testhash\n",
            "token=abc.def.ghi\n",
            "-----BEGIN OPENSSH PRIVATE KEY-----\n",
            "b3BlbnNzaC1rZXktdjE=\n",
            "-----END OPENSSH PRIVATE KEY-----\n",
            "normal_line=ok\n"
        );
        let red = redact_sensitive(sample);
        assert!(!red.contains("SuperSecret123!"));
        assert!(!red.contains("testsalt"));
        assert!(!red.contains("abc.def.ghi"));
        assert!(!red.contains("b3BlbnNzaC1rZXktdjE="));
        assert!(red.contains("password=[REDACTED]"));
        assert!(red.contains("token=[REDACTED]"));
        assert!(red.contains("[REDACTED PRIVATE KEY BLOCK]"));
        assert!(red.contains("normal_line=ok"));
    }

    #[test]
    fn parses_all_severity_levels() {
        assert_eq!(Severity::parse("Critical"), Some(Severity::Critical));
        assert_eq!(Severity::parse("high"), Some(Severity::High));
        assert_eq!(Severity::parse("med"), Some(Severity::Medium));
        assert_eq!(Severity::parse("P3"), Some(Severity::Low));
        assert_eq!(Severity::parse("urgent"), None);
    }

    #[test]
    fn generates_reviewable_bug_report_with_redaction() {
        let report = format_bug_report(&BugReportInput {
            title: "Sample glitch".into(),
            severity: Severity::Medium,
            description: "Attempted with password=leakme".into(),
            steps: "1. Open Settings\n2. Switch theme".into(),
            expected: "Theme changes".into(),
            actual: "Clipped label".into(),
            include_diagnostics: true,
            include_logs: false,
        });
        assert!(report.contains("REVIEW BEFORE SHARING"));
        assert!(report.contains("Severity:** Medium"));
        assert!(!report.contains("leakme"));
        assert!(report.contains("[REDACTED]"));
    }
}
