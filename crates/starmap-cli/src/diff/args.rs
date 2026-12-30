//! The arguments of `starmap diff`.

use clap::builder::NonEmptyStringValueParser;
use clap::parser::ValueSource;
use clap::{ArgMatches, Args, Command, FromArgMatches};
use crumbkit::Page;

use super::counts::{PAGE, TEXT_ROWS};
use crate::cli::SpecFile;

/// The arguments of `starmap diff`.
#[derive(Debug, Args)]
pub(crate) struct DiffArgs {
    /// The git revision to compare with, such as main or HEAD~3
    #[arg(value_name = "REVISION", value_parser = NonEmptyStringValueParser::new())]
    pub(crate) revision: String,

    /// The file that holds the spec.
    #[command(flatten)]
    pub(crate) file: SpecFile,

    /// How many changes print. JSON holds up to 1,000 by default, and text
    /// without `--limit` or `--all` prints the changes that fit one screen.
    #[command(flatten)]
    pub(crate) page: DiffPage,
}

/// crumbkit's `--limit` and `--all`, with diff's own number in the help of
/// `--limit`, and whether the caller typed either flag, which [`Page`] does
/// not tell from its default.
#[derive(Debug)]
pub(crate) struct DiffPage {
    /// The page that the flags ask for.
    pub(crate) page: Page<PAGE>,
    /// Whether the command line holds `--limit` or `--all`.
    pub(crate) typed: bool,
}

impl Args for DiffPage {
    fn augment_args(command: Command) -> Command {
        Page::<PAGE>::augment_args(command).mut_arg("limit", |limit| {
            limit.help(format!(
                "Print at most this many rows; without it, text prints at most {TEXT_ROWS}"
            ))
        })
    }

    fn augment_args_for_update(command: Command) -> Command {
        Self::augment_args(command)
    }
}

impl FromArgMatches for DiffPage {
    fn from_arg_matches(matches: &ArgMatches) -> Result<Self, clap::Error> {
        let typed = |id| matches.value_source(id) == Some(ValueSource::CommandLine);
        Ok(Self {
            typed: typed("limit") || typed("all"),
            page: Page::from_arg_matches(matches)?,
        })
    }

    fn update_from_arg_matches(&mut self, matches: &ArgMatches) -> Result<(), clap::Error> {
        *self = Self::from_arg_matches(matches)?;
        Ok(())
    }
}
