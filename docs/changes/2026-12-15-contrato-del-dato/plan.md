# Plan: Contrato del `dato`: sin unidad o sin fuente no entra

Spec: ./spec.md (aprobada por Jonnathan el 15/12, puerta 1)

## Diseño
Tres puntos del núcleo, cada uno en su adaptador de formato, más el borde de la CLI y la skill. No se
crea ningún módulo ni se cruza un límite nuevo.

1. **Ingesta del plan (`ingest`).** Todo plan, sea `importar plan`, `--dry-run`, `reimportar` (por
   `reimportar::preparar` → `ingest::import_plan_flipping`) o la app (por `aplicar_con`), pasa por un
   solo embudo: `import_plan_into` → `read_plan`. `read_plan` ya comprueba, en orden, versión →
   campos del contrato (`revisar_campos`) → serde. Se añade un paso más, **después** de serde y
   **antes** de `check_plan_implantation`: `check_plan_data_complete(&Plan)` recorre los `datos` de
   cada nodo y tramo y junta **todas** las faltas (`unidad` o `fuente` ausente, vacía o solo
   espacios). Si hay alguna, devuelve `E_FMT_CAMPO` con todas, sin tocar el proyecto.
   - Por qué ahí: después de `revisar_campos`, el mensaje de `unidades` por `unidad` sigue sugiriendo
     el nombre válido (decisión de la spec); antes de `check_plan_implantation`, un `talud_corte`
     sin unidad dice «falta «unidad»» y no «otra unidad».
   - `PlanDato` conserva `#[serde(default)]` en `unidad` y `fuente`: quitarlo daría `E_FMT_PARSE` con
     solo la primera falta. La comprobación explícita da el código de la tabla y la lista completa.
   - Todo o nada: el embudo ya trabaja sobre una copia (`import_plan_all_or_nothing`) y
     `reimportar::preparar` sobre una entrega aparte; el `Comando` fallido deja el proyecto, su
     revisión y su journal intactos (`canal-unico-de-cambios`).
   - `to_datos` no cambia: copia unidad y fuente tal cual (CA-06). No se rellena nada.
   - Mensaje: una entrada por objeto y clave, con el vocabulario de `check_plan_implantation`:
     `nodo PZ-001: datos.caudal: falta «fuente»`, `tramo T-3: datos.longitud_origen: falta «unidad»`
     y, si faltan las dos, `falta «unidad» y «fuente»`. Prefijo común:
     `dato sin unidad o sin fuente (D146): …; …`.
   - Pista de la CLI (`match` sobre `ErrorCode::FormatField`, en `main.rs`): se amplía para remitir a
     la referencia del plan de la skill (`references/plan.md` §2, `datos`) y a `"unidad": "-"` para
     un adimensional. Una sola pista por código, sin leer el mensaje (STANDARDS).
   - Tabla de errores: la descripción de `E_FMT_CAMPO` en `error.rs` añade «un `dato` del plan sin
     unidad o sin fuente (ausente, vacía o solo espacios, D146); el mensaje nombra cada objeto y
     clave». Sin código nuevo.

2. **Exportación GeoJSON (`export`).** `node_feature` y `link_feature` dejan de usar `valor_a_texto`
   para los atributos (esa función sigue para el DXF y la capa `REDES_INFO`, que no cambian). Una
   función nueva `geojson_attr_value(family_key, attr_key, &Value) -> serde_json::Value`:
   - `Num` o `Int` con unidad declarada en el esquema de la familia (`families::family(f)?.attr(k)?.unit`
     distinta de `Unit::None`) → `{ "valor": <número>, "unidad": <Unit::symbol()> }`.
   - `Num` o `Int` sin unidad declarada (`Unit::None`, o atributo que la familia no declara) → número.
   - `Text` y `Bool` → como hoy (el texto saneado de `valor_a_texto` y el booleano como texto), para
     que CA-08 y el golden solo cambien en los numéricos.
   - El valor es el guardado; no se convierte (D146). Un `Num` no finito no llega: guardar lo rechaza
     (DAT-03); si llegara, `serde_json` lo escribe `null`.
   - La app exporta GeoJSON por la misma función (`api::exportar::export_geojson_as`): no hay cambio
     de UI ni captura `--snap`.

3. **Escena IFC (`ifc_scene`).** `stage_of` pasa a distinguir tres casos con un tipo cerrado
   `StageRead { Stage(String), NoStage, Unreadable(String) }` (o `Result<Option<String>, String>`;
   lo elige el implementador, sin `unwrap`):
   - texto no vacío, entero, decimal sin fracción → etapa (como hoy, D145);
   - atributo ausente o texto en blanco → sin etapa, sin aviso;
   - booleano o decimal con fracción → ilegible, con el valor leído como texto.
   `stage_groups` devuelve además la lista de ilegibles; `IfcSummary` gana
   `etapa_ilegible: Vec<UnreadableStage { clase, codigo, valor }>` (clase `nodo`/`tramo`, en orden de
   código). Los ilegibles siguen fuera de todo grupo y cuentan en `sin_etapa`. El núcleo publica
   `ifc_scene::WARNING_CODES` con `W_IFC_ETAPA_ILEGIBLE` (descripción y salida 0), reexportado por
   `api::ifc` elemento a elemento; la CLI (`exportar_ifc`) añade un diagnóstico `W_IFC_ETAPA_ILEGIBLE`
   por objeto (o uno con `details` de la lista) al sobre **también con `--dry-run`**, y el catálogo de
   `redes esquema` encadena el nuevo `WARNING_CODES`. El texto `redes.escena_ifc/1` no cambia: el
   guion `export_ifc.py` lee los grupos como hoy, por eso CA-10 no toca Python.

4. **Skill `redes-ingesta`** (solo texto, D5): `references/plan.md` (tabla de `datos` de nodos y
   tramos, «`datos` frente a `attrs`», trampas del contrato con el mensaje de `E_FMT_CAMPO`,
   `"unidad": "-"` para adimensionales), `SKILL.md` (regla «Conserva la procedencia» y la sección de
   etapa). La guía docs/04 (Entregar) documenta el GeoJSON exportado y el aviso de etapa.

Diagrama archify: no hace falta. No cambian módulos, dependencias ni el flujo de datos de
ARCHITECTURE.md (Traducir → Importar → … → Exportar); solo se endurece el paso «Importar» y se
rotulan dos salidas. Si el revisor lo pide, bastaría un diagrama de flujo de `read_plan` con sus
cuatro comprobaciones en orden (versión → campos → serde → `dato` completo → implantación).

## Arquitectura
Sin desviaciones. Reglas tocadas y cómo se respetan:
- `fachada-unica`: la CLI ve el error por `api` (como hoy) y el nuevo `WARNING_CODES` por
  `api::ifc`, reexportado elemento a elemento.
- `canal-unico-de-cambios`: el rechazo ocurre dentro del `Comando` de importación; no hay `op` nuevo.
- `capas-sin-ciclos`: `export` ya usa `families`; `ifc_scene` no gana dependencias.
- `io-por-puertos`: ninguna E/S nueva en el núcleo.
- Un error nuevo sería una fila de `error.rs`: no hay error nuevo, solo cambia la descripción de una.

## Interfaces
- `ingest` (privado): `fn check_plan_data_complete(plan: &Plan) -> Result<(), RedesError>`, llamado
  desde `read_plan` tras serde.
- `export` (privado): `fn geojson_attr_value(family: &str, key: &str, v: &Value) -> serde_json::Value`.
- `ifc_scene` (público vía `api::ifc`): `IfcSummary.etapa_ilegible: Vec<UnreadableStage>`,
  `pub struct UnreadableStage { pub clase: String, pub codigo: String, pub valor: String }`,
  `pub const WARNING_CODES: &[(&str, &str, i32)]`, `pub const UNREADABLE_STAGE_WARNING: &str =
  "W_IFC_ETAPA_ILEGIBLE"`.
- Contrato `redes.plan/1`: `datos.*.unidad` y `datos.*.fuente` pasan a obligatorias (sin cambio de
  versión, D146). GeoJSON exportado: atributo numérico `{valor, unidad}` o número.
- Sobre de `exportar ifc`: `data.resumen.etapa_ilegible` y diagnósticos `W_IFC_ETAPA_ILEGIBLE`.

## Puntos de prueba
Pocos puntos públicos, por la CLI salvo los golden:
- `redes importar plan` / `--dry-run` / `redes importar reimportar` con planes en `tests/fixtures`
  (o armados en la prueba) → CA-01…CA-06 en `crates/redes-cli/tests/` (archivo nuevo
  `contrato_dato.rs`, para no mezclar con los existentes). CA-01 y CA-04 comparan el `.redes` byte a
  byte y la revisión antes y después.
- Orden de comprobaciones: un plan con `unidades` (por `unidad`) sigue dando la sugerencia (la prueba
  existente de `tests/ingesta.rs` lo cubre; no se toca).
- `redes exportar geojson` sobre un proyecto con un tanque (`diametro` mm) y un filtro (`diametro` m)
  → CA-07; un objeto con numérico sin unidad, texto y booleano → CA-08. El golden de La Esperanza
  (`golden_exportaciones__geojson.snap`) cambia solo en los atributos numéricos.
- `redes exportar ifc --dry-run` sobre un proyecto con etapas 3,5 / `true` / «2» / sin etapa → CA-09;
  la misma con Blender → CA-10 (ver Riesgos y Preguntas).
- `redes esquema` → CA-11 (golden `golden_esquema__esquema.snap` + aserción directa).
- Prueba que recorre los bloques JSON de `skills/redes-ingesta` (los que declaran `redes.plan/1` o
  traen `datos`) y comprueba que cada `dato` trae unidad y fuente; los planes completos se importan
  en seco → CA-12.
- Prueba de feature `contrato-dato` (guion de terminal, se graba con `scripts/demo.ps1`): CA-01,
  CA-06, CA-07, CA-09.

## Calidad
- **ARQ**: ver Arquitectura. Radio de impacto (codegraph + búsqueda de llamadas):
  - `read_plan`: un solo llamador, `import_plan_into` ← `import_plan_all_or_nothing` ←
    `import_plan_flipping`/`import_plan_from`/`import_plan` y la prueba interna de terrazas;
    `reimportar::preparar` y `session::imports` llegan por ahí. La app, por `aplicar_con`.
  - `node_feature`/`link_feature`: un solo llamador, `geojson_text` ← `export_geojson_as` (CLI
    `exportar.rs`, app `project_actions.rs`, pruebas `golden_exportaciones`, `cotas_tramo`,
    `detalle_presentacion`, `ingesta`, `salidas`). Las pruebas existentes leen `codigo`, `estado`,
    `familia`, cotas y longitudes, no atributos de familia: no deberían cambiar.
  - `stage_of` ← `stage_groups` ← `ifc_scene` ← CLI `exportar_ifc` y `ifc_scene/tests.rs`.
    `IfcSummary` lo usan solo la CLI y esas pruebas.
  - `valor_a_texto` sigue con sus otros dos usos (DXF y `REDES_INFO`): no se toca.
- **SEG**: el `dato` se valida en el borde, al leer el plan, antes de tocar el proyecto; da
  `RedesError`, nunca pánico. El mensaje nombra objeto y clave, sin volcar el plan ni valores.
- **DAT**: no cambia `redes.project/10` ni hay migración. Todo o nada: CA-03 (varios objetos, ninguno
  entra) y CA-04 (reimportar: diseño, revisión y journal intactos). La propiedad
  `comando-fallido-intacto` no se toca (C11).
- **REN**: una pasada más sobre los `datos` del plan, sin asignaciones salvo al fallar. Medición con
  el banco de 50 000 tramos antes y después, cifra en docs/21 (ticket 01).
- **ING**: ningún número entra sin unidad y fuente ni sale sin unidad; la unidad del GeoJSON es el
  símbolo del esquema de la familia, sin conversión. Sin norma incrustada (D40), sin cálculo.
- **PRU**: un test por CA-NN que lo nombra; golden GeoJSON y esquema cambian solo donde la spec lo
  dice; mutaciones en `scripts/mutar.ps1` (BOM) de las ramas nuevas: falta unidad, falta fuente, solo
  espacios, la acumulación de todas las faltas, numérico con/sin unidad, entero vs decimal en GeoJSON,
  etapa con fracción, etapa booleana, etapa en blanco. 0 sobrevivientes con `-Solo` por ticket.
- **UX**: mensaje con objeto, clave y qué falta; pista que remite a la referencia del plan.
- **FIA**: el todo o nada ya dicho; sin `unwrap` en las ramas nuevas.

## Riesgos
- **Fixtures que hoy traen un `dato` incompleto** → al activar el rechazo fallarían pruebas ajenas.
  Escaneados los 73 `redes.plan/1` del repo fuera de `out/`: ninguno incompleto (solo los de `out/`,
  que está ignorado). Quedan los planes armados en Rust (`json!` en pruebas, demos y el banco): el
  ticket 01 corre `cargo test --workspace` y, si alguno falla, completa el `dato` del fixture (es un
  dato de prueba, no un test de otra feature: la aserción no cambia). Si hiciera falta cambiar una
  aserción, se para y se añade a «Tests existentes que cambian» de la spec.
- **Archivos compartidos con C4 y C5** (otras estaciones `plan` en paralelo):
  - `crates/redes-core/src/error.rs`: C3 cambia la descripción de `E_FMT_CAMPO`; C4 añade
    `E_PROJ_CAMBIO_EN_DISCO` y amplía `E_IO_BLOQUEADO`. Filas distintas, conflicto textual probable
    pero trivial.
  - `crates/redes-cli/tests/snapshots/golden_esquema__esquema.snap`: lo cambian C3 (tickets 01 y 03)
    y C4. **El que se integre segundo regenera el snapshot sobre `main` y no resuelve el conflicto a
    mano**; el revisor comprueba que el diff final tiene exactamente las tres partes.
  - `crates/redes-cli/src/main.rs`: C3 toca la pista de `FormatField` y la cadena del catálogo de
    avisos; C4 toca los `std::fs` del manifiesto. Zonas distintas.
  - `crates/redes-core/src/api.rs`: C3 añade reexportes en `api::ifc`; C4 y C5 probablemente en
    `project_io`/almacenamiento. Zonas distintas.
  - `scripts/mutar.ps1` (BOM UTF-8), `docs/22-decisiones.md` (D146/D147/D148, números ya repartidos),
    docs/02, docs/18, docs/21, docs/23, docs/04 y `docs/fabrica/hallazgos.jsonl`: añadidos en zonas
    distintas; el integrador conserva el BOM de `mutar.ps1` y ordena D146 antes de D147.
  - C3 **no** toca `project_io.rs` ni `saving.rs` de la app.
- **Registros centrales dentro de C3**: el golden de esquema y `main.rs` (tickets 01 y 03) y
  `mutar.ps1` (todos). Por eso 03 va tras 01; 02 corre en paralelo con 01 (no comparte golden ni
  `main.rs`) y añade sus mutaciones en un bloque propio de `mutar.ps1`, que el integrador une.
- **CA-10 necesita Blender** y hoy las pruebas de Blender se saltan en verde («skipped»), lo que la
  auditoría marca como PRU-04 (cambio C9). La spec pide que no pase en verde en silencio → pregunta
  para la puerta 2 (abajo).
- **Golden GeoJSON**: el diff puede ser grande si La Esperanza tiene muchos atributos numéricos; el
  revisor comprueba que solo cambian atributos numéricos (ni coordenadas, ni `datos`, ni texto).

## Preguntas para la puerta 2
1. CA-10 (IFC con Blender): ¿basta con que la prueba se marque `#[ignore = "requiere Blender 5.1"]`
   (sale como «ignorada», no como «pasada») y falle si se corre sin Blender, dejando a C9 el paso de
   `-Completo` que corre las ignoradas de Blender? ¿O C3 añade ya ese paso a `scripts/check.ps1`
   (lo que pisaría a C9)?
2. Aviso de etapa en el sobre: ¿un diagnóstico `W_IFC_ETAPA_ILEGIBLE` por objeto (con `at` del
   objeto) o uno solo con la lista en `details`? El plan propone uno por objeto, como
   `W_OBJETO_DESCARTADO`.

## ADRs
- Ninguno nuevo. La decisión es D146 de docs/22 (propuesta en la spec, se registra con el primer
  commit de código, ticket 01). Cambia el contrato `redes.plan/1` sin subir versión: lo cubre esa D#,
  como pide ARCHITECTURE.md §Contratos.

## Tickets
| # | Título | Bloqueado por | Modo |
|---|---|---|---|
| 01 | El plan con un `dato` sin unidad o sin fuente se rechaza entero | — | AFK |
| 02 | El GeoJSON exporta cada atributo numérico con su unidad | — | AFK |
| 03 | La etapa ilegible se avisa al exportar IFC | 01 | AFK (CA-10 con Blender: ver pregunta 1) |
| 04 | La skill de ingesta exige unidad y fuente en cada `dato` | 01 | AFK |
| 05 | Cierre: demo `contrato-dato`, decisiones y documentos al día | 01, 02, 03, 04 | AFK |
