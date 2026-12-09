//! A checker of what AutoCAD demands of a DXF R12 (`AC1009`) when it opens one (F19-06, D94),
//! shared by the tests that read a DXF Redes wrote. There is no AutoCAD or ezdxf on the test
//! machines, so the rules are written here: a file that breaks one of them is a file AutoCAD may
//! refuse.
//!
//! The rules: ASCII only (the header declares `ANSI_1252`); group codes and values pair up and end
//! with `0 EOF`; the four sections in order; `$ACADVER AC1009` and finite `$EXTMIN`/`$EXTMAX`; the
//! LTYPE, LAYER and STYLE tables complete, with their count (70) and valid, unique names; every
//! block valid and closed; every layer, text style, line type and block an entity uses declared;
//! numbers finite and never `-0`; strings of at most 255 bytes with no control characters; TEXT
//! with its point, a positive height and a value; INSERT with attributes and POLYLINE closed by
//! SEQEND, a polyline with two vertices at least.

use std::collections::{BTreeMap, BTreeSet};

const MAX_NAME: usize = 31;
const MAX_STRING: usize = 255;
const ENTITY_KINDS: [&str; 12] = [
    "LINE", "POINT", "CIRCLE", "ARC", "TEXT", "INSERT", "ATTRIB", "ATTDEF", "POLYLINE", "VERTEX",
    "SEQEND", "3DFACE",
];

/// What is wrong with `dxf` for AutoCAD as an R12 file; empty if nothing.
pub fn problems(dxf: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(i) = dxf.iter().position(|b| !b.is_ascii()) {
        out.push(format!("byte no ASCII {:#04x} en la posición {i}", dxf[i]));
    }
    let text = String::from_utf8_lossy(dxf);
    let Some(pairs) = pairs(&text, &mut out) else {
        return out;
    };
    let mut checker = Checker::default();
    checker.walk(&pairs);
    out.extend(checker.out);
    out
}

/// `problems` as a one-line report per problem, at most `limit` of them.
pub fn report(name: &str, dxf: &[u8], limit: usize) -> String {
    let all = problems(dxf);
    let shown: Vec<&String> = all.iter().take(limit).collect();
    format!("{name}: {} problemas R12: {shown:#?}", all.len())
}

fn pairs<'a>(text: &'a str, out: &mut Vec<String>) -> Option<Vec<(i32, &'a str)>> {
    if !text.ends_with("0\nEOF\n") {
        out.push("no termina en «0\\nEOF\\n»".into());
    }
    let lines: Vec<&str> = text.lines().collect();
    if !lines.len().is_multiple_of(2) {
        out.push(format!("{} líneas: no forman pares", lines.len()));
        return None;
    }
    let mut v = Vec::with_capacity(lines.len() / 2);
    for (i, c) in lines.chunks(2).enumerate() {
        match c[0].trim().parse::<i32>() {
            Ok(code) => v.push((code, c[1])),
            Err(_) => {
                out.push(format!("par {i}: código de grupo «{}» no es entero", c[0]));
                return None;
            }
        }
    }
    Some(v)
}

fn valid_name(name: &str) -> bool {
    (1..=MAX_NAME).contains(&name.len())
        && name
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || "$-_".contains(c))
}

/// One entity or table entry: its kind and its group pairs.
struct Item<'a> {
    kind: &'a str,
    groups: Vec<(i32, &'a str)>,
}

impl Item<'_> {
    fn get(&self, code: i32) -> Option<&str> {
        self.groups
            .iter()
            .find(|(c, _)| *c == code)
            .map(|(_, v)| *v)
    }
    fn has(&self, code: i32) -> bool {
        self.get(code).is_some()
    }
}

#[derive(Default)]
struct Checker {
    out: Vec<String>,
    tables: BTreeMap<String, BTreeSet<String>>,
    blocks: BTreeSet<String>,
    used: Vec<(&'static str, String, String)>,
}

impl Checker {
    fn walk(&mut self, pairs: &[(i32, &str)]) {
        for (code, value) in pairs {
            self.value(*code, value);
        }
        let items = items(pairs);
        let sections: Vec<&str> = items
            .iter()
            .enumerate()
            .filter(|(_, it)| it.kind == "SECTION")
            .filter_map(|(_, it)| it.get(2))
            .collect();
        if sections != ["HEADER", "TABLES", "BLOCKS", "ENTITIES"] {
            self.out.push(format!("secciones {sections:?}"));
        }
        let mut section = "";
        let mut header = Vec::new();
        let mut body: Vec<&Item> = Vec::new();
        for it in &items {
            match it.kind {
                "SECTION" => {
                    section = it.get(2).unwrap_or("");
                    if section == "HEADER" {
                        header.extend(it.groups.iter().skip(1).copied());
                    }
                }
                "ENDSEC" => {
                    self.section(section, &header, &body);
                    header.clear();
                    body.clear();
                }
                "EOF" => {}
                _ if section == "HEADER" => header.extend(it.groups.iter().copied()),
                _ => body.push(it),
            }
        }
        for (what, name, entity) in std::mem::take(&mut self.used) {
            let known = match what {
                "BLOCK" => self.blocks.contains(&name),
                table => self
                    .tables
                    .get(table)
                    .is_some_and(|names| names.contains(&name)),
            };
            if !known {
                self.out
                    .push(format!("{entity} usa {what} «{name}» sin declarar"));
            }
        }
    }

    fn section(&mut self, name: &str, header: &[(i32, &str)], body: &[&Item]) {
        match name {
            "HEADER" => self.header(header),
            "TABLES" => self.tables(body),
            "BLOCKS" => self.blocks(body),
            "ENTITIES" => self.entities(body, "ENTITIES"),
            _ => self.out.push(format!("sección desconocida {name}")),
        }
    }

    fn value(&mut self, code: i32, v: &str) {
        let float = matches!(code, 10..=59 | 140..=147 | 210..=239);
        let int = matches!(code, 60..=79 | 170..=175);
        if float {
            match v.trim().parse::<f64>() {
                Ok(x) if !x.is_finite() => self.out.push(format!("código {code}: «{v}» no finito")),
                Ok(x) if x == 0.0 && v.trim().starts_with('-') => {
                    self.out.push(format!("código {code}: «{v}» es -0"))
                }
                Ok(_) => {}
                Err(_) => self
                    .out
                    .push(format!("código {code}: «{v}» no es un número")),
            }
        } else if int && v.trim().parse::<i16>().is_err() {
            self.out
                .push(format!("código {code}: «{v}» no es un entero de 16 bits"));
        } else if v.len() > MAX_STRING {
            self.out.push(format!(
                "código {code}: cadena de {} bytes (máx. {MAX_STRING}): «{}…»",
                v.len(),
                &v[..40.min(v.len())]
            ));
        }
        if v.chars().any(|c| c.is_control()) {
            self.out
                .push(format!("código {code}: carácter de control en «{v}»"));
        }
    }

    fn header(&mut self, groups: &[(i32, &str)]) {
        let mut vars: BTreeMap<&str, Vec<(i32, &str)>> = BTreeMap::new();
        let mut current = "";
        for (c, v) in groups {
            if *c == 9 {
                current = v;
                vars.entry(v).or_default();
            } else if let Some(list) = vars.get_mut(current) {
                list.push((*c, *v));
            }
        }
        if vars.get("$ACADVER").and_then(|g| g.first()) != Some(&(1, "AC1009")) {
            self.out.push("$ACADVER no es AC1009".into());
        }
        let point = |name: &str| -> Option<Vec<f64>> {
            let g = vars.get(name)?;
            [10, 20, 30]
                .iter()
                .map(|code| {
                    g.iter()
                        .find(|(c, _)| c == code)
                        .and_then(|(_, v)| v.trim().parse().ok())
                })
                .collect()
        };
        match (point("$EXTMIN"), point("$EXTMAX")) {
            (Some(lo), Some(hi)) if lo.iter().zip(&hi).all(|(a, b)| a <= b) => {}
            other => self
                .out
                .push(format!("$EXTMIN/$EXTMAX ausentes o al revés: {other:?}")),
        }
    }

    fn tables(&mut self, items: &[&Item]) {
        let mut i = 0;
        while i < items.len() {
            let it = items[i];
            if it.kind != "TABLE" {
                self.out.push(format!("{} fuera de una tabla", it.kind));
                i += 1;
                continue;
            }
            let table = it.get(2).unwrap_or("").to_string();
            let declared: usize = it.get(70).and_then(|v| v.trim().parse().ok()).unwrap_or(0);
            let mut names = BTreeSet::new();
            let mut count = 0;
            i += 1;
            while i < items.len() && items[i].kind != "ENDTAB" {
                let entry = items[i];
                count += 1;
                let name = entry.get(2).unwrap_or("");
                if entry.kind != table {
                    self.out
                        .push(format!("entrada {} en la tabla {table}", entry.kind));
                }
                if !valid_name(name) {
                    self.out.push(format!("{table}: nombre inválido «{name}»"));
                }
                if !names.insert(name.to_string()) {
                    self.out.push(format!("{table}: «{name}» repetido"));
                }
                self.table_entry(&table, entry);
                i += 1;
            }
            if i == items.len() {
                self.out.push(format!("tabla {table} sin ENDTAB"));
            }
            if count != declared {
                self.out
                    .push(format!("tabla {table}: 70 = {declared} y trae {count}"));
            }
            self.tables.insert(table, names);
            i += 1;
        }
        for table in ["LTYPE", "LAYER", "STYLE"] {
            if !self.tables.contains_key(table) {
                self.out.push(format!("falta la tabla {table}"));
            }
        }
        if !self.tables.get("LAYER").is_some_and(|l| l.contains("0")) {
            self.out.push("la tabla LAYER no declara la capa 0".into());
        }
    }

    fn table_entry(&mut self, table: &str, entry: &Item) {
        let need: &[i32] = match table {
            "LAYER" => &[2, 70, 62, 6],
            "LTYPE" => &[2, 70, 3, 72, 73, 40],
            "STYLE" => &[2, 70, 40, 41, 50, 71, 42, 3],
            _ => &[2, 70],
        };
        for code in need {
            if !entry.has(*code) {
                self.out
                    .push(format!("{table} «{:?}» sin el código {code}", entry.get(2)));
            }
        }
        if table == "LAYER"
            && let Some(lt) = entry.get(6)
        {
            self.used.push(("LTYPE", lt.to_string(), "LAYER".into()));
        }
    }

    fn blocks(&mut self, items: &[&Item]) {
        let mut i = 0;
        while i < items.len() {
            let it = items[i];
            if it.kind != "BLOCK" {
                self.out.push(format!("{} fuera de un bloque", it.kind));
                i += 1;
                continue;
            }
            let name = it.get(2).unwrap_or("");
            if !valid_name(name) {
                self.out
                    .push(format!("bloque con nombre inválido «{name}»"));
            }
            if it.get(3) != Some(name) {
                self.out
                    .push(format!("bloque «{name}»: el código 3 no repite el nombre"));
            }
            if !it.has(8) || !it.has(10) || !it.has(20) || !it.has(70) {
                self.out
                    .push(format!("bloque «{name}» sin capa, punto base o 70"));
            }
            if !self.blocks.insert(name.to_string()) {
                self.out.push(format!("bloque «{name}» repetido"));
            }
            let start = i + 1;
            while i < items.len() && items[i].kind != "ENDBLK" {
                i += 1;
            }
            if i == items.len() {
                self.out.push(format!("bloque «{name}» sin ENDBLK"));
            }
            let inner: Vec<&Item> = items[start..i.min(items.len())].to_vec();
            self.entities(&inner, name);
            i += 1;
        }
    }

    fn entities(&mut self, items: &[&Item], place: &str) {
        let mut i = 0;
        while i < items.len() {
            let it = items[i];
            self.entity(it, place);
            match it.kind {
                "INSERT" if it.get(66).map(str::trim) == Some("1") => {
                    i = self.sequence(items, i, "ATTRIB", 0, place);
                }
                "POLYLINE" => i = self.sequence(items, i, "VERTEX", 2, place),
                "VERTEX" | "SEQEND" | "ATTRIB" => {
                    self.out.push(format!("{place}: {} suelto", it.kind));
                    i += 1;
                }
                _ => i += 1,
            }
        }
    }

    /// The `child` entities after `items[at]` and the SEQEND that closes them; the next index.
    fn sequence(
        &mut self,
        items: &[&Item],
        at: usize,
        child: &str,
        least: usize,
        place: &str,
    ) -> usize {
        let mut i = at + 1;
        while i < items.len() && items[i].kind == child {
            self.entity(items[i], place);
            i += 1;
        }
        let n = i - at - 1;
        if n < least {
            self.out
                .push(format!("{place}: {} con {n} {child}", items[at].kind));
        }
        if items.get(i).map(|it| it.kind) == Some("SEQEND") {
            self.entity(items[i], place);
            i + 1
        } else {
            self.out
                .push(format!("{place}: {} sin SEQEND", items[at].kind));
            i
        }
    }

    fn entity(&mut self, it: &Item, place: &str) {
        if !ENTITY_KINDS.contains(&it.kind) {
            self.out
                .push(format!("{place}: entidad desconocida {}", it.kind));
        }
        match it.get(8) {
            Some(layer) => self
                .used
                .push(("LAYER", layer.to_string(), it.kind.to_string())),
            None => self.out.push(format!("{place}: {} sin capa (8)", it.kind)),
        }
        if let Some(lt) = it.get(6) {
            self.used
                .push(("LTYPE", lt.to_string(), it.kind.to_string()));
        }
        if matches!(it.kind, "TEXT" | "ATTDEF" | "ATTRIB") {
            self.text(it, place);
        }
        if it.kind == "INSERT" {
            match it.get(2) {
                Some(b) => self.used.push(("BLOCK", b.to_string(), "INSERT".into())),
                None => self.out.push(format!("{place}: INSERT sin bloque (2)")),
            }
        }
        if it.kind == "CIRCLE"
            && !it
                .get(40)
                .and_then(|r| r.trim().parse::<f64>().ok())
                .is_some_and(|r| r > 0.0)
        {
            self.out.push(format!("{place}: CIRCLE sin radio positivo"));
        }
    }

    fn text(&mut self, it: &Item, place: &str) {
        let style = it.get(7).unwrap_or("STANDARD");
        self.used
            .push(("STYLE", style.to_string(), it.kind.to_string()));
        for code in [10, 20, 40, 1] {
            if !it.has(code) {
                self.out
                    .push(format!("{place}: {} sin el código {code}", it.kind));
            }
        }
        if !it
            .get(40)
            .and_then(|h| h.trim().parse::<f64>().ok())
            .is_some_and(|h| h > 0.0)
        {
            self.out
                .push(format!("{place}: {} con altura no positiva", it.kind));
        }
        if it.kind != "TEXT" {
            let tag = it.get(2).unwrap_or("");
            if tag.is_empty() || tag.contains(' ') {
                self.out
                    .push(format!("{place}: {} con etiqueta «{tag}»", it.kind));
            }
        }
    }
}

fn items<'a>(pairs: &[(i32, &'a str)]) -> Vec<Item<'a>> {
    let mut out: Vec<Item<'a>> = Vec::new();
    for (code, value) in pairs {
        if *code == 0 {
            out.push(Item {
                kind: value,
                groups: Vec::new(),
            });
        } else if let Some(last) = out.last_mut() {
            last.groups.push((*code, value));
        }
    }
    out
}

#[cfg(test)]
mod checker_tests {
    use super::*;

    const GOOD: &str = "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1009\n9\n$EXTMIN\n10\n0.0\n20\n0.0\n30\n0.0\n9\n$EXTMAX\n10\n1.0\n20\n1.0\n30\n0.0\n0\nENDSEC\n\
0\nSECTION\n2\nTABLES\n\
0\nTABLE\n2\nLTYPE\n70\n1\n0\nLTYPE\n2\nCONTINUOUS\n70\n0\n3\nSolid\n72\n65\n73\n0\n40\n0.0\n0\nENDTAB\n\
0\nTABLE\n2\nLAYER\n70\n2\n0\nLAYER\n2\n0\n70\n0\n62\n7\n6\nCONTINUOUS\n0\nLAYER\n2\nLAYER_NAME\n70\n0\n62\n7\n6\nCONTINUOUS\n0\nENDTAB\n\
0\nTABLE\n2\nSTYLE\n70\n1\n0\nSTYLE\n2\nSTANDARD\n70\n0\n40\n0.0\n41\n1.0\n50\n0.0\n71\n0\n42\n1.0\n3\ntxt\n0\nENDTAB\n0\nENDSEC\n\
0\nSECTION\n2\nBLOCKS\n0\nENDSEC\n\
0\nSECTION\n2\nENTITIES\n0\nTEXT\n8\nLAYER_NAME\n10\n0.0\n20\n0.0\n30\n0.0\n40\n1.0\n1\nTEXT_VALUE\n0\nENDSEC\n0\nEOF\n";

    #[test]
    fn a_minimal_r12_passes() {
        assert_eq!(problems(GOOD.as_bytes()), Vec::<String>::new());
    }

    #[test]
    fn each_broken_rule_is_found() {
        let broken = [
            GOOD.replace("LAYER_NAME", "LAYER_(NAME)"),
            GOOD.replace("LAYER_NAME", &"L".repeat(32)),
            GOOD.replace("TEXT_VALUE", "m³"),
            GOOD.replace("TEXT_VALUE", &"x".repeat(256)),
            GOOD.replace("8\nLAYER_NAME\n10", "8\nOTRA\n10"),
            GOOD.replace("10\n1.0\n20\n1.0", "10\n-0.0\n20\n1.0"),
            GOOD.replace("70\n2\n0\nLAYER", "70\n3\n0\nLAYER"),
            GOOD.replace("0\nEOF\n", "0\nEOF"),
            GOOD.replace("40\n1.0\n1\nTEXT", "40\n0.0\n1\nTEXT"),
        ];
        for (i, dxf) in broken.iter().enumerate() {
            assert!(!problems(dxf.as_bytes()).is_empty(), "case {i} passes");
        }
    }
}
