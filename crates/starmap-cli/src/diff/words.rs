//! The words that `starmap diff` prints for a variable that was added or
//! removed: its type, show and source, without ranges, choices or binds.

use starmap::{Source, Type, Variable};

/// Returns the type, show and source of a variable that was added or
/// removed, such as `port, shown, setting`.
pub(super) fn summary(variable: &Variable) -> String {
    format!(
        "{}, {}, {}",
        type_word(variable.value_type()),
        variable.show(),
        source_word(variable.source())
    )
}

/// Returns the word of a type, such as `integer`, without its range or its
/// choices.
fn type_word(ty: &Type) -> &'static str {
    match ty {
        Type::Path { .. } => "path",
        Type::Port => "port",
        Type::Url { .. } => "url",
        Type::SocketAddress => "ip socket address",
        Type::Boolean { .. } => "boolean",
        Type::Integer(_) => "integer",
        Type::Enumeration(_) => "enumeration",
        Type::String { .. } => "string",
        Type::Bytes(_) => "bytes",
        // A type that a later release of starmap adds.
        _ => "another type",
    }
}

/// Returns the word of a source, such as `secret`, without its bind.
fn source_word(source: &Source) -> &'static str {
    match source {
        Source::Setting { .. } => "setting",
        Source::Secret { .. } => "secret",
        Source::Generated { .. } => "generated",
        Source::Inherited => "inherited",
        Source::Provided(_) => "provided",
        // A source that a later release of starmap adds.
        _ => "another source",
    }
}
