//! How a library element is named (F25-03, F25-04, D129, D140; docs/28 §5.1, §6.2): its layer,
//! its identity `<family>/<name>` and its version `MAJOR.MINOR`.
//!
//! It sits below the element's contract and the layers because both read references: the
//! validator checks the ones a manifest's components make, the layers find them.

use std::fmt;

/// Longest family or name of an identity: deep folders hit Windows' `MAX_PATH` (docs/28 §16).
pub const IDENTITY_PART_MAX_CHARS: usize = 40;

/// The three layers, closest first: in a conflict the closest wins (D130).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Layer {
    User,
    Company,
    Official,
}

impl Layer {
    pub const BY_CLOSENESS: [Layer; 3] = [Layer::User, Layer::Company, Layer::Official];

    /// The layer's name in references and in the CLI.
    pub fn name(self) -> &'static str {
        match self {
            Layer::User => "usuario",
            Layer::Company => "empresa",
            Layer::Official => "oficial",
        }
    }

    pub fn from_name(name: &str) -> Option<Layer> {
        Layer::BY_CLOSENESS.into_iter().find(|l| l.name() == name)
    }
}

/// A family or a name of an identity: lowercase letters, digits and dashes.
pub fn is_identity_part(text: &str) -> bool {
    !text.is_empty()
        && text.chars().count() <= IDENTITY_PART_MAX_CHARS
        && text
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// `MAJOR.MINOR` (D140): numbers without leading zeros, compared as numbers (`1.10` > `1.9`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
}

impl Version {
    pub fn parse(text: &str) -> Option<Version> {
        let (major, minor) = text.split_once('.')?;
        Some(Version {
            major: version_number(major)?,
            minor: version_number(minor)?,
        })
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

fn version_number(text: &str) -> Option<u32> {
    let digits = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    let leading_zero = text.len() > 1 && text.starts_with('0');
    if !digits || leading_zero {
        return None;
    }
    text.parse().ok()
}

/// The version a reference asks for: exact (`@1.0`, the plan and the project) or the highest minor
/// of a major (`@1`, only a component inside a manifest; docs/28 §6.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VersionRequest {
    Exact(Version),
    Major(u32),
}

impl fmt::Display for VersionRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VersionRequest::Exact(v) => write!(f, "{v}"),
            VersionRequest::Major(major) => write!(f, "{major}"),
        }
    }
}

/// `[<layer>/]<family>/<name>@<version>`: with a layer it is looked for only there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElementRef {
    pub layer: Option<Layer>,
    pub id: String,
    pub version: VersionRequest,
}

/// What a reference looks like, for the messages that refuse one.
pub const REFERENCE_FORM: &str = "[capa/]familia/nombre@MAYOR[.MENOR]";

impl ElementRef {
    /// `None` when `text` is not a reference ([`REFERENCE_FORM`]).
    pub fn parse(text: &str) -> Option<ElementRef> {
        let (path, version) = text.split_once('@')?;
        let version = match Version::parse(version) {
            Some(exact) => VersionRequest::Exact(exact),
            None => VersionRequest::Major(version_number(version)?),
        };
        let parts: Vec<&str> = path.split('/').collect();
        let (layer, family, name) = match parts.as_slice() {
            [family, name] => (None, *family, *name),
            [layer, family, name] => (Some(Layer::from_name(layer)?), *family, *name),
            _ => return None,
        };
        if !is_identity_part(family) || !is_identity_part(name) {
            return None;
        }
        Some(ElementRef {
            layer,
            id: format!("{family}/{name}"),
            version,
        })
    }
}

impl fmt::Display for ElementRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(layer) = self.layer {
            write!(f, "{}/", layer.name())?;
        }
        write!(f, "{}@{}", self.id, self.version)
    }
}
