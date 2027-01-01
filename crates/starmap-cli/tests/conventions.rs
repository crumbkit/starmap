//! Structural CLI convention tests for `starmap`, powered by `crumbkit-test`.

#![cfg(test)]

use clap::CommandFactory as _;
use starmap_cli::{Cli, TOOL};

#[test]
fn cli_conventions_hold() {
    crumbkit_test::check_cli(&Cli::command(), &TOOL);
}

#[test]
fn embedded_skill_commands_parse() {
    crumbkit_test::check_skill(&Cli::command(), include_str!("../skill/SKILL.md"));
}

#[test]
fn the_root_help_lists_the_commands_under_six_goal_headings_in_order() {
    let goals: Vec<(&str, &[&str])> = TOOL
        .get_help()
        .get_groups()
        .iter()
        .filter(|group| group.path().is_empty())
        .flat_map(|group| group.goals())
        .map(|goal| (goal.heading(), goal.commands()))
        .collect();
    assert_eq!(
        goals,
        [
            (
                "Write and check starmap.toml",
                &["init", "check", "verify"][..],
            ),
            ("Run a program with its environment", &["run"][..]),
            ("Read the variables", &["explain", "diff"][..]),
            ("Explore commands", &["commands", "schemas"][..]),
            ("Install starmap's skill", &["skills"][..]),
            ("Set up shell completion", &["completion"][..]),
        ]
    );
}
