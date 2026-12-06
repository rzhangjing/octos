//! `ew_gis_test`: a package-level, public-API test bench for `ew_gis`.
//!
//! This crate is intentionally independent of GPUI and of the desktop host.
//! It exposes:
//!
//! * [`Case`] / [`Category`] metadata for every public-API scenario;
//! * [`run_all`] / [`run_category`] / [`assert_all`] runners;
//! * [`SuiteReport`] with per-check pass/fail detail and timings.
//!
//! The desktop UI in `ewfuse` is a thin adapter over this crate. CI can use the
//! same package without linking a windowing system:
//!
//! ```no_run
//! let report = ew_gis_test::run_all(&ew_gis_test::Settings::default());
//! assert_eq!(report.failed(), 0);
//! ```

pub mod fixtures;
pub mod forms;
pub mod harness;
pub mod preview;
pub mod suites;

pub use forms::{
    ChoiceOption, ElementPage, FieldKind, FieldSpec, FormState, SectionSpec, element_page,
    element_pages,
};
pub use harness::{
    Case, CaseOutcome, CaseResult, Category, Check, Run, Settings, SuiteReport, assert_all,
    run_all, run_case, run_category,
};
pub use preview::preview_elements;

/// Return every registered case in display order.
pub fn all_cases() -> Vec<Case> {
    suites::all()
}

/// Number of registered cases.
pub fn case_count() -> usize {
    all_cases().len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_public_api_case_passes() {
        let settings = Settings::default();
        let report = run_all(&settings);
        let failures: Vec<_> = report
            .outcomes
            .iter()
            .filter(|outcome| !outcome.ok())
            .map(|outcome| {
                format!(
                    "{} ({}): panic={:?}, failed_checks={:?}",
                    outcome.id,
                    outcome.name,
                    outcome.panic,
                    outcome
                        .result
                        .checks
                        .iter()
                        .filter(|check| !check.passed)
                        .map(|check| format!("{}: {:?}", check.name, check.detail))
                        .collect::<Vec<_>>()
                )
            })
            .collect();
        assert!(
            failures.is_empty(),
            "failed cases:\n{}",
            failures.join("\n")
        );
    }

    #[test]
    fn case_ids_are_unique_and_every_category_has_cases() {
        let cases = all_cases();
        let mut ids = std::collections::HashSet::new();
        for case in &cases {
            assert!(ids.insert(case.id), "duplicate case id {}", case.id);
            assert!(!case.apis.is_empty(), "{} has no api list", case.id);
        }
        for category in Category::ALL {
            assert!(
                cases.iter().any(|case| case.category == category),
                "category {:?} has no cases",
                category
            );
        }
    }
    #[test]
    fn every_element_has_a_detailed_form_page() {
        let pages = element_pages();
        assert_eq!(pages.len(), 12, "one page per plotting element");
        for page in pages {
            assert!(page.sections.len() >= 4, "{} sections", page.title);
            let mut keys = std::collections::HashSet::new();
            for field in page.fields() {
                assert!(
                    keys.insert(field.key.as_str()),
                    "{} duplicate {}",
                    page.title,
                    field.key
                );
                assert!(
                    !field.label.is_empty(),
                    "{} field {}",
                    page.title,
                    field.key
                );
            }
            for required in [
                "count",
                "layout",
                "spacing_m",
                "seed",
                "fill_rgba",
                "stroke_px",
            ] {
                assert!(
                    page.field(required).is_some(),
                    "{} missing {}",
                    page.title,
                    required
                );
            }
            let form = page.defaults();
            let settings = form.to_settings();
            assert_eq!(settings.count, 4);
            assert!(settings.values.contains_key("batch_style"));
        }
    }
    #[test]
    fn every_element_page_builds_a_preview_scene() {
        for page in element_pages() {
            let settings = page.defaults().to_settings();
            let elements = preview_elements(page.category, &settings);
            assert!(
                !elements.is_empty(),
                "{} produced no preview elements",
                page.title
            );
        }
    }
}
