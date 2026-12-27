//! The arguments of `starmap diff`.

use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use crumbkit::Page;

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

    /// How many changes print. Text prints at most 18, so the summary line,
    /// the header, the rows and the count line fit one screen of 22 rows.
    #[command(flatten)]
    pub(crate) page: Page<18>,
}
