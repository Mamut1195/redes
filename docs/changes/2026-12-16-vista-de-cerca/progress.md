# Progreso: Vista de cerca (VR-01, VR-02, VR-03, VR-08)

Rama de integración: `cambio/vista-de-cerca` (sale de `fabrica/retro-2026-12-16`; se entregan juntas)
Estación actual: construir (puerta 2 aprobada el 16/12: desglose tal cual, dudas 1–6 sí)
Siguiente paso: ticket 01 · lanza: agente · puerta pendiente: ninguna hasta revisar
Ronda de revisión: —

Estas cuatro líneas son la única fuente del estado del cambio. Se actualizan al cerrar cada estación.

## Estado de tickets
Única fuente del estado de cada ticket: listo · en curso · construido · revisado.

| # | Estado | Rama | Commit |
|---|---|---|---|
| 01 | construido (cadena horneada con Blender 5.1; tiempo y tamaño en `evidencia/01-tamano-y-horneado.md`) | cambio/vista-de-cerca | 39743f39 |
| 02 | construido (pruebas CA-15 y CA-16 y dos mutaciones; sin código de producción; dudas de CA-15 y CA-16 abajo) | cambio/vista-de-cerca | este commit (… VR-03, ticket 02) |
| 03 | construido (bocas al eje, D149; pruebas CA-01, CA-02, FIA y CA-05 con el binario real; 7 mutaciones; captura `out/vista-de-cerca/03-vl111-bridas.png`) | cambio/vista-de-cerca | este commit (… VR-01) |
| 04 | construido (regla `elemento_apoyo` y notas del inspector con el mismo umbral; pruebas CA-03 núcleo y CLI con el binario real, CA-04 núcleo y app, DAT; 7 mutaciones; capturas `out/vista-de-cerca/04-*.png`) | cambio/vista-de-cerca | este commit (… VR-01) |
| 05 | listo | — | — |
| 06 | listo | — | — |
| 07 | listo | — | — |
| 08 | listo | — | — |
| 09 | listo | — | — |

## Notas
- Diagnóstico de partida: `out/inv-vista-2026-12-16/LEEME.md` (síntomas 1, 2 y 6).
- Ningún proyecto versionado trae un tramo DN 110: CA-08 necesita un proyecto de prueba propio.
- La capa oficial del repo solo tiene `valvulas/valvula-bridada@1.0`; docs/18 VR-01 dice «`@1.1`»:
  la spec usa `@1.0`, la que existe.
- Hornear la cadena (VR-03) necesita Blender 5.1: instalado en
  `C:\Program Files\Blender Foundation\Blender 5.1` (según el encargo del plan; sin comprobar que
  hornee). No hay `out/paquete/cache` en esta máquina: el 01 hornea todas las recetas desde cero.
- Plan (16/12): hoy `asignar_piezas_horneadas` hace `commit` siempre (`session/presentation.rs:36`);
  CA-13 exige que rehornear sin cambios no toque el `.redes` (plan, Dudas 1).
- 01 (16/12): `asignar_piezas_horneadas` ya no anota nada si ningún objeto cambia de pieza y la
  biblioteca es la misma. `scripts/hornear-cadena.ps1` hornea en `out/hornear-cadena/` y solo toca
  `demo/` si todo sale bien y algo cambió (ignora la hora del journal). El journal cita las recetas
  relativas al repo (`biblioteca-oficial\…`), sin carpetas de esta máquina. Mediciones «antes» y
  «después» de abrir y del primer cuadro: `evidencia/01-rendimiento-cadena.md`.
- Orden recomendado en serie: 01 → 02 → 03 → 04 → 05 → 06 → 07 → 08 → 09. El 01 no puede correr a la
  vez que una compilación.
- 16/12, orquestador: duda 1 del ticket 01 pasa al 02 (CA-16): comprobar si los tubos se dibujan con su segmento horneado o con el de respaldo; si es el respaldo, diagnosticar por qué y arreglarlo aquí solo si cabe en CA-16, si no parar y preguntar (VR-04 está fuera de alcance).
- 02 (16/12), diagnóstico de la duda 1: los tubos de VL-110 **sí** se dibujan con su segmento
  horneado (`crates/redes-core/tests/vista_de_cerca.rs`, CA-16: en la cadena sin hornear la misma
  prueba falla con el tubo de respaldo a 0,0787 m del eje; en la versionada dibuja la campana a
  0,0844 m y ningún triángulo del respaldo). No se ve unión a 2,5 m porque el segmento mide 6 m
  (ancla `salida` del `.glb`, receta: Plastigama Wavin, ficha Presión E/C, p. 2) y se tiende desde
  la boca de VL-110: la primera campana de TB-111 cae a unos 6 m, fuera del cuadro, y TB-110 llega
  a la válvula con un cuerpo cortado (las capturas a 2,5 m y a 8 m no muestran ninguna unión). La campana solo sobresale 5,7 mm del cuerpo (0,0844 frente a
  0,0787 m). Con `--objeto TB-111 --distancia 1.5` se ven campana y espiga. El tubo no trae anillo
  de junta: la receta solo lo dibuja si un catálogo declara su material (`gasket_material` nulo,
  D16). Sin cambio de código: nada que arreglar en la escena.
- 02 (16/12): `redes proyecto diff` clasifica `modelo` (la pieza horneada) como `clase: "diseno"`:
  la prueba de CA-15 exige que el único cambio sea `modelo` de «—» a una pieza (71 nodos; los
  tramos no se comparan por `modelo`) y que nodos y tramos sin `modelo` sean idénticos.
- 16/12, respuestas del orquestador a las dudas del ticket 02:
  1. (a)+(b): la captura de CA-16 es la de TB-111 a 1,5 m; la spec queda enmendada con la razón (a 2,5 m de VL-110 no cae ninguna unión).
  2. La junta no se inventa (D16): CA-16 la exige solo si un catálogo declara su material. Ticket aparte para el cierre: catálogo de la cadena demo que declare la junta como dato de ejemplo con fuente de demo, y rehornear.
  3. Aceptada la lectura de CA-15 (el único cambio es la pieza que dibuja cada objeto). Ticket aparte para el cierre: `proyecto diff` clasifica `modelo` como diseño y no compara el `modelo` de los tramos.
- 03 (16/12): `library_placement::base_height` pone primero las bocas emparejadas en el eje
  dibujado de sus tubos (promedio; un tubo sin cota o una boca sin Z no entran), después el `apoyo`
  y después la solera (D149). `ElementPlacement` gana `placed_by` (`PlacedBy::PipeAxes(tramos)`,
  `Support`, `Invert`, reexportado en `api::biblioteca`) y `support_offset_m` (altura por el apoyo
  − altura por las bocas, solo con apoyo y tubos): VL-111 fijada a la bridada oficial da −0,50 m,
  sin aplicarlo. La prueba existente `the_support_goes_to_the_invert_and_names_its_anchor` pasa a
  `ca02_…` con un elemento sin tubos emparejados (listada en la spec). CA-05 va en
  `crates/redes-cli/tests/vista_de_cerca.rs` (fija con el binario real sobre una copia de la
  cadena y compara el extremo dibujado de TB-111/TB-112 con su boca por `model_placement`). La
  escena de Blender (`blender_scene::add_nodes`) dibuja por `modelo`, no por el elemento fijado:
  comparte `model_placement`, pero hoy no exporta VL-111 como elemento. Orquestador (16/12):
  ticket aparte, fuera de este cambio (la escena de Blender exporta el elemento fijado).
- 04 (16/12): umbral `elemento_apoyo_tolerancia_m` (0,01 m, fuente «referencia de Redes, no norma»)
  en `ReglasValidacion`, en `comprobar` y en `claves`, sin subir el esquema. La regla y las notas
  comparten una sola comparación (`validar::element::support_discrepancy_m`, `>` estricto: igual al
  umbral cumple). `drawing_notes(p, n, reglas)` vive en `validar::element` (no en
  `piece_inputs`/`library_placement` como decía el plan) porque la nota da la fuente del umbral, que
  calcula `validar::threshold_source`, y `validar` ya depende de los dos; reexport
  `api::escena::drawing_notes`. La app pasa las reglas del proyecto o las de referencia, como su
  panel de validación. En la cadena versionada VL-110 y VL-111 traen pieza horneada (`modelo`), así
  que las notas de respaldo de VL-110 son hoy vacías: la prueba de la app compara además VL-110 en la
  cadena sin hornear (`demos::cadena`), donde la nota «centrado en el eje dibujado…» sigue igual.
