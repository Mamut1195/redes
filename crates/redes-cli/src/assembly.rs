//! `redes biblioteca resolver <ref>` and `redes biblioteca arbol <ref>` (F25-04, D129; docs/28
//! §4, §11): an element resolved down to its base pieces through the layers, read only.
//!
//! `resolver` gives the flattened tree (every drawn instance with its subpiece, its route and its
//! transformation in the root's frame) and the elements to pin with their version and
//! fingerprint; `arbol` gives the tree by levels with the quantities multiplied down and the
//! source of each element.

use std::path::{Path, PathBuf};

use redes_core::api::biblioteca::{
    Assembly, AssemblyError, AssemblyNode, ElementRef, Library, Parameters, PlacedInstance,
    REFERENCE_FORM, UsedElement, resolve_assembly, route_text,
};
use redes_core::api::{Diagnostic, Envelope, ErrorCode, FuentesDisco, RedesError, Severity};
use serde_json::{Value, json};

pub const RESOLVE_CMD: &str = "biblioteca.resolver";
pub const TREE_CMD: &str = "biblioteca.arbol";

const HINT: &str = "Vea docs/28 §4 (niveles y ensambles), §5.4 (componentes) y §6.2 (resolución).";

#[derive(clap::Args)]
pub struct AssemblyArgs {
    /// Referencia del elemento: `[capa/]familia/nombre@MAYOR.MENOR`, o `@MAYOR` para la menor
    /// más alta; sin capa, gana la más cercana (usuario → empresa → oficial).
    pub referencia: String,
    /// Archivo JSON con los parámetros del elemento (`{"dn_mm": 150, "pn": 10}`): deben estar
    /// entre los que declara, dentro de sus valores o de su rango (E_BIB_REFERENCIA si no).
    #[arg(long)]
    pub parametros: Option<PathBuf>,
    /// Apaga la capa oficial en esta orden (nunca en el proyecto; D142).
    #[arg(long)]
    pub sin_oficial: bool,
}

/// `biblioteca resolver`: the flattened tree and the elements it pins.
pub fn resolve(args: &AssemblyArgs) -> Envelope {
    answer(RESOLVE_CMD, args, flattened)
}

/// `biblioteca arbol`: the tree by levels with quantities and sources.
pub fn tree(args: &AssemblyArgs) -> Envelope {
    answer(TREE_CMD, args, by_levels)
}

fn answer(command: &str, args: &AssemblyArgs, data: fn(&Assembly) -> Value) -> Envelope {
    let Some(reference) = ElementRef::parse(&args.referencia) else {
        let error = RedesError::new(
            ErrorCode::LibraryReference,
            format!("«{}» no es {REFERENCE_FORM}", args.referencia),
        );
        return failed(command, &error, "ref", Vec::new());
    };
    let parameters = match args.parametros.as_deref().map(read_parameters) {
        Some(Ok(parameters)) => parameters,
        Some(Err(e)) => return failed(command, &e, "parametros", Vec::new()),
        None => Parameters::new(),
    };
    let library = match Library::load(&FuentesDisco, &crate::layers::roots(args.sin_oficial)) {
        Ok(library) => library,
        Err(e) => return failed(command, &e, "", Vec::new()),
    };
    let mut warnings: Vec<Diagnostic> = library.warnings().iter().map(warning).collect();
    let assembly = match resolve_assembly(&FuentesDisco, &library, &reference, &parameters) {
        Ok(assembly) => assembly,
        Err(e) => return refused(command, &e, warnings),
    };
    warnings.extend(assembly.warnings.iter().map(warning));
    let mut found = data(&assembly);
    found["referencia"] = json!(args.referencia);
    found["sin_oficial"] = json!(args.sin_oficial);
    let env = Envelope::ok(command).with_data(found);
    if warnings.is_empty() {
        env
    } else {
        env.with_diagnostics(warnings)
    }
}

fn read_parameters(path: &Path) -> Result<Parameters, RedesError> {
    let text = std::fs::read_to_string(path).map_err(|e| RedesError::io_at(path, &e))?;
    serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| {
        RedesError::new(
            ErrorCode::FormatParse,
            format!(
                "{}: no es un objeto JSON de parámetros ({{\"nombre\": valor}}): {e}",
                path.display()
            ),
        )
    })
}

fn warning(w: &redes_core::api::biblioteca::LayerWarning) -> Diagnostic {
    Diagnostic::new(w.code, Severity::Warning, w.message.clone()).hint(HINT)
}

fn failed(command: &str, error: &RedesError, field: &str, more: Vec<Diagnostic>) -> Envelope {
    let mut diagnostic =
        Diagnostic::new(error.code().as_str(), Severity::Error, error.to_string()).hint(HINT);
    if !field.is_empty() {
        diagnostic = diagnostic.field(field);
    }
    Envelope::fail(command, std::iter::once(diagnostic).chain(more).collect())
}

fn refused(command: &str, e: &AssemblyError, more: Vec<Diagnostic>) -> Envelope {
    let file = e.file.as_ref().map(|f| f.display().to_string());
    let mut diagnostic = Diagnostic::new(
        e.error.code().as_str(),
        Severity::Error,
        e.error.to_string(),
    )
    .details(json!({ "archivo": file, "campo": e.field }))
    .hint(HINT);
    if !e.field.is_empty() {
        diagnostic = diagnostic.field(&e.field);
    }
    Envelope::fail(command, std::iter::once(diagnostic).chain(more).collect())
}

fn summary(assembly: &Assembly) -> Value {
    json!({
        "raiz": assembly.root.key.to_string(),
        "nivel": assembly.root.level,
        "parametros": assembly.root.parameters,
        "profundidad": assembly.depth(),
        "instancias_resueltas": assembly.instances(),
    })
}

fn flattened(assembly: &Assembly) -> Value {
    let placed = assembly.placed();
    let mut data = summary(assembly);
    data["instancias_dibujadas"] = json!(placed.len());
    data["elementos"] = assembly.elements.values().map(used_element).collect();
    data["instancias"] = placed.iter().map(placed_instance).collect();
    data
}

fn used_element(e: &UsedElement) -> Value {
    json!({
        "referencia": e.key.to_string(),
        "capa": e.key.layer.name(),
        "id": e.key.id,
        "version": e.key.version.to_string(),
        "nivel": e.manifest.level,
        "huella": e.fingerprint,
        "carpeta": e.folder.display().to_string(),
        "licencia": e.manifest.licence,
    })
}

fn placed_instance(p: &PlacedInstance) -> Value {
    json!({
        "subpieza": p.subpiece,
        "ruta": route_text(&p.route),
        "elemento": p.key.to_string(),
        "nivel": p.level,
        "pos": p.transform.pos,
        "giro": p.transform.rotation,
    })
}

fn by_levels(assembly: &Assembly) -> Value {
    let mut data = summary(assembly);
    data["arbol"] = node(assembly, &assembly.root, 1);
    data
}

/// `node` and its components, each with its quantity in its parent and in the whole tree
/// (`times` of `node` are in it).
fn node(assembly: &Assembly, node: &AssemblyNode, times: u64) -> Value {
    let manifest = assembly.elements.get(&node.key).map(|e| &e.manifest);
    let components: Vec<Value> = node
        .components
        .iter()
        .map(|c| {
            let total = times.saturating_mul(c.quantity);
            json!({
                "parte": c.part,
                "cantidad": c.quantity,
                "cantidad_total": total,
                "dibujadas": c.instances.len(),
                "elemento": self::node(assembly, &c.node, total),
            })
        })
        .collect();
    json!({
        "elemento": node.key.to_string(),
        "nombre": manifest.map(|m| &m.name),
        "nivel": node.level,
        "parametros": node.parameters,
        "ficha": manifest.map(|m| json!({
            "material": m.sheet.material,
            "unidad_conteo": m.sheet.count_unit,
            "se_cuenta": m.sheet.counted,
            "fuente": m.sheet.source.as_ref().map(|s| json!({ "tipo": s.kind, "cita": s.citation })),
        })),
        "despiece": manifest.map(|m| m.breakdown.iter().map(|r| json!({
            "componente": r.name,
            "cantidad": r.quantity,
            "unidad": r.unit,
            "fuente": r.source,
        })).collect::<Vec<_>>()),
        "componentes": components,
        "uniones": manifest.map(|m| m.joins.iter().map(|j| json!({ "a": j.a, "b": j.b })).collect::<Vec<_>>()),
    })
}
