//! The arguments of `starmap diff`.

use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use crumbkit::Page;

use super::counts::PAGE;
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
    pub(crate) page: Page<PAGE>,
}
