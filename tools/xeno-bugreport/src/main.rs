use std::env;
use std::process;

use xeno_bugreport::{
    BugReportInput, Severity, format_bug_report, generate_diagnostics, redact_sensitive,
    write_report_file,
};

fn arg_val(args: &[String], flag: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == flag).map(|w| w[1].clone())
}

fn usage() {
    eprintln!(
        "Usage:\n  \
         xeno-bugreport diagnose [--include-logs] [--out PATH]\n  \
         xeno-bugreport create --title T --severity Critical|High|Medium|Low \
         --description D --steps S --expected E --actual A \
         [--with-diagnostics] [--include-logs] [--out PATH]\n  \
         xeno-bugreport redact-check\n  \
         xeno-bugreport selftest"
    );
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let Some(cmd) = args.get(1).map(|s| s.as_str()) else {
        usage();
        process::exit(2);
    };

    match cmd {
        "diagnose" => {
            let include_logs = args.iter().any(|a| a == "--include-logs");
            let report = generate_diagnostics(include_logs);
            if let Some(out) = arg_val(&args, "--out") {
                if let Err(e) = write_report_file(&out, &report) {
                    eprintln!("DIAGNOSE_ERROR={e}");
                    process::exit(1);
                }
                println!("DIAGNOSE_SAVED={out}");
            } else {
                print!("{report}");
            }
        }
        "create" => {
            let Some(title) = arg_val(&args, "--title") else {
                eprintln!("ERROR: --title is required");
                process::exit(2);
            };
            let sev_raw = arg_val(&args, "--severity").unwrap_or_else(|| "Medium".into());
            let Some(severity) = Severity::parse(&sev_raw) else {
                eprintln!("ERROR: invalid severity '{sev_raw}' (expected Critical|High|Medium|Low)");
                process::exit(2);
            };
            let input = BugReportInput {
                title,
                severity,
                description: arg_val(&args, "--description").unwrap_or_else(|| "n/a".into()),
                steps: arg_val(&args, "--steps").unwrap_or_else(|| "n/a".into()),
                expected: arg_val(&args, "--expected").unwrap_or_else(|| "n/a".into()),
                actual: arg_val(&args, "--actual").unwrap_or_else(|| "n/a".into()),
                include_diagnostics: args.iter().any(|a| a == "--with-diagnostics"),
                include_logs: args.iter().any(|a| a == "--include-logs"),
            };
            let md = format_bug_report(&input);
            if let Some(out) = arg_val(&args, "--out") {
                if let Err(e) = write_report_file(&out, &md) {
                    eprintln!("BUGREPORT_ERROR={e}");
                    process::exit(1);
                }
                println!("BUGREPORT_SAVED={out}");
            } else {
                print!("{md}");
            }
        }
        "redact-check" => {
            let sample = "password=secret\npass_hash=$y$abc$def\n-----BEGIN PRIVATE KEY-----\nXYZ\n-----END PRIVATE KEY-----\nok=1\n";
            let out = redact_sensitive(sample);
            if out.contains("secret") || out.contains("$y$") || out.contains("XYZ") {
                eprintln!("REDACT_CHECK=FAIL");
                process::exit(1);
            }
            println!("REDACT_CHECK=PASS");
        }
        "selftest" => {
            let diag = generate_diagnostics(false);
            let sample = format_bug_report(&BugReportInput {
                title: "Selftest".into(),
                severity: Severity::Low,
                description: "token=secret_tok".into(),
                steps: "n/a".into(),
                expected: "clean".into(),
                actual: "clean".into(),
                include_diagnostics: true,
                include_logs: false,
            });
            let ok = diag.contains("REVIEW BEFORE SHARING")
                && !sample.contains("secret_tok")
                && sample.contains("[REDACTED]");
            if ok {
                println!("BUGREPORT_SELFTEST=PASS");
            } else {
                eprintln!("BUGREPORT_SELFTEST=FAIL");
                process::exit(1);
            }
        }
        _ => {
            usage();
            process::exit(2);
        }
    }
}
