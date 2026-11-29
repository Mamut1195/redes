# F17-08 — La cadena completa con piezas de Blender y su recorrido de capturas (MAM-1148)

`redes proyecto cadena` (la red de F17-09 sobre el recorte Copernicus de Guamote, sin tocar su
trazado) horneada con las 22 recetas de `tools/blender` y recorrida en capturas: iso, planta, cada
tramo de la cadena con y sin terreno, foco en las unidades de planta, cortes verticales y perfiles.
La app solo dibuja: ninguna captura calcula, corrige ni mueve nada del diseño (D4, D12).

Estado: **hecho, pendiente de que el usuario apruebe el recorrido** de `out/f17-08/`.

## 1. Qué cambió

- **VL-112 ya tiene pieza.** Era la única de las 81 que una receta dibuja y quedaba con la de
  respaldo: es la válvula que cierra la distribución, con un solo tubo, y la receta pedía dos
  (`conexiones (1 tramos conectados; la pieza tiene 2 bocas)`). No faltaba un dato: en una pieza
  recta (`recto`, F17-05) la boca lejana nunca sale de un tubo, se dibuja en la prolongación, así
  que un tubo basta para el marco. Nuevo campo del contrato en la fuente `puertos`:
  `extremo_libre` (solo con `recto`): la pieza puede acabar una línea, y con un tubo la segunda
  boca es una **brida libre** a 0°, **sin DN** (no hay tubo que lo diga) y con el sentido contrario
  al del tubo (`salida__2` si el tubo llega, `entrada__2` si sale), así la retención sigue abriendo
  hacia donde va el agua. Lo lleva `build_valve.receta.json` (compuerta, mariposa, retención). No
  lo llevan la reducción (con un solo tubo, qué lado lleva cada DN sería adivinar) ni la ventosa
  (`con_dn`: pide el DN de la tubería principal a los dos lados). La clave no cambia para las
  válvulas con dos tubos (el contrato no entra en la clave, sus parámetros siguen iguales): las 11
  compuertas siguen compartiendo pieza y VL-112 hornea la segunda.
- **`--sin-terreno`** en la app: arranca con la capa Terreno apagada en cualquier escena. Con
  `--gpu3d` el terreno tapa lo enterrado (F17-09 §6); así se ve sin esperar a los recortes de
  excavación de F21-09. No es una escena nueva: es la capa que ya existe (docs/04).
- Pruebas: `a_valve_that_ends_a_line_bakes_with_a_free_far_flange` (bake.rs: compuerta con un tubo
  que llega, retención con uno que sale, reducción con uno sigue sin pieza),
  `the_chain_demo_valves_bake_to_few_pieces` (ahora las 12 válvulas tienen datos, 2 piezas) y
  `the_terrain_starts_off_only_when_asked_on_the_command_line` (app). Mutación nueva
  `extremo-libre-en-todo` en `scripts/mutar.ps1`.

## 2. Qué se dibuja con pieza de Blender

Las 22 recetas horneadas con la CLI release sobre la cadena (pozo primero, tubería al final, como
en F17-09): **81 de 81** objetos que tienen receta, con pieza; **0** con la de respaldo por falta de
datos.

| Receta | Objetos | Piezas distintas |
|---|---:|---:|
| pozo | 18 | 7 |
| tubería | 36 | 6 |
| válvula (compuerta) | 12 | 2 |
| ventosa | 1 | 1 |
| bocatoma, desarenador, cámaras de carga y de quiebre | 4 | 4 |
| unidades de PTAP y PTAR (10 recetas) | 10 | 10 |
| codo, tee, reducción, hidrante | 0 (la cadena no los tiene) | — |

**Nueve objetos no tienen receta** y siguen con la pieza paramétrica de respaldo, por decisiones ya
anotadas (F17-06 §0, F17-07 §1 y §6, docs/23): RJ-001 (reja `gruesos_manual` de la captación),
VL-002 (válvula de purga), AF-001 (Parshall: pide la tabla normalizada, que el registro no
declara), DI-001 (desinfección: su tamaño saldría de la capacidad, y eso es cálculo), CS-001 y
CS-002 (casetas), TQ-002 (reservorio), LG-001 (laguna) y CR-001 (el río, un punto de descarga). Así
que el demo **no** está aún «solo con piezas de Blender»: hacerlas es trabajo de recetas nuevas
(F20 o una ampliación de F17-06/07), que el usuario tiene que pedir (§6).

## 3. El recorrido

Lo genera `out/f17-08/recorrido.ps1` (no versionado; estos son sus pasos) desde la raíz del repo
con los binarios release, en ~11 s de capturas más ~46 s de horneado la primera vez (todo en caché
después):

```powershell
$cli = 'target\release\redes.exe'; $app = 'target\release\redes-app.exe'
& $cli proyecto cadena --salida out\f17-08\cadena.redes
# las 22 recetas, una llamada por receta: pozo primero, tubería al final
& $cli -p out\f17-08\cadena.redes biblioteca hornear --receta tools/blender/build_manhole.receta.json --sin-blend
# … build_air_valve, build_elbow, …, build_valve …
& $cli -p out\f17-08\cadena.redes biblioteca hornear --receta tools/blender/build_pipe.receta.json --sin-blend
$env:REDES_PROJECT = 'out\f17-08\cadena.redes'
# 1. toda la cadena
& $app --snap out\f17-08\iso-cpu.png --scene iso
& $app --snap out\f17-08\iso-gpu3d.png --scene iso --gpu3d
& $app --snap out\f17-08\iso-gpu3d-sin-terreno.png --scene iso --gpu3d --sin-terreno
& $app --snap out\f17-08\planta-cpu.png --scene planta
# 2. cada tramo (captacion, ptap, ptar, detalle): pintor, 3D y 3D sin terreno
& $app --snap out\f17-08\ptap-gpu3d-sin-terreno.png --scene ptap --gpu3d --sin-terreno
& $app --snap out\f17-08\detalle-cpu-rayos-x.png --scene detalle --rayos-x
# 3. foco en la planta y cortes verticales (el corte, solo en el pintor)
$env:REDES_OBJETO = 'SD-001'   # también FL-001, FI-001, RX-001
& $app --snap out\f17-08\unidad-SD-001-gpu3d.png --scene unidad --gpu3d
& $app --snap out\f17-08\unidad-corte-SD-001-cpu.png --scene unidad-corte
Remove-Item Env:REDES_OBJETO
& $app --snap out\f17-08\corte-DZ-001-cpu.png --scene corte --objeto DZ-001   # también CA-002, PZ-303
& $app --snap out\f17-08\foco-VL-112-gpu3d.png --scene foco --objeto VL-112 --gpu3d --sin-terreno
# 4. perfiles
& $cli -p out\f17-08\cadena.redes perfil --desde PZ-301 --hasta CR-001 --exageracion 5 --salida out\f17-08\perfil-colector.svg
& $cli -p out\f17-08\cadena.redes perfil --tramos TB-003,TB-004,TB-005,TB-006 --exageracion 2 --salida out\f17-08\perfil-conduccion.svg
```

Capturas (2560 × 1600) en `out/f17-08/`:

| Parte | Archivos |
|---|---|
| Toda la cadena | `iso-cpu`, `iso-gpu3d`, `iso-gpu3d-sin-terreno`, `planta-cpu` |
| Captación | `captacion-cpu`, `captacion-gpu3d`, `captacion-gpu3d-sin-terreno` |
| PTAP | `ptap-cpu`, `ptap-gpu3d`, `ptap-gpu3d-sin-terreno` |
| PTAR | `ptar-cpu`, `ptar-gpu3d`, `ptar-gpu3d-sin-terreno` |
| Pueblo | `detalle-cpu`, `detalle-cpu-rayos-x`, `detalle-gpu3d`, `detalle-gpu3d-sin-terreno` |
| Foco en la planta | `unidad-{FL-001,SD-001,FI-001,RX-001}-gpu3d` |
| Cortes verticales | `unidad-corte-{FL-001,SD-001,FI-001,RX-001}-cpu`, `corte-{DZ-001,CA-002,PZ-303}-cpu` |
| Fin de línea | `foco-VL-112-gpu3d` (brida libre), `foco-VL-111-gpu3d` (en línea, para comparar) |
| Perfiles | `perfil-colector.svg`, `perfil-conduccion.svg` |

## 4. Lo que se ve mal (revisado captura por captura)

1. **Iso de toda la cadena en `--gpu3d`**: a 5 km de cámara la red es de píxeles; con terreno no se
   ve nada de la red (enterrada o de 1–2 px) y sin terreno quedan puntos sueltos. En el pintor sí se
   lee (líneas y marcadores). Es la escala del demo, no un fallo de pieza.
2. **Con terreno, en `--gpu3d`, las unidades parecen huecas**: el terreno corta los muros a 0,3 m de
   la coronación y solo asoman los bordes (`ptap-gpu3d`, `ptar-gpu3d`). Sin terreno se ven enteras.
   Lo resuelve F21-09 (recortes de excavación).
3. **Las piezas de respaldo se ven distintas en cada modo**: casetas CS-001/CS-002, reja RJ-001 y
   purga VL-002 son **cilindros oscuros** en `--gpu3d` y cajas en el pintor; destacan junto a las
   unidades horneadas (`ptap-*-gpu3d`, `unidad-FL-001-gpu3d`, `captacion-gpu3d-sin-terreno`).
4. **`detalle` en `--gpu3d` sin terreno** (691 m): tubos de distribución y colector como hilos y
   pozos como puntos; para revisar piezas del pueblo hace falta `foco`/`pozos`.
5. **`captacion` encuadra justo**: con 70 m de alcance las obras de los extremos quedan cortadas
   en los bordes del lienzo (`captacion-gpu3d-sin-terreno`).
6. **`corte` con terreno** (`corte-DZ-001-cpu`): el objeto sale pequeño (36 m) y el terreno de la
   ladera, cortado por el mismo plano, ocupa la vista; `unidad-corte` (sin terreno, más cerca) se lee
   mejor. Los cortes de unidades (`unidad-corte-*`) y del pozo PZ-303 se leen bien: muro con poché,
   banqueta, escalones, pantallas y tubos con campana.
7. **El corte no existe en `--gpu3d`** (ya anotado en docs/23): los cortes del recorrido son del
   pintor.
8. El inspector del proyecto dice «puntos de terreno 0» con el TIN de malla de 8 400 nodos (cuenta
   solo `puntos`, no la malla): confunde.

## 5. Banco

Medido el 28/11/2026, release, Windows 11, `cargo test --release -p redes-core --test banco -- --nocapture`
(la red en peine de 20k tramos; no usa la cadena), frente a la última columna de docs/21 §4.3:

| Medida (20k tramos) | docs/21 | F17-08 | Umbral CI |
|---|---:|---:|---:|
| Ingesta | 182 ms | 178 ms | 1 000 ms |
| Escena | 7,0 ms | 6,2 ms | 100 ms |
| Abrir | 115 ms | 102 ms | 600 ms |
| Reimportar | 349 ms | 312 ms | 2 000 ms |
| Búsquedas | 8,1 ms | 7,5 ms | — |
| Escena 50k | 13,4 ms | 11,9 ms | — |
| Malla 3D 20k | ~85 ms, 22,9 MB, 1 188 B/objeto | 108,5 ms, 34,3 MB, 1 779 B/objeto | 1 000 ms, 4 000 B |

Sin regresión en lo que mide §4.3. La malla 3D pesa un 50 % más que lo anotado en §4.4, dentro
del umbral; este ticket no toca la escena 3D (la red del banco no tiene biblioteca), así que el
aumento es anterior y queda por localizar (anotado en docs/21).

Recorrido: horneado de la cadena con la caché vacía en 22 llamadas, 45,9 s (pozo 7,5 s; cada
receta con Blender ~2,2 s); las 30 capturas y 2 perfiles en 11 s; primer frame 20–23 ms en el
pintor y 40–78 ms con `--gpu3d` (GPU integrada AMD, DX12).

## 6. Para el usuario

1. **Aprobar el recorrido** de `out/f17-08/` y la regla de la brida libre (`extremo_libre`) en las
   válvulas en línea.
2. **Los nueve objetos sin receta** (§2): ¿se hacen sus recetas ahora (reja manual, purga,
   casetas, reservorio, laguna; Parshall y desinfección piden decidir qué es dato) para que la
   cadena sea entera de Blender, o se acepta F17-08 con ellos en respaldo hasta F20?
3. ¿Una escena para la red enterrada vista de cerca (p. ej. `detalle` a menos distancia) o basta
   `--sin-terreno` con las escenas que hay?
4. ¿Ampliar el encuadre de `captacion` (punto 5 de §4)?

## 7. Ajustes de F17-14 (MAM-1181)

Estado: **hecho, pendiente de que el usuario apruebe las capturas** de `out/f17-14/` (las genera
`out/f17-14/recorrido.ps1`: los pasos de §3 más `pueblo` y el foco de las piezas de respaldo en los
dos modos; `-SinHornear` reutiliza la caché).

- **Encuadre con la huella** (`captacion`, `ptap`, `ptar`, `detalle`, `pueblo`): el recuadro
  suma a cada objeto su radio en planta (el de su modelo horneado o, sin él, el de su pieza) y la
  distancia es 1,5 × la diagonal (antes 1,3 × la de los centros). La captación ya no corta las obras
  del borde (punto 5 de §4).
- **`detalle`** encuadra las manzanas a 130 m del pozo de muestra: la cámara queda a 356 m (antes
  691 m). **Escena nueva `pueblo`**: el pozo de muestra (PZ-302) de cerca, a 20 m, con sus tubos,
  campanas y cono (punto 4 de §4 y pregunta 3 de §6).
- **Iso** (punto 1 de §4): encuadra la red y no el recorte de terreno, pero la cadena mide ~2,4 km
  y la cámara sigue a 3 km, así que no basta. Con `--gpu3d`, los tubos que en pantalla serían más
  finos que 2,2 puntos se dibujan como **líneas** encima de la imagen 3D, con el color y el ancho del
  pintor (`view::distant_link_lines`). Es lo menos invasivo: no toca el shader ni la malla, solo
  añade a la capa 2D que ya lleva las etiquetas. Contra: esas líneas no las tapa el terreno (se
  ven como en rayos X). De cerca el tubo vuelve a ser malla y la línea desaparece.
- **Piezas de respaldo iguales** (punto 3 de §4): el pase 3D y los exportadores tomaban la pieza
  de `pieza_local`, que no conocía las familias de la cadena (`parts_cadena`) y caía en el cilindro
  de hierro del final; el pintor usaba `pieza_partes`. Ahora la malla es siempre la unión de las
  partes de `pieza_partes`: CS-001/002 y RJ-001 se ven como caseta y reja en los dos modos (también
  en el glTF). VL-002 ya era la misma válvula de purga en los dos; queda a 1,8 m bajo la tapa y
  junto a la conducción, como la sitúa el demo (no se corrige).
- **Inspector** (punto 8 de §4): «puntos de terreno 8400» y «de ellos, nodos de malla 8400».
- **Banco**: causa y cifras en docs/21 §4.4 («Malla 3D del banco tras F17»): 34,3 → 32,7 MB; el
  resto del aumento sobre F14-05 es el corte de los tubos en la pared del pozo y la instancia con
  inclinación (F17-04), justificado.

Pruebas: `the_3d_pass_draws_the_same_fallback_pieces_as_the_painter`,
`distant_pipes_are_lines_and_near_ones_are_not`, `the_halves_of_a_flat_quad_share_vertices` (core) y
`the_inspector_counts_the_grid_nodes_of_the_terrain` (app); mutaciones `normales-bit-a-bit`,
`respaldo-distinto`, `lineas-lejanas` y `terreno-sin-malla`.

Lo que sigue viéndose mal: con terreno, en `--gpu3d`, la red enterrada solo se ve por las líneas
lejanas y de cerca no se ve (F21-09); `detalle` con `--gpu3d` y terreno muestra líneas, no pozos
(enterrados); el corte sigue sin existir en `--gpu3d`.