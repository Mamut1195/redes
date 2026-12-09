//! What a DXF R12 (`AC1009`) accepts and AutoCAD enforces when it opens one (F19-06, D94).
//!
//! - A symbol name (layer, block, text style) is 1 to 31 characters of `A–Z 0–9 $ - _`: every name
//!   the exports write goes through [`SymbolNames`], which shortens a long one the same way every
//!   time and never gives two names the same short one.
//! - A string value is at most 255 bytes and, with `$DWGCODEPAGE = ANSI_1252`, ASCII only: a
//!   character outside ASCII travels as `\U+XXXX`, which AutoCAD, BricsCAD and ezdxf decode. The
//!   `REDES_INFO` payloads are escaped the same way and a long one is cut into numbered pieces that
//!   [`read_info_lines`] puts back together.

use std::collections::BTreeMap;
use std::fmt::Write as _;

/// Longest symbol name R12 accepts.
pub const MAX_NAME_CHARS: usize = 31;
/// Longest string value R12 accepts.
pub const MAX_TEXT_BYTES: usize = 255;

/// Prefix of one piece of a `REDES_INFO` payload longer than a DXF string:
/// `REDES|1|+|<payload>|<piece>|<pieces>|<text>`, numbered from 1.
pub const INFO_PIECE_PREFIX: &str = "REDES|1|+|";
/// Room left for a piece's text, under [`MAX_TEXT_BYTES`] with its prefix and numbers.
const INFO_PIECE_TEXT_BYTES: usize = 220;

/// Spanish words a long name can do without, so the words that tell it apart keep their letters.
const FILLER_WORDS: [&str; 15] = [
    "DE", "DEL", "LA", "LAS", "LOS", "EL", "Y", "E", "O", "U", "A", "AL", "EN", "CON", "PARA",
];
/// A word is never shortened below this many letters.
const SHORTEST_WORD: usize = 4;
/// Hex digits of the hash a name takes when shortening alone cannot fit it or tell it apart.
const HASH_DIGITS: usize = 4;

/// The names one drawing uses: each wanted name to its R12 name, the same each time it is asked
/// for and different for different wanted names.
#[derive(Default)]
pub struct SymbolNames {
    given: BTreeMap<String, String>,
    owner: BTreeMap<String, String>,
}

impl SymbolNames {
    pub fn name(&mut self, wanted: &str) -> String {
        if let Some(done) = self.given.get(wanted) {
            return done.clone();
        }
        let mut name = r12_name(wanted);
        let mut salt = 0u32;
        while self.owner.get(&name).is_some_and(|w| w != wanted) {
            name = hashed_name(&clean_name(wanted), wanted, salt);
            salt += 1;
        }
        self.owner.insert(name.clone(), wanted.to_string());
        self.given.insert(wanted.to_string(), name.clone());
        name
    }
}

/// `wanted` as a valid R12 name: upper case without accents, any other character as `_`, and
/// shortened to [`MAX_NAME_CHARS`] by dropping filler words, then trimming the longest words to
/// [`SHORTEST_WORD`] letters, and only then cutting it with a short hash of the whole name (D94).
pub fn r12_name(wanted: &str) -> String {
    let clean = clean_name(wanted);
    if clean.len() <= MAX_NAME_CHARS {
        return clean;
    }
    let mut words: Vec<String> = clean
        .split('_')
        .filter(|w| !FILLER_WORDS.contains(w))
        .map(str::to_string)
        .collect();
    while joined_len(&words) > MAX_NAME_CHARS {
        let Some(longest) = longest_trimmable(&words) else {
            return hashed_name(&clean, wanted, 0);
        };
        words[longest].pop();
    }
    words.join("_")
}

fn clean_name(wanted: &str) -> String {
    let mut out = String::with_capacity(wanted.len());
    for c in wanted.chars().flat_map(char::to_uppercase) {
        let c = fold_accent(c);
        let c = if c.is_ascii_uppercase() || c.is_ascii_digit() || matches!(c, '$' | '-') {
            c
        } else {
            '_'
        };
        if c == '_' && (out.is_empty() || out.ends_with('_')) {
            continue;
        }
        out.push(c);
    }
    while out.ends_with('_') {
        out.pop();
    }
    if out.is_empty() {
        out.push_str("SIN_NOMBRE");
    }
    out
}

fn fold_accent(c: char) -> char {
    match c {
        'Á' | 'À' | 'Ä' | 'Â' | 'Ã' | 'Å' => 'A',
        'É' | 'È' | 'Ë' | 'Ê' => 'E',
        'Í' | 'Ì' | 'Ï' | 'Î' => 'I',
        'Ó' | 'Ò' | 'Ö' | 'Ô' | 'Õ' => 'O',
        'Ú' | 'Ù' | 'Ü' | 'Û' => 'U',
        'Ñ' => 'N',
        'Ç' => 'C',
        _ => c,
    }
}

fn joined_len(words: &[String]) -> usize {
    words.iter().map(String::len).sum::<usize>() + words.len().saturating_sub(1)
}

/// The first of the longest words without digits that can still lose a letter: a DN or a number
/// tells two layers apart and is never trimmed.
fn longest_trimmable(words: &[String]) -> Option<usize> {
    let mut best: Option<usize> = None;
    for (i, w) in words.iter().enumerate() {
        let trimmable = w.len() > SHORTEST_WORD && !w.chars().any(|c| c.is_ascii_digit());
        if trimmable && best.is_none_or(|b| w.len() > words[b].len()) {
            best = Some(i);
        }
    }
    best
}

/// The start of `clean` and a short hash of `wanted` (and `salt`, for the rare second clash).
fn hashed_name(clean: &str, wanted: &str, salt: u32) -> String {
    let keep = MAX_NAME_CHARS - HASH_DIGITS - 1;
    let start: String = clean.chars().take(keep).collect();
    let hash = fnv1a(wanted.as_bytes(), salt);
    format!(
        "{}_{:0width$X}",
        start.trim_end_matches('_'),
        hash & 0xFFFF,
        width = HASH_DIGITS
    )
}

fn fnv1a(bytes: &[u8], salt: u32) -> u32 {
    let mut h: u32 = 0x811C_9DC5 ^ salt;
    for b in bytes {
        h ^= u32::from(*b);
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

/// One character as the ASCII a DXF R12 string carries: itself, or `\U+XXXX` (two of them, a
/// surrogate pair, past U+FFFF). A backslash is escaped too, so the escape reads back unambiguously.
fn escaped(c: char, out: &mut String) {
    match c {
        '\r' | '\n' | '\t' => out.push(' '),
        '\\' => out.push_str("\\U+005C"),
        ' '..='~' => out.push(c),
        _ => {
            let mut units = [0u16; 2];
            for unit in c.encode_utf16(&mut units) {
                write!(out, "\\U+{unit:04X}").ok();
            }
        }
    }
}

/// A visible text as an R12 string: ASCII with `\U+XXXX`, on one line and cut with `...` past
/// [`MAX_TEXT_BYTES`] (a drawing label; the data travel whole in `REDES_INFO`).
pub fn r12_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut piece = String::new();
    for c in s.chars() {
        piece.clear();
        escaped(c, &mut piece);
        if out.len() + piece.len() > MAX_TEXT_BYTES - 3 {
            out.push_str("...");
            return out;
        }
        out.push_str(&piece);
    }
    out
}

/// A `REDES_INFO` payload as the DXF strings that carry it: one if it fits, else numbered pieces
/// under `INFO_PIECE_PREFIX` with the payload's number `serial` in the drawing.
pub fn info_lines(payload: &str, serial: usize) -> Vec<String> {
    let mut tokens: Vec<String> = Vec::with_capacity(payload.len());
    for c in payload.chars() {
        let mut t = String::new();
        escaped(c, &mut t);
        tokens.push(t);
    }
    let whole: String = tokens.concat();
    if whole.len() <= MAX_TEXT_BYTES {
        return vec![whole];
    }
    let mut pieces: Vec<String> = vec![String::new()];
    for t in tokens {
        if pieces
            .last()
            .is_some_and(|p| p.len() + t.len() > INFO_PIECE_TEXT_BYTES)
        {
            pieces.push(String::new());
        }
        if let Some(last) = pieces.last_mut() {
            last.push_str(&t);
        }
    }
    let n = pieces.len();
    pieces
        .into_iter()
        .enumerate()
        .map(|(i, text)| format!("{INFO_PIECE_PREFIX}{serial}|{}|{n}|{text}", i + 1))
        .collect()
}

/// The `REDES_INFO` payloads of the strings read from a DXF: the pieces of a long one put back
/// together in their order (where its first piece was) and every `\U+XXXX` decoded. A payload with
/// a piece missing is left out: the import then says which objects did not come back.
pub fn read_info_lines(raw: &[String]) -> Vec<String> {
    let mut out: Vec<Option<String>> = Vec::with_capacity(raw.len());
    let mut pieces: BTreeMap<String, (usize, usize, BTreeMap<usize, String>)> = BTreeMap::new();
    for line in raw {
        let Some((serial, index, count, text)) = info_piece(line) else {
            out.push(Some(decode_escapes(line)));
            continue;
        };
        let slot = out.len();
        let entry = pieces.entry(serial.to_string()).or_insert_with(|| {
            out.push(None);
            (slot, count, BTreeMap::new())
        });
        entry.2.insert(index, text.to_string());
    }
    for (slot, count, parts) in pieces.into_values() {
        let complete = parts.len() == count && parts.keys().copied().eq(1..=count);
        if complete && let Some(cell) = out.get_mut(slot) {
            *cell = Some(decode_escapes(&parts.into_values().collect::<String>()));
        }
    }
    out.into_iter().flatten().collect()
}

fn info_piece(line: &str) -> Option<(&str, usize, usize, &str)> {
    let rest = line.strip_prefix(INFO_PIECE_PREFIX)?;
    let mut fields = rest.splitn(4, '|');
    let serial = fields.next()?;
    let index = fields.next()?.parse().ok()?;
    let count = fields.next()?.parse().ok()?;
    Some((serial, index, count, fields.next()?))
}

/// `\U+XXXX` back to its character (a surrogate pair to one); anything else stays as it is.
pub fn decode_escapes(s: &str) -> String {
    if !s.contains("\\U+") {
        return s.to_string();
    }
    let mut units: Vec<u16> = Vec::with_capacity(s.len());
    let mut rest = s;
    while !rest.is_empty() {
        if let Some(unit) = rest
            .strip_prefix("\\U+")
            .and_then(|h| h.get(..4))
            .and_then(|h| u16::from_str_radix(h, 16).ok())
        {
            units.push(unit);
            rest = &rest[7..];
            continue;
        }
        let Some(c) = rest.chars().next() else {
            break;
        };
        let mut buf = [0u16; 2];
        units.extend_from_slice(c.encode_utf16(&mut buf));
        rest = &rest[c.len_utf8()..];
    }
    String::from_utf16_lossy(&units)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid(name: &str) -> bool {
        (1..=MAX_NAME_CHARS).contains(&name.len())
            && name
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || "$-_".contains(c))
    }

    #[test]
    fn a_short_clean_name_stays_as_it_is() {
        assert_eq!(r12_name("CL_TUBERIA"), "CL_TUBERIA");
        assert_eq!(r12_name("REDES_INFO"), "REDES_INFO");
        assert_eq!(r12_name("0"), "0");
    }

    #[test]
    fn accents_and_forbidden_characters_become_valid() {
        assert_eq!(
            r12_name("SD_Sedimentador (agua potable)"),
            "SD_SEDIMENTADOR_AGUA_POTABLE"
        );
        assert_eq!(r12_name("TQ_Tanque / reservorio"), "TQ_TANQUE_RESERVORIO");
        assert_eq!(r12_name("Cámara de conducción"), "CAMARA_DE_CONDUCCION");
        assert_eq!(r12_name("()"), "SIN_NOMBRE");
    }

    #[test]
    fn a_long_name_drops_filler_words_then_trims_the_longest_ones() {
        let name = r12_name("AP_TB_TUBERIA_DE_AGUA_POTABLE_DN200_PENDIENTE");
        assert!(valid(&name), "{name}");
        assert_eq!(name, "AP_TB_TUBE_AGUA_POTA_DN200_PEND");
        let name = r12_name("SAN_PZ_POZO_DE_REVISION_APROBADO");
        assert!(valid(&name), "{name}");
        assert!(name.starts_with("SAN_PZ_POZO_"), "{name}");
    }

    #[test]
    fn a_name_too_long_even_trimmed_takes_a_hash() {
        let wanted = "A1_B2_C3_D4_E5_F6_G7_H8_I9_J10_K11_L12";
        let name = r12_name(wanted);
        assert!(valid(&name), "{name}");
        assert_eq!(name, r12_name(wanted), "deterministic");
        assert_ne!(name, r12_name("A1_B2_C3_D4_E5_F6_G7_H8_I9_J10_K11_L13"));
    }

    #[test]
    fn two_wanted_names_never_share_a_short_one() {
        let mut names = SymbolNames::default();
        let a = names.name("SD_SEDIMENTADOR (AGUA POTABLE)");
        let b = names.name("SD_SEDIMENTADOR_AGUA_POTABLE");
        assert_ne!(a, b);
        assert!(valid(&a) && valid(&b), "{a} {b}");
        assert_eq!(names.name("SD_SEDIMENTADOR (AGUA POTABLE)"), a);
    }

    #[test]
    fn a_visible_text_is_ascii_and_fits() {
        assert_eq!(r12_text("Cota: 3 m³\nfin"), "Cota: 3 m\\U+00B3 fin");
        let long = r12_text(&"á".repeat(100));
        assert!(long.len() <= MAX_TEXT_BYTES && long.ends_with("..."));
        assert!(long.is_ascii());
    }

    #[test]
    fn an_info_payload_comes_back_whole_from_its_pieces() {
        let payload = format!("DATOS|CL-001|v=408=m³=Civil 3D \\ 😀;{}", "x;".repeat(300));
        let lines = info_lines(&payload, 7);
        assert!(lines.len() > 1);
        assert!(
            lines
                .iter()
                .all(|l| l.is_ascii() && l.len() <= MAX_TEXT_BYTES)
        );
        let mut raw = vec!["REDES|1|CRS|EPSG:32717".to_string()];
        raw.extend(lines.iter().rev().cloned());
        raw.push("ATTRS|N-1|nombre=Cami\\U+00F3n".into());
        assert_eq!(
            read_info_lines(&raw),
            [
                "REDES|1|CRS|EPSG:32717".to_string(),
                payload,
                "ATTRS|N-1|nombre=Camión".into()
            ]
        );
    }

    #[test]
    fn a_payload_with_a_piece_missing_is_left_out() {
        let payload = "y".repeat(600);
        let mut lines = info_lines(&payload, 1);
        lines.remove(1);
        assert!(read_info_lines(&lines).is_empty());
    }

    #[test]
    fn a_short_payload_is_one_line() {
        assert_eq!(info_lines("REDES|1|N|a", 3), ["REDES|1|N|a"]);
    }
}
