//! The points of a survey column by column (F21-06c): coordinates in `f64` as surveyed, the class
//! in one byte, the description as an index into the table of the distinct ones and every point
//! number in one shared text. One `String` per number and per description took ~2 GB at 20 M
//! points; here a point takes 45 bytes plus its number.
//!
//! `redes.topografia/1` is read straight into the columns ([`SurveyPoints`] and [`NumberList`]
//! implement `Deserialize`), with the same errors the derived structs gave.

use std::collections::HashMap;
use std::fmt;

use serde::de::{self, DeserializeSeed, Deserializer, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Serialize, Serializer};

/// What a survey point is for. The class comes from the translation (D18): the app never
/// reclassifies a point.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PointClass {
    #[serde(rename = "terreno")]
    Ground,
    #[serde(rename = "quiebre")]
    Breakline,
    #[serde(rename = "contorno")]
    Boundary,
    #[serde(rename = "excluido")]
    Excluded,
}

impl PointClass {
    pub fn key(self) -> &'static str {
        match self {
            PointClass::Ground => "terreno",
            PointClass::Breakline => "quiebre",
            PointClass::Boundary => "contorno",
            PointClass::Excluded => "excluido",
        }
    }
    pub fn enters_tin(self) -> bool {
        self != PointClass::Excluded
    }
}

/// A chain as the file writes it: the numbers of its points.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileChain {
    #[serde(rename = "descripcion", default)]
    pub description: String,
    #[serde(rename = "puntos")]
    pub points: NumberList,
}

/// How a message names the `k`-th chain of a kind: «quiebre 3 «borde»».
pub(crate) fn chain_name(kind: &str, k: usize, description: &str) -> String {
    if description.is_empty() {
        format!("{kind} {}", k + 1)
    } else {
        format!("{kind} {} «{}»", k + 1, description)
    }
}

/// One survey point, borrowed from its columns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurveyPoint<'a> {
    pub number: &'a str,
    pub e: f64,
    pub n: f64,
    pub z: f64,
    pub description: &'a str,
    pub class: PointClass,
}

/// Strings packed in one text: the point numbers of a survey, or those a chain cites.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NumberList {
    text: String,
    ends: Vec<u64>,
}

impl NumberList {
    pub fn len(&self) -> usize {
        self.ends.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ends.is_empty()
    }

    pub fn get(&self, i: usize) -> &str {
        let start = if i == 0 { 0 } else { self.ends[i - 1] as usize };
        &self.text[start..self.ends[i] as usize]
    }

    pub fn push(&mut self, s: &str) {
        self.text.push_str(s);
        self.close();
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = &str> + '_ {
        (0..self.len()).map(|i| self.get(i))
    }

    /// Ends the string written into `text` since the last one.
    fn close(&mut self) {
        self.ends.push(self.text.len() as u64);
    }

    fn reserve(&mut self, n: usize) {
        self.ends.reserve(n);
    }
}

impl<'a> FromIterator<&'a str> for NumberList {
    fn from_iter<I: IntoIterator<Item = &'a str>>(iter: I) -> NumberList {
        let mut list = NumberList::default();
        for s in iter {
            list.push(s);
        }
        list
    }
}

impl Serialize for NumberList {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(self.iter())
    }
}

impl<'de> Deserialize<'de> for NumberList {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<NumberList, D::Error> {
        struct ListVisitor;
        impl<'de> Visitor<'de> for ListVisitor {
            type Value = NumberList;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a sequence")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<NumberList, A::Error> {
                let mut list = NumberList::default();
                while seq.next_element_seed(AppendText(&mut list.text))?.is_some() {
                    list.close();
                }
                Ok(list)
            }
        }
        d.deserialize_seq(ListVisitor)
    }
}

/// Writes a JSON string into a shared text without a `String` of its own.
struct AppendText<'t>(&'t mut String);

impl<'de> DeserializeSeed<'de> for AppendText<'_> {
    type Value = ();
    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        d.deserialize_str(self)
    }
}

impl<'de> Visitor<'de> for AppendText<'_> {
    type Value = ();
    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a string")
    }
    fn visit_str<E: de::Error>(self, v: &str) -> Result<(), E> {
        self.0.push_str(v);
        Ok(())
    }
}

/// The distinct descriptions in the order they first appear, so equal surveys have equal tables.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct DescriptionTable {
    names: Vec<String>,
    index: HashMap<String, u32>,
}

impl DescriptionTable {
    fn intern(&mut self, s: &str) -> u32 {
        if let Some(&i) = self.index.get(s) {
            return i;
        }
        let i = self.names.len() as u32;
        self.names.push(s.to_string());
        self.index.insert(s.to_string(), i);
        i
    }
}

/// Every point of a survey, in the order of the file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SurveyPoints {
    e: Vec<f64>,
    n: Vec<f64>,
    z: Vec<f64>,
    class: Vec<PointClass>,
    description: Vec<u32>,
    numbers: NumberList,
    descriptions: DescriptionTable,
}

impl SurveyPoints {
    pub fn with_capacity(n: usize) -> SurveyPoints {
        let mut points = SurveyPoints::default();
        points.reserve(n);
        points
    }

    fn reserve(&mut self, n: usize) {
        self.e.reserve(n);
        self.n.reserve(n);
        self.z.reserve(n);
        self.class.reserve(n);
        self.description.reserve(n);
        self.numbers.reserve(n);
    }

    pub fn len(&self) -> usize {
        self.e.len()
    }

    pub fn is_empty(&self) -> bool {
        self.e.is_empty()
    }

    pub fn get(&self, i: usize) -> SurveyPoint<'_> {
        SurveyPoint {
            number: self.numbers.get(i),
            e: self.e[i],
            n: self.n[i],
            z: self.z[i],
            description: &self.descriptions.names[self.description[i] as usize],
            class: self.class[i],
        }
    }

    pub fn number(&self, i: usize) -> &str {
        self.numbers.get(i)
    }

    pub fn class(&self, i: usize) -> PointClass {
        self.class[i]
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = SurveyPoint<'_>> + '_ {
        (0..self.len()).map(|i| self.get(i))
    }

    pub fn push(&mut self, p: SurveyPoint<'_>) {
        self.numbers.push(p.number);
        let description = self.descriptions.intern(p.description);
        self.push_values(p.e, p.n, p.z, description, p.class);
    }

    fn push_values(&mut self, e: f64, n: f64, z: f64, description: u32, class: PointClass) {
        self.e.push(e);
        self.n.push(n);
        self.z.push(z);
        self.description.push(description);
        self.class.push(class);
    }

    /// Moves point `i` in plan (a reprojection, F21-10).
    pub fn set_plan(&mut self, i: usize, e: f64, n: f64) {
        self.e[i] = e;
        self.n[i] = n;
    }

    /// The distinct descriptions, in the order they first appear.
    pub fn descriptions(&self) -> &[String] {
        &self.descriptions.names
    }

    /// The index of point `i`'s description in [`Self::descriptions`].
    pub fn description_index(&self, i: usize) -> u32 {
        self.description[i]
    }

    /// `self`'s points followed by `then`'s (`--agregar`, F21-07).
    pub fn joined(&self, then: &SurveyPoints) -> SurveyPoints {
        let mut out = SurveyPoints::with_capacity(self.len() + then.len());
        for p in self.iter().chain(then.iter()) {
            out.push(p);
        }
        out
    }
}

const POINT_FIELDS: &[&str] = &["numero", "e", "n", "z", "descripcion", "clase"];

enum PointField {
    Number,
    E,
    N,
    Z,
    Description,
    Class,
}

impl<'de> Deserialize<'de> for PointField {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<PointField, D::Error> {
        struct FieldVisitor;
        impl Visitor<'_> for FieldVisitor {
            type Value = PointField;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("field identifier")
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<PointField, E> {
                Ok(match v {
                    "numero" => PointField::Number,
                    "e" => PointField::E,
                    "n" => PointField::N,
                    "z" => PointField::Z,
                    "descripcion" => PointField::Description,
                    "clase" => PointField::Class,
                    other => return Err(de::Error::unknown_field(other, POINT_FIELDS)),
                })
            }
        }
        d.deserialize_identifier(FieldVisitor)
    }
}

impl<'de> Deserialize<'de> for SurveyPoints {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<SurveyPoints, D::Error> {
        struct PointsVisitor;
        impl<'de> Visitor<'de> for PointsVisitor {
            type Value = SurveyPoints;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a sequence")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<SurveyPoints, A::Error> {
                let mut points = SurveyPoints::default();
                while seq.next_element_seed(PointInto(&mut points))?.is_some() {}
                Ok(points)
            }
        }
        d.deserialize_seq(PointsVisitor)
    }
}

/// Reads one point object into the columns.
struct PointInto<'p>(&'p mut SurveyPoints);

impl<'de> DeserializeSeed<'de> for PointInto<'_> {
    type Value = ();
    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        d.deserialize_struct("SurveyPoint", POINT_FIELDS, self)
    }
}

/// Looks a description up in the table (or adds it) without a `String` per point.
struct InternDescription<'t>(&'t mut DescriptionTable);

impl<'de> DeserializeSeed<'de> for InternDescription<'_> {
    type Value = u32;
    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<u32, D::Error> {
        d.deserialize_str(self)
    }
}

impl<'de> Visitor<'de> for InternDescription<'_> {
    type Value = u32;
    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a string")
    }
    fn visit_str<E: de::Error>(self, v: &str) -> Result<u32, E> {
        Ok(self.0.intern(v))
    }
}

impl<'de> Visitor<'de> for PointInto<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("struct SurveyPoint")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        let points = self.0;
        let mut number = false;
        let (mut e, mut n, mut z) = (None, None, None);
        let mut description = None;
        let mut class = None;
        while let Some(field) = map.next_key::<PointField>()? {
            match field {
                PointField::Number => {
                    if number {
                        return Err(de::Error::duplicate_field("numero"));
                    }
                    map.next_value_seed(AppendText(&mut points.numbers.text))?;
                    number = true;
                }
                PointField::E => set_once(&mut e, "e", map.next_value()?)?,
                PointField::N => set_once(&mut n, "n", map.next_value()?)?,
                PointField::Z => set_once(&mut z, "z", map.next_value()?)?,
                PointField::Description => {
                    let i = map.next_value_seed(InternDescription(&mut points.descriptions))?;
                    set_once(&mut description, "descripcion", i)?;
                }
                PointField::Class => set_once(&mut class, "clase", map.next_value()?)?,
            }
        }
        if !number {
            return Err(de::Error::missing_field("numero"));
        }
        let e = e.ok_or_else(|| de::Error::missing_field("e"))?;
        let n = n.ok_or_else(|| de::Error::missing_field("n"))?;
        let z = z.ok_or_else(|| de::Error::missing_field("z"))?;
        let description = description.ok_or_else(|| de::Error::missing_field("descripcion"))?;
        let class = class.ok_or_else(|| de::Error::missing_field("clase"))?;
        points.numbers.close();
        points.push_values(e, n, z, description, class);
        Ok(())
    }
}

fn set_once<T, E: de::Error>(slot: &mut Option<T>, field: &'static str, v: T) -> Result<(), E> {
    if slot.is_some() {
        return Err(E::duplicate_field(field));
    }
    *slot = Some(v);
    Ok(())
}

/// Indices into a list, found by a key the caller hashes and compares: an open-addressing table
/// of `u32` instead of a `HashMap` of 20 M owned keys (F21-06c).
pub(crate) struct IndexTable {
    /// `0`: empty; otherwise the stored index plus one.
    slots: Vec<u32>,
    mask: usize,
}

impl IndexTable {
    /// Room for `n` indices at most 60 % full.
    pub(crate) fn with_capacity(n: usize) -> IndexTable {
        let size = (n * 5 / 3 + 1).next_power_of_two().max(16);
        IndexTable {
            slots: vec![0; size],
            mask: size - 1,
        }
    }

    /// The index stored under the key of `i` (as `same` tells), or `None` after storing `i`.
    pub(crate) fn insert_or_get(
        &mut self,
        hash: u64,
        i: u32,
        same: impl Fn(u32) -> bool,
    ) -> Option<u32> {
        let mut at = hash as usize & self.mask;
        loop {
            match self.slots[at] {
                0 => {
                    self.slots[at] = i + 1;
                    return None;
                }
                stored if same(stored - 1) => return Some(stored - 1),
                _ => at = (at + 1) & self.mask,
            }
        }
    }

    pub(crate) fn get(&self, hash: u64, same: impl Fn(u32) -> bool) -> Option<u32> {
        let mut at = hash as usize & self.mask;
        loop {
            match self.slots[at] {
                0 => return None,
                stored if same(stored - 1) => return Some(stored - 1),
                _ => at = (at + 1) & self.mask,
            }
        }
    }
}

/// A well-mixed 64-bit hash of `bytes` (FNV over 8-byte words, then the splitmix64 finaliser).
pub(crate) fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64 ^ bytes.len() as u64;
    for chunk in bytes.chunks(8) {
        let mut word = [0u8; 8];
        word[..chunk.len()].copy_from_slice(chunk);
        h = (h ^ u64::from_le_bytes(word)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    mix(h)
}

pub(crate) fn mix(mut h: u64) -> u64 {
    h ^= h >> 30;
    h = h.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h ^= h >> 27;
    h = h.wrapping_mul(0x94d0_49bb_1331_11eb);
    h ^ (h >> 31)
}

/// Survey points by number. Built once per import (and per terrain file read) to resolve the
/// chains; the first of two points with the same number is the one found.
pub(crate) struct NumberIndex {
    table: IndexTable,
    /// Numbers that appear more than once, each time after the first.
    pub(crate) repeated: Vec<u32>,
}

impl NumberIndex {
    pub(crate) fn build(points: &SurveyPoints) -> NumberIndex {
        let mut table = IndexTable::with_capacity(points.len());
        let mut repeated = Vec::new();
        for i in 0..points.len() {
            let number = points.number(i);
            let same = |j: u32| points.number(j as usize) == number;
            if table
                .insert_or_get(hash_bytes(number.as_bytes()), i as u32, same)
                .is_some()
            {
                repeated.push(i as u32);
            }
        }
        NumberIndex { table, repeated }
    }

    pub(crate) fn find(&self, points: &SurveyPoints, number: &str) -> Option<u32> {
        self.table.get(hash_bytes(number.as_bytes()), |j| {
            points.number(j as usize) == number
        })
    }
}

#[cfg(test)]
mod tests;
