//! `caprica-validate`: command-line front end of the Caprica validator.

use caprica_validator::{apply_sheet, i18n, stamp, validate_i18n_csv, validate_package, Report};
use std::process::ExitCode;

const USAGE: &str = "\
caprica-validate: safety and playability validator for Caprica story packages

USAGE
  caprica-validate <story.caprica.json> [--i18n <sheet.csv>]
  caprica-validate <sheet.csv>
  caprica-validate <story.caprica.json> --hash
  caprica-validate <story.caprica.json> --stamp --out <new.caprica.json>
  caprica-validate <story.caprica.json> --export-i18n <sheet.csv>
  caprica-validate <story.caprica.json> --apply-i18n <sheet.csv> --out <new.caprica.json>
  caprica-validate <story.caprica.json> --embed <demo/index.html>

OPTIONS
  --i18n <sheet.csv>         also validate a localization sheet against the package
  --hash                     print the SHA-256 content address of the package body
  --stamp                    write a copy with the correct content_sha256 (needs --out)
  --export-i18n <sheet.csv>  write the Excel-ready 5-language sheet (UTF-8 with BOM)
  --apply-i18n <sheet.csv>   replace the package strings with a translated sheet (needs --out)
  --embed <index.html>       refresh the package embedded in the web demo
  --out <file>               output path for --stamp and --apply-i18n
  -h, --help                 show this text

EXIT CODES
  0  valid      1  validation failed      2  usage or I/O error
";

const EMBED_OPEN: &str = "<script type=\"application/json\" id=\"caprica-package\">";
const EMBED_CLOSE: &str = "</script>";

#[derive(Default)]
struct Args {
    input: Option<String>,
    i18n: Option<String>,
    export_i18n: Option<String>,
    apply_i18n: Option<String>,
    embed: Option<String>,
    out: Option<String>,
    hash: bool,
    stamp: bool,
}

fn parse_args() -> Result<Option<Args>, String> {
    let mut args = Args::default();
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        let mut value = |name: &str| it.next().ok_or_else(|| format!("{name} needs a path"));
        match arg.as_str() {
            "-h" | "--help" => return Ok(None),
            "--hash" => args.hash = true,
            "--stamp" => args.stamp = true,
            "--i18n" => args.i18n = Some(value("--i18n")?),
            "--export-i18n" => args.export_i18n = Some(value("--export-i18n")?),
            "--apply-i18n" => args.apply_i18n = Some(value("--apply-i18n")?),
            "--embed" => args.embed = Some(value("--embed")?),
            "--out" => args.out = Some(value("--out")?),
            flag if flag.starts_with('-') => return Err(format!("unknown option {flag}")),
            _ if args.input.is_none() => args.input = Some(arg),
            _ => return Err(format!("unexpected argument {arg}")),
        }
    }
    if args.input.is_none() {
        return Ok(None);
    }
    Ok(Some(args))
}

fn read(path: &str) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))
}

fn write(path: &str, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|e| format!("cannot write {path}: {e}"))
}

fn print_report(name: &str, report: &Report) {
    for issue in &report.warnings {
        println!("  warning  {issue}");
    }
    for issue in &report.errors {
        println!("  error    {issue}");
    }
    if report.is_ok() {
        println!("PASS  {name}  ({} warnings)", report.warnings.len());
    } else {
        println!(
            "FAIL  {name}  ({} errors, {} warnings)",
            report.errors.len(),
            report.warnings.len()
        );
    }
}

fn pretty(value: &serde_json::Value) -> Result<String, String> {
    serde_json::to_string_pretty(value)
        .map(|s| s + "\n")
        .map_err(|e| e.to_string())
}

fn run(args: Args) -> Result<bool, String> {
    let input = args.input.unwrap_or_default();
    let source = read(&input)?;

    if input.to_lowercase().ends_with(".csv") {
        let report = validate_i18n_csv(&source, None);
        print_report(&input, &report);
        return Ok(report.is_ok());
    }

    let (report, pkg) = validate_package(&source);

    if args.hash {
        let hash = report.content_sha256.clone().ok_or("the package is not valid JSON")?;
        println!("{hash}");
        return Ok(true);
    }

    if args.stamp {
        let out = args.out.as_deref().ok_or("--stamp needs --out <file>")?;
        let mut value: serde_json::Value =
            serde_json::from_str(source.trim_start_matches(i18n::BOM)).map_err(|e| e.to_string())?;
        stamp(&mut value);
        write(out, &pretty(&value)?)?;
        println!("wrote {out}");
        return Ok(true);
    }

    print_report(&input, &report);
    if let Some(hash) = &report.content_sha256 {
        println!("  content_sha256  {hash}");
    }
    if let Some(proof) = &report.proof {
        println!(
            "  tier-1 proof    {} states explored, {} endings reachable with 0 AI calls",
            proof.states_explored,
            proof.endings_reachable.len()
        );
        for start in &proof.starts {
            println!(
                "    {} -> {} in {} steps: {}",
                start.start,
                start.ending,
                start.witness.len(),
                start.witness.join(" > ")
            );
        }
    }
    let mut ok = report.is_ok();

    if let Some(sheet_path) = &args.i18n {
        let sheet_report = validate_i18n_csv(&read(sheet_path)?, pkg.as_ref());
        print_report(sheet_path, &sheet_report);
        ok &= sheet_report.is_ok();
    }

    if let Some(sheet_path) = &args.apply_i18n {
        let out = args.out.as_deref().ok_or("--apply-i18n needs --out <file>")?;
        let mut sheet_report = Report::default();
        let sheet = i18n::validate_sheet(&read(sheet_path)?, None, &mut sheet_report);
        print_report(sheet_path, &sheet_report);
        let Some(sheet) = sheet.filter(|_| sheet_report.is_ok()) else {
            return Ok(false);
        };
        let value: serde_json::Value =
            serde_json::from_str(source.trim_start_matches(i18n::BOM)).map_err(|e| e.to_string())?;
        let merged = pretty(&apply_sheet(&value, &sheet))?;
        let (merged_report, _) = validate_package(&merged);
        print_report(out, &merged_report);
        if !merged_report.is_ok() {
            return Ok(false);
        }
        write(out, &merged)?;
        println!("wrote {out}");
    }

    // Everything below publishes the package somewhere, so it must be valid.
    if !ok {
        return Ok(false);
    }
    let Some(pkg) = pkg else {
        return Ok(false);
    };

    if let Some(path) = &args.export_i18n {
        write(path, &i18n::export_csv(&pkg))?;
        println!("wrote {path}");
    }

    if let Some(path) = &args.embed {
        let html = read(path)?;
        let start = html
            .find(EMBED_OPEN)
            .ok_or_else(|| format!("{path} has no caprica-package script element"))?
            + EMBED_OPEN.len();
        let end = start
            + html[start..]
                .find(EMBED_CLOSE)
                .ok_or_else(|| format!("{path} has an unterminated caprica-package element"))?;
        // The validated source is embedded as written, so authored key order
        // (stats, clues) is what the player shows. Markup was rejected above.
        let body = source.trim_start_matches(i18n::BOM).trim();
        write(path, &format!("{}\n{}\n{}", &html[..start], body, &html[end..]))?;
        println!("wrote {path}");
    }

    Ok(true)
}

fn main() -> ExitCode {
    let args = match parse_args() {
        Ok(Some(args)) => args,
        Ok(None) => {
            print!("{USAGE}");
            return ExitCode::from(2);
        }
        Err(message) => {
            eprintln!("error: {message}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match run(args) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::from(2)
        }
    }
}
