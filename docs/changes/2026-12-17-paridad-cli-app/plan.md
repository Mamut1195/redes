# Plan: Paridad CLI–app — ficha del objeto, historial, aspecto del terreno y guardia PARIDAD

Spec: ./spec.md (aprobada por Jonnathan el 17/12, puerta 1, con D-1 (a) y D-2 (a); el grupo se
llama `terreno aspecto`).

## Diseño
Nada de esto es un `op` nuevo: cinco órdenes que leen (`objeto ver`, `proyecto historial`,
`proyecto rescate`, `terreno aspecto` sin opciones) o arman un `op` que ya existe (`terreno
aspecto` con opciones → `aspecto_terreno`), campos nuevos en dos sobres que solo crecen, y una
guardia de pruebas en la app. Primero se hace fácil el cambio (tickets 01–03: lo que el inspector
calcula baja al núcleo y sus valores ganan clave, sin cambiar un píxel); después cada orden es una
rebanada con su prueba de binario real; al final la guardia y el cierre.

### Refactor previo: una sola fuente para el inspector y la CLI — tickets 01, 02 y 03
Hoy la app arma textos que la CLI no puede importar (regla `fachada-unica`). Bajan al núcleo, se
reexportan en `api` y la app los llama desde allí, con el mismo texto:
- **Líneas de la pieza horneada y del despiece** (`piece_labels` de la app entero: `piece_lines`,
  `adaptable_lines`, `breakdown_line`, `breakdown_weight_line`, `missing_breakdown_line`): a un
  módulo del núcleo junto a `object_sheet` (capa de la ficha). Sus 3 pruebas (y las demás del
  archivo) viajan con él sin cambiar lo que afirman (spec, «Tests existentes que cambian»).
- **Peso del nodo** (texto de `weight_row`), **función del aforador** (`flume_function_text`),
  **historial del objeto** (predicado de `history_rows`, `history_label`, `HISTORY_ROWS`),
  **conteo del terreno** (`terrain_counts`, que ya separa «de ellos, nodos de malla»), **red de un
  objeto** (`NetworkLayer::of` ya está en el núcleo; gana su nombre de CLI `agua|saneamiento|comun`,
  D-1 (a)), **colector de una selección** (`profile_through`: nodo → su primer tramo → `colector_de`)
  y **densidad del levantamiento en un punto** (hoy `SparseMask::points_per_ha` sobre la máscara que
  la app arma con `SPARSE_MASK_SIDE`; baja una función que da la densidad en un punto sin armar la
  máscara entera, con una prueba que la iguala a la máscara, y la constante del lado de la rejilla).
- **Claves** (ticket 03): las filas del inspector que hoy se arman con `value_row`/`kv` sin clave
  (Este, Norte, cotas de terreno, tapa y solera, medidas, diámetro interior, Desde, Hasta, DN, cotas
  inicial y final, líneas de la pieza horneada, «dibujo» del tramo, resumen de atributos, cada
  entrada del historial, filas del proyecto y del terreno) ganan una clave estable. Ninguna clave
  existente cambia; nada visible cambia (CA-25).

### La ficha del objeto — tickets 04 y 05
Una función del núcleo, reexportada en `api`, arma la ficha de un objeto con la forma de D-0:
cabecera (`codigo`, `tipo`, `familia`, `subtipo`, `estado`, `red`, `desde`, `hasta`) y secciones
con filas `{clave, etiqueta, texto, valor, unidad, fuente}`. Cada fila sale de la **misma** función
del núcleo que usa el inspector (no se calcula nada que el inspector no muestre); la `clave` es,
literal, la clave del elemento del inspector (`inspector-este`, `attr-diametro`, `despiece-tubo`…),
de modo que la guardia compara una con otra sin tabla de traducción. `texto` es la cadena entera que
el inspector escribe antes de separar número y unidad para pintarlos; `valor` es el número (o el
texto) y `null` donde falta. Las filas `SheetRow` de hoy no cambian de forma (36 símbolos dependen
de ella, entre ellos `blender_scene`): la fila estructurada es un tipo nuevo que se arma desde
`SheetRow` más el número que ya tiene el modelo.

Secciones, en el orden del inspector: geometría (incluye lat/long solo si el CRS las da, D25, y la
densidad si hay levantamiento), notas de dibujo (D149, `drawing_notes`), función del aforador,
elemento fijado (referencia, nombre, licencia, fuente; `encontrado:false`; `null` sin elemento),
despiece, pieza de biblioteca y modelo, catálogo (solo con catálogos en el proyecto, accesorios por
nodo como la app), pieza horneada, datos importados, peso, atributos («N de M declarados» y los no
declarados con «—»), ficha de la familia y fichas de tema, procedencia, sin dato en el origen e
historial. Fuera, como pide la spec: el hallazgo de `validar` y las observaciones.

La biblioteca del proyecto se carga como ya la carga `cantidades --grupo despiece`; las fichas de
familia y de tema se buscan como `redes ficha` (misma carpeta y `--fichas`, ver Dudas 1). La CLI
añade un módulo propio para la orden (su `main.rs` tiene 2 583 líneas): solo despacha, llama a
`api` y envuelve en el sobre.

### `proyecto historial` — ticket 06
Lee `Project::journal` del proyecto abierto, de la más nueva a la más vieja, con el mismo predicado
que el inspector (bajado en el 02). Cada entrada: `revision`, `cuando`, `usuario` (`null` si no está,
D2), `op` y `comando` (el `Comando` serializado tal como lo guarda el journal: pegable en
`redes.comandos/1`). `--limite` (100 por omisión; ≤ 0 → `E_ARG_INVALID`), `total`, `truncado`.
`writes_files_while_running` nombra `Historial` como de solo lectura (nota del progress).

### `terreno aspecto` — ticket 07
Grupo nuevo `terreno` con la suborden `aspecto`. Sin opciones: `data.aspecto` con todos los campos
de `TerrainLook` con sus nombres de `vista_terreno` y su valor vigente, también los por omisión
(`rampa_cota_min`/`max` como `"auto"` cuando son `None`), y `data.densidad` con el umbral
(`lado_max_m`) y los triángulos que lo superan (lo que dice la leyenda). Con opciones: parte del
aspecto vigente, cambia solo lo pedido, valida en el borde con los rangos con que el núcleo sanea un
`vista_terreno` (y rechaza lo que hoy recorta: opacidad 1,5 es `E_ARG_INVALID`, no 1,0), y si el
resultado difiere aplica `Comando::AspectoTerreno` por `api::aplicar`; el único `save` de `run`
guarda. Igual → `cambiado:false`, ni revisión ni journal. `--dry-run`: el aspecto resultante, sin
guardar (el canal ya trabaja sobre la copia).

### Lo menor — ticket 08
- `objeto lista`: `red` al final de cada ítem (nodos y tramos), `--red agua|saneamiento|comun` y
  `--codigo-prefijo` (sin distinguir mayúsculas, como la búsqueda de la app); se combinan con
  `--familia` y `--estado`; los campos y el orden de hoy no cambian.
- `proyecto info`: `capas` (`{agua, saneamiento, comun}` con su conteo, como la barra lateral) y
  `terreno.nodos_malla` (`null` sin malla), del conteo bajado en el 02.
- `perfil --colector <código>`: resuelve con la función bajada en el 02 y sigue el camino de
  `--tramos`; excluyente con `--tramos` y `--desde` (clap `conflicts_with`, código 2).

### `proyecto rescate` — ticket 09
Deriva la ruta del `.rescate` del `.redes` abierto, lo lee con `read_rescue` del núcleo (la misma
validación y el mismo límite que un `.redes`), compara `revision_base` con la revisión en disco
(`recuperable`, la regla que usa la ventana de rescate, que baja al núcleo si hoy vive en la app) y
publica las diferencias por objeto con la forma de `proyecto diff` (la comparación de dos proyectos
en memoria se separa de la lectura de dos archivos en el módulo `diff` de la CLI). Nunca escribe,
borra ni carga el rescate. Enmienda de D148 en docs/22 en el mismo commit (D-2 (a)).

### Guardia PARIDAD — ticket 10
Módulo de pruebas de la app (`#[cfg(test)]`), con la tabla de la auditoría:
`Camino::{Op(op), Orden(orden, clave_o_puntero), Presentacion(motivo), Decidido(cita)}` por clave o
prefijo de clave (`attr-`, `dato-`, `despiece-`…). Cuatro pruebas: (1) toda clave pulsable de
`ribbon::actions()`, de cada desplegable abierto y del `--tree` de los estados de referencia tiene
fila, con una prueba de la guardia que siembra un botón sin fila y ve el fallo; (2) cada `Op` está
en `COMMAND_SPECS`, cada `Orden` en los `comandos` de `redes esquema` (binario real, una vez), cada
`Decidido` cita una D# de docs/22 o un apartado de docs/25 que existe, cada `Presentacion` trae
motivo, y cada `op` tiene orden propia; (3) cada valor con clave del inspector tiene `Orden` y su
texto es igual al que da la orden sobre el mismo `.redes` (para la ficha, la fila con la misma
`clave`; para otros sobres, un puntero JSON RFC 6901); (4) ninguna fila `pendiente`. Fila nueva en
el mapa de determinismo con su violación sembrada.

### Diagrama (no generado; describir para archify en `construir` si se pide)
Flujo «una sola fuente»: modelo y biblioteca → funciones de la ficha en el núcleo (`object_sheet`
y lo bajado de la app) → `api` → (a) inspector de la app (layout y claves) y (b) `objeto ver` de la
CLI (sobre D-0) → la guardia PARIDAD compara (a) con (b) clave a clave. No cambian capas ni el
esquema `.redes`; no hay ADR.

## Arquitectura
Sin desviaciones.
- `fachada-unica`: todo lo nuevo que usan la CLI y la app (ficha, líneas de pieza, peso, función,
  historial, red, colector, densidad en un punto, conteo del terreno, recuperabilidad del rescate)
  se reexporta elemento a elemento en `api`. Nada se copia de la app a la CLI.
- `capas-sin-ciclos`: el módulo de la ficha va arriba en el núcleo (depende de `object_sheet`,
  `cantidades`, `breakdown`, `catalogue`, `library_placement`, `validar::element`, `bake`, `crs`,
  `terrain_quality`, `family_sheet`, `perfil`) y nada del núcleo lo importa salvo `api`. Las líneas
  de pieza dependen solo de `biblioteca`/`base`.
- `io-por-puertos`: las fichas de tema y de familia se leen por el mismo camino que `redes ficha`;
  el rescate por `read_rescue` (`Storage`); el núcleo no lee el entorno (la carpeta de fichas la da
  la CLI).
- `canal-unico-de-cambios`: `terreno aspecto` aplica `aspecto_terreno` por `api::aplicar`; la CLI
  sigue guardando en un solo `save`; las demás órdenes nuevas no guardan.
- `claves-de-familia-en-tabla`: la red sale de la categoría del registro (`NetworkLayer::of`); el
  aforador y los accesorios con `Family::…`, sin literales.
- `fs-en-los-bordes`: ningún archivo nuevo de la CLI o la app abre el disco; la lista no sube.
- `codigos-en-su-tabla`: los errores nuevos se nombran con `ErrorCode` desde `api`; ningún literal
  `E_*`/`W_*` nuevo fuera de su tabla (la línea base de 49 no sube).
- `error-tragado`: un rescate ilegible o una ficha de tema ilegible dan su error o su fila «—» con
  la causa; nunca `let _ =` ni `.ok()` descartado.

## Interfaces
Núcleo (inglés, D13; la fachada sigue la costumbre de `api`):
- `object_card` (módulo nuevo): `ObjectCard { code, kind: Node|Link, family, subtype, state,
  network: NetworkLayer, from: Option<String>, to: Option<String>, sections: Vec<CardSection> }`,
  `CardSection { key, title, rows: Vec<CardRow> }`, `CardRow { key, label, text, value:
  Option<CardValue>, unit: Option<String>, source: Option<String> }`, `CardValue::{Number(f64),
  Text(String)}`. `pub fn object_card(p: &Project, bib: Option<&Biblioteca>, code: &str, ctx:
  &CardContext) -> Option<ObjectCard>`; `CardContext` lleva lo que el núcleo no lee solo: la
  carpeta de fichas y el aspecto vigente (lado máximo de la densidad).
- Líneas de pieza (de `piece_labels`): mismas firmas (`piece_lines(&Entrada)`,
  `adaptable_lines(&Entrada)`, `breakdown_line(&Component)`, `breakdown_weight_line`,
  `missing_breakdown_line`), `PieceLine`, `WeightLine`.
- `node_weight_text(&Node) -> Option<String>`, `flume_function(&Node) -> Option<String>`,
  `object_history(p, code, limit) -> Vec<&JournalEntry>` + `history_label(&Comando)` +
  `HISTORY_ROWS`, `terrain_counts(&Terrain)`, `NetworkLayer::key()` (`agua|saneamiento|comun`) y
  `NetworkLayer::from_key`, `collector_through(p, code) -> Result<Vec<String>, PerfilError>`,
  `survey_density_at(terrain, origin, max_edge_m, at) -> Option<f64>` y `SPARSE_MASK_SIDE`,
  `rescue_recoverable(&RescueFile, revision_on_disk) -> bool` (si no existe ya).
- `TerrainLook`: una función de validación estricta en el borde que comparte los rangos con
  `sanitised` (una sola tabla de rangos).
CLI: `objeto ver --codigo [--fichas]`, `proyecto historial [--codigo] [--limite]`, `proyecto
rescate`, `terreno aspecto [opciones de la spec]`, `objeto lista --red --codigo-prefijo`, `perfil
--colector`; `proyecto info` gana `capas` y `terreno.nodos_malla`. `command` del sobre:
`objeto.ver`, `proyecto.historial`, `proyecto.rescate`, `terreno.aspecto`.
App: claves nuevas en el inspector (ticket 03); tabla y pruebas PARIDAD (solo pruebas).

## Puntos de prueba
- Núcleo: pruebas de cada función bajada (las de `piece_labels` viajan; nuevas para peso, función,
  historial, red, colector por nodo, densidad en un punto igual a la máscara, conteo del terreno,
  recuperable) y de `object_card` en memoria (filas con `null` y «—», lat/long ausente sin CRS).
- CLI, binario real sobre copias de `demo/cadena-completa.redes` (con `biblioteca fijar` de VL-111,
  `importar catalogo` de `demo/catalogos` y `importar topografia` de `demo/topografia` donde el CA
  lo pide), archivo de prueba por orden: `objeto_ver.rs` (CA-01…CA-11), `historial.rs`
  (CA-12…CA-14), `terreno_aspecto.rs` (CA-15, CA-17), `paridad_menor.rs` (CA-18…CA-20), `rescate.rs`
  (CA-21, el archivo existe), `contrato.rs` y `golden_esquema.rs` (CA-26), y una prueba transversal
  de solo lectura y hostilidad (CA-27, CA-28). CA-29 en el banco (`--test banco`, release).
- App: `cli_equals_app` (CA-16: chip de curvas contra `terreno aspecto --curvas si`; igualdad de
  textos por orden), el módulo PARIDAD (CA-22…CA-24), capturas `--snap` antes y después (CA-25).
- Prueba de feature `paridad-cli-app` (`demos/paridad-cli-app.tape`, vhs), recorre CA-01, CA-04,
  CA-05, CA-12, CA-13, CA-15, CA-16, CA-18, CA-20, CA-21.
- Mutación `scripts/mutar.ps1 -Solo` por ticket; completa en el cierre. Cero sobrevivientes.

## Calidad
- **ARQ** — ver Arquitectura. Radio de impacto (`codegraph impact`, 17/12): `SheetRow` 36 símbolos
  (`object_sheet`, `blender_scene`, `api`, inspector): no cambia de forma. `node_measures` 4,
  `link_fields` 8, `link_lengths` 7, `node_attributes` 10, `imported_data` 10 (incluye
  `blender_scene`): se llaman, no cambian. `colector_de` 8 (`perfil`, `export/profile_view`, `api`):
  no cambia; la resolución por nodo es función nueva. `NetworkLayer` 30 (vista, árbol, capas): gana
  dos métodos, sin cambiar variantes. `read_rescue` 2: se llama tal cual. `drawing_notes` 5: se llama
  tal cual. `node_weight` 6: no cambia; su texto es función nueva. `TerrainLook` 69: no cambia de
  forma; gana validación estricta. `piece_lines` 4 (todo en `piece_labels` de la app y sus pruebas):
  se mueve entero.
- **SEG** — entradas nuevas validadas en el borde (clap para cerrados; rangos y NaN para números del
  aspecto; `--limite` > 0; `--codigo` buscado, nunca usado como ruta). La ruta del rescate se deriva,
  no se recibe. Textos del proyecto salen como cadenas JSON escapadas por `serde_json`; ninguna ruta
  del journal ni de las fuentes se abre (CA-28). Sin identidad nueva (D2, D43).
- **DAT** — sin cambio de esquema `.redes`, journal ni `redes.rescate/1`. Lectura sin efectos
  (CA-27); `terreno aspecto` escribe solo con cambio real, una entrada por orden (CA-16, CA-17). La
  ficha y el historial se leen del proyecto abierto, sin caché.
- **REN** — con 20 000 tramos (CA-29): `objeto ver` busca el objeto por código una vez y cada
  sección recorre a lo sumo una vez lo que necesita; la densidad se calcula en el punto, sin armar la
  máscara; `proyecto historial --codigo` es un filtro lineal sobre el journal. Se mide el abrir de
  hoy (115 ms, docs/21 §4.3) y cada orden en release, antes de optimizar nada; cifras a docs/21 con
  la orden que las reproduce. Sin verificar hoy.
- **FIA** — filas a medias dan `null` y «—», sin fallar; rescate ilegible falla con su código y el
  archivo queda; lectura sin cerrojo responde con `W_SIN_CERROJO` (D147).
- **ING** — cada fila numérica con `unidad` y `fuente` o `valor:null` y «—» (D4); la discrepancia del
  apoyo se publica, no se corrige (D149); lat/long solo si el CRS las da (D25); nada de hidráulica ni
  norma.
- **UX** — cada error nuevo con su pista (`objeto lista`, rangos admitidos, `--tramos` o
  `--colector`). En la app nada visible cambia: capturas `--snap` antes (01, sobre `main`) y después
  (03 y cierre) del inspector de VL-111, TB-112 y sin selección, comparadas píxel a píxel, cada una
  con su `.commit`. Estados de la ficha en la CLI (encontrado, no encontrado, sin elemento, sin
  catálogo, sin CRS, sin levantamiento) con su CA.

## Riesgos
- **Contrato roto (zona sensible `redes-cli/src/`).** Cinco tickets tocan el golden de `redes
  esquema`, `command_id`, `writes_files_while_running` y el `Cmd` de clap. → en serie; cada ticket
  cambia el golden solo con lo suyo y lo dice; `contrato.rs` fija nombres y tipos de `objeto lista` y
  `proyecto info` **antes** de añadirles campos (08 escribe primero la prueba que falla si un campo
  cambia); `ok:false` ⇔ salida ≠ 0 en cada orden nueva.
- **Mover lógica del inspector sin cambiar lo que se ve (CA-25).** `piece_labels` tiene 1 042 líneas
  y muchas pruebas; el inspector arma textos con formato fino (decimales, «—», «·»). → el 01 toma las
  capturas «antes» sobre `main` y las de referencia antes de tocar nada; 01–03 se cierran con las
  mismas capturas iguales píxel a píxel y las pruebas movidas sin cambiar sus afirmaciones
  (`regresion.py` lo vigila: «movido», no «borrado»).
- **Qué es «el texto» de una fila del inspector.** `value_row` parte «3029.890 m» en dos textos para
  pintarlos; el `--tree` puede no darlo junto. → el 03 empieza mirando qué emite `--tree` de una fila
  con clave (`inspector-latitud` ya existe) y fija cómo la prueba recupera la cadena entera, sin
  cambiar el dibujo; si exige cambiar Rune, para (vendor intocable).
- **Rendimiento con 20 000.** `SparseMask::build`, `object_breakdown` o la carga de la biblioteca
  pueden pasar de 100 ms en una red grande. → medir primero (05 y 11), densidad en un punto (02), y si
  algo no cabe, la cifra decide y se informa; no se baja el presupuesto sin Jonnathan.
- **Datos de prueba.** La cadena versionada no trae catálogo importado ni, quizá, levantamiento
  (sin verificar). → las pruebas importan `demo/catalogos` y `demo/topografia` sobre la copia; si la
  cadena no admite el levantamiento, el 05 lo dice y usa un proyecto de prueba con terreno levantado.
- **Pruebas de la app que cuentan claves del `--tree`.** Claves nuevas (03) pueden cambiar conteos de
  pruebas ajenas. → si una cambia, se para y va a «Tests existentes que cambian» antes de tocarla.
- **`mutar.ps1`** (BOM UTF-8) lo tocan casi todos los tickets; las mutaciones de `piece_labels` se
  reapuntan en el 01. → en serie; conservar el BOM.
- **Una compilación a la vez.** El 01 cambia el núcleo: `check` recompila los tres crates (~10 min,
  docs/fabrica/determinismo.md). → antes de compilar, el agente mira que haya > 8 GB de RAM libre; con
  menos, espera.

## ADRs
- Ninguno. D154 (las decisiones de la spec: CLI sin deshacer, leer el `.redes` a mano no es camino,
  ninguna orden nueva es `op` nuevo, rescate visible) y la enmienda de D148 se registran en docs/22:
  la enmienda en el 09, D154 en el cierre.

## Tickets
| # | Título | Bloqueado por | Modo | Tamaño |
|---|---|---|---|---|
| 01 | Las líneas de la pieza horneada y del despiece salen del núcleo | — | AFK | M |
| 02 | Peso, función, historial, red, colector, densidad y conteo del terreno salen del núcleo | 01 | AFK | M |
| 03 | Cada valor del inspector tiene clave, sin cambiar lo que se ve | 02 | AFK | S |
| 04 | `objeto ver`: cabecera, extremos, geometría, atributos y datos del objeto | 03 | AFK | L |
| 05 | `objeto ver`: elemento, pieza, catálogo, fichas, densidad e historial | 04 | AFK | M |
| 06 | `proyecto historial`: el journal en el sobre | 02 | AFK | M |
| 07 | `terreno aspecto`: leer y cambiar el aspecto del terreno | — | AFK | M |
| 08 | Red y prefijo en `objeto lista`, capas y malla en `proyecto info`, `perfil --colector` | 02 | AFK | M |
| 09 | `proyecto rescate`: mirar el rescate sin tocarlo | — | AFK | M |
| 10 | Guardia PARIDAD | 05, 06, 07, 08, 09 | AFK | L |
| 11 | Entradas hostiles, lectura sin efectos y presupuesto con 20 000 tramos | 05, 06 | AFK | M |
| 12 | Cierre: demo, cifras, decisiones y documentos | 10, 11 | AFK | S |

Registros centrales (no en paralelo): golden de `redes esquema` y `Cmd`/`command_id`/
`writes_files_while_running` de la CLI (04, 06, 07, 08, 09); `api.rs` (01, 02, 04, 05, 09);
`scripts/mutar.ps1` (todos); inspector de la app (01, 02, 03); `cli_equals_app` (07, 10); `docs/04`
(cada ticket de orden su sección; el cierre la frase «todo»); docs/22 (09 la enmienda, 12 D154);
docs/21 (11 mide, 12 escribe).

Orden recomendado, **en serie**: 01 → 02 → 03 → 04 → 05 → 06 → 07 → 08 → 09 → 10 → 11 → 12. Los
refactores van primero (haz fácil el cambio); 07 y 09 no dependen de ellos y pueden correr antes si
algo bloquea a 01–03.
Paralelo posible solo con `target/` propio por worktree (borrado al terminar), RAM libre > 8 GB
antes de cada compilación y nunca dos compilaciones a la vez en esta máquina: **07 ∥ 09** frente a
01–03. No compensa: comparten el golden de `redes esquema`, `main.rs` de la CLI y `mutar.ps1` (el
segundo en integrarse se pone al día y regenera el golden), un `target/` nuevo cuesta una
compilación completa y el disco ya se llenó una vez (46 GB). Recomendación: en serie.

## Dudas para la puerta 2
1. **`--fichas` en `objeto ver`.** CA-09 pide las fichas «buscadas como `ficha`, con `--fichas`»,
   pero la lista de nombres de la spec no da a `objeto ver` esa opción. El plan propone que `objeto
   ver` acepte `--fichas <carpeta>` con el mismo valor por omisión que `redes ficha` (la carpeta
   junto al ejecutable o del repo). ¿De acuerdo?
2. **Cuántas entradas trae la sección Historial de la ficha.** El inspector muestra las 6 más nuevas
   (`HISTORY_ROWS`). El plan propone que la sección de `objeto ver` traiga las mismas 6 (igual que el
   inspector, CA-09) y que `proyecto historial --codigo` use `--limite` (100 por omisión); CA-13
   compara el inspector con `proyecto historial --codigo VL-111 --limite 6`. ¿De acuerdo?
3. **Valores fuera de rango en `terreno aspecto`.** El núcleo hoy **recorta** un `vista_terreno` leído
   (opacidad 1,5 → 1,0); CA-17 pide que la CLI lo **rechace** con `E_ARG_INVALID`. El plan comparte la
   tabla de rangos y rechaza en el borde; el saneo al leer el `.redes` no cambia. ¿De acuerdo?

## Respuestas de la puerta 2 (17/12)
Desglose aprobado tal cual (12 tickets, en serie de 01 a 12). Las tres dudas, con la propuesta del plan:
1. Sí: `objeto ver --fichas <carpeta>`, con la misma carpeta por omisión que `redes ficha`.
2. Sí: la ficha trae las 6 entradas más nuevas, como el inspector; `proyecto historial --codigo` usa `--limite` (100 por omisión) y CA-13 compara con `--limite 6`.
3. Sí: una sola tabla de rangos; la CLI rechaza en la entrada y el saneo al leer el `.redes` no cambia.
