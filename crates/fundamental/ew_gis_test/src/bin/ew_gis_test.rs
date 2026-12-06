//! CI entry point for the `ew_gis_test` package.
//!
//! ```text
//! cargo run -p ew_gis_test
//! cargo run -p ew_gis_test -- --list
//! cargo run -p ew_gis_test -- --category point
//! ```

use ew_gis_test::{
    Category, Settings, all_cases, element_page, element_pages, run_all, run_category,
};

fn main() {
    let mut settings = Settings::default();
    let mut category = None;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--list" => {
                for case in all_cases() {
                    println!(
                        "{:<28} {:<12} {}",
                        case.id,
                        case.category.label(),
                        case.name
                    );
                }
                return;
            }
            "--pages" => {
                for page in element_pages() {
                    println!("{}  ({})", page.title, page.category.label());
                    for section in &page.sections {
                        println!("  {}: {} fields", section.title, section.fields.len());
                        for field in &section.fields {
                            println!("    {:<20} {}", field.key, field.label);
                        }
                    }
                }
                return;
            }
            "--set" => {
                index += 1;
                let Some(pair) = args.get(index) else {
                    eprintln!("--set requires key=value");
                    std::process::exit(2);
                };
                let Some((key, value)) = pair.split_once('=') else {
                    eprintln!("--set requires key=value");
                    std::process::exit(2);
                };
                settings.values.insert(key.to_owned(), value.to_owned());
            }
            "--form" => {
                index += 1;
                let Some(value) = args.get(index) else {
                    eprintln!("--form requires a category name");
                    std::process::exit(2);
                };
                let Some(category) = Category::ALL
                    .into_iter()
                    .find(|candidate| candidate.label() == value.as_str())
                else {
                    eprintln!("unknown category {value:?}");
                    std::process::exit(2);
                };
                if let Some(page) = element_page(category) {
                    for field in page.fields() {
                        settings
                            .values
                            .insert(field.key.clone(), field.default.clone());
                    }
                }
            }
            "--category" => {
                index += 1;
                let Some(value) = args.get(index) else {
                    eprintln!("--category requires a name");
                    std::process::exit(2);
                };
                category = Category::ALL
                    .into_iter()
                    .find(|candidate| candidate.label() == value.as_str());
                if category.is_none() {
                    eprintln!("unknown category {value:?}");
                    std::process::exit(2);
                }
            }
            "--count" => {
                index += 1;
                if let Some(value) = args.get(index).and_then(|value| value.parse().ok()) {
                    settings.count = value;
                }
            }
            "--vertices" => {
                index += 1;
                if let Some(value) = args.get(index).and_then(|value| value.parse().ok()) {
                    settings.vertices = value;
                }
            }
            other => {
                eprintln!("unknown argument {other:?}");
                std::process::exit(2);
            }
        }
        index += 1;
    }

    let report = match category {
        Some(category) => run_category(category, &settings),
        None => run_all(&settings),
    };
    for outcome in &report.outcomes {
        let status = if outcome.ok() { "PASS" } else { "FAIL" };
        println!(
            "{status} {:<28} {:>8.2} ms  {} passed / {} failed",
            outcome.id,
            outcome.duration.as_secs_f64() * 1000.0,
            outcome.passed(),
            outcome.failed()
        );
        if let Some(panic) = &outcome.panic {
            println!("     PANIC: {panic}");
        }
        for check in &outcome.result.checks {
            if !check.passed {
                println!("     FAIL: {}", check.name);
                if let Some(detail) = &check.detail {
                    println!("           {detail}");
                }
            }
        }
    }
    println!(
        "\n{} cases: {} passed, {} failed, {} checks failed",
        report.outcomes.len(),
        report.passed_cases(),
        report.failed_cases(),
        report.failed()
    );
    if report.failed_cases() != 0 || report.failed() != 0 {
        std::process::exit(1);
    }
}
