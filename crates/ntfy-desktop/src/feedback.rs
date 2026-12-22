//! Feedback goes to the public issue forms on GitHub, opened in the browser.

use crate::usage::OS;

const NEW_ISSUE: &str = "https://github.com/alaibe/ntfy-desktop/issues/new";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feedback {
    Problem,
    Feature,
}

impl Feedback {
    /// The form, filled in with the app's version and the system's name, and nothing else.
    pub fn url(self) -> String {
        let template = match self {
            Self::Problem => "bug_report.yml",
            Self::Feature => "feature_request.yml",
        };
        let version = env!("CARGO_PKG_VERSION");
        format!("{NEW_ISSUE}?template={template}&version={version}&platform={OS}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_form_exists_and_has_the_fields_filled_in() {
        for (kind, form) in [
            (
                Feedback::Problem,
                include_str!("../../../.github/ISSUE_TEMPLATE/bug_report.yml"),
            ),
            (
                Feedback::Feature,
                include_str!("../../../.github/ISSUE_TEMPLATE/feature_request.yml"),
            ),
        ] {
            assert!(form.contains("id: version") && form.contains("id: platform"));
            let url = kind.url();
            let version = env!("CARGO_PKG_VERSION");
            assert!(url.ends_with(&format!(".yml&version={version}&platform={OS}")), "{url}");
        }
        assert!(Feedback::Problem.url().contains("template=bug_report.yml&"));
        assert!(Feedback::Feature.url().contains("template=feature_request.yml&"));
    }
}
