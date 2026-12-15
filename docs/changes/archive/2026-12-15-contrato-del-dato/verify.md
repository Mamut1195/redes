# Verify: Contrato del `dato`: sin unidad o sin fuente no entra

Ronda: 1 · Revisor: Claude (contexto limpio, solo lectura; sin compilar ni correr cargo ni scripts, por la compilación en curso)
Commits: `fca4878`, `aa921be`, `d3ae26e`, `a4787da`, `90f85d6`, `d7cdc9a`, `3efdac7`, `76c7a2a` (rama `auditoria/p1`)

## Veredicto: APROBADO

Sin bloqueantes. Tres observaciones (el máximo de REVIEW.md es cinco), con destino. Límites de esta
revisión: no corrí `check`, las pruebas, la mutación ni la demo; me apoyo en la lectura del diff, de la
spec y de las pruebas, y en lo que declara `progress.md`. No escribí en `docs/fabrica/hallazgos.jsonl`
(revisión de solo lectura): las observaciones van abajo para que se registren al integrar la ronda.
Lo que sí comprobé a mano: el `.mp4.commit` de la demo dice `3efdac7`, y entre ese commit y `HEAD` no
cambia ningún archivo de `crates/`, `skills/` ni `scripts/` (solo documentos).

## CA × evidencia

| CA | ¿Se cumple? | Evidencia (código y prueba) | ¿Falla sin el arreglo? |
|---|---|---|---|
| CA-01 | Sí | `ingest.rs:1139` `check_plan_data_complete`, llamada desde `read_plan` antes de tocar el proyecto; prueba `ca_01_…` (mensaje `nodo PZ-1: datos.caudal: falta «fuente»`, sin «unidad», bytes del `.redes` iguales) | Sí: `evidencia/t01-rojo.txt` (salida 0 en vez de 7) |
| CA-02 | Sí | Mismo código, `trim().is_empty()`; `ca_02_…` recorre unidad ausente, vacía y en blanco | Sí: `t01-rojo.txt` |
| CA-03 | Sí | Acumula `faults` y une con `; `; `ca_03_…` exige las tres faltas, que PZ-2 no figure y cero nodos guardados | Sí: `t01-rojo.txt` |
| CA-04 | Sí | `reimportar` entra por `import_plan_into` → `read_plan`; `ca_04_…` compara bytes, `revision` y `journal` | Sí: `t01-rojo.txt` |
| CA-05 | Sí | `ca_05_…` compara mensaje y `diagnostics` entre seco y real | Sí: `t01-rojo.txt` |
| CA-06 | Sí | `ca_06_…` (unidad `L/s` y `-`, fuente intacta); el adimensional con `"-"` pasa, no se rechaza | No aplica (es el «como hoy»), correcto |
| CA-07 | Sí | `export.rs:1004` `geojson_attr_value`, unidad del esquema de la familia con `Unit::symbol()`; `ca_07_…` y el golden | Sí: `t02-rojo.txt` |
| CA-08 | Sí | `Unit::None` o familia desconocida → número; texto y booleano por `valor_a_texto`; `ca_08_…` | Sí: `t02-rojo.txt` |
| CA-09 | Sí | `ifc_scene.rs:323` `stage_of` → `StageRead::{Stage,NoStage,Unreadable}`; `exportar_ifc.rs:149` un `Diagnostic` por objeto; `ca_09_…` (dos avisos, `etapa_ilegible` ordenado, «2» en su grupo, vacía y ausente sin aviso, sin archivo escrito) | Sí: `t03-rojo.txt` |
| CA-10 | Parcial (aprobado en puerta 2) | `exportar_ifc.rs:145` pone el mismo aviso en la salida real; `ca_10_…` está `#[ignore]` (Blender), su paso en `-Completo` queda para C9 | La prueba que lo cubre no corre en `check` (observación 2) |
| CA-11 | Sí | `error.rs` (descripción de `E_FMT_CAMPO`), `WARNING_CODES` encadenado en `main.rs` y reexportado en `api::ifc`; `ca_11_…` y el golden de `redes esquema` | Sí: `t03-rojo.txt` |
| CA-12 | Sí | `skills/redes-ingesta/references/plan.md` (trampa 8, tabla de `datos`, etapa) y `SKILL.md`; `ca_12_…` recorre los JSON de la skill, siembra un ejemplo incompleto y lo detecta, e importa en seco los planes enteros | Sí: `t04-rojo.txt` |

Pruebas fuera de la tabla: la de feature `feature_contrato_dato_no_number_enters_or_leaves_without_its_unit`
(CA-01, CA-06, CA-07, CA-09 por la CLI) y la demo `demos/contrato-dato.tape`, con video enlazado en
`progress.md` y su `.commit` igual a `3efdac7`.

## Búsqueda adversarial

- **Caminos de entrada de un `dato`.** El plan tiene un solo embudo (`import_plan_into` → `read_plan`):
  importar, `--dry-run` y `reimportar` pasan por él. Ningún `Comando` de `aplicar` ni `biblioteca aplicar`
  recibe un `Dato` del usuario: `biblioteca::aplicar_a` escribe `modelo:<id>` con la unidad fija (`m3`, `m2`).
  Los números que Redes mismo fabrica (`dato_m`, con la fuente del plan y unidad `m`) llevan las dos.
  El único otro lector de `Dato` externo es el DXF propio (observación 1).
- **Legítimos rechazados.** No: el adimensional con `"-"` pasa (CA-06), el valor `0` y los enteros no se
  miran (solo `unidad` y `fuente`), y un nombre de campo mal escrito (`unidades`) se rechaza antes por
  `revisar_campos`, con su sugerencia.
- **Rechazo e `.redes`.** Todo ocurre en `read_plan`, antes de `plan_crs` y de cualquier escritura; CA-01,
  CA-03 y CA-04 comparan bytes. El orden «campos fuera del contrato primero» se respeta.
- **GeoJSON.** Los consumidores documentados (docs/04, skills `redes-*`) no leen atributos de familia del
  GeoJSON que Redes exporta: la referencia `geojson-sig.md` trata del GeoJSON ajeno que entra y no cambia;
  el único consumidor en código es la propia exportación. La guía (docs/04, «Propiedades del GeoJSON»)
  documenta el nuevo formato. Ningún atributo numérico queda como texto: `Num` e `Int` pasan por
  `geojson_attr_value`; texto y booleano siguen como texto, como pide la spec.
- **IFC.** `W_IFC_ETAPA_ILEGIBLE` se emite por objeto en seco (`exportar_ifc.rs:112`) y en real (`:145`);
  `stage_of` no redondea (`3.5` y booleano van a `Unreadable`, `3.0` sigue siendo la etapa `3`, D145) y
  los borrados no se cuentan. No se inventa etapa.
- **Documentos.** D146 en docs/22 dice lo que hace el código (plan, GeoJSON, etapa, orden de
  comprobaciones, sin lista de unidades). La skill `redes-ingesta` coincide: mensaje, `"-"`, etapa texto o
  entero.

## Observaciones

1. **El DXF propio aún admite un `dato` con unidad o fuente vacías** · `crates/redes-core/src/ingest.rs:2365`
   (`datos_of_info`) · un `DATOS|P1|caudal=12.5==` (cuatro partes, las dos últimas vacías) entra como `Dato`
   con `unidad: ""` y `fuente: ""`, que es el número sin fuente que D146 cierra en el plan · severidad:
   observación. La spec lo deja fuera de alcance (DXF editado a mano y fidelidad de tipos son C7, DAT-04,
   PRU-02) y es preexistente. Destino: C7 (ticket), no bloquea. No la reproduje con el binario.
2. **El aviso de etapa en la exportación real no tiene prueba en `check`** · `exportar_ifc.rs:145` ·
   escenario: quitar `.with_diagnostics(unreadable_stage_warnings(&model))` de la rama real no rompe ninguna
   prueba que corra por defecto; solo lo detectaría CA-10, que está `#[ignore]` (decisión de la puerta 2,
   su paso en `-Completo` es de C9), y `progress.md` ya lo dice («sin prueba de mutación para el aviso en la
   exportación real»). Severidad: observación. Destino: C9 (ticket ya previsto); mientras tanto la rama real
   comparte la misma función que la seca, que sí está cubierta por CA-09.
3. **El banco de 50 000 tramos no ejercita la pasada nueva** · `docs/21-cifras-medidas.md` §4.41 y
   `evidencia/banco-50k.txt` · el plan del banco no trae `datos`, así que la medida solo recorre los
   objetos; la spec (REN) pide que la ingesta no empeore, y la cifra de docs/21 lo dice con honestidad
   («aquí solo se mide el recorrido de los objetos»), pero no prueba el caso con `datos` en cada objeto. La
   primera corrida de reimportar salió bastante más alta que las otras dos (documentado como ruido, con una
   segunda corrida que no lo repite). Severidad: observación. Destino: descartada para este cambio (el
   coste es lineal y son dos `trim` por dato); si se quiere cifra, un banco con `datos` va con C11.

## Registro de hallazgos (pendiente de escribir al integrar)

- `2026-12-15-contrato-del-dato-r1-ING-01` · `ing/dato-sin-fuente` · observación · DXF propio (obs. 1)
- `2026-12-15-contrato-del-dato-r1-PRU-02` · `pru/criterio-sin-test` · observación · aviso real sin prueba en `check` (obs. 2)
- `2026-12-15-contrato-del-dato-r1-REN-03` · `ren/sin-medicion` · observación · banco sin `datos` (obs. 3)
- Línea de ronda: `{"ronda_cerrada": 1, "cambio": "2026-12-15-contrato-del-dato", "veredicto": "APROBADO"}`
  y luego `hallazgos.py validar`.

## Siguiente paso
`/entregar` · lanza: Jonnathan · puerta pendiente: 3 · estado en: `progress.md`.
