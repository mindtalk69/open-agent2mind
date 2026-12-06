#[path = "../src/model.rs"]
mod model;

use model::{OrchestratorRule, RuleWhen, rule_matches};

fn design_rules() -> Vec<OrchestratorRule> {
    serde_json::from_str::<serde_json::Value>(include_str!("../samples/orchestrators.json"))
        .and_then(|value| serde_json::from_value(value["rules"].clone()))
        .expect("design rules parse")
}

#[test]
fn design_rules_choose_the_first_matching_profile() {
    let rules = design_rules();
    for (project, task, difficulty, index, profile) in [
        ("sapa-bnn", "ui", "moderate", 0, "codex-lead"),
        ("agent2mind", "ui", "difficult", 1, "agy-ui"),
        ("agent2mind", "docs", "moderate", 2, "sonnet-quick"),
        ("agent2mind", "tests", "moderate", 2, "sonnet-quick"),
        ("agent2mind", "docs", "difficult", 3, "opus-lead"),
        ("unknown", "unknown", "unknown", 3, "opus-lead"),
    ] {
        assert_eq!(rule_matches(&rules, project, task, difficulty), Some(index));
        assert_eq!(rules[index].profile, profile);
    }
}

#[test]
fn unmatched_rules_and_empty_lists_have_no_match() {
    assert_eq!(rule_matches(&[], "", "", ""), None);
    let rules = [OrchestratorRule {
        when: RuleWhen::TaskTypeAndDifficulty(vec!["docs".into()], "moderate".into()),
        profile: "sonnet-quick".into(),
    }];
    assert_eq!(rule_matches(&rules, "", "core", "moderate"), None);
    assert_eq!(rule_matches(&rules, "", "docs", "difficult"), None);
}

#[test]
fn anything_matches_even_before_a_more_specific_rule() {
    let rules = [
        OrchestratorRule {
            when: RuleWhen::Anything,
            profile: "default".into(),
        },
        OrchestratorRule {
            when: RuleWhen::Project("sapa-bnn".into()),
            profile: "specific".into(),
        },
    ];
    assert_eq!(rule_matches(&rules, "sapa-bnn", "ui", "moderate"), Some(0));
}
