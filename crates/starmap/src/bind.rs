//! The binds a variable's source takes: the provider of a provided value,
//! the path template of a setting, the reference of a secret, and the size
//! of a generated value. It also holds the values bound to variables before
//! they are checked.

use std::collections::BTreeMap;
use std::error::Error;
use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use crate::{Name, Secret};

#[cfg(test)]
mod tests;

/// The keys that name a bind's kind in `starmap.toml`. A provided bind's
/// qualifiers may not use them.
pub(crate) const BIND_KINDS: [&str; 3] = ["provided", "path", "one-password"];

/// Whether `text` is not empty, starts with a lower case ASCII letter and
/// holds only lower case ASCII letters, digits and hyphens.
fn is_lower_word(text: &str) -> bool {
    let mut characters = text.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_lowercase())
        && characters.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// The kind of value a provider supplies, written `<host>/<kind>`, such as
/// `multiverse/port`.
///
/// The host and the kind each start with a lower case ASCII letter and hold
/// only lower case ASCII letters, digits and hyphens. [`FromStr`] is the
/// only way to build one.
///
/// ```
/// let kind: starmap::ProviderKind = "multiverse/port".parse()?;
/// assert_eq!(kind.as_str(), "multiverse/port");
/// # Ok::<(), starmap::ProviderKindError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProviderKind(String);

impl ProviderKind {
    /// Returns the kind as `<host>/<kind>`.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for ProviderKind {
    type Err = ProviderKindError;

    /// Accepts `<host>/<kind>`, where each part fits the rule.
    ///
    /// # Errors
    ///
    /// Returns [`ProviderKindError`] when the text does not have exactly one
    /// `/` or a part does not fit the rule.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text.split_once('/') {
            Some((host, kind)) if is_lower_word(host) && is_lower_word(kind) => {
                Ok(Self(text.to_owned()))
            }
            _ => Err(ProviderKindError(())),
        }
    }
}

impl fmt::Display for ProviderKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// The reason text is not a [`ProviderKind`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderKindError(());

impl fmt::Display for ProviderKindError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(
            "a provider kind is written <host>/<kind>, and each part starts with a lower case \
             letter and holds only lower case letters, digits and hyphens",
        )
    }
}

impl Error for ProviderKindError {}

/// A provided bind: the kind of value a provider supplies, and the
/// qualifiers that tell the provider which value, such as
/// `process = "api"`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProvidedRef {
    kind: ProviderKind,
    qualifiers: BTreeMap<String, String>,
}

impl ProvidedRef {
    /// Builds the bind of `kind` with `qualifiers`. A qualifier's name
    /// starts with a lower case ASCII letter, holds only lower case ASCII
    /// letters, digits and hyphens, and is not `provided`, `path` or
    /// `one-password`, which name a bind's kind.
    ///
    /// # Errors
    ///
    /// Returns [`QualifierError`] for the first qualifier whose name breaks
    /// the rule.
    pub fn new(
        kind: ProviderKind,
        qualifiers: BTreeMap<String, String>,
    ) -> Result<Self, QualifierError> {
        if let Some(key) = qualifiers
            .keys()
            .find(|key| BIND_KINDS.contains(&key.as_str()) || !is_lower_word(key))
        {
            return Err(QualifierError { key: key.clone() });
        }
        Ok(Self { kind, qualifiers })
    }

    /// Returns the kind of value the provider supplies.
    #[must_use]
    pub fn kind(&self) -> &ProviderKind {
        &self.kind
    }

    /// Returns the value of the qualifier `key`, if the bind has it.
    #[must_use]
    pub fn qualifier(&self, key: &str) -> Option<&str> {
        self.qualifiers.get(key).map(String::as_str)
    }

    /// Returns each qualifier's name and value, in name order.
    pub fn qualifiers(&self) -> impl Iterator<Item = (&str, &str)> {
        self.qualifiers
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
    }
}

/// The reason a qualifier's name does not fit a [`ProvidedRef`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QualifierError {
    key: String,
}

impl fmt::Display for QualifierError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "a provided bind has the qualifier {:?}, and a qualifier's name starts with a lower \
             case letter, holds only lower case letters, digits and hyphens, and is not \
             provided, path or one-password",
            self.key
        )
    }
}

impl Error for QualifierError {}

/// A place that a path template names, which the host fills in when it
/// resolves the template.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Placeholder {
    /// `{workspace}`: the directory of the workspace the app runs in.
    Workspace,
    /// `{checkout}`: the app's checkout.
    Checkout,
    /// `{home}`: the home directory of the person who runs the app.
    Home,
}

impl Placeholder {
    /// Returns the placeholder that `name` names, without its braces.
    fn named(name: &str) -> Option<Self> {
        match name {
            "workspace" => Some(Self::Workspace),
            "checkout" => Some(Self::Checkout),
            "home" => Some(Self::Home),
            _ => None,
        }
    }
}

impl fmt::Display for Placeholder {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Workspace => "{workspace}",
            Self::Checkout => "{checkout}",
            Self::Home => "{home}",
        })
    }
}

/// A place that has no directory: the placeholder this holds. A path
/// template that uses the placeholder cannot be filled, and
/// [`PathTemplate::fill`] returns it. A host also returns it for a
/// generated value, which needs the `{workspace}` place to name the value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoPlace(pub Placeholder);

impl fmt::Display for NoPlace {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} has no directory", self.0)
    }
}

impl Error for NoPlace {}

/// The path template of a setting's path bind, such as
/// `{workspace}/books.db`.
///
/// A template is not empty, and each `{` opens one of the placeholders
/// `{workspace}`, `{checkout}` and `{home}`. A brace outside a placeholder
/// is refused, so a template has no other braces. [`FromStr`] is the only
/// way to build one.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PathTemplate(String);

impl PathTemplate {
    /// Returns the template as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns the placeholders the template names, in order.
    pub fn placeholders(&self) -> impl Iterator<Item = Placeholder> + '_ {
        self.pieces().filter_map(|(placeholder, _)| placeholder)
    }

    /// Returns the path the template names when `place` gives the
    /// directory of each placeholder. The rest of the template is kept as
    /// it is written.
    ///
    /// ```
    /// use std::path::{Path, PathBuf};
    ///
    /// let template: starmap::PathTemplate = "{checkout}/books.db".parse()?;
    /// let path = template.fill(|_| Some(Path::new("/src/shelf")));
    /// assert_eq!(path, Ok(PathBuf::from("/src/shelf/books.db")));
    /// # Ok::<(), starmap::PathTemplateError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns [`NoPlace`] with the first placeholder for which `place`
    /// gives no directory.
    pub fn fill<'p>(
        &self,
        mut place: impl FnMut(Placeholder) -> Option<&'p Path>,
    ) -> Result<PathBuf, NoPlace> {
        self.pieces()
            .try_fold(OsString::new(), |mut path, (placeholder, text)| {
                if let Some(placeholder) = placeholder {
                    path.push(place(placeholder).ok_or(NoPlace(placeholder))?);
                }
                path.push(text);
                Ok(path)
            })
            .map(PathBuf::from)
    }

    /// Returns each piece of the template in order: the text before the
    /// first placeholder, then each placeholder with the text that follows
    /// it. [`FromStr`] has checked that every `{` opens a known
    /// placeholder that `}` closes.
    fn pieces(&self) -> impl Iterator<Item = (Option<Placeholder>, &str)> + '_ {
        let mut pieces = self.0.split('{');
        let before = pieces.next().unwrap_or_default();
        let rest = pieces.filter_map(|piece| {
            let (name, after) = piece.split_once('}')?;
            Some((Some(Placeholder::named(name)?), after))
        });
        std::iter::once((None, before)).chain(rest)
    }
}

impl FromStr for PathTemplate {
    type Err = PathTemplateError;

    /// Accepts text that is not empty and whose braces each belong to one
    /// of the three placeholders.
    ///
    /// # Errors
    ///
    /// Returns [`PathTemplateError`] for empty text, an unknown placeholder,
    /// or a brace outside a placeholder.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        if text.is_empty() {
            return Err(PathTemplateError::Empty);
        }
        let mut pieces = text.split('{');
        // The text before the first `{` holds no placeholder.
        if pieces.next().is_some_and(|before| before.contains('}')) {
            return Err(PathTemplateError::Brace);
        }
        for piece in pieces {
            let Some((name, after)) = piece.split_once('}') else {
                return Err(PathTemplateError::Brace);
            };
            if after.contains('}') {
                return Err(PathTemplateError::Brace);
            }
            if Placeholder::named(name).is_none() {
                return Err(PathTemplateError::UnknownPlaceholder {
                    name: name.to_owned(),
                });
            }
        }
        Ok(Self(text.to_owned()))
    }
}

impl fmt::Display for PathTemplate {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// The reason text is not a [`PathTemplate`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PathTemplateError {
    /// The text is empty.
    Empty,
    /// A pair of braces names something other than `workspace`,
    /// `checkout` and `home`.
    UnknownPlaceholder {
        /// The text between the braces.
        name: String,
    },
    /// A `{` has no `}` before the next `{` or the end, or a `}` has no
    /// `{` before it.
    Brace,
}

impl fmt::Display for PathTemplateError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => formatter.write_str("a path template is empty"),
            Self::UnknownPlaceholder { name } => write!(
                formatter,
                "a path template names the placeholder {{{name}}}, and the placeholders are \
                 {{workspace}}, {{checkout}} and {{home}}"
            ),
            Self::Brace => formatter.write_str(
                "a path template has a brace outside {workspace}, {checkout} and {home}",
            ),
        }
    }
}

impl Error for PathTemplateError {}

/// The reference a secret's bind names, which a resolver reads the
/// secret's value from.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SecretRef {
    /// A 1Password secret reference.
    OnePassword(OnePasswordRef),
}

/// A secret variable's bind: the reference a resolver reads the value
/// from, and whether a cache of resolved values may keep the value.
///
/// ```
/// use starmap::{Cache, SecretBind, SecretRef};
///
/// let reference = SecretRef::OnePassword("op://Personal/shelf mirror/token".parse()?);
/// let bind = SecretBind::new(reference, Cache::Never);
/// assert_eq!(bind.cache(), Cache::Never);
/// # Ok::<(), starmap::OnePasswordRefError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SecretBind {
    reference: SecretRef,
    cache: Cache,
}

impl SecretBind {
    /// Returns the bind of `reference`, whose value a cache may keep when
    /// `cache` allows it.
    #[must_use]
    pub fn new(reference: SecretRef, cache: Cache) -> Self {
        Self { reference, cache }
    }

    /// Returns the reference a resolver reads the value from.
    #[must_use]
    pub fn reference(&self) -> &SecretRef {
        &self.reference
    }

    /// Returns whether a cache of resolved values may keep the value.
    #[must_use]
    pub fn cache(&self) -> Cache {
        self.cache
    }
}

/// Whether a cache of resolved values, such as a per-user agent that
/// keeps 1Password values in memory, may keep a secret's value. A
/// `starmap.toml` writes `cache = false` on a one-password bind for
/// [`Cache::Never`], and a bind without `cache` is [`Cache::Allowed`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Cache {
    /// A cache may keep the value.
    Allowed,
    /// No cache may keep the value, so each resolution reads it from its
    /// store.
    Never,
}

/// A 1Password secret reference, written
/// `op://<vault>/<item>[/<section>]/<field>`.
///
/// Each part is not empty and holds no `/` and no control character. A
/// part may hold spaces, as 1Password's names do. [`FromStr`] is the only
/// way to build one.
///
/// ```
/// let reference: starmap::OnePasswordRef = "op://Personal/shelf mirror/token".parse()?;
/// assert_eq!(reference.as_str(), "op://Personal/shelf mirror/token");
/// # Ok::<(), starmap::OnePasswordRefError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OnePasswordRef(String);

impl OnePasswordRef {
    /// Returns the reference as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for OnePasswordRef {
    type Err = OnePasswordRefError;

    /// Accepts `op://` followed by three or four parts separated by `/`,
    /// each not empty and without a control character.
    ///
    /// # Errors
    ///
    /// Returns [`OnePasswordRefError`] for any other text.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let Some(rest) = text.strip_prefix("op://") else {
            return Err(OnePasswordRefError(Malformed::Scheme));
        };
        let parts: Vec<&str> = rest.split('/').collect();
        if !(3..=4).contains(&parts.len()) {
            return Err(OnePasswordRefError(Malformed::Parts(parts.len())));
        }
        if parts.iter().any(|part| part.is_empty()) {
            return Err(OnePasswordRefError(Malformed::EmptyPart));
        }
        if parts.iter().any(|part| part.chars().any(char::is_control)) {
            return Err(OnePasswordRefError(Malformed::Control));
        }
        Ok(Self(text.to_owned()))
    }
}

impl fmt::Display for OnePasswordRef {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// The reason text is not a [`OnePasswordRef`]. It says what is wrong with
/// the text and never holds the text, because a reference names a vault,
/// an item and a field that a message must not reveal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OnePasswordRefError(Malformed);

/// What is wrong with text that is not a [`OnePasswordRef`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Malformed {
    /// The text does not start with `op://`.
    Scheme,
    /// The text has this many parts after `op://`, which is not 3 or 4.
    Parts(usize),
    /// A part is empty.
    EmptyPart,
    /// A part holds a control character.
    Control,
}

impl fmt::Display for OnePasswordRefError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Malformed::Scheme => formatter.write_str("the reference does not start with op://")?,
            Malformed::Parts(1) => formatter.write_str("the reference has 1 part after op://")?,
            Malformed::Parts(count) => {
                write!(formatter, "the reference has {count} parts after op://")?;
            }
            Malformed::EmptyPart => formatter.write_str("the reference has an empty part")?,
            Malformed::Control => formatter.write_str("the reference has a control character")?,
        }
        formatter.write_str(
            ", and a 1password reference is op://vault/item/field or \
             op://vault/item/section/field",
        )
    }
}

impl Error for OnePasswordRefError {}

/// A number of bytes from 1 to 1024. It is the length of a bytes type
/// after decoding, and the number of random bytes in a generated value,
/// which runs from 16 to 1024.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ByteCount(u16);

impl ByteCount {
    /// The fewest bytes a count may have.
    pub const MIN: u16 = 1;
    /// The fewest bytes a generated value may have.
    pub const GENERATED_MIN: u16 = 16;
    /// The most bytes a count may have.
    pub const MAX: u16 = 1024;
    /// The size of a generated value whose variable does not set `bytes`.
    pub const DEFAULT: Self = Self(32);

    /// Builds the count of `bytes` bytes.
    ///
    /// # Errors
    ///
    /// Returns [`BytesError`] when `bytes` lies outside 1 to 1024.
    pub fn new(bytes: u16) -> Result<Self, BytesError> {
        Self::within(bytes, Self::MIN)
    }

    /// Builds the size of a generated value of `bytes` bytes.
    ///
    /// # Errors
    ///
    /// Returns [`BytesError`] when `bytes` lies outside 16 to 1024.
    pub fn generated(bytes: u16) -> Result<Self, BytesError> {
        Self::within(bytes, Self::GENERATED_MIN)
    }

    /// Builds the count of `bytes` bytes when it lies from `min` to
    /// [`ByteCount::MAX`].
    fn within(bytes: u16, min: u16) -> Result<Self, BytesError> {
        if (min..=Self::MAX).contains(&bytes) {
            Ok(Self(bytes))
        } else {
            Err(BytesError { min })
        }
    }

    /// Returns the number of bytes.
    #[must_use]
    pub fn get(self) -> u16 {
        self.0
    }
}

impl Default for ByteCount {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl fmt::Display for ByteCount {
    /// Writes the count with its unit, such as `1 byte` or `32 bytes`.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let unit = if self.0 == 1 { "byte" } else { "bytes" };
        write!(formatter, "{} {unit}", self.0)
    }
}

/// The reason a number is not a [`ByteCount`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BytesError {
    /// The fewest bytes the count takes: [`ByteCount::MIN`], or
    /// [`ByteCount::GENERATED_MIN`] for a generated value.
    min: u16,
}

impl fmt::Display for BytesError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = if self.min == ByteCount::GENERATED_MIN {
            "a generated value takes"
        } else {
            "a byte length runs"
        };
        write!(
            formatter,
            "{what} from {} to {} bytes",
            self.min,
            ByteCount::MAX
        )
    }
}

impl Error for BytesError {}

/// The values bound to variables by name, before they are checked against
/// a spec. [`capture`](crate::capture) builds them from an environment, and
/// a host builds them from what it resolves.
#[derive(Debug, Default)]
pub struct Bindings(BTreeMap<Name, Bound>);

impl Bindings {
    /// Returns bindings that bind no variable.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Binds `name` to `bound`, replacing any value bound to it before.
    pub fn bind(&mut self, name: Name, bound: Bound) {
        self.0.insert(name, bound);
    }

    /// Returns the value bound to `name`, if there is one.
    #[must_use]
    pub fn get(&self, name: &Name) -> Option<&Bound> {
        self.0.get(name)
    }

    /// Returns each bound name with its value, in name order.
    pub fn iter(&self) -> impl Iterator<Item = (&Name, &Bound)> {
        self.0.iter()
    }
}

/// A value bound to one variable. [`check`](crate::check) refuses a
/// plain value bound to a withheld variable, and a secret or a
/// [`Bound::NotUnicode`] bound to a shown one.
#[derive(Debug)]
#[non_exhaustive]
pub enum Bound {
    /// A value that may be shown, as the environment holds it.
    Plain(OsString),
    /// A withheld value.
    Secret(Secret),
    /// A withheld value that is not Unicode, which a [`Secret`]
    /// cannot hold. [`check`](crate::check) refuses it. The variant exists
    /// so that the refusal says the variable is set with a value it cannot
    /// take, where leaving the variable unbound would report it as
    /// missing.
    NotUnicode,
}
