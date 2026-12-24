//! The parser of `starmap.toml`. It reads the text once into the spec's
//! types (BASE-32), builds each value through its checking constructor
//! (BASE-42), and collects every problem it finds before it returns.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fmt::Display;
use std::ops::Range;

use toml_edit::{Document, Item, Key, TableLike};

use super::{
    EMPTY_WORDS, ENCODING_WORDS, Empty, SHOW_WORDS, SOURCE_WORDS, Show, Source, SourceKind, Spec,
    SpecError, SpecProblem, SpecProblemKind as Kind, TYPE_WORDS, UNSET_WORDS, Unset, UnsetRule,
    Variable, word_of,
};
use crate::bind::BIND_KINDS;
use crate::{
    ByteRule, Cache, Encoding, IntegerRange, Name, OnePasswordRef, PathTemplate, PathTemplateError,
    Pattern, ProvidedRef, ProviderKind, SecretBind, SecretRef, Type, Value,
};

mod bytes;
mod enumerations;
mod families;
mod groups;
mod lists;
mod mode;
mod pointer;
mod secret;
mod tool;

use lists::list;
pub(super) use pointer::parse_pointer;

/// The keys of the file's top-level table.
const ROOT_FIELDS: &[&str] = &[
    "mode",
    "enumerations",
    "groups",
    "families",
    "variables",
    "tool",
];
/// The keys of a variable's table.
const VARIABLE_FIELDS: &[&str] = &[
    "purpose", "effect", "check", "type", "presence", "empty", "unset", "show", "source", "bind",
    "bytes", "tool",
];
/// What an effect sentence says, as a refusal of one names it.
const EFFECT_SAYS: &str = "what the application does when the variable is unset";
/// What a check sentence says, as a refusal of one names it.
const CHECK_SAYS: &str = "what the application's own code checks of the value";
/// The keys of a type table.
const TYPE_TABLES: &[&str] = &[
    "path",
    "integer",
    "enumeration",
    "string",
    "url",
    "bytes",
    "boolean",
];
/// The keys of an unset table.
const UNSET_FIELDS: &[&str] = &["local", "default", "production"];

/// Parses `text` into a spec, or returns every problem it holds.
pub(super) fn parse(text: &str) -> Result<Spec, SpecError> {
    let mut parser = Parser::default();
    let spec = parser.document(text);
    if parser.problems.is_empty() {
        Ok(spec)
    } else {
        Err(SpecError::new(parser.problems, parser.references))
    }
}

impl SourceKind {
    /// Returns the rule for the binds this source takes.
    fn bind_rule(self) -> &'static str {
        match self {
            Self::Setting => "a setting takes only a path bind",
            Self::Secret => "a secret takes only a one-password bind",
            Self::Generated => "a generated variable takes no bind",
            Self::Inherited => "an inherited variable takes no bind",
            Self::Provided => "a provided variable takes only a provided bind",
        }
    }
}

/// A parsed bind, before it is merged with the source.
enum Bind {
    Provided(ProvidedRef),
    Path(PathTemplate),
    OnePassword(OnePasswordRef, Cache),
}

impl Bind {
    /// Returns the key that names the bind's kind.
    fn kind(&self) -> &'static str {
        match self {
            Self::Provided(_) => "provided",
            Self::Path(_) => "path",
            Self::OnePassword(..) => "one-password",
        }
    }
}

/// Returns the span of `range`, or the empty span at the start of the text
/// when the parser has no position.
fn span(range: Option<Range<usize>>) -> Range<usize> {
    range.unwrap_or(0..0)
}

/// One key of a table and its item, with the dotted path that names it in
/// messages, such as `variables.SHELF_PORT.type`.
struct Field<'a> {
    path: String,
    key: &'a Key,
    item: &'a Item,
}

impl<'a> Field<'a> {
    /// Returns the span of the key.
    fn key_span(&self) -> Range<usize> {
        span(self.key.span())
    }

    /// Returns the span of the value, or of the key when the value has
    /// none, as a table made of dotted keys has none.
    fn span(&self) -> Range<usize> {
        span(self.item.span().or_else(|| self.key.span()))
    }

    /// Returns the field `name` of `table`, whose path is this field's.
    fn child(&self, table: &'a dyn TableLike, name: &str) -> Option<Self> {
        let (key, item) = table.get_key_value(name)?;
        Some(Self {
            path: format!("{}.{name}", self.path),
            key,
            item,
        })
    }
}

/// The parser's state: the problems it has found so far, the
/// enumerations the file declares, which a variable's type may name, the
/// span of each secret reference it has read, and the offset of each
/// line's first byte.
#[derive(Default)]
struct Parser {
    problems: Vec<SpecProblem>,
    enumerations: enumerations::Declared,
    references: Vec<Range<usize>>,
    line_starts: Vec<usize>,
}

impl Parser {
    /// Records a problem.
    fn report(&mut self, span: Range<usize>, kind: Kind, message: String) {
        self.problems.push(SpecProblem {
            span,
            kind,
            message,
        });
    }

    /// Parses the whole file. The spec it returns holds every part that
    /// parsed, and it is the result only when no problem was reported.
    fn document(&mut self, text: &str) -> Spec {
        let mut spec = Spec {
            mode: None,
            enumerations: Vec::new(),
            groups: Vec::new(),
            families: Vec::new(),
            variables: Vec::new(),
            tools: Vec::new(),
        };
        self.line_starts = secret::line_starts(text);
        let Some(document) = self.toml(text) else {
            return spec;
        };
        let root = document.as_table();
        if let Some(field) = root_field(root, "spec") {
            self.points(root, &field);
            return spec;
        }
        self.known(root, "", ROOT_FIELDS);
        if let Some(field) = root_field(root, "enumerations") {
            self.enumerations = self.enumerations(&field);
            spec.enumerations = self.enumerations.values().flatten().cloned().collect();
        }
        if let Some(field) = root_field(root, "families") {
            spec.families = self.families(&field);
        }
        let mut declared = Vec::new();
        if let Some(field) = root_field(root, "variables")
            && let Some(table) = self.table(&field)
        {
            for (key, item) in entries(table) {
                let field = Field {
                    path: format!("variables.{}", key.get()),
                    key,
                    item,
                };
                let name = self.name(&field);
                let (kind, variable) = self.variable(&field, VARIABLE_FIELDS);
                self.not_a_member(&field, name.as_ref(), &spec.families);
                if let Some(name) = name {
                    declared.push((name.clone(), kind));
                    if let Some(variable) = variable {
                        spec.variables.push((name, variable));
                    }
                }
            }
        }
        if let Some(field) = root_field(root, "mode") {
            spec.mode = self.mode(&field, &declared, &spec.variables);
        }
        if let Some(field) = root_field(root, "groups") {
            spec.groups = self.groups(&field, &declared, &spec.variables, &spec.families);
        }
        if let Some(field) = root_field(root, "tool") {
            spec.tools = self.tools(&field).unwrap_or_default();
        }
        spec
    }

    /// Returns the TOML document of `text`, or reports that the text is
    /// over [`Spec::MAX_BYTES`] or is not TOML.
    fn toml<'t>(&mut self, text: &'t str) -> Option<Document<&'t str>> {
        if text.len() > Spec::MAX_BYTES {
            let message = format!(
                "the file has {} bytes, and the limit is {} bytes",
                text.len(),
                Spec::MAX_BYTES
            );
            self.report(0..0, Kind::TooLarge, message);
            return None;
        }
        match Document::parse(text) {
            Ok(document) => Some(document),
            Err(error) => {
                // BASE-37: the message copies toml_edit's text and drops the
                // error itself. A typed detail on SpecProblem replaces it if
                // a caller needs the cause.
                let message = format!("the file is not valid toml: {}", error.message().trim());
                self.report(span(error.span()), Kind::Syntax, message);
                None
            }
        }
    }

    /// Reports each key of `table` that is not in `known`. `path` is the
    /// table's dotted path, which is empty for the file's top level.
    fn known(&mut self, table: &dyn TableLike, path: &str, known: &[&str]) {
        let owner = if path.is_empty() {
            "the file".to_owned()
        } else {
            format!("`{path}`")
        };
        for (key, _) in entries(table) {
            if !known.contains(&key.get()) {
                let message = format!(
                    "{owner} has the field `{}`, and it takes {}",
                    key.get(),
                    list(known, "")
                );
                self.report(span(key.span()), Kind::UnknownField, message);
            }
        }
    }

    /// Returns the field `name` of `table`, or reports that it is missing
    /// from the table that `owner` is.
    fn required<'a>(
        &mut self,
        owner: &Field<'a>,
        table: &'a dyn TableLike,
        name: &str,
    ) -> Option<Field<'a>> {
        let field = owner.child(table, name);
        if field.is_none() {
            let message = format!("`{}` has no `{name}` field, and it needs one", owner.path);
            self.report(owner.key_span(), Kind::MissingField, message);
        }
        field
    }

    /// Returns the field's value as a table, or reports what it is.
    fn table<'a>(&mut self, field: &Field<'a>) -> Option<&'a dyn TableLike> {
        let table = field.item.as_table_like();
        if table.is_none() {
            self.wrong_type(field, "a table");
        }
        table
    }

    /// Returns the field's value as text, or reports what it is.
    fn string<'a>(&mut self, field: &Field<'a>) -> Option<&'a str> {
        let text = field.item.as_str();
        if text.is_none() {
            self.wrong_type(field, "text");
        }
        text
    }

    /// Reports that the field's value has the wrong TOML type, and that it
    /// takes `wanted`.
    fn wrong_type(&mut self, field: &Field<'_>, wanted: &str) {
        let message = format!(
            "`{}` is a toml {}, and it takes {wanted}",
            field.path,
            field.item.type_name()
        );
        self.report(field.span(), Kind::BadValue, message);
    }

    /// Returns the field's text, or reports it when it is not text or still
    /// ends in the `?` that `starmap init` wrote.
    fn confirmed<'a>(&mut self, field: &Field<'a>) -> Option<&'a str> {
        let text = self.string(field)?;
        if text.ends_with('?') {
            let message = format!(
                "`{}` is {text:?}, which still ends in the ? that starmap init wrote",
                field.path
            );
            self.report(field.span(), Kind::Guess, message);
            return None;
        }
        Some(text)
    }

    /// Returns the value that the field's word names in `words`, or reports
    /// a guess or a word that is not listed.
    fn word<T: Clone>(&mut self, field: &Field<'_>, words: &[(&str, T)]) -> Option<T> {
        let text = self.confirmed(field)?;
        let found = words.iter().find(|(word, _)| *word == text);
        if found.is_none() {
            let names: Vec<&str> = words.iter().map(|(word, _)| *word).collect();
            let message = format!(
                "`{}` is {text:?}, and it takes one of {}",
                field.path,
                list(&names, "\"")
            );
            self.report(field.span(), Kind::BadValue, message);
        }
        found.map(|(_, value)| value.clone())
    }

    /// Returns the value of a checking constructor's result, or reports its
    /// refusal at `at`, naming `path` and quoting `text` when it is not
    /// empty.
    fn checked<T, E: Display>(
        &mut self,
        at: Range<usize>,
        path: &str,
        text: &str,
        kind: Kind,
        result: Result<T, E>,
    ) -> Option<T> {
        // BASE-37: the message flattens each constructor's error type to its
        // text and drops the error's source(). A typed detail on SpecProblem
        // replaces this if a caller needs the cause.
        let error = match result {
            Ok(value) => return Some(value),
            Err(error) => error,
        };
        let message = if text.is_empty() {
            format!("`{path}` does not fit, because {error}")
        } else {
            format!("`{path}` is {text:?}, and {error}")
        };
        self.report(at, kind, message);
        None
    }

    /// Returns the variable name that the field's key holds, or reports
    /// why it is not one.
    fn name(&mut self, field: &Field<'_>) -> Option<Name> {
        match field.key.get().parse::<Name>() {
            Ok(name) => Some(name),
            Err(error) => {
                let message = format!("`{}` is not a variable name, because {error}", field.path);
                self.report(field.key_span(), Kind::BadName, message);
                None
            }
        }
    }

    /// Parses one variable's table, or a family's, whose table takes the
    /// `known` keys. It returns the variable's source word, when that
    /// parsed, even when the variable as a whole did not, so that the mode
    /// rule can still be checked against it.
    fn variable(
        &mut self,
        field: &Field<'_>,
        known: &[&str],
    ) -> (Option<SourceKind>, Option<Variable>) {
        let Some(table) = self.table(field) else {
            return (None, None);
        };
        self.known(table, &field.path, known);
        let purpose = self
            .required(field, table, "purpose")
            .and_then(|purpose| self.purpose(&purpose));
        let effect = match field.child(table, "effect") {
            None => Some(None),
            Some(effect) => self.sentence(&effect, "an effect", EFFECT_SAYS).map(Some),
        };
        let check = match field.child(table, "check") {
            None => Some(None),
            Some(check) => self.sentence(&check, "a check", CHECK_SAYS).map(Some),
        };
        let ty = self
            .required(field, table, "type")
            .and_then(|type_field| Some((self.value_type(&type_field)?, type_field)));
        let show = self
            .required(field, table, "show")
            .and_then(|show| Some((self.word(&show, SHOW_WORDS)?, show)));
        let withheld = matches!(show, Some((Show::Withheld, _)));
        let unset = self
            .required(field, table, "unset")
            .and_then(|unset| self.unset(&unset, ty.as_ref().map(|(ty, _)| ty), withheld));
        // A family's keys leave `presence` out, so `known` has reported it.
        let presence = match field.child(table, "presence") {
            Some(presence) if known.contains(&"presence") => {
                self.presence(&presence, ty.as_ref().map(|(ty, _)| ty), unset.as_ref())
            }
            _ => Some(false),
        };
        let empty = match field.child(table, "empty") {
            None => Some(Empty::Unset),
            Some(empty) => self.empty(&empty, presence),
        };
        let kind = self
            .required(field, table, "source")
            .and_then(|source| Some((self.word(&source, SOURCE_WORDS)?, source)));
        let bind = field.child(table, "bind").map(|bind| self.bind(&bind));
        let bytes = field.child(table, "bytes");
        let tools = match field.child(table, "tool") {
            None => Some(Vec::new()),
            Some(tool) => self.tools(&tool),
        };

        if let (Some((Show::Shown, show)), Some((kind, _))) = (&show, &kind)
            && matches!(kind, SourceKind::Secret | SourceKind::Generated)
        {
            let message = format!(
                "`{}` is \"shown\", and a secret or generated variable is withheld",
                show.path
            );
            self.report(show.span(), Kind::ShownSecret, message);
        }
        if let (Some((Show::Withheld, _)), Some((ty, type_field))) = (&show, &ty)
            && !matches!(ty, Type::String { .. } | Type::Bytes(_))
        {
            let message = format!(
                "`{}` is not \"string\" or a bytes type, and a withheld variable has the type \
                 string, with or without a pattern, or bytes",
                type_field.path
            );
            self.report(type_field.span(), Kind::WithheldType, message);
        }
        let rule = match &ty {
            Some((Type::Bytes(rule), type_field)) => Some((*rule, type_field)),
            _ => None,
        };
        let source = kind
            .as_ref()
            .and_then(|(kind, source)| self.source(field, source, *kind, bind, bytes, rule));
        let variable = match (
            purpose, effect, check, ty, presence, empty, unset, show, source, tools,
        ) {
            (
                Some(purpose),
                Some(effect),
                Some(check),
                Some((ty, _)),
                Some(presence),
                Some(empty),
                Some(unset),
                Some((show, _)),
                Some(source),
                Some(tools),
            ) => Some(Variable {
                purpose,
                effect,
                check,
                value_type: ty,
                presence,
                empty,
                unset,
                show,
                source,
                tools,
            }),
            _ => None,
        };
        (kind.map(|(kind, _)| kind), variable)
    }

    /// Parses a variable's `presence` field, and reports a true one beside
    /// a type or an unset rule that it does not go with.
    fn presence(
        &mut self,
        field: &Field<'_>,
        ty: Option<&Type>,
        unset: Option<&UnsetRule>,
    ) -> Option<bool> {
        let Some(presence) = field.item.as_bool() else {
            self.wrong_type(field, "true or false");
            return None;
        };
        let defaults = |unset: &UnsetRule| {
            matches!(unset.local, Unset::Default(_))
                || matches!(unset.production, Unset::Default(_))
        };
        let rule = match (ty, unset) {
            _ if !presence => return Some(false),
            (Some(Type::Boolean { spellings: Some(_) }), _) => {
                "a variable that reads its presence takes any value, so its type declares no \
                 spellings"
            }
            (Some(ty), _) if !matches!(ty, Type::Boolean { .. }) => {
                "only a variable with the type \"boolean\" reads its presence"
            }
            (_, Some(unset)) if defaults(unset) => {
                "a variable that reads its presence is false when it is unset, so it takes no \
                 default"
            }
            _ => return Some(true),
        };
        let message = format!("`{}` is true, and {rule}", field.path);
        self.report(field.span(), Kind::BadValue, message);
        None
    }

    /// Parses a variable's `empty` field, and reports one beside a true
    /// `presence`, because a variable that reads its presence counts an
    /// empty value as set already. `presence` is the parsed `presence`
    /// field, or `None` when it did not parse.
    fn empty(&mut self, field: &Field<'_>, presence: Option<bool>) -> Option<Empty> {
        let empty = self.word(field, EMPTY_WORDS)?;
        if presence == Some(true) {
            let word = word_of(EMPTY_WORDS, &empty);
            let message = format!(
                "`{}` is {word:?}, and a variable that reads its presence already counts an \
                 empty value as set, so it takes no `empty`",
                field.path
            );
            self.report(field.span(), Kind::BadValue, message);
            return None;
        }
        Some(empty)
    }

    /// Parses the purpose sentence.
    fn purpose(&mut self, field: &Field<'_>) -> Option<String> {
        self.sentence(field, "a purpose", "what the variable is for")
    }

    /// Parses a sentence field, which is text that is neither blank nor
    /// the `?` that `starmap init` writes. `noun` names the field, such as
    /// "a purpose", and `says` what its sentence says.
    fn sentence(&mut self, field: &Field<'_>, noun: &str, says: &str) -> Option<String> {
        let text = self.string(field)?;
        let (kind, rule) = if text == "?" {
            (
                Kind::Guess,
                format!("the guess that starmap init wrote, and {noun}"),
            )
        } else if text.trim().is_empty() {
            (Kind::BadValue, format!("which is empty, and {noun}"))
        } else {
            return Some(text.to_owned());
        };
        let message = format!(
            "`{}` is {text:?}, {rule} is one sentence that says {says}",
            field.path
        );
        self.report(field.span(), kind, message);
        None
    }

    /// Parses the `type` field: a word, or a table with one key.
    fn value_type(&mut self, field: &Field<'_>) -> Option<Type> {
        if field.item.is_str() {
            return self.word(field, TYPE_WORDS);
        }
        let table = self.table(field)?;
        self.known(table, &field.path, TYPE_TABLES);
        let named: Vec<&str> = TYPE_TABLES
            .iter()
            .copied()
            .filter(|name| table.contains_key(name))
            .collect();
        match named.as_slice() {
            ["path"] => self.path_type(&field.child(table, "path")?),
            ["integer"] => self.integer_type(&field.child(table, "integer")?),
            ["enumeration"] => self.enumeration_type(&field.child(table, "enumeration")?),
            ["string"] => self.string_type(&field.child(table, "string")?),
            ["bytes"] => self.bytes_type(&field.child(table, "bytes")?),
            ["url"] => self.url_type(&field.child(table, "url")?),
            ["boolean"] => self.boolean_type(&field.child(table, "boolean")?),
            // Each unknown key was reported above.
            [] if !table.is_empty() => None,
            [] => {
                let message = format!(
                    "`{}` is an empty table, and it takes one of {}",
                    field.path,
                    list(TYPE_TABLES, "")
                );
                self.report(field.span(), Kind::MissingField, message);
                None
            }
            _ => {
                let message = format!(
                    "`{}` names {}, and a type names one of them",
                    field.path,
                    list(&named, "")
                );
                self.report(field.span(), Kind::BadValue, message);
                None
            }
        }
    }

    /// Parses `{ path = { absolute = .. } }`.
    fn path_type(&mut self, field: &Field<'_>) -> Option<Type> {
        let table = self.table(field)?;
        self.known(table, &field.path, &["absolute"]);
        let Some(absolute) = field.child(table, "absolute") else {
            return Some(Type::Path { absolute: false });
        };
        let value = absolute.item.as_bool();
        if value.is_none() {
            self.wrong_type(&absolute, "true or false");
        }
        Some(Type::Path { absolute: value? })
    }

    /// Parses `{ string = { pattern = .. } }`, whose pattern is optional.
    fn string_type(&mut self, field: &Field<'_>) -> Option<Type> {
        let table = self.table(field)?;
        self.known(table, &field.path, &["pattern"]);
        let Some(pattern) = field.child(table, "pattern") else {
            return Some(Type::String { pattern: None });
        };
        let text = self.string(&pattern)?;
        let parsed = text.parse::<Pattern>();
        let pattern = self.checked(
            pattern.span(),
            &pattern.path,
            text,
            Kind::BadPattern,
            parsed,
        )?;
        Some(Type::String {
            pattern: Some(pattern),
        })
    }

    /// Parses `{ integer = { min = .., max = .. } }`.
    fn integer_type(&mut self, field: &Field<'_>) -> Option<Type> {
        let table = self.table(field)?;
        self.known(table, &field.path, &["min", "max"]);
        let mut bound = |name: &str| {
            let bound = self.required(field, table, name)?;
            let number = bound.item.as_integer();
            if number.is_none() {
                self.wrong_type(&bound, "a whole number");
            }
            number
        };
        let (min, max) = (bound("min"), bound("max"));
        let (min, max) = (min?, max?);
        let range = IntegerRange::new(min, max).ok();
        if range.is_none() {
            let message = format!(
                "`{}` has the min {min} above the max {max}, and a range runs from its min up \
                 to its max",
                field.path
            );
            self.report(field.span(), Kind::BadRange, message);
        }
        range.map(Type::Integer)
    }

    /// Parses the `unset` field: a word, or a table with `local` or
    /// `default` and an optional `production`. A default is checked against
    /// `ty`, and a variable whose type did not parse gets no rule. A
    /// `withheld` variable's default is refused without being read.
    fn unset(&mut self, field: &Field<'_>, ty: Option<&Type>, withheld: bool) -> Option<UnsetRule> {
        if field.item.is_str() {
            let local = self.word(field, UNSET_WORDS)?;
            return Some(UnsetRule {
                production: local.clone(),
                local,
            });
        }
        let table = self.table(field)?;
        self.known(table, &field.path, UNSET_FIELDS);
        let production = match field.child(table, "production") {
            None => Some(None),
            Some(production) => self.word(&production, UNSET_WORDS).map(Some),
        };
        let local = match (field.child(table, "local"), field.child(table, "default")) {
            (Some(local), None) => self.word(&local, UNSET_WORDS),
            (_, Some(_)) if withheld => {
                // The default is never read, so no message can echo it.
                let message = format!(
                    "`{}` sets a default, and a withheld variable has none, because \
                     `starmap.toml` would hold it in plain text",
                    field.path
                );
                self.report(field.span(), Kind::WithheldDefault, message);
                None
            }
            (None, Some(default)) => {
                let text = default.item.as_str();
                if text.is_none() {
                    self.wrong_type(&default, "text, such as \"20\"");
                }
                self.default_value(&default, text?, ty?).map(Unset::Default)
            }
            (local, _) => {
                let (kind, count) = match local {
                    Some(_) => (Kind::BadValue, "both"),
                    None => (Kind::MissingField, "neither"),
                };
                let message = format!(
                    "`{}` sets {count} local and default, and it takes one of them",
                    field.path
                );
                self.report(field.span(), kind, message);
                None
            }
        };
        let (local, production) = (local?, production?);
        Some(UnsetRule {
            production: production.unwrap_or_else(|| local.clone()),
            local,
        })
    }

    /// Reads a default in the variable's type, or reports why it does not
    /// fit.
    fn default_value(&mut self, field: &Field<'_>, text: &str, ty: &Type) -> Option<Value> {
        let result = match ty.parse(OsStr::new(text)) {
            Ok(Some(value)) => Ok(value),
            Ok(None) => Err("a relative path, and the type takes only an absolute path".to_owned()),
            Err(error) => Err(error.to_string()),
        };
        self.checked(field.span(), &field.path, text, Kind::BadDefault, result)
    }

    /// Parses the `bind` field: a table with exactly one of `provided`,
    /// `path` and `one-password`.
    fn bind(&mut self, field: &Field<'_>) -> Option<(Bind, Range<usize>)> {
        self.keep_references(field);
        let table = self.table(field)?;
        let named: Vec<&str> = BIND_KINDS
            .iter()
            .copied()
            .filter(|name| table.contains_key(name))
            .collect();
        let bind = match named.as_slice() {
            ["provided"] => self.provided(field, table).map(Bind::Provided),
            [kind @ ("path" | "one-password")] => {
                let known: &[&str] = if *kind == "path" {
                    &["path"]
                } else {
                    &["one-password", "cache"]
                };
                self.known(table, &field.path, known);
                let value = field.child(table, kind)?;
                if *kind == "path" {
                    let text = self.confirmed(&value)?;
                    let template = text.parse::<PathTemplate>();
                    let problem = match template {
                        Err(PathTemplateError::Empty) => Kind::BadValue,
                        _ => Kind::UnknownPlaceholder,
                    };
                    // The message leaves the template out, because the
                    // problem's span already points at it and a template
                    // reads as a path that no field of a failure carries.
                    self.checked(value.span(), &value.path, "", problem, template)
                        .map(Bind::Path)
                } else {
                    let text = self.reference_text(&value)?;
                    let cache = self.cache(field, table);
                    let reference = self.one_password(&value, text);
                    Some(Bind::OnePassword(reference?, cache?))
                }
            }
            _ => {
                let named = if named.is_empty() {
                    "no kind of bind".to_owned()
                } else {
                    list(&named, "")
                };
                let message = format!(
                    "`{}` names {named}, and a bind names exactly one of provided, path and \
                     one-password",
                    field.path
                );
                self.report(field.span(), Kind::BadValue, message);
                None
            }
        };
        Some((bind?, field.span()))
    }

    /// Parses the optional `cache` of a one-password bind: `false` for
    /// [`Cache::Never`], and `true` or no `cache` for [`Cache::Allowed`].
    fn cache(&mut self, field: &Field<'_>, table: &dyn TableLike) -> Option<Cache> {
        let Some(cache) = field.child(table, "cache") else {
            return Some(Cache::Allowed);
        };
        let value = cache.item.as_bool();
        if value.is_none() {
            self.wrong_type(&cache, "true or false");
        }
        Some(if value? { Cache::Allowed } else { Cache::Never })
    }

    /// Parses `{ provided = "<host>/<kind>", .. }`, whose other keys are
    /// qualifiers.
    fn provided(&mut self, field: &Field<'_>, table: &dyn TableLike) -> Option<ProvidedRef> {
        let kind_field = field.child(table, "provided")?;
        let kind = self.confirmed(&kind_field).and_then(|text| {
            let kind = text.parse::<ProviderKind>();
            self.checked(
                kind_field.span(),
                &kind_field.path,
                text,
                Kind::BadValue,
                kind,
            )
        });
        let mut qualifiers = BTreeMap::new();
        let mut whole = true;
        for (key, _) in entries(table).filter(|(key, _)| key.get() != "provided") {
            if key.get() == "cache" {
                // `cache` is reserved, so a later release can give provided
                // binds a cache policy without reading an old qualifier.
                let message = format!(
                    "`{}` has the field `cache`, which only a `one-password` bind takes",
                    field.path
                );
                self.report(span(key.span()), Kind::UnknownField, message);
                whole = false;
                continue;
            }
            let Some(qualifier) = field.child(table, key.get()) else {
                continue;
            };
            match self.string(&qualifier) {
                Some(value) => {
                    qualifiers.insert(key.get().to_owned(), value.to_owned());
                }
                None => whole = false,
            }
        }
        let kind = kind?;
        if !whole {
            return None;
        }
        let reference = ProvidedRef::new(kind, qualifiers);
        self.checked(field.span(), &field.path, "", Kind::BadValue, reference)
    }

    /// Merges the source word with its bind and its `bytes`, or reports a
    /// combination the rules forbid (BASE-45). `rule` is the variable's
    /// bytes type and its field, when it has one, which gives a generated
    /// value its length and encoding.
    fn source(
        &mut self,
        variable: &Field<'_>,
        field: &Field<'_>,
        kind: SourceKind,
        bind: Option<Option<(Bind, Range<usize>)>>,
        bytes: Option<Field<'_>>,
        rule: Option<(ByteRule, &Field<'_>)>,
    ) -> Option<Source> {
        let bytes = self.bytes(variable, kind, bytes, rule.is_some());
        let bind = match bind {
            None => None,
            // The bind's own problem was reported.
            Some(None) => return None,
            Some(Some(bind)) => Some(bind),
        };
        let source = match (kind, bind) {
            (SourceKind::Setting, None) => Source::Setting { bind: None },
            (SourceKind::Setting, Some((Bind::Path(template), _))) => Source::Setting {
                bind: Some(template),
            },
            (SourceKind::Secret, None) => Source::Secret { bind: None },
            (SourceKind::Secret, Some((Bind::OnePassword(reference, cache), _))) => {
                Source::Secret {
                    bind: Some(SecretBind::new(SecretRef::OnePassword(reference), cache)),
                }
            }
            (SourceKind::Generated, None) => match rule {
                Some((rule, type_field)) => {
                    let count = self.generated_length(rule, type_field);
                    Source::Generated {
                        bytes: count?,
                        encoding: rule.encoding(),
                    }
                }
                None => Source::Generated {
                    bytes: bytes?.unwrap_or_default(),
                    encoding: Encoding::Base64Url,
                },
            },
            (SourceKind::Inherited, None) => Source::Inherited,
            (SourceKind::Provided, Some((Bind::Provided(reference), _))) => {
                Source::Provided(reference)
            }
            (SourceKind::Provided, None) => {
                let message = format!(
                    "`{}` is \"provided\", and a provided variable needs a provided bind, such \
                     as {{ provided = \"host/kind\" }}",
                    field.path
                );
                self.report(field.span(), Kind::BindMismatch, message);
                return None;
            }
            (kind, Some((bind, at))) => {
                let message = format!(
                    "`{}.bind` is a {} bind, and {}",
                    variable.path,
                    bind.kind(),
                    kind.bind_rule()
                );
                self.report(at, Kind::BindMismatch, message);
                return None;
            }
        };
        bytes?;
        Some(source)
    }
}

/// Returns the top-level field `name`, whose path is its name.
fn root_field<'a>(root: &'a dyn TableLike, name: &str) -> Option<Field<'a>> {
    let (key, item) = root.get_key_value(name)?;
    Some(Field {
        path: name.to_owned(),
        key,
        item,
    })
}

/// Returns each key of `table` with its item, in the file's order.
fn entries(table: &dyn TableLike) -> impl Iterator<Item = (&Key, &Item)> {
    table
        .iter()
        .filter_map(|(name, _)| table.get_key_value(name))
}
