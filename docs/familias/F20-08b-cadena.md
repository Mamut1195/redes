# F20-08b — Los nueve objetos de la cadena que no tenían pieza (MAM-1182)

`redes proyecto cadena` horneada entera con Blender: **90 de 90** objetos con pieza horneada y
`redes cantidades --grupo despiece` sin ningún objeto en `sin_despiece`. Los nueve que seguían con
la pieza paramétrica de respaldo (F17-08 §2) tienen ahora receta, contrato de despiece y piloto.

Estado: **hecho, pendiente de que el usuario apruebe las capturas** de `out/f20-08b/` (comandos en
`out/f20-08b/LEEME.md`).

La app solo dibuja lo diseñado (D22, D24): ninguna receta dimensiona ni completa una medida. Toda
medida que la receta dibuja es **dato del diseño** (atributo o `Dato` del objeto) o **forma** fijada
y versionada en el contrato (detalle de dibujo, nunca `Dato`). Lo que el diseño no trae queda `—` en
el despiece con su motivo; si falta una medida que la pieza necesita, el objeto no se hornea y
conserva la pieza de respaldo con `W_PARAMETRO_FALTANTE`.

## 1. Receta de cada objeto

| Objeto | Familia / subtipo | Receta | Dibuja | Despiece (medido) | `—` con motivo |
|---|---|---|---|---|---|
| RJ-001 | `comun.reja` / `gruesos_manual` | `build_plant_screen` (la de RJ-002, ampliada) | canal, barras inclinadas, **plataforma de escurrido** en vez del rastrillo mecánico | losa y muros (m³), barras y plataforma (u) | — |
| VL-002 | `agua.valvula` / `purga` | `build_purge_valve` (nueva, el marco de la ventosa) | te sobre la línea, ramal horizontal al pie (solera del ramal = solera de la línea), válvula de compuerta con bridas, vástago y dado | te, válvula y accionamiento (u) | pernos y empaques (catálogo de bridas), tubería de desagüe y cámara (no están en el diseño) |
| AF-001 | `comun.aforador` / `parshall` | `build_parshall_flume` (nueva) | losa plegada (convergente horizontal en la cresta, garganta que baja N, divergente que sube a −K) y muros de altura E | losa y muros (m³) | canal de llegada y transición, regla o pozo de medición |
| DI-001 | `agua.desinfeccion` / `hipoclorito_sodio` | `build_disinfection` (nueva) | losa de apoyo, tanque de solución, una bomba dosificadora por bomba declarada | losa (m³), tanque y bombas (u) | línea de dosificación |
| CS-001, CS-002 | `comun.caseta` (cualquier subtipo) | `build_shed` (nueva) | muros y losa de cubierta | muros y cubierta (m³) | contrapiso, puertas y ventanas |
| TQ-002 | `agua.tanque` / `apoyado_cilindrico` | `build_tank` (nueva) | losa de fondo, muro cilíndrico, losa de cubierta | losa, muro y cubierta (m³) | escalera, tapa, ventilación y rebose |
| LG-001 | `saneamiento.laguna` (`facultativa`, `aerobia`, `maduracion`, `lodos`) | `build_pond` (nueva) | bordos con el talud interior, dique entre celdas, lámina de agua | — (bordos y agua `no_se_cuenta`: el terraplén es movimiento de tierras, D4) | revestimiento, obras de entrada, salida e interconexión |
| CR-001 | `comun.cuerpo_receptor` / `rio`, `quebrada` | `build_outfall` (nueva) | cabezal de descarga frente al tubo que llega, con la boca del DN del tubo a su solera, y zampeado hacia el agua | cabezal y zampeado (m³) | aleros, protección del cauce |

Reutilizado: la reja manual es la receta de la reja mecánica con `subtipos` y el subtipo como
parámetro (dibuja rastrillo o plataforma); la purga usa `redes_mallas.py` y el contrato de puertos
de la ventosa (`con_dn`: la línea da el DN de los puertos, la válvula el suyo); las demás usan
`plant_units.py` sin tocarlo (así no cambia la clave de las otras 10 unidades de planta). Las piezas
que no se parecían a ninguna (Parshall, laguna, cabezal, caseta, reservorio, dosificación) son
recetas nuevas.

## 2. Partición dato / forma

| Receta | Dato (del diseño) | Forma (del contrato) |
|---|---|---|
| reja | `ancho`, `altura`, `inclinacion`, `abertura`, `espesor_barra`, `espesor_pared`, subtipo | canal 3,0 m, losa 0,25 m, barra de 0,05 m de fondo, acero; mecánica: carcasa 0,6 × 0,5 m; manual: plataforma 0,5 × 0,05 m |
| purga | `diametro_nominal`, `material`, el DN de la línea (puertos) | ramal a 90° del marco (el plano no dice a qué lado sale), te de 1,25 × DN línea, proporciones de la válvula por DN, vástago 0,3 m, dado 0,05 m |
| Parshall | `ancho_garganta` (W), `longitud_garganta` (F), `ancho_entrada` (D), `ancho_salida` (C), `longitud_convergente` (B), `longitud_divergente` (G), `altura_muro` (E), `depresion_garganta` (N), `desnivel_salida` (K), `espesor_pared`, `material` | losa 0,25 m |
| desinfección | `largo`, `ancho`, `espesor_losa`, `material`, `diametro_tanque`, `altura_tanque`, `material_tanque`, `numero_bombas` | bomba genérica 0,4 × 0,3 × 0,35 m de PVC (sin ficha del fabricante), holgura 0,2 m |
| caseta | `largo`, `ancho` (interiores), `altura` (piso a cara superior de la cubierta), `espesor_pared`, `espesor_losa`, `material` | — |
| reservorio | `diametro_interior`, alto = tapa − solera, `espesor_pared`, `espesor_losa`, `material` | losa de fondo 0,25 m (como el tanque de contacto) |
| laguna | `largo`, `ancho` (en el borde interior de la corona), `profundidad` (fondo a corona), `talud`, `ancho_corona`, `numero_celdas`, `cota_agua` | banda de 0,3 m bajo el fondo para que un corte se lea macizo, lámina de 0,02 m |
| descarga | `ancho_cabezal`, `altura_cabezal`, `espesor_cabezal`, `longitud_zampeado`, `espesor_zampeado`, `material`, el tubo que llega (dirección, solera y DN) | — |

**Parshall.** La tabla normalizada **no se calcula ni se elige**: el diseño declara la fila (las
nueve medidas) y la receta la dibuja. Sin una de ellas, el aforador conserva la pieza de respaldo y
dice cuál falta (`the_parshall_takes_its_table_row_as_declared_and_never_works_it_out`). El aforador
corre a lo largo de su tubo de llegada: el extremo convergente mira a `entrada__…` (sin ese tubo, o
con dos, la receta se niega; ver §5).

**Desinfección.** El tanque no sale de `capacidad_tanque`: sin `diametro_tanque` y `altura_tanque`
la unidad no se hornea (`the_disinfection_unit_is_never_sized_from_its_capacity`).

Atributos nuevos en el registro (`families_extra.rs`, `BAKED_STRUCTURE_DATA`): las siete medidas de
la tabla Parshall y `material` en `comun.aforador`; losa, tanque y materiales en
`agua.desinfeccion`; `espesor_losa` en `comun.caseta` y `agua.tanque`; `diametro_interior` en
`agua.tanque` (el demo ya lo usaba); cabezal, zampeado y `material` en `comun.cuerpo_receptor`; y
`espesor_pared` en `comun.aforador` y `comun.caseta`. No cambia el esquema del proyecto.

Tabla de piezas de `validar` (`pieces.rs`): la purga es una válvula recta de dos bocas montada en
la línea (como la ventosa, su DN es el de su salida) y las estructuras nuevas toman `conexiones`
(un giro dentro de ellas es de la obra y no se juzga).

## 3. Datos del demo

`demo_cadena.rs` (`declare_demo_chain_structures`) declara lo que pide cada receta como `Dato` con
la fuente «demo: dato de ejemplo, no de un diseño»; la fila de la Parshall lleva la fuente «demo:
fila W = 1 pie (0,305 m) de la tabla normalizada de la Parshall, no de un diseño» (W 0,305, F 0,61,
D 0,845, C 0,61, B 1,343, G 0,915, E 0,915, N 0,229, K 0,076 m). Cambios de cota del demo: la cresta
de AF-001 baja a 0,92 m bajo su tapa (los muros de E = 0,915 m llegan a la tapa) y es su solera; la
reja RJ-001 se apoya en su umbral; DI-001 y la descarga CR-001 se apoyan en el terreno (la descarga
recibe al emisario CL-312 a su solera). `demo/cadena-completa.redes` regenerado.

## 4. Pilotos y pruebas

Pilotos en `tools/blender/piloto/chain/` (parámetros del objeto del demo, `.glb` y `.despiece.json`
con el nombre de la clave): reja manual, purga, Parshall, desinfección, caseta (CS-001), reservorio,
laguna y descarga. El piloto de la reja mecánica de `piloto/plant/` se rehorneó (la receta ganó el
parámetro `subtype`).

- `redes-core/tests/cadena_horneada.rs`: los 90 objetos de la cadena tienen receta con sus datos
  (falla sin este ticket: 9 sin receta); cada piloto es un sólido cerrado por parte con su despiece
  según el contrato y el hormigón del despiece igual al del `.glb`; ancla de solera y una por tubo;
  unidades de las recetas iguales a las del registro; los datos del demo dicen que son de ejemplo;
  Parshall con muros a E sobre la cresta y la garganta N por debajo; reservorio, caseta, laguna y
  descarga a sus alturas; la purga montada en la línea.
- `redes-cli/tests/hornear_cadena.rs`: con Blender 5.1, los ocho pilotos se rehornean byte a byte,
  con el mismo despiece (sin Blender se salta).
- `integridad.rs` (`the_piece_table_says_what_the_recipes_say`, `the_demo_chain_has_no_integrity_defect`)
  y `planta_horneada.rs` (la receta de la reja dibuja dos objetos del demo) siguen en verde.
- Mutaciones en `scripts/mutar.ps1`: `cadena-sin-datos`, `parshall-sin-k`,
  `purga-fuera-de-la-tuberia` y `purga-sin-pieza`, todas detectadas.

Horneado de la cadena entera con caché vacía, una llamada por receta (29), CLI release: 57 s.

## 5. Lo que queda para otro ticket

- La Parshall necesita **un** tubo de llegada para orientarse; sin él la receta se niega y el lote
  entero de esa receta falla (no solo ese objeto). Lo mismo la descarga con más de un tubo.
- La purga sale siempre al lado +Y de su marco (convención del contrato): el plano no dice el lado.
- Los bordos de la laguna no cuentan en el despiece (D4); el revestimiento y las obras de entrada y
  salida esperan a que el diseño las declare.
