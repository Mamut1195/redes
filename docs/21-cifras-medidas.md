# 21 — Cifras medidas (y cómo reproducirlas)

> Este documento manda sobre cualquier número que aparezca en los informes anteriores
> (`docs/10` a `docs/17`). Aquellas páginas se conservan como historia del proyecto; varias de sus
> cifras se escribieron antes de que el código cambiara y ya no son ciertas.
>
> Medición: **2026-11-21**, binarios `--release`, `cargo test --workspace` en el mismo árbol.

## 1. Registro de familias

| Concepto | Cifra | Cómo se comprueba |
|---|---:|---|
| Familias | **47** | `redes capacidades` (campo `data.familias`) |
| Subtipos | **321** | suma de `subtipos` por familia |
| Atributos declarados | > 400 | `redes capacidades` |
| Prueba que lo fija | — | `capacidades_publica_el_registro_completo` (47 y 321 exactos) |

El registro se compone de 29 familias del consejo original (216 subtipos) más 17 familias de la
cadena de agua cruda con 95 subtipos, 17 subtipos nuevos en familias existentes y 13 retirados (sin
alias): `216 + 95 + 17 − 13 = 315`; el consejo del 30/11 (F20-02) quitó 4 sin fuente (`pozo.inspeccion_rectangular`, `camara.compensacion`, `descarga.pozo_infiltracion`, `descarga.rebose_tanque`): **311**; RD-I5 (03/12) añadió `camara.tanque_tormenta`: **312**; RD-M9 (08/12, D81) añadió `accesorio.junta_desmontaje`, `accesorio.adaptador_brida_espiga` y `cruce.alcantarilla_vial`: **315**; F20-07b paso 4 (09/12, D87 e, D90) añadió la familia `saneamiento.filtro_percolador` con los seis subtipos de la tabla E.4.20 del RAS 2000: **47 familias y 321 subtipos**.

## 2. Salidas glTF

| Proyecto | Triángulos | Bytes | Primitivas | Dimensiones |
|---|---:|---:|---:|---|
| Ciudad de demostración | **31 710** | 3 439 708 | 20 | 900 × 696 × 71,8 m |
| Catálogo de piezas | **7 682** | 852 132 | 30 | 120 × 48 × 11,5 m |

Reproducir:

```powershell
redes -p demo/ciudad-san-bartolo.redes exportar gltf --salida out/ciudad.glb
redes biblioteca cantidades --glb out/ciudad.glb
```

Ojo: los bytes del `.glb` y los triángulos que reporta `biblioteca cantidades` incluyen el terreno
y los edificios cuando el proyecto los tiene. Las cifras de los informes antiguos («26 810
triángulos», «1,1 MB») corresponden a una versión anterior del exportador.

## 3. Demostraciones

| Proyecto | Objetos | Arcos | Red (m) | Familias distintas |
|---|---:|---:|---:|---:|
| `demo/ciudad-san-bartolo.redes` | 43 | 37 | — | 8 |
| `demo/cadena-completa.redes` (terreno Copernicus, F17-09; ramal norte y caseríos, F20-13b) | **115** | **47** | **5 381,7** | 32 |
| `demo/catalogo-piezas.redes` | 49 | 8 | — | 12 |
| `demo/plantilla.redes` | 3 | 2 | 50,0 | 2 |

Reproducir: `redes -p demo/cadena-completa.redes cantidades`.

## 4. Rendimiento

| Medida | Valor | Contexto |
|---|---:|---|
| `redes vista` de la ciudad | **31,5 ms** | release, proceso completo incluido |
| Reconstrucción de la ciudad (p95) | **34,5 ms** | `cargo test --test rendimiento`, perfil de depuración |
| Reconstrucción con corte (p95) | **33,9 ms** | ídem |
| Catálogo completo (p95) | **6,6 ms** | ídem |
| Pase 3D de 700 pozos | < 400 ms primer frame | `--gpu3d --snap`, incluido el arranque de wgpu |

En release la reconstrucción baja a ~9–12 ms. El «p95 247 ms → 2,5 ms» de `docs/16` no tiene banco
reproducible detrás: se retira como afirmación.

### 4.1 Índices del proyecto (F14-01)

Red sintética de `redes.plan/1` (`plan_sintetico` en `crates/redes-core/tests/indices.rs`), release,
2026-11-25. «Antes» es el recorrido lineal previo a F14-01 (cifras del informe de la rama); «después»,
medido al integrar con `cargo test --release -p redes-core --test indices -- --include-ignored --nocapture`.

| Medida | 50k antes | 50k después | 20k después |
|---|---:|---:|---:|
| Ingesta del plan | 91 s | **485 ms** | 194 ms |
| Escena (`build_opts`, mediana de 3) | 4,0 s | **49 ms** | 21 ms |
| Reimportar la misma entrega | 167 s | **912 ms** | 389 ms |
| Abrir el `.redes` (incluye `reindexar`) | 279 ms | **269 ms** | 103 ms |
| Búsquedas por código e id (3 por tramo) | — | 24 ms | 9,5 ms |

Abrir no empeora de forma medible: reconstruir el índice es lineal y queda dentro del ruido de la
deserialización.

### 4.2 Pase 3D sin regenerar ni copiar (F14-02, F14-03)

Ciudad (`demo/ciudad-san-bartolo.redes`), release, `--gpu3d`, 2026-11-25 (cifras de la rama).

| Medida | Antes | Después |
|---|---:|---:|
| Cambio de cámara (arrastrar, rueda, botón de cámara) | 6,03 ms | **0,008 ms** |
| Regeneraciones de malla en 30 cambios de cámara | 30 | **0** |
| Bytes copiados por frame con la escena quieta | 3,6 MB (0,46 ms con el mutex) | **0** |

La malla solo se regenera si cambia `ClaveMalla` (proyecto y revisión, capas, biblioteca); la
exageración vertical va en la matriz. Pruebas `mover_la_camara_en_3d_no_regenera_la_malla` y
`la_escena_quieta_no_se_vuelve_a_subir`.

### 4.3 Banco de 20k tramos, perfil y escena (F14-10, F14-09, F14-04, F14-07)

Red en peine de `tests/comun` (sin azar), release, Windows 11 de 16 hilos, 2026-11-27, con
`cargo test --release -p redes-core --test banco -- --include-ignored --nocapture` (escena: mediana
de 9 `build_opts`, vista encuadrada 900×600). Cada columna se midió al integrar ese paso en `main`.

| Medida (20k tramos) | F14-10 | + perfil F14-09 | + escena F14-04/07 | Umbral CI |
|---|---:|---:|---:|---:|
| Ingesta | 392 ms | 184 ms | 182 ms | 1 000 ms |
| Escena | 30,1 ms | 18,8 ms | **7,0 ms** | 100 ms |
| Abrir | 217 ms | 121 ms | 115 ms | 600 ms |
| Reimportar | 697 ms | 335 ms | 349 ms | 2 000 ms |
| Búsquedas | 14,9 ms | 8,7 ms | 8,1 ms | — |
| Escena 50k | 77,5 ms | 49,9 ms | **13,4 ms** | — |

Repetido al cerrar F17-08 (28/11/2026, mismo comando): ingesta 178 ms, escena 6,2 ms, abrir
102 ms, reimportar 312 ms, búsquedas 7,5 ms, escena 50k 11,9 ms: sin regresión. La fase «malla
3D» sí creció frente a §4.4: 20k en 108,5 ms (antes ~85) y **34,3 MB, 1 779 bytes por objeto**
(antes 22,9 MB y 1 188), dentro de los umbrales (1 000 ms, 4 000 bytes). Localizado y en parte
corregido en F17-14: §4.4, «Malla 3D del banco tras F17».

F14-04 pedía la escena ≥ 3× más rápida: con el mismo perfil, ×2,7 a 20k y ×3,7 a 50k (×4,3 a 20k
frente a antes de F14-09). Depuración con dependencias en `opt-level 2`: escena 20k 93 ms.

`tests/escena.rs` (`banco_escena`, ignorado, mínimo de 15, release), antes → después de F14-04/07:

| Cámara | Antes | Después | Primitivas |
|---|---:|---:|---:|
| Red 20k encuadrada | 17,3 ms | **6,5 ms** | 40 299 |
| Red 20k de cerca | 444 ms | **5,4 ms** | 3 054 → 493 |
| Ciudad encuadrada | 3,8 ms | **2,1 ms** | 12 009 |
| Ciudad de cerca | 3,9 ms | **1,3 ms** | 12 494 → 541 |

De cerca, el recorte por pantalla deja fuera lo que no se ve antes de teselarlo y ordenarlo. La
selección por rejilla: con 20k encuadrados un clic mira < 10 % de los 40 299 objetos (las filas
lejanas se apiñan); de cerca, < 50.

### 4.4 Pase 3D con instancias, LOD y recorte (F14-05)

Red en peine de `plan.py` (la misma que `tests/comun`), importada con `redes importar plan`.
Captura `redes-app --gpu3d --snap … --scene iso` en release, el 27/11/2026, en una AMD Radeon
integrada (DX12) cuyo `max_buffer_size` es **256 MB**. «MB de GPU» es lo que pide la escena:
antes, vértices sin índices; ahora, vértices + índices + búfer de instancias del peor caso. El
tiempo es el del proceso entero, de arrancar a escribir el PNG. La RAM es el pico del proceso.

| Red | MB de GPU antes → después | Triángulos dibujados | Primer frame | Proceso entero | RAM pico |
|---|---:|---:|---:|---:|---:|
| 5k tramos (10 374 objetos) | 285 (recortado a 255) → **5,9** | 2,8 M → 124 488 | 219 → **60 ms** | 4,7 → **0,9 s** | 1 023 → **243 MB** |
| 20k tramos (40 299 objetos) | 1 110 (recortado a 255: se veía ~¼ de la red) → **22,9** | 10,8 M → 483 588 | 2 750 → **135 ms** | 12,9 → **1,1 s** | 2 920 → **319 MB** |
| Ciudad demo | — → — | 33 320 → 11 874 | 48 → 41 ms | 0,97 → 0,65 s | 243 → 208 MB |

Antes, con 5k y 20k, la escena no cabía en el búfer de 256 MB y se dibujaba solo una parte. Ahora
se dibuja entera y sin aviso. La captura de la ciudad se ve igual que antes: misma vista, LOD
completo de cerca y cajas de 1 a 3 px de lejos. En la escena `pozos` el recorte deja 960
triángulos de 33 320. Captura de la red de 20k entera: `docs/img/gpu3d-20k.png`.

Exportación glTF (`redes exportar gltf`, release, proceso entero). Las piezas iguales comparten
malla y el binario se escribe sin copias intermedias:

| Red | Antes | Después |
|---|---:|---:|
| 5k tramos | 286 MB, 34,9 s, 1,0 GB de RAM | **6,8 MB**, 0,3 s |
| 20k tramos | 1 111 MB, 25,9 s, 4,0 GB de RAM | **26,2 MB**, 3,6 s, 80 MB de RAM |
| Ciudad demo | 3,4 MB, 95 ms | 3,5 MB, 82 ms (43 piezas distintas: no comparte) |

El `.glb` de 20k tiene 20 201 nodos y 2 mallas (241 710 triángulos guardados, 10,8 M dibujados).

Banco (`tests/banco.rs`, release, fase «malla 3D»): la escena de 20k tramos se arma en ~85 ms
(umbral CI 1 000 ms) y pide 22,9 MB, 1 188 bytes por objeto (tope 4 000; antes ~55 kB por pozo).
#### Malla 3D del banco tras F17 (F17-14)

Misma fase del banco (`cargo test --release -p redes-core --test banco -- --nocapture`), medida en
cada commit que tocó `redes-core` desde F14-05, con un volcado de la escena (vértices e índices de
prototipos y lotes, instancias), 28/11/2026:

| Commit | Malla 3D 20k | MB | B/objeto | Vértices de los lotes | Búfer de instancias |
|---|---:|---:|---:|---:|---:|
| `80fe8ac` F14-05 | 83,7 ms | 22,9 | 1 188 | — | — |
| `17fc39f` F17-07 | 84,7 ms | 22,9 | 1 188 | 279 366 | 10,99 MB |
| `5cfd0fb` F17-04 | 99,7 ms | 32,5 | 1 688 | 483 588 | 13,74 MB |
| `8a697ef` F17-09 | 103,8 ms | 34,3 | 1 779 | 534 312 | 13,74 MB |
| F17-14 | 105,6–109,0 ms | **32,7** | **1 700** | ~490 000 (del total) | 13,74 MB |

Índices iguales en todos (723 564: los mismos 241 188 triángulos). Dos causas:

- **F17-04 (justificado).** Los tubos se cortan en la pared del pozo en vez de cruzarlo. Antes los
  tramos colineales del peine se tocaban en el centro del pozo y compartían el anillo del extremo
  (mismo punto, misma normal): 1,16 vértices por triángulo. Cortados, no se tocan: 2,0. Son
  +7,3 MB de vértices. Además la instancia pasó de 32 a 40 bytes para llevar la inclinación del
  tubo horneado en pendiente (+2,7 MB). El tiempo sube por esos vértices y por buscar el ancla
  de cada extremo (`drawn_axis`). Es el precio de dibujar bien el tubo; se queda.
- **F17-09 (corregido).** Con el origen centrado al importar cambiaron los últimos bits de las
  coordenadas locales, y las dos mitades de cada cara plana del tubo, con la normal calculada por
  separado, dejaron de coincidir bit a bit: 2,2 vértices por triángulo. `add_indexed` compara ahora
  las normales a 1/65 536 (prueba `the_halves_of_a_flat_quad_share_vertices`, mutación
  `normales-bit-a-bit`): 34,3 → 32,7 MB.

Queda un ~43 % sobre §4.4 en memoria y ~25 % en tiempo, lejos de los umbrales del CI (4 000 B por
objeto, 1 000 ms).

### 4.5 Deshacer por diferencias (F14-08)

Red en peine de `tests/comun` con 20k tramos (20 200 pozos, 20 099 tramos), 20 observaciones
seguidas en pozos distintos (`tests/undo.rs`,
`twenty_steps_on_20k_links_weigh_a_tiny_fraction_of_copies`, 27/11/2026). La memoria se estima
con el tamaño en JSON de lo que guarda la pila: el proyecto entero antes, solo los objetos y
entradas del journal que cambiaron ahora. La RAM real de una copia es mayor que su JSON (cadenas y
mapas en el montón), así que la cifra de antes se queda corta.

| Pila de 20 pasos | Antes (20 copias del `Project`) | Después (diferencias) |
|---|---:|---:|
| Red de 20k tramos | **270,1 MB** | **14,9 kB** (~750 B por paso: el pozo antes y después y la entrada del journal) |

El paso guarda lo que cambió, no el tamaño de la red: el umbral de la prueba es < 1 % de las
copias y < 4 kB por paso.

### 4.6 Horneado de piezas en Blender sin ventana (F17-01)

Pozo prototipo `tools/blender/build_manhole.py`, Blender 5.1.0, Windows 11, 28/11/2026; tres
horneados por juego de parámetros (detalle en docs/17 §10.2).

| Medida | Valor |
|---|---:|
| Tiempo por pieza (508–1 020 triángulos) | **2,0–2,2 s** |
| de ellos, arranque de Blender (`-b --factory-startup --python-expr "pass"`) | 1,54–1,68 s |
| `.glb` iguales byte a byte con los mismos parámetros | **3 de 3** en los 3 juegos |

Se rehace con `blender -b --factory-startup --python-exit-code 1 --python tools/blender/build_manhole.py -- params.json`
dos veces y comparando `Get-FileHash` de las salidas.

### 4.7 Horneado en lote y caché (F17-02)

Pozos distintos (diámetro y profundidad distintos en cada uno), 764 triángulos y ~37 kB por pieza;
Blender 5.1.0, CLI en release, Windows 11, 28/11/2026 (detalle en docs/17 §11.5).

| Medida | Valor |
|---|---:|
| Arranque de Blender | 1,50 s |
| 10 piezas en 10 procesos | 20,8 s |
| 10 / 100 piezas en **un** proceso | **2,51 / 7,18–7,22 s** |
| Pieza añadida a un lote | ~0,053 s |
| `biblioteca hornear` con proyecto, 1 / 10 / 100 pozos sin caché, sin `.blend` | 2,28 / 2,55 / 7,35 s |
| ídem, 10 / 100 pozos con `.blend` de revisión (por defecto) | 2,60 / 9,03 s |
| `biblioteca hornear` con proyecto, 1 / 10 / 100 pozos en caché (sin Blender) | **26 / 31 / 86 ms** |
| `.glb` de un lote igual byte a byte al horneado suelto | sí (lotes de 1, 10 y 100) |
| `.glb` igual con y sin `.blend` de revisión | sí (3 de 3) |
| Tamaño del `.blend` de revisión (sin comprimir) | ~585 kB por pieza |

Se rehace con un plan de N pozos con `diametro`, `cota`, `cota_tapa` y `attrs.espesor_pared`/`material`,
`redes -p x.redes biblioteca hornear --receta tools/blender/build_manhole.receta.json` dos veces
(la primera hornea, la segunda sale de la caché) y `segundos_blender` del sobre.

### 4.8 Pozo piloto en la red (F17-03)

Blender 5.1.0, CLI en release, Windows 11, 28/11/2026 (detalle en docs/17 §12.7).

| Medida | Valor |
|---|---:|
| Pozos de `redes proyecto cadena` horneados | 18 de 18 |
| Piezas distintas (las anclas entran en la clave) | 7 |
| Hornear las 7 en un proceso, con `.blend` | 2,49 s |
| Triángulos por pozo: sin tubos / con dos / piloto con tres | 1 676 / 1 868 / 1 940 |
| Piloto versionado (`tools/blender/piloto/`) | 93 kB, cerrado, 1,7 × 1,7 × 2,6 m |
| Triángulos del pintor, escena `foco` de la cadena con modelos | 6 134 |

### 4.9 Terreno real del demo (F17-09)

Binarios release, Windows 11, 28/11/2026 (detalle en docs/familias/F17-09-ejemplo-real.md §5).

| Medida | Valor |
|---|---:|
| Recorte Copernicus GLO-30 (`demo/topografia/`) | 120 × 70 nodos, 68 kB |
| TIN | 8 400 vértices, 16 422 triángulos |
| `redes importar topografia` en un proyecto vacío | 41 ms |
| `demo/cadena-completa.redes` | 1,7 MB (antes 0,28 MB) |
| Objetos de la cadena con pieza horneada (22 recetas) | 80 de 81; **81 de 81** desde F17-08 (VL-112 con brida libre); 9 de los 90 sin receta; desde F20-13b, 115 de 115 (ramal norte con codos y tee de catálogo y los caseríos con séptico, FAFA e Imhoff) |
| Horneado de la cadena entera, caché vacía (F17-08) | 22 llamadas, 45,9 s (18 con Blender, ~2,2 s cada una; pozo 7,5 s) |
| Horneado de la cadena entera, caché vacía (F20-13b, 115 objetos) | 35 llamadas (todas las recetas, como `empaquetar.ps1`), 111,6 s con Blender 5.1 |
| Recorrido de capturas F17-08 (30 PNG y 2 SVG) | 11 s; primer frame 20–23 ms en el pintor y 40–78 ms con `--gpu3d` |

### 4.10 Paquete portable con la cadena horneada (F17-10)

`powershell -File scripts/empaquetar.ps1`, release, 28/11/2026: **zip de 12,5 MB** (13 134 808
bytes), 34,7 MB descomprimido. La cadena horneada son **30 piezas, 1,3 MB** de `.glb` (sin `.blend`);
recetas, módulos y pilotos (91 archivos) y la skill con sus 7 referencias. Con la caché vacía, el
paquete entero (compilación incremental + horneado con Blender 5.1) tardó 4,2 min.

Prueba de humo con el `redes.exe` del paquete desde `%TEMP%`, fuera del repo, con
`REDES_BLENDER` apuntando a un archivo que no existe: `proyecto cadena` (33 ms), `importar
topografia` del recorte del paquete (38 ms), las 22 recetas con `--receta tools/blender/X.receta.json`
(29–261 ms cada una, **todas de la caché del paquete, 0 horneadas**: 81 de 81 objetos con pieza),
`validar`, `exportar dxf` y `cantidades --csv` (20 ms cada una) y `redes-app --snap` de la cadena
recién horneada (`ptap --gpu3d`, 0,9 s) y de la demo del paquete: todo con salida 0.

### 4.11 Despiece y lista de materiales de la cadena (F20-10, F20-11)

30/11/2026, `redes` release, Blender 5.1: `redes proyecto cadena` + catálogo de PVC + las 22 recetas
con caché vacía (pozo y tubo con `.blend`): **44 s** en total. `cantidades --grupo despiece` de la
cadena: **75 líneas** de 81 objetos con despiece (9 sin pieza horneada); el CSV, 75 filas.

### 4.12 Coste de compilar (F20-10, 30/11/2026)

Worktree nuevo, `CARGO_BUILD_JOBS=2`, Windows, RAM pico de `rustc`+`cargo`+enlazador muestreada cada
segundo:

| Orden | `CARGO_INCREMENTAL` | Tiempo | RAM pico | `target/` después |
|---|---|---|---|---|
| `cargo test --workspace --no-run`, desde cero | 0 | 109 min | 3,2 GB | 2,2 GB |
| `cargo test -p redes-core --no-run`, tras cambiar `redes-core` | 1 | 76 s (la primera, con todo el crate) / 12–22 s después | 1,5 GB | 3,3 GB |
| `cargo test -p redes-app`, tras cambiar la app | 1 | 13 min la primera (recompila Rune y las dependencias del `vendor` con otras banderas) / 35 s después | — | — |
| `cargo clippy` de los tres crates | 1 | 7,4 min | — | — |
| `cargo build --release -p redes-app -p redes-cli` | 0 | 12 min (desde cero) / 5 min (tras cambiar `redes-core`) | 3,8 GB | 12,8 GB (debug incremental + clippy + release) |

Cambiar `CARGO_INCREMENTAL` invalida también las dependencias de `vendor/rune` (son rutas locales,
compiladas con la misma bandera que el workspace): la primera compilación tras el cambio paga Rune
entero. Después, el incremental baja el ciclo de pruebas de un crate a decenas de segundos, a cambio
de un `target/` mucho más grande.

### 4.13 Pasada completa de mutación (01/12/2026)

`powershell -NoProfile -File scripts/mutar.ps1` sobre main `4d52d87`: **196 mutaciones en 37,8 min,
0 supervivientes**. Tres salieron «no aplicable» porque F20 había movido su código; se renovaron sus
patrones (`tee-referencia-en-el-ramal`, `inspector-forma-sin-ambar`, `camara-boca-sin-diseno`) y las
tres salen «Detectada» con `-Solo`.

### 4.14 Terreno grande: cifras de partida (F21-00)

Medido antes de optimizar nada, el 01/12/2026, binarios release, en la máquina de referencia
(Ryzen 9 5900HX, 32 GB, Windows 11). Terreno sintético determinista
(`redes_core::demo_terrain`, semilla 21): ladera de 6,1 × 4,1 km con una quebrada (eje y dos
bordes), un corte de vía (dos pies y dos coronas), cinco picos en cono, contorno, zonas densas
(×4) y escasas (¼); siete líneas de quiebre. Encima, la red en peine de 20k tramos de F14 (mismos
códigos y posiciones que `tests/comun`, con la cota de tapa sobre este terreno y la solera 2 m
debajo). Comando: `redes-app --banco-terreno todo --tamanos 1,5,20` (docs/04 §5.4); cada etapa
en su propio proceso, con tope de 120 s y 6 GB. Órbita: 120 frames alrededor del encuadre.

**Adaptadores** (wgpu 30; solo hay backend DX12 compilado: ni Vulkan ni GL aparecen):

| Adaptador | Backend | Tipo | `max_buffer_size` | `max_texture_dimension_2d` | `max_storage_buffer_binding_size` |
|---|---|---|---:|---:|---:|
| AMD Radeon(TM) Graphics (driver 30.0.13002.19003) — la de referencia | DX12 | integrada | 2 048 MB | 16 384 | 2 048 MB |
| NVIDIA GeForce RTX 3060 Laptop | DX12 | dedicada | 2 048 MB | 16 384 | 2 048 MB |
| Microsoft Basic Render Driver (WARP) | DX12 | CPU (software) | 2 048 MB | 16 384 | 2 048 MB |

Los **256 MB** de búfer máximo de la app no son de la AMD: son el `Limits::default()` de wgpu que
pide Rune al crear el dispositivo (`render.rs`, `device_on`, que solo copia del adaptador las
resoluciones y alineaciones). El adaptador ofrece 2 GB.

| Medida | 1 M puntos | 5 M puntos | 20 M puntos |
|---|---:|---:|---:|
| Puntos / triángulos del TIN | 998 925 / 1 997 034 | 4 995 911 / 9 991 006 | 19 986 620 / 39 972 424 |
| Generar / JSON `redes.topografia/1` | 0,15 s / 96 MB | 0,74 s / 485 MB | 2,9 s / 1 953 MB |
| TIN en memoria (`Terrain::triangulate`) | **0,91 s** | **5,6 s** | **28,0 s** (4,9 GB) |
| `redes importar topografia` (RAM pico) | 2,7 s (1,0 GB) | 18,1 s (4,8 GB) | **no termina: > 6 GB en 5 s** |
| Guardar el `.redes` / tamaño | 1,4 s / 412 MB | 7,4 s / 1 995 MB | no termina (> 6 GB) |
| Abrir el `.redes`, 1.ª y 2.ª vez | 1,17 s / 1,17 s (628 MB) | **no abre**: `E_TIN_INVALIDO` tras 5,2 s y 3,5 GB | sin archivo |
| Copia aligerada del pintor (`thinned`) | 39 ms → 23 684 triángulos | 149 ms → 23 684 | 571 ms → 23 684 |
| Pintor: primer frame (abrir + aligerar + escena) | 1,22 s | — (no abre) | — |
| Pintor: escena por frame al orbitar, mediana / p95 | 14,4 / 15,5 ms (69 fps) | 15,3 / 18,6 ms (65 fps)¹ | 15,5 / 16,6 ms (65 fps)¹ |
| `--gpu3d`: armar la escena 3D | 1,07 s | 7,0 s¹ | **no termina: > 6 GB** |
| `--gpu3d`: GPU pedida / subida | 262 / 256 MB, **recortada** (8 de 272 mallas sin dibujar) | 1 177 / 249 MB, **recortada** (202 de 272) | — |
| `--gpu3d`: ¿cabe en el tope? dispositivo 256 MB / adaptador 2 GB | no / sí | no / sí | — |
| `--gpu3d`: primer frame (abrir + escena + subir + dibujar) | 2,87 s | — (no abre) | — |
| `--gpu3d` AMD: frame al orbitar, mediana / p95 | **14,2 / 15,1 ms (70 fps)**, 2,4 M triángulos | 12,5 / 13,1 ms (80 fps)¹² | — |
| `--gpu3d` NVIDIA: frame al orbitar, mediana / p95 | 4,5 / 5,1 ms (222 fps) | 4,4 / 8,2 ms (228 fps)¹² | — |
| `--gpu3d` WARP (sin GPU): frame, mediana / p95 | **146,5 / 155,7 ms (6,8 fps)**; primer dibujo 25,8 s | — | — |
| RAM pico, pase 3D | 1,24 GB (app real: 1,51 GB) | 4,94 GB¹ | > 6 GB |
| App real `--snap` (proceso entero), pintor / `--gpu3d` | 1,6 s / 3,9 s (primer frame de Rune 49 ms / 1 163 ms) | proyecto vacío: no abre | — |
| `z_at` por consulta (100 000 al azar) | **36 µs** | **190 µs** | **806 µs** |
| Perfil de una fila (199 tramos, muestreo cada 1 m) | 37 ms | 240 ms¹ | 1,79 s¹ |

¹ La app no abre ese tamaño: el banco arma el mismo proyecto en memoria (red + TIN, sin el registro
del levantamiento) para medir lo que vendría después. ² Rápido porque **no dibuja la mayor parte
del terreno**: el resto no cabe en el tope.

**Cuellos de botella observados** (entrada para F21-06 y F21-11; no se corrige nada aquí):

1. **El terreno va entero y sin índice compartido al pase 3D.** `gltf::static_triangles_around`
   emite cada triángulo con su normal plana (`Triangulo`, 64 B en RAM) y `scene3d` lo mete en los
   lotes fijos: ~120 B de GPU por triángulo de terreno ((262 − 33 de la red) MB / 2 M). Armarlo
   cuesta ~0,5 µs por triángulo (1,07 s a 1 M, 7,0 s a 5 M) y la RAM intermedia es la que revienta
   a 20 M. Ya a 1 M la escena no cabe en 256 MB y se recorta en silencio (solo la barra de estado).
2. **El tope de 256 MB lo pone Rune**, no la GPU: el adaptador ofrece 2 GB en los tres casos.
3. **`z_at` es lineal en el tamaño.** `TriIndex` usa una rejilla fija de 48 × 48 celdas: a 1 M son
   ~870 triángulos por celda, a 20 M ~17 000, y `candidates()` clona el `Vec` de la celda en cada
   consulta. El perfil, `validar` y el dibujo de calles heredan ese coste (perfil de 199 tramos:
   37 ms → 1,8 s).
4. **Importar y abrir no escalan.** `survey::parse` lee el archivo entero a `serde_json::Value`
   (1 GB de RAM a 1 M, 4,8 GB a 5 M, > 6 GB a 20 M); el `.redes` guarda cada punto dos veces (TIN y
   registro del levantamiento, con número y descripción) en JSON con sangría (412 MB a 1 M), y
   `project_io::load` lee el texto y lo analiza dos veces (cabecera y proyecto): 1,17 s a 1 M.
5. **Lo que se importa no siempre se abre.** `redes importar topografia` acepta 5 M puntos y
   escribe un `.redes` de 2 GB que `project_io::validar_tin` rechaza al abrir (más de 4 M
   triángulos): la app arranca con un proyecto vacío.
6. **El pintor va fluido porque dibuja poco terreno**: la copia aligerada tiene siempre ~23 700
   triángulos (celda = diagonal/46), así que el frame lo marca la red (64 000 primitivas, ~14 ms);
   aligerar es lineal (39 ms → 571 ms) y se paga al abrir.
7. **Sin GPU real (WARP), 1 M puntos van a 6,8 fps** y el primer dibujo tarda 26 s; el pase 3D en
   la AMD dibuja 2,4 M triángulos a 70 fps y en la NVIDIA a 222: el frame en sí no es el problema,
   sí la cantidad que se sube.

Presupuestos (`crates/redes-core/tests/rendimiento.rs`): el CI corre el terreno de 1 M
(`el_terreno_de_1m_cabe_en_el_presupuesto`, ~30 s en depuración) con ~3× lo medido (la GPU pedida,
determinista, +10 %); 5 M va en `terreno_grande` (ignorada, release, `REDES_BANCO_TERRENO_PUNTOS`
para otro tamaño): `cargo test --release -p redes-core --test rendimiento -- --ignored --nocapture`.
Mutación `terreno-rejilla-gruesa` (rejilla de 4 × 4 en `TriIndex`). Las cifras de GPU, apertura y
RAM no tienen presupuesto en el CI (dependen de la máquina): se rehacen con el banco de la app.

### 4.15 Terreno grande después de F21-06 parte A

Mismo banco, misma máquina y mismos terrenos que §4.14, el 01/12/2026, release
(`redes-app --banco-terreno todo --tamanos 1,5,20 --salida out\f21-06`). Cambió el lado de los
datos (docs/16 §Terreno grande): archivo binario del terreno junto al `.redes`, topes nuevos,
topografía en streaming, rejilla de `z_at` que crece con el TIN y pirámide de teselas que el
pintor ya usa. El pase `--gpu3d` todavía sube el TIN entero (parte B), así que sus cifras no
cambian.

| Medida | 1 M antes → después | 5 M antes → después | 20 M antes → después |
|---|---:|---:|---:|
| `redes importar topografia` (incluye triangular y la pirámide) / RAM pico | 2,7 s (1,0 GB) → **2,2 s (0,42 GB)** | 18,1 s (4,8 GB) → **12,9 s (2,4 GB)** | no termina (> 6 GB) → **no termina (> 6 GB en 20 s)** |
| Guardar / tamaño del `.redes` + terreno + teselas | 1,4 s / 412 MB → **0,8–1,2 s** / 23 + 83 + 18 MB¹ | 7,4 s / 1 995 MB → **2,7 s** / 23 + 418 + 86 MB | — |
| Guardar sin cambios en el terreno | 1,4 s → **0,4 s** (no se reescribe) | — | — |
| Abrir, 1.ª / 2.ª vez (RAM) | 1,17 / 1,17 s (628 MB) → **0,55 / 0,55 s (264 MB)** | **no abría** → **2,81 / 2,75 s (1,1 GB)** | sin archivo → sin archivo² |
| Pirámide: construir / teselas / niveles | — → **0,21 s** / 99 / 5 | — → **0,78 s** / 436 / 6 | — → **2,95 s** / 1 696 / 7 |
| Pirámide al abrir | — → **de su caché** | — → **de su caché** | — |
| Copia del pintor | 39 ms (23 684 tr.) → **2,6 ms** (30 056 tr., corte de la pirámide) | 149 ms → **3,0 ms** (32 068 tr.) | 571 ms → **3,3 ms** (32 068 tr.) |
| Pintor: frame al orbitar, mediana / p95 | 14,4 / 15,5 ms → 14,0 / 14,7 ms (72 fps) | — → 15,3 / 17,5 ms (66 fps) | 15,5 / 16,6 → 15,7 / 19,2 ms (64 fps)² |
| Pintor: primer frame (abrir + copia + escena) | 1,22 s → **0,57 s** | no abría → **2,8 s** | — |
| App real `--snap` con el pintor (proceso entero) | 1,6 s → **1,0 s** (483 MB) | no abría → **3,3 s** (1,3 GB) | — |
| `z_at` por consulta (100 000 al azar) | 36 µs → **0,6 µs** | 190 µs → **0,7 µs** | 806 µs → **0,8 µs** |
| Perfil de una fila (199 tramos, cada 1 m) | 37 ms → **1,3 ms** | 240 ms → **1,6 ms** | 1,79 s → **2,9 ms**² |
| `--gpu3d`: escena / GPU pedida / RAM pico | 1,07 s / 262 MB / 1,2 GB (igual) | 7,0 s / 1 177 MB / 5,6 GB (igual) | no termina (> 6 GB, igual) |
| `--gpu3d` app real | 3,3 s (1,5 GB) | **no termina: > 6 GB** (parte B) | — |

¹ En la pasada completa el primer guardado de 1 M marcó 6,0 s (primer archivo nuevo en el disco;
dos repeticiones dieron 1,2 y 0,8 s). ² 20 M no se importa: el banco arma el mismo proyecto en
memoria (triangular 32,7 s y 4,9 GB, la mitad en spade), así que «abrir» son 35 s de triangular.

**Metas de F21 con 5 M y la red (docs/18):** apertura < 10 s la primera vez y < 3 s después: sí
(2,8 s con la pirámide de su caché; la primera vez tras importar es la misma). RAM < 2 GB: sí con el
pintor (1,1 GB al abrir, 1,3 GB la app); con `--gpu3d` no (> 6 GB, parte B). ≥ 30 fps al orbitar:
el pintor va a 66 fps; el pase 3D depende de la parte B.

**20 M no cabe en 6 GB al importar.** Lo que pesa: el levantamiento como `SurveyPoint` (dos
`String` por punto: ~2 GB a 20 M) más la triangulación de spade (~4,9 GB de pico). Queda para un
ticket (ver docs/23): número y descripción del punto sin `String` propia por punto y triangular
por bloques.

**Cuellos de botella que quedan** (entrada de la parte B y de F21-11): el pase 3D sigue armando el
TIN entero con normales planas (5,6 GB a 5 M y > 6 GB en la app); a 1 M la escena se sigue
recortando en el tope de 256 MB; sin GPU real (WARP) 1 M va a 6,5 fps.

Presupuestos nuevos en `tests/rendimiento.rs` (~3× lo medido): `z_at` 3 µs (antes 110), perfil
10 ms (antes 150), pirámide y copia del pintor 700 ms a 1 M y 2,5 s a 5 M. Mutaciones de F21-06:
`terreno-rejilla-gruesa` (renovada), `teselas-sin-quiebres`, `teselas-borde-simplificado`,
`teselas-sin-picos`, `seleccion-sin-presupuesto`, `seleccion-sin-tronco`, `terreno-ajeno`,
`cuenta-sin-tope` y `compartida-escritura-directa` (patrón renovado).

### 4.16 Terreno grande después de F21-06 parte B

Mismo banco, máquina y terrenos que §4.14–4.15, el 01/12/2026, release
(`redes-app --banco-terreno todo --tamanos 1,5 --salida out\f21-06 --tambien nvidia`; WARP a 5 M
con `--banco-terreno gpu --puntos 5000000 --adaptador fallback --frames 60`). El pase `--gpu3d`
ya no arma el TIN entero: dibuja las teselas que elige la cámara (docs/16 §Parte B). El primer
frame sube todas las teselas elegidas antes de dibujar (como una captura); la órbita las sube de
a pocas. Órbita de 120 frames a 1280 × 800.

| Medida | 1 M antes → después | 5 M antes → después |
|---|---:|---:|
| Escena 3D (sin terreno) | 1,07 s → **0,12 s** | 7,0 s → **0,12 s** |
| GPU pedida / subida | 262 / 256 MB recortada → **45 MB** (escena 33,5 + teselas 11,3) | 1 177 / 249 MB recortada → **47 MB** (teselas 13,5) |
| Búfer mayor de una tesela / presupuesto de la caché | — → 0,40 MB / 128 MB | — → 0,46 MB / 128 MB |
| Triángulos dibujados, máximo (terreno) | 2,4 M → **0,82 M** (0,34 M) | recortado → **1,03 M** (0,54 M) |
| Primer frame `--gpu3d` (abrir + escena + teselas + dibujar) | 2,87 s → **1,38 s** | no abría → **4,13 s** (abrir 2,74 s, primer dibujo 0,75 s) |
| AMD integrada: frame al orbitar, mediana / p95 | 14,2 / 15,1 ms (70 fps) → **2,7 / 3,8 ms (373 fps)** | 12,5 / 13,1 ms¹ → **3,0 / 4,0 ms (333 fps)** |
| NVIDIA RTX 3060: mediana / p95 | 4,5 / 5,1 ms (222 fps) → **1,6 / 1,9 ms (611 fps)** | 4,4 / 8,2 ms¹ → **1,7 / 1,9 ms (594 fps)** |
| WARP (sin GPU): mediana / p95 | 146,5 / 155,7 ms (6,8 fps) → **104,9 / 108,9 ms (9,5 fps)** | — → **110,3 / 115,1 ms (9,1 fps)** |
| WARP: primer frame | 25,8 s → **4,0 s** | — → **7,7 s** |
| Frames de la órbita con alguna tesela de respaldo (AMD) | — → 14 de 120 | — → 8 de 120 |
| RAM pico, etapa `gpu` | 1,24 GB → **0,60 GB** | 5,6 GB → **1,49 GB** |
| App real `--gpu3d --snap` (proceso entero, RAM) | 3,3 s (1,5 GB) → **1,3 s (0,60 GB)** | no termina (> 6 GB) → **4,1 s (1,45 GB)** |

¹ Antes, rápido porque no dibujaba la mayor parte del terreno (no cabía en el tope).

20 M no se midió: sigue sin importarse en 6 GB (parte A, §4.15); queda para F21-06c.

**Metas de F21 con 5 M y la red (docs/18), en la AMD integrada:** ≥ 30 fps al orbitar: **sí**, 333
fps de mediana y 249 en el p95. RAM < 2 GB: **sí**, 1,45–1,49 GB. Apertura < 10 s la primera vez y
< 3 s después: abrir el proyecto (datos y pirámide de su caché) tarda 2,75 s las dos veces; el
primer frame 3D llega a los 4,1 s del arranque del proceso (abrir 2,75 s + GPU, escena y 543 000
triángulos de teselas). Sin GPU real (WARP) 5 M va a 9 fps: lo atiende F21-11 (aviso y menos
detalle).

Presupuestos (`tests/rendimiento.rs`, ~3× lo medido; la GPU, determinista, +10 %): las teselas de
la cámara encuadrada (normales del TIN completo y búferes) y los MB de GPU del pase 3D (escena sin
terreno + esas teselas). Mutaciones nuevas: `teselas-lru-sin-presupuesto`,
`teselas-lru-desaloja-lo-dibujado`, `subidas-sin-tope`, `seleccion-gpu-sin-origen`,
`seleccion-gpu-sin-exageracion`, `teselas-origen-en-f32`, `teselas-sin-trocear`,
`respaldo-solapado` y `normales-sin-quiebres`.

### 4.17 Terreno grande después de F21-11 (la GPU que haya, detalle adaptativo)

Mismo banco, máquina y terrenos que §4.14–4.16, el 01/12/2026, release
(`WGPU_ADAPTER_NAME=AMD redes-app --banco-terreno todo --tamanos 1,5 --salida out\f21-11 --tambien
nvidia`; WARP a 5 M con `--banco-terreno gpu --puntos 5000000 --adaptador fallback --frames 60`).
La etapa `gpu` arranca ahora con el detalle de la clase del adaptador y lo ajusta con los tiempos de
la órbita (`detail.rs`, docs/16 §F21-11); los frames del banco no esperan al vsync. Niveles: 0 =
100 000 triángulos / 4 px, 1 = 200 000 / 3 px, 4 = 1 M / 1,5 px (el corte fijo de F21-06), 5 =
1,5 M / 1,25 px, 6 = 2 M / 1 px.

| Medida | AMD integrada (referencia) | NVIDIA RTX 3060 | WARP (sin GPU) |
|---|---:|---:|---:|
| Clase / nivel inicial → final (cambios) | integrada / 4 → 5 (1) | dedicada / 6 → 6 (0) | sin tarjeta / 1 → 0 (1) |
| 1 M: frame mediana / p95 | **2,9 / 4,0 ms (345 fps)** | 1,7 / 1,9 ms (588 fps) | 98,5 / 103,7 ms (10 fps) |
| 1 M: triángulos de terreno (máx.) / total | 424 000 / 908 000 | 424 000 / 908 000 | 154 000 / 637 000 |
| 1 M: primer frame (etapa `gpu`) / RAM | 1,11 s / 571 MB | 1,12 s / 551 MB | 3,5 s / 536 MB |
| 5 M: frame mediana / p95 | **3,2 / 4,1 ms (313 fps)** | 1,7 / 2,0 ms (588 fps) | 99,7 / 105,3 ms (10 fps) |
| 5 M: triángulos de terreno (máx.) / total | 543 000 / 1 027 000 | 543 000 / 1 027 000 | 195 000 / 679 000 |
| 5 M: primer frame (etapa `gpu`) / RAM | 2,67 s / 1,31 GB | 2,47 s / 1,29 GB | 5,3 s / 1,25 GB |

Con el detalle fijo a mano en la AMD a 1 M (30 frames): bajo 154 000 triángulos de terreno (3,1 ms),
medio 336 000 (2,9 ms), alto 424 000 (4,0 ms): la tolerancia en píxeles limita antes que el tope.

| Medida | antes (§4.16) → después |
|---|---:|
| App real `--snap` con la vista GPU, 5 M, AMD (proceso entero, RAM) | 4,1 s (1,45 GB) → **2,3 s (1,48 GB)**; tres pasadas: 2,94 / 2,32 / 2,30 s |
| App real `--snap` con la vista GPU, 1 M, AMD | 1,3 s (0,60 GB) → **0,97 s (0,60 GB)** |
| Primer frame de Rune en esa captura (5 M) | 890–955 ms → **427–443 ms** |
| App real `--snap` con el pintor (`--cpu`), 5 M / 1 M | 3,3 s / 1,0 s → **1,75 s / 0,69 s** |
| Abrir el proyecto (etapa `abrir`), 5 M / 1 M | 2,75 s / 0,55 s → **1,36 s / 0,34 s** |
| `z_at` por consulta (índice ya armado), 5 M / 1 M | 0,7 / 0,6 µs (igual) |
| WARP, 1 M: app real con el aviso (`--at 0.5`, 31 frames) | — → 7,6 s, sin fallos |

**Por qué bajó el primer frame** (medido con trazas temporales en la captura de 5 M antes del
cambio: abrir 3,03 s, de ellos 1,31 s leer el terreno y **1,52 s armar el índice de `z_at`**; y en
el primer frame **0,73 s de normales** del TIN completo): el índice de `z_at` de un terreno leído
de disco se arma ahora en su primera consulta o antes, en un hilo que la app lanza al abrir, y las
normales de las teselas (`Terrain::shading`, compartidas por los clones) en otro; las teselas del
primer frame de una captura se arman en todos los núcleos. Meta de F21-11 (< 3,5 s a 5 M en la
AMD): **sí**. Metas de F21 a 5 M con la red en la AMD: ≥ 30 fps (313), RAM < 2 GB (1,31–1,48 GB),
apertura < 3 s (1,36 s): **sí**.

**Sin GPU (WARP)** el terreno baja al nivel 0 y aun así va a 10 fps: el frame lo marca la red
(483 000 triángulos de los 637 000 a 1 M), que no baja con los fps (ticket F21-11c).

Presupuestos de `tests/rendimiento.rs`: sin cambios (miden `redes-core`: TIN, `z_at` con el índice
armado al triangular, perfil, pirámide; F21-11 no los mueve). Las cifras de la app dependen de la
máquina y se rehacen con el banco.

### 4.18 Sombreado del terreno (F21-01)

Mismo banco y terrenos, el 02/12/2026, release, **con el portátil a batería** (las cifras absolutas
salen ~2× más lentas que en §4.17, medidas enchufado; el banco completo `--banco-terreno todo` dio
7,5 ms a 5 M en la AMD y 3,9 ms en la NVIDIA). Para separar el sombreado del estado de energía se
compiló también `855b76e` (antes de F21-01) y se alternaron los dos binarios en la misma sesión
(`--banco-terreno gpu`, 120 frames; WARP 60):

| Frame, mediana / p95 (ms) | antes (`855b76e`) | F21-01 |
|---|---:|---:|
| AMD integrada, 1 M (dos pasadas) | 5,25 / 7,5 · 5,37 / 7,0 | 5,79 / 8,4 · 5,10 / 7,8 |
| AMD integrada, 5 M | 5,88 / 7,8 · 6,24 / 8,4 | 6,14 / 15,8 · 5,85 / 9,0 |
| NVIDIA RTX 3060, 1 M | 2,94 / 3,8 · 2,99 / 4,0 | 2,90 / 3,8 · 3,57 / 7,6 |
| NVIDIA RTX 3060, 5 M | 3,85 / 5,3 · 4,34 / 7,7 | 3,47 / 4,4 · 3,68 / 4,4 |
| WARP, 5 M | 127,6 / 155 · 152,7 / 223 | 137,8 / 205 · 139,2 / 180 |
| WARP, 1 M | 131,7 / 169 | 133,2 / 162 |

El sombreado no se nota en el frame: la diferencia queda dentro del ruido entre pasadas del mismo
binario. A 5 M en la AMD (referencia) van ~170 fps a batería: la meta de ≥ 30 fps se cumple con
holgura. El vértice sigue en 16 bytes (normal octaédrica 2 × snorm16 en lugar de 4 × snorm8), así
que memoria de GPU y subidas no cambian (5 M: 13,5 MB de teselas, 47 MB subidos, igual que §4.17);
`TerrainShading` pasa de 3 a 4 bytes por vértice (+5 MB a 5 M). El uniforme crece de 96 a 256 bytes.
La rampa va por vértice y la luz por píxel (normalizar, un producto escalar y el *dither*).
Presupuestos de `tests/rendimiento.rs`: sin cambios (no miden la GPU). Mutaciones nuevas, las ocho
detectadas con `-Solo`: `normales-en-8-bits`, `luz-sin-azimut`, `sombreado-siempre`,
`rampa-sin-tope`, `rampa-ignora-cotas-del-usuario`, `uniforme-terreno-desordenado`,
`aspecto-terreno-sin-guardar` y `terreno-gpu-sin-luz`.

### 4.19 Obras visibles (F21-09)

Banco de 5 M puntos con la red en peine de 20 000 tramos, el 02/12/2026, release, etapa
`--banco-terreno gpu --puntos 5000000 --frames 120 --salida out\f21-09\banco`, sin y con
`--obras-visibles todas` (el peor caso: 40 299 huellas, una por nodo y por segmento de tubo),
alternados en dos pasadas:

| Frame, mediana / p95 (ms) | sin ventana | con ventana de todas las obras |
|---|---:|---:|
| AMD Radeon integrada, pasada 1 | 3,89 / 4,1 | 4,01 / 5,2 |
| AMD Radeon integrada, pasada 2 | 3,14 / 4,3 | 3,95 / 4,7 |
| NVIDIA RTX 3060 Laptop, pasada 1 | 1,81 / 2,5 | 1,76 / 2,1 |
| NVIDIA RTX 3060 Laptop, pasada 2 | 1,81 / 2,5 | 1,76 / 2,5 |

La ventana cuesta hasta ~0,8 ms en la AMD (una lectura de textura y el *pipeline* con `discard`
para el terreno) y nada medible en la NVIDIA; a 5 M la AMD sigue por encima de 250 fps: las metas de
F21 (≥ 30 fps a 5 M con la red) se cumplen. Sin ventana se dibuja con el *pipeline* de siempre, así
que la vista por omisión no cambia. Armar la máscara de las 40 299 huellas (4096 × 2746 celdas,
11 MB de textura `R8Unorm`) tarda **~162 ms** en la CPU: solo al cambiar alcance, selección, margen,
capas o proyecto, nunca al mover la cámara; con «Selección» es una fracción de eso. Presupuestos de
`tests/rendimiento.rs`: sin cambios. Mutaciones nuevas, las ocho detectadas con `-Solo`:
`ventana-obras-sin-descartar`, `ventana-obras-pipeline-de-siempre`, `zanja-sin-diametro`,
`huella-sin-giro`, `huella-sin-margen`, `seleccion-sin-sus-tramos`, `pintor-ignora-ventana`,
`mascara-pierde-zanjas-finas` (y las dos de F21-01b, `color-gpu-sin-codificar` y
`fondo-gpu-sin-codificar`).

### 4.20 Curvas de nivel (F21-02) y terreno translúcido (F21-09b)

Banco de terreno con la red en peine de 20 000 tramos, el 02/12/2026, release, etapa
`--banco-terreno gpu --puntos <n> --frames 120 --salida out\f21-02\banco --adaptador <amd|nvidia>`
sin y con `--curvas 1` (intervalo 1 m, maestra cada 5); WARP con `--adaptador fallback --frames
60`. La órbita es de lejos: solo se dibujan las maestras. JSON en `out\f21-02\banco\resumen*.json`.

| Frame, mediana / p95 (ms) | 1 M sin curvas | 1 M con curvas | 5 M sin curvas | 5 M con curvas |
|---|---:|---:|---:|---:|
| AMD Radeon integrada | 2,87 / 3,9 | 2,81 / 3,8 | 3,62 / 4,3 | 3,50 / 4,2 |
| NVIDIA RTX 3060 Laptop | 1,71 / 2,4 | 1,72 / 2,1 | 1,73 / 2,4 | 1,77 / 2,3 |
| WARP (sin GPU) | 100,4 / 107,7 | 105,8 / 112,9 | 100,9 / 110,8 | 107,0 / 116,7 |

| Curvas a 1 m | 1 M | 5 M |
|---|---:|---:|
| Trazar todo el terreno (todas las hojas en paralelo, luego los padres) | 53 ms | 105 ms |
| Memoria de las curvas trazadas (CPU) | 4,1 MB | 9,1 MB |
| Segmentos dibujados por frame, máximo (solo maestras de lejos) | 3 072 | 3 443 |
| GPU de las curvas residentes | 0,75 MB | 0,74 MB |

Las curvas no cuestan nada medible en la AMD ni en la NVIDIA (dentro del ruido entre pasadas) y
~6 ms en WARP; las metas de F21 (≥ 30 fps a 5 M con la red) siguen cumplidas con holgura. Trazar
el terreno entero cuesta ~0,1 s a 5 M y se hace en un hilo, tesela a tesela, así que no hace
falta guardarlas en el archivo de teselas (queda como ticket F21-02b si un terreno lo pide). El
terreno translúcido (F21-09b) añade un pase solo sobre las teselas que tocan las obras; el campo de
distancia de la máscara (F21-09c) se arma en el mismo recorrido que la máscara de antes. Mutaciones
nuevas o renovadas, todas detectadas con `-Solo`: `ventana-obras-sin-descartar`,
`pintor-ignora-ventana`, `mascara-pierde-zanjas-finas` (renovadas), `ventana-translucida-sin-pase`,
`ventana-translucida-opaca`, `ventana-borde-en-escalera`, `mascara-sin-distancia`,
`pintor-tira-lo-de-fuera`, `curvas-vertice-sin-clave`, `curvas-sin-encadenar`,
`curvas-padre-sin-simplificar`, `curvas-cache-otro-intervalo`, `curvas-lejos-con-intermedias`,
`curvas-gpu-sin-elevar`, `curvas-gpu-sin-dibujar` y `curvas-dxf-sin-maestras`.

### 4.21 Calidad y densidad del levantamiento (F21-04)

Banco de terreno de 5 M puntos (4 995 911, 9 991 006 triángulos) con la red en peine de 20 000
tramos, el 02/12/2026, release: `--banco-terreno importar --puntos 5000000` y `--banco-terreno gpu
--puntos 5000000 --frames 120 --adaptador <amd|nvidia>` sin y con `--densidad 6` (a 6 m el banco
marca sus dos parches escasos: 91 283 triángulos). JSON en `out\f21-04\banco\resumen-gpu.jsonl`.

| Importar 5 M | Medido |
|---|---:|
| `importar topografia` entero (leer, triangular, pirámide, calidad) | 15,3 s |
| de ello, las comprobaciones de calidad (`terrain_quality::assess`) | 0,93 s (6 %) |
| avisos con los umbrales por omisión | ninguno (densidad 400 / 1 668 / 6 754 pts/ha) |

| Frame a 5 M con la red, mediana / p95 (ms) | sin la capa | con la capa a 6 m |
|---|---:|---:|
| AMD Radeon integrada | 3,08 / 4,2 (324 fps) | 3,95 / 5,0 (253 fps) |
| NVIDIA RTX 3060 Laptop | 1,73 / 2,0 (577 fps) | 1,74 / 2,3 (575 fps) |

| Capa «Densidad» a 5 M | Medido |
|---|---:|
| Construir la máscara (lado de cada triángulo del TIN completo y rasterizado de los largos) | 0,31 s |
| Celdas de la máscara | 4 096 × 2 767 |
| Memoria (máscara y rejilla de densidad) | 10,8 MB |
| RAM pico del proceso | 1 328 MB (1 318 sin la capa) |

La capa vuelve a dibujar las teselas del frame: +0,9 ms en la AMD, nada medible en la NVIDIA; las
metas de F21 (≥ 30 fps a 5 M con la red, RAM < 2 GB) siguen con holgura. La máscara se construye en
el hilo de la interfaz al encenderla o cambiar el umbral (0,3 s a 5 M); la primera versión
preguntaba `z_at` por cada celda de densidad y obligaba a construir su índice (1,9 s), así que la
rejilla de la capa cuenta vértices y celdas marcadas en su lugar. Mutaciones nuevas, todas
detectadas con `-Solo`: `calidad-espiga-solo-arriba`, `calidad-lado-fijo`,
`calidad-quiebre-fuera-ignorado`, `aligerado-pierde-la-cima`, `densidad-pintor-sin-tinte`,
`densidad-gpu-sin-dibujar` y `calidad-sobre-sin-avisos`.

### 4.22 Detalle por distancia en toda la escena (F21-12)

Banco de terreno de 5 M puntos (4 995 911, 9 991 006 triángulos) con la red en peine de 20 000
tramos (20 200 objetos), el 03/12/2026, release, `--banco-terreno gpu --puntos 5000000 --frames
120 --adaptador <amd|nvidia|fallback>`, órbita completa. **El portátil estaba a batería**, así que
las cifras absolutas no se comparan con las de §4.16–4.21 (enchufado): se midió en la misma sesión
el binario de antes (HEAD 4f7dd41) y el de F21-12, alternados, varias veces. JSON en
`out\f21-12\banco\resumen-gpu.jsonl`; los datos del banco se borraron después de medir.

| Frame mediana (fps), a batería | antes (HEAD) | F21-12 |
|---|---:|---:|
| AMD Radeon integrada, 9 corridas de cada | 6,5–7,5 ms (134–153 fps, media 139) | 6,4–7,3 ms (137–156 fps, media 145) |
| NVIDIA RTX 3060 Laptop, 13 corridas de cada (120 y 240 frames) | 2,0–2,7 ms (365–492 fps, media 443) | 2,1–2,8 ms (354–470 fps, media 414) |
| WARP (sin tarjeta), 3 pares | 102,6–104,1 ms (9,6–9,7 fps) | 99,9–101,3 ms (9,9–10,0 fps) |

| Qué se dibuja (órbita lejana) | antes | F21-12 |
|---|---:|---:|
| Triángulos por frame, AMD y NVIDIA (escalón 1 M / 2 M) | 1 026 686 | **906 092** |
| Triángulos por frame, WARP (escalón 200 k) | 678 534 | **557 940** |
| de ellos, la red | 483 588 | **362 994** (20 200 cajas, 256 celdas de tubos de 3 caras) |
| Plan por cámara (mediana) | 0,9–2,4 ms | 1,0–2,6 ms |
| GPU pedida | 33,5 MB | 43,8 MB (+ las mallas gruesas de los tubos, ~0,5 kB por tramo) |
| RAM pico | 1 259–1 319 MB | 1 292–1 351 MB |

En la NVIDIA la media baja un 7 % (443 → 414 fps), dentro del ruido de la batería (±15 % entre
corridas iguales, rangos solapados) pero sin poder decir que sea ≥: a más de 350 fps el frame lo
marca la CPU, y el plan cuesta algo más por la histéresis y la memoria de niveles de 20 200 objetos
(ticket propuesto: medirlo enchufado y, si se confirma, plan en hilos o memoria compacta). En la AMD
y en WARP F21-12 va igual o algo mejor: dibuja un 12 %
menos de triángulos, pero en WARP el frame no lo marcan los triángulos sino el relleno, así que
sigue en 10 fps. La primera versión del plan costaba 0,3 ms más que antes en la NVIDIA (las
prioridades con el peso del pivote para los 20 200 objetos en cada frame). Ahora el plan dibuja en
una sola pasada al nivel pedido y solo reparte por prioridad si se pasa del presupuesto. El
presupuesto no se alcanza nunca en este banco de lejos: todo va en caja. Presupuesto de GPU de
`tests/rendimiento.rs`: 42 → 54 MB a 1 M y 46 → 57 MB a 5 M (48,6 MB medidos a 1 M), por las
mallas gruesas de los tubos.

Mutaciones nuevas, todas detectadas con `-Solo`:

- `escena-sin-histeresis`
- `escena-presupuesto-sin-foco`
- `escena-tubos-sin-version-gruesa`
- `modelo-caja-sin-girar`
- `modelo-sin-reducir`
- `terreno-sin-foco`
- `teselas-sin-orden-de-foco`
- `escena-sin-nivel-de-detalle`
- `modelo-reducido-cada-vez`

### 4.23 Ortofoto sobre el terreno (F21-03)

Banco de terreno de 5 M puntos con la red en peine de 20 000 tramos (20 200 objetos) y una
ortofoto **sintética** de 16 384 × 11 067 px a 0,37 m/px sobre todo el terreno, el 03/12/2026,
release, **enchufado** (100 %): `--banco-terreno generar|importar --puntos 5000000`, luego
`orto-generar --ortofoto-px 16384` y `orto-importar`, y `gpu --frames 120 --adaptador
<amd|nvidia>` (WARP: `fallback`, 60 frames) alternando en la misma sesión el binario de antes
(`3e3c14c`), el de F21-03 con `--sin-ortofoto` y el de F21-03 con la foto. JSON en
`out\f21-03\banco\resumen.jsonl` (importación) y `resumen-ab.jsonl` (frames); los datos del banco
se borraron después de medir.

| Importar la ortofoto (5 M) | Medido |
|---|---:|
| Generar y escribir el PNG sintético (197 MB) | 5,1 s |
| `importar ortofoto` (decodificar, pirámide de 7 niveles, 3 761 teselas JPEG en paralelo) | 4,5 s |
| Guardar el proyecto | 1,4 s |
| Archivo `.redes-ortofoto` | 91 MB |
| RAM pico de la importación (la imagen entera decodificada: 725 MB RGBA) | 2 041 MB |

| Frame a 5 M con la red, mediana (fps) | antes (`3e3c14c`) | F21-03 sin foto | F21-03 con foto |
|---|---:|---:|---:|
| AMD Radeon integrada, 3 corridas de cada | 3,05–3,83 ms (285) | 3,72–4,04 ms (258) | 3,92–4,03 ms (251) |
| NVIDIA RTX 3060 Laptop, 3 corridas de cada | 1,97–2,55 ms (463) | 1,91–2,09 ms (500) | 2,05–2,48 ms (440) |
| WARP (sin tarjeta), 1 corrida | 98,1 ms (10,2) | 97,7 ms (10,2) | 130,5 ms (7,7) |

| Con la foto | AMD | NVIDIA | WARP |
|---|---:|---:|---:|
| Ranuras de la GPU (un cuarto de la caché de teselas del terreno) | 91 | 91 | 91 |
| GPU de la foto | 31,8 MB | 31,8 MB | 31,8 MB |
| Teselas subidas en la órbita / dibujadas en el último frame | 33 / 18 | 56 / 48 | 7 / 4 |
| Frames con teselas en camino (de 120; WARP de 60) | 5 | 7 | 1 |
| RAM pico del proceso (sin foto) | 1 404 MB (1 352) | 1 328 MB (1 325) | 1 294 MB (1 294) |

Sin foto, F21-03 dibuja como antes en las tres: en WARP igual, en la NVIDIA algo más rápido y en la
AMD dentro del ruido (en otra ronda de la misma sesión, antes de compilar los *pipelines* sin foto,
dio 237 / 233 / 236 fps: la AMD varía ±15 % entre rondas). Con foto cuesta poco en las tarjetas
(frente a sin foto, AMD −3 % y NVIDIA −12 %; frente a antes, −12 % y −5 %, con rangos que se
solapan) y un tercio en WARP, que muestrea la
textura en la CPU: 7,7 fps, por debajo de los 10 de antes. Las metas de F21 (≥ 30 fps a 5 M con la red, RAM de la
app < 2 GB) se cumplen con foto en las tarjetas; la importación de una imagen de 181 M píxeles pasa
de los 2 GB porque decodifica la imagen entera (ticket F21-03b: por partes).

Dos errores de la primera versión, que el banco descubrió:

- **6,5 ms por frame con la foto apagada.** `prepare_photo` pedía `Terrain::z_range()`, que recorre
  los 5 M puntos, antes de mirar si la foto se dibuja: AMD 87 fps y NVIDIA 104 con y sin foto
  (`resumen.jsonl`). Ahora mira primero si se dibuja y toma las cotas de las teselas del terreno.
- **WARP +30 % sin foto.** El muestreo y sus derivadas costaban en WARP aunque la bandera del
  uniforme los saltara. Ahora los *pipelines* de terreno se compilan dos veces con la constante
  `override PHOTO`, y sin foto se usan los que no la llevan.

Mutaciones nuevas, todas detectadas con `-Solo`:

- `ortofoto-sin-histeresis`
- `ortofoto-sin-foco`
- `ortofoto-sin-suplente`
- `ortofoto-world-file-esquina`
- `ortofoto-remuestreo-sin-reproyectar`
- `ortofoto-crs-en-conflicto`
- `ortofoto-sombreado-ignorado`
- `ortofoto-pintor-sin-foto`
- `ortofoto-no-se-abre-al-cargar`
- `ortofoto-gpu-sin-foto`
- `ortofoto-sobre-sin-avisos`

### 4.24 Varias superficies (F21-07)

Banco de terreno de 5 M puntos con la red en peine de 20 000 tramos, más una **segunda superficie
de otros 5 M puntos** (otro levantamiento sintético del mismo sitio, semilla distinta, triangulado
aparte, «segunda»), el 03/12/2026, release, **enchufado** (100 %, sin descargar):
`--banco-terreno generar|importar --puntos 5000000`, `armar-segunda --segunda-superficie` y luego
`gpu --frames 120 --adaptador <amd|nvidia>` (WARP: `fallback`, 60 frames) alternando en la misma
sesión, ronda a ronda, el proyecto de una superficie y el de dos (las dos visibles). No se alternó
con el binario de antes: con una superficie el pase es el de antes (la otra superficie no existe) y
las cifras caen dentro de las de §4.23 sin foto. JSON en `out\f21-07\banco\preparar.jsonl` y
`resumen.jsonl`; los datos del banco se borraron después de medir.

| Preparar (5 M + 5 M) | Medido |
|---|---:|
| Triangular la segunda superficie (5 M puntos, 10 M triángulos) | 8,9 s |
| Su pirámide | 0,8 s |
| Guardar el proyecto con las dos (dos `.redes-terreno` de 439 MB y dos `.redes-teselas` de 90 MB) | 18,6 s |
| Abrir el proyecto (una superficie → dos) | 1,4 s → 2,8 s |

| Frame a 5 M con la red, mediana en ms (fps) | Una superficie | Dos visibles |
|---|---:|---:|
| AMD Radeon integrada, 3 rondas | 2,98 / 3,06 / 4,02 (335 / 327 / 249) | 4,56 / 6,33 / 4,40 (219 / 158 / 227) |
| NVIDIA RTX 3060 Laptop, 3 rondas | 1,89 / 2,85 / 1,99 (528 / 351 / 504) | 2,15 / 2,58 / 2,13 (464 / 388 / 469) |
| WARP (sin tarjeta), 1 ronda | 97,9 (10,2) | 98,0 (10,2) |

| Una → dos superficies | AMD | NVIDIA | WARP |
|---|---:|---:|---:|
| Triángulos de terreno dibujados (máx.) | 543 098 → 1 086 042 | 543 098 → 1 174 806 | 194 946 → 190 028 |
| Caché de teselas por superficie | 128 → 64 MB | 128 → 64 MB | 128 → 64 MB |
| GPU de las teselas (todas las superficies) | 13,5 → 28,7 MB | 11,5 → 28,0 MB | 6,2 → 5,6 MB |
| Frames con teselas en camino (de 120; WARP de 60) | 7–8 → 14–16 | 0 → 11–13 | 2 → 0 |
| RAM pico del proceso | 1 351 → 2 276 MB | 1 327 → 2 251 MB | 1 294 → 2 197 MB |

Las dos superficies se reparten el presupuesto de una (caché de teselas a la mitad; triángulos,
la mitad del escalón cada una), pero a 5 M la cámara del banco no llega al tope del escalón en la
AMD ni en la NVIDIA: cada superficie pide los mismos ~543 000 triángulos que pedía sola y el total se
duplica sin pasar del presupuesto de una. En WARP, donde el controlador baja al nivel 0, sí manda el
reparto: el total queda igual que con una (190 000) y los fps no cambian. La segunda superficie
cuesta un 30 % de fps en la AMD (rangos de las rondas solapados por su ruido de ±15 %) y un 10 % en
la NVIDIA; las metas de F21 (≥ 30 fps a 5 M con la red) se siguen cumpliendo con holgura. La GPU
sube 15 MB. **La RAM sube unos 925 MB**: la segunda superficie se tiene entera en memoria (TIN e
índice de `z_at` aunque nada lea sus cotas), y con dos de 5 M el proceso pasa de los 2 GB de la meta
(ticket F21-07g: cargar el TIN completo de una superficie que no es la de referencia solo cuando
haga falta; la vista solo usa su pirámide).

Mutaciones nuevas, todas detectadas con `-Solo`:

- `superficie-sin-promocion`
- `superficie-referencia-sin-intercambio`
- `superficie-importar-sin-ambiguedad`
- `superficie-agregar-reemplaza`
- `superficie-agregar-dos-contornos`
- `superficies-presupuesto-sin-reparto`
- `superficies-presupuesto-sin-desalojo`
- `superficie-archivo-borrado`
- `perfil-sin-otras-superficies`
- `vista-superficie-opaca`
- `superficies-gpu-sin-dibujar`
- `superficies-gpu-presupuesto-entero`

### 4.25 Vista suavizada (F21-05)

El 03/12/2026, release, **enchufado** (100 %), `--banco-terreno gpu` alternando en la misma sesión,
corrida a corrida, sin y con `--suavizado` (120 frames; WARP 60). JSON en
`out\f21-05\banco\resumen.jsonl` (5 M) y `resumen-escaso.jsonl` (levantamientos escasos); los datos
grandes del banco se borraron después de medir.

**5 M puntos con la red de 20 000 tramos** (`generar|importar --puntos 5000000`; cámara del banco y
`--cerca 20`, 20 veces más cerca). El levantamiento sintético es denso (lados de 1–4 m): ninguna
arista pasa de 10 m, ninguna hoja tiene nada que partir y la vista suavizada dibuja lo mismo.

| Frame a 5 M con la red, mediana en ms, sin → con (2 rondas) | Banco | `--cerca 20` |
|---|---:|---:|
| AMD Radeon integrada | 3,95 → 4,03 · 4,06 → 3,80 | 0,92 → 0,87 · 0,82 → 0,89 |
| NVIDIA RTX 3060 Laptop | 2,13 → 2,10 · 1,97 → 1,97 | 0,65 → 0,64 · 0,65 → 0,68 |
| WARP (sin tarjeta), 1 ronda | 101,4 → 103,7 | 32,5 → 22,5 |

Triángulos de terreno, RAM (1,3 GB) y teselas suavizadas (0) iguales; las diferencias caen en el
ruido de cada tarjeta. Con `--cerca 20` hay teselas en camino en todos los frames, con y sin
suavizado (la órbita de cerca pide teselas nuevas sin parar; ya pasaba antes); con el suavizado la
GPU de las teselas al final es menor (AMD 22 → 15 MB, NVIDIA 17 → 8 MB) porque el hilo de las
teselas también atiende las peticiones suavizadas (vacías: se responden una vez y no se repiten).

**Levantamientos escasos** (`--proyecto`): la cadena de la demo (MDT de 30 m, 8 400 puntos, 16 422
triángulos, una sola hoja de la pirámide) y la quebrada de las pruebas (135 puntos cada 10 m, con
quiebres). Mediana de frame en ms, sin → con, dos rondas iguales salvo ±0,03 ms:

| | Cadena, banco | Cadena, `--cerca 10` | Quebrada |
|---|---:|---:|---:|
| AMD | 0,28 → 0,85 | 0,39 → 1,07 | 0,27 → 0,26 |
| NVIDIA | 0,24 → 0,49 | 0,26 → 0,39 | 0,25 → 0,26 |
| WARP | 2,96 → 3,15 (no cabe: levantada) | 4,06 → 4,15 (no cabe) | 1,38 → 2,15 |
| Triángulos de terreno dibujados | 16 422 → 983 440 | 16 422 → 983 440 | 244 → 2 822 |
| GPU de las teselas | 0,3 → 19,1 MB | 0,3 → 19,1 MB | 0,03 → 0,1 MB |
| RAM pico (AMD) | 177 → 267 MB | 176 → 268 MB | 172 → 172 MB |
| Primer frame (`--snap` arma la hoja antes) | 0,7 → 0,8 s (WARP 0,6 → 3,0 s) | igual | 0,5 → 0,5 s |

Cada lado de 30 m del MDT se parte en 6 tramos: la hoja de la cadena pasa de 16 000 a 983 000
triángulos (×60) y entra en el escalón de la AMD y la NVIDIA (1 M), así que se dibuja suavizada a
~1 000–2 000 fps. En WARP el escalón es más bajo, la hoja suavizada no cabe y se dibuja levantada
(la vista sigue a 3 ms), pero **se arma y se sube igual** (19 MB de GPU y 2,4 s más hasta el primer
frame): ticket F21-05d (no subir la hoja que no cabe, y partir en hojas más pequeñas un MDT de
pocos puntos para que el suavizado quepa por partes). Las metas de F21 se cumplen con holgura en
todos los casos.

Mutaciones nuevas, todas detectadas con `-Solo`:

- `suavizado-quiebre-curvo`
- `suavizado-borde-partido`
- `suavizado-sin-tope`
- `suavizado-mueve-levantados`
- `suavizado-sin-presupuesto`
- `suavizado-padres`
- `suavizado-no-se-guarda`
- `suavizado-sin-rotulo`
- `suavizado-sin-bandera`
- `suavizado-gpu-apagado`

### 4.26 Importar 20 M puntos en 6 GB (F21-06c)

El 03/12/2026, release, **enchufado** (100 %), Ryzen con 32 GB y AMD Radeon integrada más NVIDIA
RTX 3060 Laptop. Banco de F21-00 (`redes-app --banco-terreno generar|importar|gpu`, levantamiento
sintético con 7 líneas de quiebre, espigas y densidad desigual bajo la red de 20 000 tramos),
**alternando en la misma sesión** el binario de antes (c8d681b más las marcas de etapa, sin otro
cambio) y el nuevo. Pico = máximo de memoria de trabajo y de memoria privada, muestreado desde fuera
cada 50 ms; las etapas las marca el propio proceso (`etapas` del JSON: pico y RAM al cerrar cada
una). Los datos grandes del banco se borraron después de medir.

**Importar** (leer, plan, triangular, calidad, pirámide y guardar):

| Puntos | Antes: tiempo · pico | Después: tiempo · pico |
|---:|---:|---:|
| 1 M | 3,3 s · 410 MB | 3,0 s · 285 MB |
| 5 M | 15,4 s · 2 263 MB | 14,4 s · 1 471 MB |
| 20 M | 86,5 s · **9 307 MB** | 61,1 s · **3 989 MB** |

Por etapa a 20 M (MB al cerrar la etapa, pico hasta ahí entre paréntesis; tiempo acumulado):

| Etapa | Antes | Después |
|---|---:|---:|
| leer (JSON de 1,95 GB en streaming) | 3 291 (4 463) · 10,3 s | 1 481 (1 610) · 8,5 s |
| plan (números, mismos sitios, cadenas) | 5 179 (7 259) · 22,3 s | 2 016 (2 273) · 16,9 s |
| triangular | 6 362 (9 307) · 55,0 s | 3 122 (3 276) · 31,3 s |
| calidad | 6 360 · 59,5 s | 3 122 (3 427) · 34,5 s |
| pirámide | 5 776 · 62,7 s | 3 552 (3 999) · 37,2 s |
| guardar (1,7 GB de terreno y 0,34 GB de teselas) | 85,4 s | 60,8 s |

Ahora el pico está en la pirámide (F21-06f). Guardar varía con el disco: 10,5 s en una corrida y
23,6 s en otra del mismo binario. A 1 M y 5 M el TIN sale del CDT entero de antes (los bloques
empiezan en 8 M): lo que baja es el levantamiento por columnas. `redes importar topografia` con la
CLI, 20 M en un proyecto con la red: **47 s y 4,1 GB**, y el archivo de terreno sale con el mismo
hash que el del banco.

**Abrir y dibujar 20 M en la vista GPU** (`--banco-terreno gpu --frames 120`, cámara del banco),
antes → después:

| Adaptador | Abrir | Primer frame | Frame mediana · p95 | RAM pico |
|---|---:|---:|---:|---:|
| AMD Radeon integrada (2 rondas) | 7,8 → 5,5 s · 5,6 → 5,3 s | 13,3 → 8,8 s · 8,4 → 8,5 s | 5,0 → 4,2 ms · 4,0 → 4,1 ms (p95 ~5 ms) | 4 203 → 2 933 MB |
| NVIDIA RTX 3060 Laptop | 5,8 → 5,4 s | 8,9 → 8,6 s | 5,1 → 3,9 ms · p95 7,8 → 5,1 ms | 4 174 → 2 908 MB |
| WARP (sin tarjeta) | 5,8 → 5,2 s | 12,9 → 12,0 s | 97,8 → 98,1 ms · p95 ~100 ms | 4 142 → 2 872 MB |

La primera ronda en la AMD (antes) llegó con la caché de disco fría. El frame no cambia: dibuja la
misma pirámide. Una primera versión resolvía las cadenas al abrir con un índice de los 20 M números
y abría en 7,6 s: ahora busca solo los números citados. `--snap` del proyecto de 20 M: 3,7 GB
(`out/f21-06c`).

**Mismo TIN.** Por bloques (desde 8 M) el TIN es el CDT entero triángulo a triángulo en posición
general: lo comparan `tin_blocks::tests` (6 000 puntos con quiebres, bloques de 400, 1 000 y 2 500) y
`five_million_bench_points_give_the_same_triangles_by_blocks` (`--ignored`, banco de 5 M con bloques
de 1 M: mismos triángulos y mismas restricciones). A 20 M salen 39 972 424 triángulos antes y
después.

**Banco del CI** (`tests/rendimiento.rs`): 1 M en el CI como antes; 5 M (`terreno_grande`) y 20 M
(`terreno_de_20m`, nuevo, por bloques) con `--ignored`. A 20 M: TIN 14,4 s, `z_at` 0,9 µs, perfil
2,2 ms, pirámide y copia del pintor 2,8 s, pintor 15 ms, teselas 2,4 s, GPU 57,4 MB.

Mutaciones nuevas, todas detectadas con `-Solo`:

- `bloques-sin-holgura`
- `bloques-lado-oeste-abierto`
- `bloques-banda-sin-borde`
- `bloques-relleno-cruza-el-borde`
- `bloques-cubre-sin-mirar`
- `bloques-rodeado-con-uno`
- `bloques-quiebres-solo-propios`
- `puntos-campo-repetido`
- `puntos-numero-repetido`
- `levantamiento-cadenas-por-indice`
- `calidad-sin-quiebres`
### 4.27 Nube LAS de 5 M puntos de suelo y malla de 4 M nodos (F21-06d)

El 03/12/2026, release, **con batería** (43 % → 27 %, plan «Performance»), mismo equipo que §4.26.
Banco de F21-00 con `--entrada las|malla` (`redes-app --banco-terreno generar|importar|gpu`) bajo
la red de 20 000 tramos. La nube la escribe `demo_las` sobre el mismo sitio sintético: LAS 1.4,
formato 6, WKT compuesto (EPSG:32717 + EGM2008), 6 320 707 registros de los que 5 009 439 son clase
2 (4 986 de ellos retenidos, que no entran), 1 285 455 de vegetación (3, 4 y 5), 23 251 de techos (6)
y 2 562 de ruido (7); 181 MB. La malla la escribe `write_grid_json`: 1 647 × 2 438 nodos de 2,49 m
(4 015 386, 4 863 sin dato en una laguna), 31 MB de `redes.topografia/1` con solo `malla`. Como
referencia en la misma sesión y con el mismo binario, el levantamiento JSON de 5 M de §4.26. No hay
«antes» que alternar: antes de F21-06d la nube no entraba y una malla sola de 4 M pasaba del tope de
1,5 M nodos (`E_TOPO_MALLA`). Los datos grandes se borraron después de medir.

**Importar** (red, leer, triangular, calidad, pirámide y guardar):

| Entrada | Tiempo total | Terreno hasta la pirámide | Guardar | Pico | Vértices · triángulos |
|---|---:|---:|---:|---:|---:|
| Levantamiento JSON 5 M (referencia) | 23,4 s | 13,6 s | 9,6 s | 1 568 MB | 5 000 000 · 9 991 006 |
| Nube LAS, 5 004 453 de suelo | 13,5 s | 10,5 s | 2,7 s | 1 450 MB | 5 004 453 · 10 008 860 |
| Malla 4 M, celda a celda | 6,5 s | 1,4 s | 4,9 s | 572 MB | 4 010 523 · 8 012 600 |

La nube se lee en bloques de 65 536 registros, así que leer no pesa (0,4 s); el pico es el CDT, como
en el JSON. La malla no pasa por Delaunay: dos triángulos por celda en 0,4 s. La calidad avisa
`W_TOPO_TRIANGULOS_LARGOS` en la nube (652 triángulos bajo los techos y el agua, donde no hay suelo:
F21-06h) y `W_TOPO_TERRAZAS` en las dos (planos de la rejilla y del sintético). Guardar varía con el
disco (§4.26).

**Abrir y dibujar** (`gpu`, 120 frames de órbita; 60 en WARP; pirámide en caché salvo donde se dice):

| Entrada · adaptador | Abrir | Primer frame | Frame mediana · p95 | fps | RAM pico |
|---|---:|---:|---:|---:|---:|
| Nube · AMD Radeon integrada | 1,3 s | 2,7 s | 8,7 · 10,1 ms | 115 | 1 030 MB |
| Nube · AMD, **sin pirámide** (se construye al abrir, 0,74 s) | 1,2 s | 3,1 s | 8,1 · 9,8 ms | 123 | 1 049 MB |
| Nube · NVIDIA RTX 3060 | 1,3 s | 2,4 s | 2,8 · 4,0 ms | 351 | 1 005 MB |
| Nube · WARP | 1,3 s | 6,2 s | 102 · 112 ms | 9,8 | 973 MB |
| Malla · AMD | 0,27 s | 1,0 s | 7,0 · 8,4 ms | 143 | 712 MB |
| Malla · NVIDIA | 0,26 s | 1,2 s | 2,6 · 3,4 ms | 388 | 695 MB |
| Malla · WARP | 0,26 s | 4,7 s | 99 · 108 ms | 10,1 | 654 MB |

Metas de F21 a 5 M: ≥ 30 fps, abrir en menos de 10 s la primera vez y de 3 s después, menos de 2 GB.
En AMD y NVIDIA se cumplen las tres con la nube y con la malla. En WARP (render por software, sin GPU)
no: unos 10 fps y primer frame de 4,7–6,2 s, igual que los bancos de 5 M de §4.22–4.25 en WARP. Importar la nube
(13,5 s, una sola vez) no es abrir: queda por debajo del JSON del mismo tamaño.

**Mutaciones (12, todas detectadas):** `las-retenidos-entran`, `las-clase-byte-equivocado`,
`las-clase-con-banderas`, `las-sin-escala`, `las-paso-el-mas-alto`, `las-crs-distinto-aceptado`,
`las-datum-distinto-aceptado`, `las-laz-sin-aviso`, `las-aligerado-sin-fuente`,
`malla-otra-diagonal`, `malla-cruza-sin-dato`, `malla-sola-por-delaunay`.

### 4.28 Datos reales (Ecuador): MDT y ortofoto oficiales por hojas (F21-03)

Primera prueba fuera de lo sintético, el 03/12/2026, release, **enchufado** (100 %, plan
«Performance»), mismo equipo. Datos prestados por el usuario, que no entran al repositorio:
cartografía oficial en hojas de ≈ 2,3 × 2,3 km en UTM 17S, un MDT por hoja (GeoTIFF `float32` sin
comprimir, 774 × 770 nodos de 3 m, *PixelIsPoint*, sin NoData, `.prj` de ESRI sin datum
vertical) y una ortofoto por hoja (GeoTIFF sin comprimir, ≈ 7 740 × 7 700 px a 0,30 m/px, 4
muestras de 8 bits con la cuarta sin especificar, 227 MB). Se eligió una hoja de páramo con
≈ 490 m de desnivel (3 942–4 435 m) y sus tres vecinas para un bloque de 2 × 2. Las hojas no
declaran todas el mismo CRS: dos MDT y dos fotos traen SIRGAS 2000 «definido por el usuario» y
las otras `EPSG:32717`; todas caen en la misma rejilla (3 m y 0,30 m) y los solapes del MDT dan la
misma cota al centímetro.

**Camino.** Sin GDAL, como un agente con la skill: Python (Pillow + numpy) lee las etiquetas y
escribe `redes.topografia/1` con solo `malla` (`EPSG:31977`, `no_declarado`), nodo a nodo sin
remuestrear (*PixelIsPoint*: el *tiepoint* ya es el centro del nodo; lo que faltaba en la skill y
se añadió a `references/topografia.md` §3.4). La foto de una hoja entra directa
(`importar ortofoto <hoja>.tif`, CRS de sus etiquetas, reproyección nula EPSG:15894 al proyecto
31977); las cuatro fotos se pegaron fuera en un TIFF RGBA + `.tfw` (Redes guarda una sola foto,
F21-03b).

| Importar | Hoja (0,6 M nodos · 60 M px) | Bloque 2 × 2 (2,4 M nodos · 238 M px) |
|---|---:|---:|
| `redes.topografia/1` | 4,8 MB | 19 MB (4 622 nodos sin dato en los bordes) |
| Terreno: tiempo · pico | 0,6 s · 104 MB | 2,4 s · 333 MB |
| Vértices · triángulos | 595 980 · 1 188 874 | 2 379 298 · 4 752 424 |
| `.redes-terreno` + `.redes-teselas` | 29 + 11 MB | 114 + 43 MB |
| Ortofoto, disco frío (la hoja recién leída de un disco externo) | 8,3 s | 22,7 s |
| Ortofoto, en caché · pico | 1,6 s · 625 MB | 4,8 s · 2 454 MB |
| Ortofoto sin reproyección (proyecto 32717) · pico | 0,9 s · 404 MB | 2,8 s · 1 824 MB |
| `.redes-ortofoto` (niveles · teselas) | 57 MB (6 · 1 302) | 178 MB (7 · 5 023) |

**Abrir y dibujar** (`--banco-terreno gpu --proyecto`, 120 frames de órbita; WARP 60; terreno y
foto, sin red):

| Adaptador | Abrir | Primer frame | Frame mediana · p95 | fps | RAM pico |
|---|---:|---:|---:|---:|---:|
| Hoja · AMD Radeon integrada | 28 ms | 0,59 s | 0,92 · 1,24 ms | 1 082 | 396 MB |
| Hoja · NVIDIA RTX 3060 | 28 ms | 0,54 s | 0,59 · 0,90 ms | 1 689 | 354 MB |
| Hoja · WARP | 28 ms | 1,24 s | 52,9 · 67,5 ms | 18,9 | 231 MB |
| Bloque · AMD | 109 ms | 0,85 s | 0,53 · 2,07 ms | 1 871 | 516 MB |
| Bloque · NVIDIA | 113 ms | 0,68 s | 0,31 · 0,78 ms | 3 208 | 474 MB |
| Bloque · WARP | 107 ms | 1,11 s | 49,2 · 60,8 ms | 20,3 | 350 MB |

La foto ocupa 31,8 MB de GPU (91 ranuras) en las tres. Teselas del terreno en camino: hoja 108
(AMD) y 25 (NVIDIA) de 120 frames; bloque 96 y 119 (F21-06j).

**Alineación.** En planta con sombreado y de cerca, las sombras de los riscos, los cauces y las
lagunas de la foto caen sobre las crestas, los fondos de valle y los planos del MDT (las 2 406
`W_TOPO_TERRAZAS` del bloque son lagunas); no se ve desfase a la escala de la celda (3 m). La
única costura visible es radiométrica (otra fecha de vuelo entre hojas), de la entrega.

**Qué salió:** `E_CRS` correcto al pedir `--crs EPSG:31977` sobre una foto que declara 32717 y al
importar sin `--crs` una hoja «definida por el usuario»; la cuarta muestra no se toma como alfa
(solo las 225 teselas de borde son PNG); world file y etiquetas dan la misma colocación. Tickets:
F21-03g (remuestreo de una reproyección nula), F21-03h (fila de procedencia cortada), F21-03i
(ruta de la entrega en `fuentes`), F21-06j (teselas en camino) y cifras nuevas en F21-03b.
Capturas en `out/real-ecuador/`; los proyectos y el mosaico se borraron después de medir.

### 4.29 Guardar fuera del hilo de UI (F15-09)

`cargo test --release -p redes-app measure_the_ui_time -- --ignored --nocapture` con
`REDES_MEDIR_GUARDADO=<.redes>` (04/12/2026, portátil RTX 3060, NVMe). Tres rondas por proyecto; se
dan la segunda y la tercera (la primera escribe además el archivo de terreno nuevo). «Antes» es
`project_io::save` entero en el hilo que lo llama, como hacía `State::save`; «después», lo que
`Saver::request` retiene el hilo de UI (tomar el `Arc` y lanzar el hilo trabajador).

| Proyecto | `.redes` | Antes (hilo de UI) | Después (hilo de UI) | Trabajador | Copia si se edita durante el guardado |
|---|---:|---:|---:|---:|---:|
| `redes proyecto ciudad` | 0,16 MB | 4,6–4,8 ms | 1,6–2,2 ms | 6–7 ms | 0,1–0,2 ms |
| Banco: red de 20k tramos + terreno de 1 M puntos (`--banco-terreno armar --puntos 1000000`) | 24,9 MB (+ 87 MB de terreno) | 300–307 ms | 2,0–2,7 ms | 259–263 ms | 33–43 ms |

La ventana ya no se congela: lo que queda en el hilo de UI es crear el hilo en Windows (≈ 2 ms), por
debajo de un frame a 60 Hz. La ciudad es pequeña y su guardado nunca congelaba; el banco es el caso
que pedía el ticket. Una edición hecha mientras el trabajador escribe copia el proyecto una vez
(`Arc::make_mut`, 33–43 ms en el banco): es el coste de que el archivo sea exactamente la instantánea
pedida (D44).

### 4.30 Coste de la copia por `aplicar` (F15-14a)

docs/25 §3.2 pedía medir, antes de F15-14a, cuánto cuesta copiar el proyecto en cada comando.
`Sesion::aplicar` copia el proyecto cuando guarda historial (la app: el paso de deshacer es la
diferencia contra la versión anterior, F14-08) o cuando las vistas lo comparten (`Arc::make_mut`);
la sesión corta de la CLI, sin historial, cambia su proyecto en su sitio. Cifras del banco
(`cargo test --release -p redes-core --test banco -- --include-ignored --nocapture --test-threads=1
banco_20k banco_aplicar`, 06/12/2026, portátil RTX 3060, NVMe; mediana de 9, dos rondas):

| Proyecto | Copia del proyecto (`clone`) | `Sesion::aplicar` de una observación con historial |
|---|---:|---:|
| Banco: red de 20k tramos | 28,0–28,2 ms | 25,2–26,9 ms |
| Banco: red de 20k tramos + terreno de 1 M puntos (2 M triángulos) | 35,7–36,3 ms | 33,6–34,6 ms |

`aplicar` incluye la copia, el comando, el journal y el paso de deshacer; sale algo por debajo de la
copia sola porque la copia medida aparte también se libera dentro de la medida. El terreno de 1 M
puntos añade ≈ 8 ms: lo que pesa es la red (nodos y tramos con sus atributos), no el terreno, así que
**no se ha puesto el terreno detrás de `Arc`** (D49 g). Es el mismo orden que la copia que la app ya
hacía en cada acción de revisión (`observaciones.rs`, 33–43 ms en §4.29) y queda por debajo de dos
frames a 60 Hz en una acción que pide un clic. El banco vigila la fase `aplicar` con umbral de
250 ms en release y 2 500 ms en depuración (`tests/banco.rs`); la de terreno es la prueba ignorada
`banco_aplicar_con_terreno`.

### 4.31 Importaciones por el canal y su huella (F15-14d)

Una importación por `aplicar_con` no copia el proyecto en la CLI (sesión corta, sin historial): el
plan y el DXF trabajan sobre una copia propia, como el plan ya hacía antes, y la topografía, el
catálogo, la ortofoto y `reimportar` cambian el proyecto solo al final. En la app, con historial,
la importación es un paso de deshacer y paga la copia de §4.30. Lo nuevo es la huella: el archivo
principal se lee una vez más, entero, para su BLAKE3 (`sources::Huellas`). Medido con la hoja
oficial más grande de la ortofoto del IGM (`ÑV-C2b-F2.tif`, 597 MB, 7746 × 7700 px, UTM 17S;
`redes --dry-run importar ortofoto … --crs EPSG:32717` en release, archivo ya en la caché del
sistema, 06/12/2026, el portátil de §4.30), dos rondas alternas:

| Binario | Importación completa |
|---|---:|
| sin la pasada de huella (prueba temporal) | 1,15–1,37 s |
| con la huella (F15-14d) | 1,32–1,40 s |

La pasada de huella añade ≈ 0,05–0,17 s en 597 MB, dentro del ruido de la decodificación. Con el
archivo frío en disco la primera lectura domina (la primera orden sobre la hoja, que se detuvo en
`E_CRS` tras leerla, tardó 5,1 s) y la huella la deja en la caché para la decodificación que sigue.

### 4.32 Cruces del tramo con el TIN para el recubrimiento (RD-I4b)

`recubrimiento` lee, además de la muestra cada 1 m, cada cruce del tramo con una arista del TIN
(`Terrain::edge_crossings`, que busca los triángulos por la rejilla de `z_at`, D80). Medido con
una prueba temporal en release (08/12/2026, la máquina compartida con otras dos compilaciones):
rejilla de 0,5 m de 200 × 200 m (160 801 puntos, 320 000 triángulos) y 50 tramos en diagonal de
≈ 280 m.

| Lectura | 50 tramos | Por tramo |
|---|---:|---:|
| muestras cada 1 m (`z_at`, 10 979) | 2,5 ms | 0,05 ms |
| cruces con las aristas (56 065) | 13,4 ms | 0,27 ms |

Los cruces cuestan unas cinco veces las muestras, en absoluto 0,27 ms por tramo de 280 m sobre
una nube de 0,5 m: mil tramos así añaden ≈ 0,3 s a `validar`.

### 4.33 Ortofoto en WGS 84 sobre un proyecto SIRGAS 2000 sin remuestrear (F21-03g)

Una hoja real de la prueba de §4.28 (GeoTIFF RGB de 7 742 × 7 699 px a 0,30 m/px, etiquetas en
`EPSG:32717`), importada con `redes importar ortofoto` (release, 09/12, máquina cargada con otras
compilaciones) en un proyecto `EPSG:31977` y en uno `EPSG:32717`:

| | proyecto 31977 | proyecto 32717 |
|---|---|---|
| `remuestreo` | «ninguno: … mueve la imagen 3,2·10⁻⁵ px como mucho» | «ninguno: la imagen ya está al norte…» |
| `reproyeccion` | inversa de EPSG:15894 (nula, 1 m) | — |
| tamaño colocado | 7 742 × 7 699 px (antes 1 px más por lado) | 7 742 × 7 699 px |
| archivo de teselas | `…052990e6b2d1c56d.redes-ortofoto`, 56 770 467 B, 1 302 teselas | el mismo hash y los mismos bytes |
| tiempo (archivo en caché) | 1,69 s | 1,65 s |
| pico de memoria del proceso | 404 MB (antes 625 MB, §4.28) | 404 MB |

El desplazamiento se mide reproyectando esquinas, medios de los lados y centro (WGS 84 y GRS80 solo
difieren en el aplanamiento); el tope es 0,01 px (`NULL_SHIFT_TOLERANCE_PX`). En frío, la primera
lectura del TIFF desde el disco D: tardó 8,9 s.

### 4.34 Árbol de la red con 20 000 tramos (F18-15)

El proyecto del banco de 20k tramos (`api::demos::bench_network_plan(20_000)`, sin terreno: 40 299
objetos) en la ventana de 1280 × 800, prueba `the_tree_of_twenty_thousand_links_stays_fluid`
(`cargo test -p redes-app`, perfil de pruebas **sin optimizar**, 09/12, máquina cargada con otras
compilaciones):

| | valor |
|---|---:|
| armado del modelo (red › familia › objeto, códigos en orden natural) | 91,6 ms |
| cuadro que revela otro tramo (abre su familia y lo lleva a la vista) | 62,3 ms |
| filas dibujadas | 41 de 40 299 |

El árbol se arma una vez por cambio del proyecto (revisión, número de validaciones), no por
cuadro, y solo monta las filas a la vista (`virtual_rows` de rune-kit). Las cifras son de un
binario de pruebas sin optimizar: en release serán menores; no se midió aparte.

### 4.35 Niveles de la ortofoto real a 400 m (F21-03k)

La hoja real de §4.33 (0,30 m/px, 6 niveles) sobre su MDT de 3 m (595 980 nodos, 3 942–4 435 m)
en `EPSG:31977`, escena `terreno-cerca` (400 m, az −55°, el 22°, exageración 2) a 2560 × 1600
(`--snap`, escala 2), NVIDIA RTX 3060 Laptop, release, 09/12. Teselas elegidas y residentes por
nivel (nivel 0 = 0,30 m/px), contadas con una instrumentación temporal que no quedó en el código
(el banco las da en `teselas_gpu_por_nivel`):

| | píxeles por radián | ranuras | elegidas (0 / 1 / 2 / 3) | residentes tras el cuadro |
|---|---:|---:|---|---|
| antes: puntos, todo el rango de cotas | 692,9 | 91 | 44 / 25 / 7 / 12 | las mismas + la raíz |
| píxeles del dispositivo, todo el rango | 1 385,8 | 91 | 44 / 25 / 7 / 12 | las mismas + la raíz |
| después: píxeles y cotas bajo cada tesela | 1 385,8 | 91 | 40 / 22 / 16 / 10 | las mismas + la raíz |

Las 91 ranuras (un cuarto de la caché del terreno con el `max_buffer_size` de 256 MB de Rune:
32 MB) se llenan en los tres casos (88 de 90). Con las cotas de cada tesela las ranuras dejan el
suelo bajo la vista: las laderas a los lados del primer plano pasan del nivel 1 al 0 (capturas
`tinte-niveles-*.png`). El primer plano ya estaba en el nivel 0 antes y lo dibuja el mip 0
(forzar `textureSampleLevel(…, 0)` da la misma imagen): lo blando que queda es la foto entregada
(un recorte 1:1 del GeoTIFF se ve igual de suave) estirada por la ladera y la exageración. La
pasada por los 1,19 M triángulos para `TileHeights` no se nota en el tiempo de la captura
(1,2–1,8 s antes y 1,3–1,5 s después, con la máquina cargada).
### 4.36 La luz del rediseño (F18-19, F18-20)

`--banco-terreno gpu` (terreno de 1 M de puntos y la red en peine de 20k tramos, release, 09/12)
mide tras la órbita pares alternos a la cámara del último cuadro: el pase 3D solo sobre el
`Rgba16Float` de la luz, y el mismo pase más la decodificación a lineal y rune-light con la lámpara
en el centro y dos paneles (`luz` en el informe). Mediana de 60 pares; «+ luz» es la diferencia.

| Adaptador | 1280 × 800: sin luz / con luz (p95) / + luz | 2560 × 1600: sin luz / con luz (p95) / + luz |
|---|---|---|
| AMD Radeon integrada (Vulkan; la de referencia) | 2,86 / 8,10 (12,2) / **+5,2 ms** | 2,82 / 20,1 (23,9) / **+17,3 ms** |
| AMD, segunda pasada | 2,80 / 7,99 (17,8) / +5,2 ms | — |
| NVIDIA RTX 3060 Laptop (Vulkan) | 0,84 / 1,26 (1,37) / **+0,42 ms** | 0,95 / 2,38 (2,58) / **+1,44 ms** |
| NVIDIA, otras dos pasadas | 0,82 / 1,25 (1,37) / +0,43 ms · 0,83 / 1,23 (1,47) / +0,41 ms | — |

En la NVIDIA la luz cabe en los 1–3 ms del ticket; en la integrada de referencia no: cuesta lo que
recorre rune-light por píxel (4 M de píxeles a 2560 × 1600). Por eso con el detalle **Automático**
solo se enciende en una tarjeta dedicada, y en una integrada hay que pedirla con **Alto** (D88 h3).
La órbita del banco no lleva luz (13,9 ms de mediana en la AMD y 3,0 ms en la NVIDIA en esta
pasada); en la segunda pasada de cada tarjeta solo se leyó el par de 1280 × 800.

### 4.37 Ranuras de la ortofoto en una vista cercana de montaña (F21-03m)

La hoja real de §4.35 (`NV-D4c-F4`: MDT de 3 m, 3 942–4 435 m, y foto de 0,30 m/px, el mismo
archivo de teselas de §4.33) y la cadena con foto sintética de 0,30 m/px, release, 09/12, con el
número de ranuras forzado por una instrumentación temporal que no quedó en el código (las teselas
que pediría la selección sin tope salen de la misma `select_photo_tiles` con un tope enorme).
Capturas `--snap` a 2560 × 1600 (escala 2) en la NVIDIA RTX 3060 Laptop. «Visibles» son las
teselas elegidas que la cámara ve, por nivel (0 = 0,30 m/px, 1 = 0,60, 2 = 1,2, 3 = 2,4); «lo más
grueso a la vista» es el nivel más grueso entre ellas: las laderas y crestas del fondo.

| Vista | ranuras | MB de GPU | elegidas | visibles (0 / 1 / 2 / 3) | lo más grueso a la vista | captura |
|---|---:|---:|---:|---|---:|---:|
| hoja, `terreno-cerca` (400 m) | 91 (antes) | 31,8 | 88 | 29 / 19 / 7 / 3 | 2,4 m/px | 4,4 s |
| | 128 | 44,7 | 127 | 59 / 14 / 18 / 0 | 1,2 m/px | 3,7 s |
| | 192 | 67,0 | 190 | 98 / 37 / 8 / 0 | 1,2 m/px | 3,6 s |
| | **256 (después)** | **89,3** | **235** | **123 / 60 / 0 / 0** | **0,60 m/px** | 3,8 s |
| | sin tope | — | 235 | 123 / 60 / 0 / 0 | 0,60 m/px | — |
| cadena, `VL-002` a 400 m | 91 | 31,8 | 90 | 25 / 19 / 7 / 2 (+1 de 4,8 m/px) | 4,8 m/px | 4,9 s |
| | 128 / 192 | 44,7 / 67,0 | 126 / 189 | 53 / 15 / 14 / 4 · 99 / 26 / 16 / 2 | 2,4 m/px | 4,5 / 4,6 s |
| | **256** | **89,3** | **252** | **125 / 62 / 10 / 0** | **1,2 m/px** | 4,8 s |
| | sin tope | — | 252 | 125 / 62 / 10 / 0 | 1,2 m/px | — |
| cadena, `VL-002` a 60 m | 91 | 31,8 | 90 | 25 / 19 / 9 / 3 | 2,4 m/px | 4,3 s |
| | 192 | 67,0 | 189 | 89 / 39 / 7 / 0 | 1,2 m/px | 4,8 s |
| | **256** | **89,3** | **195** | **93 / 42 / 6 / 0** | **1,2 m/px** | 4,3 s |

Con 256 ranuras la selección cabe entera en las tres vistas (lo que pediría sin tope). Más allá de
256 no se puede con los límites de Rune: `max_texture_array_layers` es 256 (`using_resolution` solo
copia las dimensiones del adaptador). El tiempo de la captura no depende de las ranuras (la lectura
de las teselas manda: 3,6–4,9 s con la máquina libre).

**Tiempo de cuadro** (`--banco-terreno gpu --proyecto <hoja> --cerca 8`, la órbita de 120 cuadros
ocho veces más cerca que la vista de toda la hoja, 1280 × 800 sin luz; mediana · p95 en ms, teselas residentes por
nivel al final):

| Adaptador | 91 ranuras | 256 ranuras |
|---|---|---|
| NVIDIA RTX 3060 Laptop | 0,92 · 1,91 (21 / 35 / 22 / 12) | 1,02 · 2,03 (101 / 102 / 40 / 12) |
| AMD Radeon integrada | 1,89 · 3,76 (28 / 26 / 24 / 12) | 1,19 · 2,55 (100 / 104 / 39 / 12) |
| WARP (30 cuadros) | 190 · 367 | 178 · 392 |

En la NVIDIA 128 y 192 dan 1,14 y 1,09 ms; con la vista de toda la hoja (`--cerca 1`) la selección
pide 16–22 teselas y las ranuras no se usan (1,07 ms con 91, 1,21 con 256). Las diferencias son
ruido de la órbita (las teselas siguen llegando 6 por cuadro mientras la cámara gira); la RAM pico
del proceso sube de 499 a 526 MB. Decisión D93.

### 4.38 Luz por píxel de las piezas y tono (F24-02)

`--banco-terreno gpu --puntos 1000000 --frames 120` (terreno de 1 M de puntos y la red en peine de
20k tramos, release, 10/12, a batería), dos pasadas alternas por adaptador con el ejecutable de
`main` (luz por vértice) y el de F24-02 sobre los mismos archivos. «Órbita» es la mediana (p95) de
la órbita de 120 cuadros; «pase» es el pase 3D solo a 1280 × 800 y a 2560 × 1600 (`luz`, sin la
luz del rediseño). En ms.

| Adaptador | Órbita antes | Órbita después | Pase 1280 × 800 antes / después | Pase 2560 × 1600 antes / después |
|---|---|---|---|---|
| AMD Radeon integrada (Vulkan) | 15,0 (29,1) · 12,9 (24,7) | 16,2 (28,4) · 13,2 (24,6) | 3,67 · 2,41 / 1,64 · 2,25 | 3,20 · 1,98 / 2,54 · 2,16 |
| NVIDIA RTX 3060 Laptop (Vulkan) | 4,46 (8,40) · 2,94 (3,47) | 3,76 (4,71) · 3,98 (4,87) | 1,11 · 0,74 / 0,68 · 0,80 | 0,89 · 0,95 / 0,88 · 1,05 |

La diferencia entre pasadas es mayor que la que hay entre antes y después: el fragmento nuevo
(una normalización, un `pow` y el tono) no se nota con la red en cajas de esta vista. La captura
`--snap` dice lo mismo: primer cuadro 2,26–2,33 s antes y 2,30–2,51 s después en VL-111, PZ-403 e
iso de la cadena (lo manda la carga, no el pase).

### 4.39 Leer flotantes con `float_roundtrip` (D145, 14/12/2026)

`float_roundtrip` vale para todo `serde_json` del workspace, también para leer `redes.topografia/1`,
el plan y el catálogo. Se midió `redes importar topografia` del terreno del banco de 1 M de puntos
(`redes-app --banco-terreno generar --puntos 1000000`, 998 925 puntos, 96 MB, coordenadas con 3
decimales) en un proyecto vacío, con dos `redes.exe` release compilados del mismo commit, uno con la
feature y otro sin ella (quitada del `Cargo.toml` solo para compilar). Pasadas alternas sin/con, en
ms, proceso entero (`Measure-Command`, incluye leer, triangular, pirámide, calidad y guardar). Para
el peor caso se repitió con el mismo archivo pasado a 17 cifras significativas (`e`, `n` y `z` + 1/3,
124 MB): sin la feature es donde serde_json más se equivoca y donde la lectura exacta trabaja más.

| Archivo | Sin la feature: mín / mediana | Con la feature: mín / mediana |
|---|---|---|
| Banco, 3 decimales (2 tandas de 5) | 3 314 / 3 749 · 3 365 / 3 512 | 3 231 / 3 299 · 3 352 / 3 652 |
| 17 cifras (tandas de 5 y de 7) | 3 393 / 5 383 · 3 314 / 3 558 | 3 509 / 3 660 · 3 487 / 3 628 |

Solo leer el JSON a `serde_json::Value` (crate aparte con `serde_json` 1.0.154, release, 3 tandas de
7), mediana en ms: banco 1 111 / 982 / 1 096 sin la feature y 1 010 / 944 / 1 045 con ella; 17 cifras
1 058 / 979 / 1 097 sin y 1 174 / 1 115 / 1 085 con.

**Lectura.** Con 3 decimales no hay diferencia medible: el camino rápido de serde_json ya es exacto
con mantisas cortas. Con 17 cifras la feature cuesta a lo sumo unos 0,17 s de 3,3 s (≈ 5 %, los
mínimos), dentro de la dispersión entre tandas. El «2× al leer flotantes» no se ve en la importación:
la manda la triangulación y la reserva de memoria, no el análisis de números. Las colas de 8 a 25 s
de algunas pasadas salieron en las dos variantes por igual (ruido de la máquina), por eso
se comparan mínimos y medianas. Archivos y ejecutables en `out/d145-medir/` (ignorado; se rehace con
los pasos de arriba).

### 4.40 Guardar con la revisión en disco (D147, C4, 15/12/2026)

`banco_guardar_con_revision` (`crates/redes-core/tests/banco.rs`, ignorada; release, commit
`31d1c81`): la red sintética de 50 000 tramos se guarda 7 veces con `api::guardar` (sin comprobar) y
7 con `api::guardar_si_no_cambio` (toma el cerrojo del SO del `.redes`, lee solo su cabecera y
compara la revisión antes de escribir). Mediana de cada una, en ms; tres corridas seguidas:

| Corrida | Guardar | Guardar con revisión | Diferencia |
|---|---|---|---|
| 1 | 400,1 | 404,4 | +4,3 |
| 2 | 685,7 | 807,9 | +122,2 |
| 3 | 1 232,6 | 1 245,6 | +13,0 |

**Lectura.** La comprobación lee la cabecera del `.redes` y para en cuanto tiene `schema` y
`revision`, sin leer el cuerpo: en la corrida más limpia cuesta unos 4 ms sobre 400 ms (≈ 1 %). Las
corridas 2 y 3 salieron con la máquina cargada (la propia mediana de guardar se triplica de una a
otra), así que su diferencia es ruido de disco y no de la comprobación; no hay umbral en el CI.
Se rehace con
`cargo test --release -p redes-core --test banco banco_guardar_con_revision -- --ignored --nocapture`.


### 4.41 Ingesta del plan con el contrato del `dato` (D146, C3, 15/12/2026)

`banco_50k` (`crates/redes-core/tests/banco.rs`, ignorada; release), red sintética de 50 000 tramos.
«Antes» sobre `49fbbe5`; «después» con `ingest::check_plan_data_complete` (ticket 01), dos corridas:

| Medida (50k tramos) | Antes | Después (1) | Después (2) |
|---|---:|---:|---:|
| Ingesta | 520,0 ms | 499,8 ms | 496,2 ms |
| Reimportar | 920,3 ms | 1 576,8 ms | 914,5 ms |

**Lectura.** La comprobación es una pasada más sobre los `datos` de cada objeto, sin asignar nada
salvo al fallar: no se mide ningún empeoro (las diferencias son ruido; el reimportar de 1,6 s de la
primera corrida no se repite en la segunda). El plan del banco no trae `datos`, así que aquí solo se
mide el recorrido de los objetos; con `datos`, el coste es lineal en su número y cada uno son dos
`trim` sobre cadenas cortas. Se rehace con
`cargo test --release -p redes-core --test banco banco_50k -- --ignored --nocapture`.
### 4.40 Escribir el rescate y guardar con uno al lado (C5, D148)

`cargo test --release -p redes-core --test banco banco_rescate -- --ignored --nocapture` (15/12/2026,
portátil de desarrollo, NVMe; salida en
`docs/changes/archive/2026-12-15-cerrar-sin-perder/evidencia/07-banco-rescate.txt`). Red sintética de
50 000 tramos sin archivos de terreno nuevos; mediana de 7 de cada uno.

| Operación | Mediana |
|---|---:|
| Guardar el `.redes` sin rescate al lado | 422 ms |
| Escribir el rescate (lo que hace cerrar con cambios) | 458 ms |
| Guardar el `.redes` con un rescate vivo al lado | 488 ms (+66 ms) |

Escribir el rescate cuesta lo que guardar el `.redes` (mismo proyecto serializado más su cabecera),
como pedía la spec. Guardar con un rescate al lado lee y analiza el rescate entero para saber qué
archivos de terreno y ortofoto cita: +66 ms con 50 000 tramos, y solo mientras hay un rescate.

### 4.42 Leer las capas al fijar y avisar `W_ELEMENTO_ALTERADO` (F25-06, D136, 15/12/2026)

Release, portátil de desarrollo (RTX 3060, disco local), capa oficial del repo (36 elementos). Dos
mediciones del cambio `docs/changes/archive/2026-12-15-fijar-elemento/`:

| Medida | Caso | `meta.duration_ms` |
|---|---|---:|
| Primera lectura de las capas (`Library::load`, la que hace el selector «Elemento» de la app la primera vez que se abre): `redes biblioteca lista --capa oficial` | 6 corridas seguidas, capa recorrida | 52–60 |
| Abrir un proyecto con 30 árboles fijados (`redes -p red.redes proyecto info`) | sin capa (base) | 5 |
| ídem, con la comprobación de `W_ELEMENTO_ALTERADO` | copia reindexada de la oficial | 7 |
| ídem | `biblioteca-oficial/` del repo tal cual | 7 (una corrida de 8 dio 9) |

**Lectura.** La primera lectura del selector cuesta lo que recorrer la capa oficial, 52–60 ms por
corrida (evidencia/05-lectura-capa-oficial.txt; incluye armar el sobre, y el `indice.json` de la
capa no se usó). El aviso al abrir suma +2 ms por orden con 30 árboles fijados porque lee solo el
`indice.json` de cada capa y no abre manifiestos; la primera versión, que validaba el índice contra
las carpetas, costaba 54–61 ms y se descartó (evidencia/07-aviso-alterado.txt, 8 corridas por caso,
con la pared del proceso). Sin verificar: una capa en carpeta de red y una de 5 000 elementos (el
índice se analiza entero). Los guiones de medición quedaron en el scratchpad de la sesión (no
versionados); se rehace con el binario release y las órdenes de la cabecera de cada evidencia.

### 4.43 Vista de cerca: cadena horneada y clic por el recorrido dibujado (VR-01…VR-08, D149, D151, 16/12/2026)

Portátil de desarrollo (Windows 11, RTX 3060 Laptop, disco local). Evidencias en
`docs/changes/archive/2026-12-16-vista-de-cerca/evidencia/` (01-tamano-y-horneado.md,
01-rendimiento-cadena.md, 05-rejilla-seleccion.md), cada una con sus órdenes.

**Tamaño de la cadena demo horneada en el repo** (`Get-ChildItem demo/biblioteca/horneado -File |
Measure-Object Length -Sum`):

| Qué | Archivos | Bytes |
|---|---:|---:|
| `demo/biblioteca/horneado/*.glb` | 58 | 3 620 368 |
| `demo/biblioteca/horneado/*.despiece.json` | 58 | 86 695 |
| `demo/biblioteca.json` (manifiesto) | 1 | 591 233 |
| `demo/cadena-completa.redes` (antes 133 331) | 1 | 149 070 |
| **Total nuevo o cambiado** | 118 | **4 447 366 (4,24 MiB)**, bajo el tope de 10 MB de la puerta 2 |

**Tiempo de hornearla** (`pwsh -File scripts/hornear-cadena.ps1`, Blender 5.1, bucle de 36 recetas):
desde cero, 58 piezas con Blender, **84,2 s**; desde la caché versionada, sin Blender, **10,2 / 11,7 /
10,7 s** en tres corridas. Todos los objetos que alguna receta dibuja tienen pieza (26 pozos, 49
tramos, 14 válvulas…); 31 entradas de horneado en el journal para 36 recetas (las que no dibujan nada
no anotan).

**Abrir la cadena y primer cuadro en la GPU, antes y después de hornearla** (release del commit
39743f39 para las dos; `redes-app --abrir demo/cadena-completa.redes --gpu3d --snap … --scene iso` y
`… --scene validar --objeto VL-110 --distancia 2.5`; «primer cuadro» es la línea `first frame` de Rune;
mediana de 3 corridas):

| Medida | Antes (sin hornear) | Después (horneada) |
|---|---:|---:|
| `--scene iso`: proceso entero | 3 718 ms | 3 714 ms |
| `--scene iso`: primer cuadro | 2 427 ms | 2 473 ms |
| VL-110 a 2,5 m: proceso entero | 3 432 ms | 3 536 ms |
| VL-110 a 2,5 m: primer cuadro | 2 385 ms | 2 400 ms |
| `redes proyecto info` (`meta.duration_ms`) | 3 ms | 3 ms |

Hornear no cambia de forma medible abrir ni el primer cuadro: las diferencias (15–105 ms) están dentro
de la dispersión entre corridas (hasta 350 ms).

**Armar la rejilla de selección con 20 000 tramos** (`cargo test --release -p redes-core --test escena
-- --ignored --nocapture banco_rejilla`; viewport 900 × 600, exageración 2; mínimo de 15 armados;
cuatro corridas):

| Cámara | Antes (cuerda entre extremos) | Después (segmentos del eje dibujado) | Candidatos antes → después | Peor celda antes → después |
|---|---|---|---:|---:|
| Encuadrada | 5,0–5,4 ms | 11,6–12,6 ms | 40 299 → 40 299 | 3 099 → 3 062 (< 10 %) |
| De cerca (60 m del primer nodo) | 0,18–0,30 ms | 4,95–6,56 ms | 12 → 18 | 3 → 3 (< 50) |

**Lectura.** La rejilla cuesta más porque calcula el eje dibujado de cada tramo vivo
(`pipe_layout::drawn_axis`); se arma una vez por cámara al primer clic y cada clic sigue mirando solo
su celda (CA-12). Aceptado por el orquestador el 16/12: un clic sigue por debajo de un cuadro. La red con tramos
de muchos vértices se midió en la ronda 2 (abajo).

**Rejilla tras la ronda 2 de revisión (B3, 16/12)**: se guarda con la cámara y el proyecto para los
que se armó (un clic ya no la rehace) y descarta con la caja de cada tramo lo que no alcanza la vista
antes de calcular su eje dibujado. Misma orden y máquina; fase nueva del banco con 20 vértices por
tramo; tres corridas (`docs/changes/archive/2026-12-16-vista-de-cerca/evidencia/r2-rejilla-seleccion.md`):

| Cámara | Antes, ms | Después, ms |
|---|---|---|
| 20k encuadrada | 12,98–13,37 | 13,46–13,56 |
| 20k de cerca (60 m) | 6,13–6,36 | 0,74–0,83 |
| 20k encuadrada, 20 vértices (402 081 candidatos) | 35,76–35,94 | 39,15–39,40 |
| 20k de cerca, 20 vértices | 8,23–8,63 | 2,57–2,75 |

En la app (release, cadena demo en `--scene iso`, 30 clics en 0,87 s): p95 por cuadro de 8,9–10,3 ms
a 6,0–6,2 ms. El armado encuadrado con 20 vértices (unos 39 ms) se paga una vez por cámara.

### 4.44 Lecturas de la CLI con 20 000 tramos (Paridad CLI–app, CA-29, D154, 17/12/2026)

Release, Windows 11 de 16 hilos, árbol de trabajo de `cambio/paridad-cli-app` sobre 7970f3af con el
ticket 11. Red en peine del banco (§4.3: 101 filas de 200 pozos, 20 099 tramos) con un journal de
20 000 observaciones, una de cada 100 de PZ-50-100 (200 entradas). Se midió antes de optimizar y nada
pidió optimización: «antes» y «después» son la misma medida. Presupuesto de CA-29: cada orden
≤ 1 000 ms de punta a punta y ≤ 100 ms después de abrir. Evidencia:
`docs/changes/archive/2026-12-17-paridad-cli-app/evidencia/11-rendimiento.md`.

**Después de abrir** (`cargo test --release -p redes-core --test banco banco_ficha_e_historial_20k --
--nocapture`; el `.redes` se guarda y se abre del disco; mediana de 9 por corrida; tres corridas):

| Medida | Cifra |
|---|---:|
| Ficha de PZ-50-100 (`object_card`) | 0,19–0,31 ms |
| Ficha de CL-50-100 | 0,46–0,56 ms |
| Historial de `pz-50-100` (`typed_code_history`) | 0,06 ms |

**De punta a punta** (`cargo test --release -p redes-cli --test banco_lectura -- --ignored
--nocapture`, paso «lecturas de punta a punta» de `check -Completo`; el binario importa el plan y la
prueba alarga el journal; mediana de 7 por corrida; tres corridas; `proyecto historial --limite 1` es
lo que cuesta arrancar y abrir):

| Orden | Cifra |
|---|---:|
| Abrir (`proyecto historial --limite 1`) | 110,1–113,7 ms |
| `objeto ver` de un nodo | 112,2–114,1 ms |
| `objeto ver` de un tramo | 113,5–114,7 ms |
| `proyecto historial --codigo pz-50-100` | 110,3–112,2 ms |

**Densidad en un punto con 5 M de puntos** (`cargo test --release -p redes-core --test banco
banco_densidad_en_un_punto -- --ignored --nocapture`; terreno de `bench_survey`, 4 995 911 puntos y
9 991 006 triángulos; mediana de 9): `survey_density_at` en PZ-50-100, 26,19 ms; la ficha de PZ-50-100
con la densidad, 26,78 ms.

**Lectura.** Abrir sigue en lo de §4.3 (115 ms) y cada orden nueva queda dentro de su ruido: margen
de ×8 de punta a punta y de más de ×150 después de abrir. La densidad recorre los puntos una vez y con
5 M ocupa la cuarta parte de los 100 ms.

### 4.45 Respaldo visual con 20 000 tramos (VR-04…VR-07, CA-04, D151, 19/12/2026)

Release, Windows 11 de 16 hilos, RTX 3060 Laptop (Dx12). «Antes»: `main` medido en el ticket 01
(`docs/changes/archive/2026-12-17-respaldo-visual/evidencia/01-antes.md`); «después»: `cambio/respaldo-visual`
en `06fe4793` con todo el cambio (`evidencia/08-cierre.md`). Red en peine del banco (§4.3).

**Escena GPU** (`cargo test --release -p redes-core --test banco -- --nocapture --test-threads=1`):

| Medida | Antes | Después | Umbral |
|---|---:|---:|---|
| Armar la escena de 20k tramos (`malla3d`) | 196,9 ms (una corrida) | 400,4–415,8 ms (tres corridas) | < 1 000 ms |
| Escena GPU | 42,7 MB | 42,7 MB | 512 MB |
| Bytes por objeto | 2 216,2 | 2 215,4 | < 4 000 |
| Escena GPU de 5k tramos | 11,0 MB | 11,0 MB | — |

**Primer cuadro** de `redes-app --snap <png> --scene iso` sobre la red de 20 000 tramos
(`redes-app --banco-terreno generar --puntos 1000`, `redes proyecto nuevo`, `redes importar plan`;
órdenes completas en la evidencia), cinco corridas alternadas de `main` (`5baf4f05`) y de la rama el
mismo día: mediana 2 446,06 ms en `main` y 2 659,78 ms en la rama, **+8,7 %** (tope de CA-04: +20 %).

**Lectura.** El nivel cercano de celda (D151) no pesa en la escena de lejos: los MB y los bytes por
objeto quedan como en `main`, y el primer cuadro sube menos de la mitad del tope. Armar la escena
tarda el doble que en el ticket 01 (otro día, una corrida) y sigue a 2,5 veces del umbral.

**Qué ticket lo sube** (ronda 1 de revisar, `evidencia/revisar-r1-dat-ren.md`, «REN · qué ticket
sube armar la escena»: el banco de cada commit, cinco rondas alternadas). Mediana en la misma serie
contra `main`: 200,1 ms en `main` y 405,2 ms en la rama (×2,02); por commits, ×1,38 al cerrar el
ticket 01 (nivel cercano por celda), ×1,71 tras el 04 (dentro del ruido frente al 01, ×1,36–1,71 en
las dos series) y ×2,07 al cerrar el 09 (juntas en anillo de 48 triángulos); la tanda 1 y el cierre
no suben nada. Los dos escalones están en `Builder::count_near_cells` (`scene3d.rs`): al armar la
escena dibuja la malla cercana de cada tramo solo para contar sus triángulos por celda y la suelta,
y el 09 sube cada junta de 10 a 48 triángulos dentro de esa malla. La memoria de GPU no cambia,
porque esa malla no se sube al cargar. Sigue dentro del tope de CA-04 (1 000 ms); contar por
fórmula sin armar la malla queda en el backlog (VR).

## 5. Pruebas

| Suite | Pruebas |
|---|---:|
| Núcleo (`redes-core`, unitarias) | **170** |
| Validación geométrica (`redes-core/tests/validar.rs`) | **13** |
| Acta de revisión (`redes-core/tests/acta.rs`) | **5** |
| Reimportar (`redes-core/tests/reimportar.rs`) | **8** |
| Ingesta con fixtures (`tests/ingesta.rs`) | **33** |
| Cotas de tramo (`tests/cotas_tramo.rs`) | **3** |
| Presupuesto de frame y terreno de 1 M (`tests/rendimiento.rs`, + 1 de 5 M ignorado, F21-00) | **3** |
| Terreno en disco y niveles de detalle (`tests/terreno_archivo.rs`, F21-06) | **2** |
| Índices del proyecto (`tests/indices.rs`) | **3** |
| Banco 20k con la fase `aplicar` (`tests/banco.rs`, + 1 de 50k y 1 de `aplicar` con 1 M puntos ignorados, F15-14a) | **1** |
| Escena y selección (`tests/escena.rs`, + 1 banco ignorado) | **2** |
| Deshacer por diferencias (`tests/undo.rs`) | **6** |
| Pozo piloto horneado (`tests/pozo_horneado.rs`, sin Blender) | **3** |
| Interfaz (`redes-app`) | **28** |
| Contrato del CLI (`tests/contrato.rs`) | **19** |
| Perfil del CLI (`tests/perfil.rs`) | **3** |
| Validar del CLI (`tests/validar.rs`) | **4** |
| Acta del CLI (`tests/acta.rs`) | **2** |
| Reimportar del CLI (`tests/reimportar.rs`) | **2** |
| Hornear del CLI (`tests/hornear.rs`; las dos de Blender se saltan sin Blender; F20-00c añade la salida `especificacion`) | **6** |
| Recetas que leen el catálogo (`redes-core/src/bake.rs`, F20-00c: dos catálogos, sin catálogo, fila por clase, huecos declarados, junta no dibujable, codo, inserción por boca, juego a mano) | **8** |
| Catálogo del fabricante (`redes-core/tests/catalogo.rs`, F20-00a) | **11** |
| Catálogo del CLI (`redes-cli/tests/catalogo.rs`, F20-00a y los ejemplos de la skill de F20-00b) | **5** |
| Doctest | **1** |
| **Total** | **313** |

Más el arnés de mutación: `powershell -File scripts/mutar.ps1` rompe cuarenta y seis comportamientos (cinco
de vista, tres de `redes validar`, el estado derivado de las observaciones y dos del acta: escapar el
HTML y no sacar columnas de autor sin registrarlo, D2; y tres de reimportar: reiniciar el aprobado
cuyo diseño cambió, conservar las observaciones y no dar de baja en silencio; y abrir un `.redes` de otra versión sin
migrar, F15-01, D10; y olvidar el nodo final en el índice de tramos por nodo, F14-01; y dos del pase 3D: regenerar la malla
al mover la cámara, F14-02, y volver a subirla en cada frame, F14-03; una escena cuadrática en el banco, F14-10;
dos de la caché de piezas y proxies, F14-06; y siete de la escena y la selección, F14-04/07: recortar de más,
no recortar, esfera de pozo corta, orden de negativos, bloques de hilos desordenados, rejilla de una celda y
rejilla que pierde tramos; y cinco de la escena 3D instanciada, F14-05: no compartir prototipos, olvidar la escala en Z, LOD fijo, sin recorte y sin tope; y dos del `.glb`: una malla por nodo y el largo truncado a `u32`; y cuatro del deshacer, F14-08: guardar cada objeto
en cada paso, no devolver la revisión, no rehacer los índices tras un alta y no registrar la
revisión de la app; y una clave de horneado que no cambia al editar la receta, F17-02; y cinco del pozo piloto, F17-03: apoyarlo
en la tapa, dibujar la paramétrica además del modelo en el pase 3D o en vez de él en el pintor, guardar
los `extras` de un solo nodo e inventar la cota de un tramo para ponerle ancla) y exige que la suite falle.

## 6. Qué cifras de los informes anteriores son falsas

| Documento | Dice | Medido |
|---|---|---|
| `docs/15` | «57 pruebas (49+7+1), 25 s» | 118 pruebas, ~2 s |
| `docs/10` | «vitrina 27 de 29 familias» | catálogo total con **46** familias |
| `docs/16` | «`.glb` ciudad 1,1 MB, 20 primitivas, 26 810 triángulos» | 3,44 MB, 20 primitivas, **31 710** |
| `docs/16` | «pozo completo 260 triángulos» | 332 completos / 176 simples (medido en `parts`) |
| `docs/16` | «p95 247 ms → 2,5 ms» | sin banco; ver §4 |
| `docs/15` | «la cobertura pasa por el mismo camino que el render» | hoy sí: `cada_familia_del_registro_dibuja` usa el render real |

## 7. Cómo rehacer esta tabla

1. `cargo build --release -p redes-app -p redes-cli`.
2. Los comandos de §2 y §3.
3. `cargo test --workspace` para el conteo de pruebas.
4. `cargo test -p redes-core --test rendimiento -- --nocapture` para los p95.

Si una cifra de este documento y el código discrepan, manda el código: actualizar aquí en el mismo
commit que cambie el comportamiento.
