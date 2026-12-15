# Arquitectura

Las cinco primeras secciones son normativas: solo cambian con un ADR aceptado por Jonnathan.
El detalle histórico está en [docs/01](../01-arquitectura.md) y en la propuesta aprobada de la
fachada y el canal de comandos ([docs/25](../25-propuesta-fachada-y-comando.md), D46).

## Estilo
**Puertos y adaptadores (hexagonal) con un núcleo sin E/S**: [ADR 0002](../adr/0002-estilo-de-arquitectura.md),
el ADR de estilo (el 0001 es la biblioteca jerárquica).
`redes-core` es el interior: modelo, revisión, validación y canal de cambios. Solo habla con el
exterior por la fachada `api` (entrada) y por los puertos `Fuentes`, `Storage` y `Clock` (salida).
La CLI `redes` y la app Rune son adaptadores de entrada; el disco y el reloj, adaptadores de salida.

## Reglas de dependencia
La fuente de cada regla es la prueba que la hace cumplir; esta tabla la nombra y la explica.

| Regla (nombre exacto) | Módulo o capa | Puede importar | Prohibido | Por qué | Prueba |
|---|---|---|---|---|---|
| `fachada-unica` | `redes-cli`, `redes-app` | `redes_core::api` | cualquier otra ruta `redes_core::`; ningún módulo del núcleo nombra `api` | Una sola puerta del núcleo (D48) | `crates/redes-core/tests/facade_only.rs` |
| `capas-sin-ciclos` | módulos de `redes-core` | módulos de capa igual o inferior; `geom`, `family_schema`, `family_key` y `base` en el fondo | ciclos; aristas hacia arriba (`KNOWN_UPWARD_EDGES` vacía) | Un tipo compartido baja de capa (D47, D60) | `crates/redes-core/tests/module_layers.rs` |
| `io-por-puertos` | `redes-core` | `sources`, `storage`, `atomic_file` para el disco; `Clock` inyectado | `std::fs` y `SystemTime` fuera de esos módulos; leer el entorno | El núcleo es probable en memoria (F15-08, D55, D61) | `crates/redes-core/tests/io_ports.rs` |
| `canal-unico-de-cambios` | todo lo que cambia un proyecto | `api::aplicar` / `aplicar_con` con un `Comando` de la lista cerrada; un único `save` en la CLI | `Project::commit` desde la CLI o la app; `api::guardar` fuera de `save` | Journal completo, todo o nada (D49, D50, D53) | `crates/redes-cli/tests/canal.rs` |
| `claves-de-familia-en-tabla` | `redes-core` (salvo `demo*` y pruebas) | `Family` de `family_key` | literales `"red.nombre"` | Familias como dato (D52, D56) | `crates/redes-core/tests/family_keys.rs` |

Reglas de forma que no son de dependencia (las hace cumplir `check`, ver STANDARDS cuando exista):
ninguna función de más de 150 líneas (`function_length.rs`), y nada de `unwrap`, `expect`, `panic!` ni
`unreachable!` fuera de las pruebas (atributo `deny` en los tres crates).

## Dónde va cada cosa
| Tipo de código | Carpeta |
|---|---|
| Modelo, revisión, validación, cantidades, canal de cambios | `crates/redes-core/src/` (`model`, `revision`, `validar`, `cantidades`, `session`, `base`) |
| Tipos compartidos de capa baja | `crates/redes-core/src/base/`, `geom`, `screen`, `glb`, `port_frame`, `recipe_params` |
| Lectura y escritura de formatos (plan, DXF, topografía, LAS, catálogo, ortofoto, glTF, IFC) | `crates/redes-core/src/` (`ingest`, `export`, `gltf`, `las`, `ortho_*`, …) [POR CONFIRMAR: el estilo objetivo los separaría como adaptadores] |
| Lo que el núcleo ofrece a la CLI y la app | reexportado elemento a elemento en `crates/redes-core/src/api.rs` |
| Un error nuevo | una fila de la tabla de `crates/redes-core/src/error.rs` |
| Un cambio nuevo del proyecto | un `op` de `base::Comando` y su fila en `COMMAND_SPECS` (decisión de Jonnathan) |
| Una familia nueva | `crates/redes-core/data/familias.json` y una fila de `GEOMETRY` en `view.rs` |
| Una orden de la CLI | `crates/redes-cli/src/main.rs` (clap) y su módulo si es grande |
| Ventana, GPU, paneles | `crates/redes-app/src/` |
| Recetas de Blender | `tools/blender/X.py` y `X.receta.json` |
| Traducción de formatos ajenos | `skills/redes-ingesta/references/` (sin scripts, D5) |

## Comprobación
Las pruebas guardia de la tabla corren con `cargo test --workspace` (CI, job `calidad`). El comando
`check` que las agrupa lo define `configurar`.

## Desviaciones conocidas
Línea base de adopción: 5 desviaciones el 2026-12-14. Solo puede bajar.
| Desviación | Dónde | Plan |
|---|---|---|
| ~95 módulos `pub mod`: la fachada se impone por prueba, no por visibilidad | `crates/redes-core/src/lib.rs` | F15-13d: cerrarlos a `pub(crate)` |
| Capas intermedias sin definir: solo se fijan el fondo y `api`; un módulo de dominio puede importar `export` o `scene3d` | `module_layers.rs` | [POR CONFIRMAR] declarar niveles con nombre |
| Adaptadores de formato y render conviven con el modelo dentro del núcleo | `view`, `scene3d`, `gltf`, `ifc_scene`, `blender_scene`, `las`, `ortho_*`, `ingest`, `export` | [POR CONFIRMAR] capa o crate de adaptadores |
| La CLI usa `std::fs` directamente en lugar de `Storage` | `crates/redes-cli/src/hornear.rs`, `exportar_ifc.rs`, `loose_element.rs`, `main.rs` | [POR CONFIRMAR] |
| Demos dentro del núcleo, exentas de `io-por-puertos` y `claves-de-familia-en-tabla` | `crates/redes-core/src/demo*.rs` (feature `demos`) | [POR CONFIRMAR] |

## Estado actual y objetivo
Lo que ya cumple el estilo: fachada única, canal de cambios con `Comando`, puertos `Fuentes`, `Storage` y
`Clock`, grafo de módulos sin ciclos y bordes delgados (la CLI despacha y guarda en un solo sitio).

Lo que falta, por orden de riesgo:
1. Cerrar la visibilidad (F15-13d), para que la regla `fachada-unica` la diga el compilador y no solo una prueba.
2. Declarar las capas intermedias del núcleo con nombre (modelo → revisión y validación → formatos y escena → `api`).
3. Separar los adaptadores de formato y de render del modelo (una capa propia o un crate).
4. Llevar los accesos al disco de la CLI a `Storage`, o declararlos borde.
5. Partir los archivos más grandes (`redes-app/src/main.rs` 4 829 líneas, `view.rs` 4 703, `bake.rs` 4 089,
   `ingest.rs` 3 086). Ninguna función pasa de 150 líneas, pero los módulos sí son grandes.

## Panorama
Tres crates: `redes-core` (núcleo headless, unas 157 fuentes y ~100 módulos de primer nivel),
`redes-cli` (binario `redes`, 24 fuentes) y `redes-app` (visor Rune con wgpu, 41 fuentes). La app y la
CLI dependen del núcleo; Rune (vendorizado) solo entra en la app. Unas 113 000 líneas en `src`.

[PENDIENTE: diagrama archify del panorama y del canal de cambios, cuando Jonnathan confirme el estilo.]

## Flujo de datos
1. **Traducir**: un agente con `skills/redes-ingesta` o `skills/redes-catalogo` convierte la entrega ajena
   en `redes.plan/1`, `redes.topografia/1` o `redes.catalogo/1`.
2. **Importar**: un `Comando` de importación por `aplicar_con`, leyendo por `Fuentes` (plan, DXF propio con
   capa `REDES_INFO`, topografía o LAS, catálogo, ortofoto). Deja un informe, una `Fuente` y la huella
   del archivo en el journal.
3. **Guardar**: `project_io` escribe por `Storage` los archivos de terreno y ortofoto con su hash y después
   el `.redes`, de forma atómica. Rechaza NaN.
4. **Validar**: `validar` es puro, geométrico y con los umbrales del usuario.
5. **Revisar**: observar, cerrar, aprobar por objeto y aprobar el proyecto; `reimportar` traslada la revisión por código.
6. **Exportar**: DXF R12, GeoJSON, `.glb`, CSV de cantidades y materiales, acta, perfiles, escenas de
   Blender e IFC. La CLI envuelve cada resultado en `redes.envelope/1`.

## Contratos
No se rompen sin un ADR (o una D# de docs/22, para los que ya existen):
- Proyecto `redes.project/10` (`.redes`), con `redes.terreno/1` y `redes.ortofoto/1` a su lado.
- Rescate `redes.rescate/1` (`<nombre del .redes>.rescate`, D148): `schema`, `revision_base` y `proyecto`
  (el proyecto completo en `redes.project/10`); lo escribe y lee el núcleo (`rescue`, por `Storage`) y la app
  decide cuándo; `project_io::save_in` conserva los archivos que cita.
- Entradas: `redes.plan/1`, `redes.topografia/1`, `redes.catalogo/1`, `redes.norma/1`, `redes.comandos/1`.
- Biblioteca: `redes.biblioteca/1`, `redes.biblioteca.proyecto/1`, `redes.biblioteca.indice/1`,
  `redes.receta/1`, `redes.despiece/1`, `redes.fichas/1`, `redes.familias/1`.
- Escenas exportadas: `redes.escena_blender/1`, `redes.escena_ifc/1`.
- CLI: sobre `redes.envelope/1` con `ok:false` ⇔ salida ≠ 0; 93 códigos `E_*` con su salida (0, 1, 2, 3,
  4, 5, 7) en la tabla de `error.rs`, publicados por `redes esquema`.
- Lista cerrada de `Comando` (17 `op`), publicada por `redes esquema` desde `COMMAND_SPECS`.
- DXF propio de ida y vuelta: capa `REDES_INFO`.
