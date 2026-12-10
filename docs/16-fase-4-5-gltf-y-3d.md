# 16 — Fase 4 y fase 5: glTF y pase 3D con profundidad

> ⚠️ **Cifras corregidas.** Varios números de este documento se escribieron antes de que el
> código cambiara y ya no son ciertos. Las cifras vigentes, con cómo reproducirlas, están en
> [`21-cifras-medidas.md`](21-cifras-medidas.md). Este documento se conserva como historia.


## Fase 4 — `exportar gltf`

```powershell
.\target\release\redes.exe -p out\ciudad.redes exportar gltf --salida out\ciudad.glb
.\target\release\redes.exe -p out\ciudad.redes exportar gltf --salida out\sin-terreno.glb --sin-terreno
```

Qué contiene el `.glb`:

- La malla `redes` del nodo raíz lleva **una primitiva por familia** de la geometría fija
  (tuberías, terreno, calles y manzanas). Cada familia tiene su material con
  `KHR_materials_unlit` y color por vértice.
- **Un nodo hijo por pieza** (pozos, válvulas, accesorios…), con el código del objeto como nombre
  y su posición como `translation`. Las piezas iguales (misma `ClavePieza`) **comparten una
  malla** (F14-05). Antes cada pozo copiaba su malla entera, y 20k tramos daban un `.glb` de
  1,1 GB en 26 s con 4 GB de RAM (`docs/21` §4.4).
- El binario se escribe de una vez, sin búferes intermedios: primero se calcula la disposición y
  luego se vuelca cada vértice. Si el archivo pasara de 4 GB (los largos del GLB son `u32`),
  `exportar_glb` devuelve `GlbTooLarge` y la CLI responde `E_IO_TOO_LARGE`, en vez de escribir un
  largo truncado.
- **Metros**, origen restado (coordenadas locales) para no perder precisión en `float32`.
- Nodo raíz con rotación de **Z‑arriba a Y‑arriba** (convención glTF).
- Sin extensiones obligatorias: se abre en Blender, three.js, Windows 3D Viewer, Babylon.

**Verificación hecha:**

| Comprobación | Resultado |
|---|---|
| Contenedor GLB (magic, versión, largo, chunk JSON/BIN) | válido, largo declarado = real |
| Accessors y bufferViews | `count × 12` bytes por accessor, offsets dentro del BIN |
| Importación real en **Blender 5.1 headless** | `REDES_MESH 2 REDES_TRIS 26816` para la ciudad |
| Catálogo | 30 primitivas, 6 696 triángulos |
| Ciudad con contexto urbano | 20 primitivas, 26 810 triángulos (incluye 10 calles y 108 manzanas) |
| `--sin-terreno` | reduce la malla al modelo |

Pruebas en `crates/redes-core/src/gltf.rs`: cabecera y JSON, coordenadas en metros dentro del
modelo, tamaño razonable, calles y cubiertas presentes, y **persistencia**: guardar y volver a
abrir un proyecto conserva el entorno y su TIN.

## Fase 5 — pase 3D con z‑búfer

`--gpu3d` (o `REDES_GPU3D=1`) activa un compositor propio dentro de Rune:

1. Se sube la malla (posiciones, normales y color) a un `vertex buffer` y la matriz
   vista‑proyección a un `uniform`.
2. Se abre **un pase propio de wgpu con textura de profundidad** sobre el mismo `target` de la
   ventana, con `LoadOp::Clear`.
3. Se dibuja la interfaz de Rune encima, reabriendo el pase con `LoadOp::Load`
   (`Renderer::draw_range_with`).
4. El canvas y el contenedor raíz se pintan **transparentes** para que el 3D se vea a través.

Sin el flag, todo sigue por el renderer 2D (algoritmo del pintor): la app funciona igual.

**Cámara y malla separadas (F14-02, F14-03).** La malla se guarda en coordenadas locales (origen
restado en `f64` antes de bajar a `f32`) **con la cota real**; la exageración vertical va en la
matriz (`Geometry::set_camera` → `Camera::matriz(aspecto, z_scale)`, alrededor de la cota del
objetivo). Por eso orbitar, desplazar, acercar o cambiar `z_scale` solo recalcula la matriz, el plan de dibujo y las
etiquetas (`view::etiquetas`, mismas reglas que la escena del pintor); en `--gpu3d` no se ejecuta
`build_opts` ni se arma el `Shape`. La escena (`scene3d::Scene`) se regenera solo cuando
cambia su clave: proyecto (`Arc` y `revision`), capas terreno/agua/alcantarillado/edificios o la
llegada de la biblioteca. La escena va en un `Arc`: el compositor toma la matriz y el plan cada frame y
la escena solo si la generación es nueva (`Geometry::take`), sin copiar la malla con el mutex
tomado. En la ciudad (release): 6,0 ms → 0,008 ms por cambio de cámara y 3,6 MB copiados por
frame → 0. La barra de estado cuenta, en `--gpu3d`, los triángulos que dibuja la GPU.

**Caché de mallas de pieza (F14-06).** La malla paramétrica de un nodo sale de
`redes_core::mallas::CachePiezas`, con clave `ClavePieza` = familia, subtipo, atributos (DN,
diámetros, ángulos…), bits de `z_rim − z_invert`, falta de altura y nivel de detalle; la posición no
entra (la malla es local). La caché vive en el estado de la app entre reconstrucciones: apagar una
capa o editar un objeto regenera la malla de la escena, pero solo genera las piezas cuya clave
cambió (`CachePiezas::generadas`, prueba `la_segunda_reconstruccion_no_genera_piezas`). Cada
pasada poda lo que no usó, así que no crece con las ediciones. `triangulos_exportables` (glTF)
usa una caché efímera: dos nodos iguales comparten la malla también al exportar.

**Por qué importa** (medido por la revisión de pruebas, release, p95 por frame):

| Escena | 2D (pintor) | 3D (`--gpu3d`) |
|---|---|---|
| `ciudad` | 33,9 ms | **2,3 ms** |
| `corte` | 247,0 ms | **2,5 ms** |

El corte es el caso que justifica el pase: recortar cientos de triángulos y ordenarlos por el
pintor cuesta ~250 ms; con z‑búfer la GPU lo hace en 2,5 ms y **el orden es correcto por
construcción** (adiós a los artefactos del pintor).

**Límites conocidos:**

- El resaltado de selección y los colores de revisión (aprobado/observado) siguen siendo del
  camino 2D; en `--gpu3d` el modelo se dibuja con su color de material.
- El modo corte en 3D **no** recorta (el z‑búfer no necesita recorte para ocluir): el corte
  sigue siendo del camino 2D. Son dos herramientas distintas, no dos versiones del mismo pase.
- **Instancias, LOD y recorte (F14-05).** La escena del pase es `redes_core::scene3d::Scene`:
  - **Prototipos compartidos.** La malla de cada pieza (de `CachePiezas`) se parte por sus primitivas
    (`Mesh::part_breaks`, que anota `Mesh::extend`). Cada parte se lleva a forma canónica (esquina
    mínima en el origen y alto 1) y se busca entre los prototipos ya registrados, con firma
    cuantizada a 0,1 mm en planta y 10⁻⁴ del alto en Z. Un fuste de 2 m y otro de 3 m son el mismo
    prototipo con otra escala en Z, y los peldaños de una escalera, uno solo. Cada pieza es una
    lista de instancias: desplazamiento, escala y giro, 32 bytes. El desplazamiento se suma en `f64`
    (base del nodo − origen + esquina de la parte) y solo después baja a `f32` (docs/15).
  - **Tres LOD por objeto:** completo, simple y caja envolvente con el color medio. Se elige por
    radio en pantalla: ≥ 14 pt completo, ≥ 3 pt simple, el resto caja. El umbral de 14 pt es el
    mismo que usa el pintor.
  - **Recorte por tronco de visión:** cada objeto lleva su caja. La geometría fija (tuberías,
    calles y manzanas; el terreno va por teselas desde F21-06 parte B) va en lotes indexados en una rejilla de 16 × 16, cada uno con su
    caja.
  - **Plan por cámara.** `scene3d::plan` recorta, elige el LOD y agrupa las instancias por
    prototipo. Lo calcula `Geometry::set_camera`: mover la cámara solo rehace el plan y el búfer de
    instancias; vértices e índices se suben una vez por generación.
  - **Shader.** Aplica la instancia (`escala → giro en Z → desplazamiento`) y lleva la normal por la
    escala inversa. Cada llamada enlaza el búfer de instancias en su primera instancia, sin
    `first_instance` (no todos los backends lo admiten).
- **Tope con aviso.** La escena entera (vértices + índices + búfer de instancias del peor caso) no
  pasa de `GPU_BUDGET` = 512 MB ni de `max_buffer_size` del dispositivo (`gpu3d::device_budget`).
  El compositor baja el tope al del dispositivo y regenera la escena. Si no cabe, se suben los
  primeros prototipos y lotes que caben y la barra de estado avisa «La escena 3D pide … MB de GPU y
  el tope es … MB: no se dibujan …». El aviso sale de la escena, así que también aparece en una
  captura `--snap`. Antes el tope era 512 MB fijo y una GPU de 256 MB entraba en pánico con ~5k
  pozos. Con instancias, 20k tramos piden 22,9 MB en vez de 1 110 MB (ver docs/21 §4.4).
- **Pruebas** (`scene3d`): `manholes_of_different_depth_share_prototypes`,
  `instancing_reproduces_the_exported_mesh` (las instancias en LOD completo dan los mismos
  triángulos que el glTF, a 1 mm), `distant_objects_draw_as_boxes_and_near_ones_in_full`,
  `objects_outside_the_view_are_culled` y `a_scene_over_budget_is_trimmed_and_warns`. En la app:
  `the_budget_respects_the_device_limit`. El banco (`tests/banco.rs`) tiene una fase «malla 3D»
  con tope de bytes por objeto.
- La app pide `wgpu ~30.0.1`, la misma versión que usa Rune fijado en `vendor/rune`.

Pruebas: las de la fase 1‑3 más `el_proyecto_guardado_conserva_el_entorno`; el pase 3D se verificó
con capturas headless (`--gpu3d --snap`) de `ciudad`, `vitrina`, `pozos` y `pieza`.

## Terreno grande: archivo propio y teselas con niveles de detalle (F21-06, parte A)

**Archivo del terreno.** El `.redes` (`redes.project/6`) ya no lleva los puntos: guarda del terreno
el nombre, el datum, la caja, el contorno y los huecos, y en `terrain.datos` cita su archivo
binario (`formato`, `archivo`, `blake3`, `puntos`, `triangulos`). Junto al `.redes` quedan:

| Archivo | Formato | Contenido |
|---|---|---|
| `<nombre>.<hash16>.redes-terreno` | `redes.terreno/1` | puntos (E, N, Z en `f64`), triángulos y aristas de quiebre (`u32`), y el levantamiento: números, clase, descripciones en tabla y, en JSON compacto, quiebres, contorno, huecos y malla |
| `<nombre>.<hash16>.redes-teselas` | `redes.teselas/1` | la pirámide de niveles de detalle de ese terreno (caché: si falta o no cuadra, se vuelve a construir) |

Cabecera de ambos: firma (`REDESTIN` / `REDESLOD`), versión, largo del cuerpo y su hash BLAKE3;
todo en little-endian. El nombre lleva el hash, así que guardar escribe el archivo nuevo al lado
del viejo (por temporal y renombrado, `atomic_file::write_atomic_streamed`) y luego el `.redes`
cambia de uno a otro con su propio renombrado: un corte deja el par viejo o el nuevo, nunca un
`.redes` que cite un terreno a medio escribir. Si el terreno no cambió no se reescribe. Los
archivos del mismo nombre que el `.redes` ya no cita se borran después. Al abrir se comprueban la
firma, la versión, el largo, el hash (contra la cabecera y contra el `.redes`), cada cuenta contra
los bytes que quedan antes de reservar memoria, los índices, que ningún triángulo repita vértice y
que los puntos sean finitos; cualquier fallo es `E_TIN_INVALIDO` con el motivo (falta el archivo,
dañado, truncado, de otro proyecto). **Para copiar un proyecto hay que copiar también sus
`.redes-terreno` y `.redes-teselas`.**

**Topes.** Hasta 50 M puntos de TIN (`MAX_TIN_POINTS`; triangularlos pide ~6 GB, lo que da la
máquina de referencia) y menos de 2 triángulos por punto (una triangulación plana de `n` puntos
tiene menos de `2n`; tope absoluto 100 M). Sustituye al tope de 4 M triángulos que dejaba importar
5 M puntos y luego no abrirlos. `importar topografia` rechaza antes de triangular un levantamiento
que pase el tope (`E_TOPO_GRANDE`). La topografía se lee en streaming, directamente a los tipos del
contrato, sin el árbol JSON intermedio.

**Índice de `z_at`.** Rejilla uniforme que crece con el TIN (unos 2 triángulos por celda, como
mucho 16 384 celdas por lado), en filas comprimidas: cada consulta presta la lista de su celda, sin
copiarla. Da exactamente las mismas cotas que la rejilla fija de 48 × 48 (prueba
`z_at_answers_exactly_what_the_fixed_grid_answered`, bit a bit, con vértices y puntos medios de
aristas donde decide el desempate) y prueba unos 8 triángulos por consulta a cualquier tamaño.

**Pirámide de teselas** (`redes_core::terrain_lod`, solo presentación, D21):

- La planta se parte en una rejilla de teselas hoja de unos 32 768 triángulos (cada triángulo va a
  la tesela de su centroide). Una hoja dibuja sus triángulos tal cual.
- Cada nivel de un árbol cuaternario junta 2 × 2 teselas del de abajo con una malla simplificada:
  el punto más alto y el más bajo de cada celda de una rejilla que dobla su lado por nivel,
  retriangulados con Delaunay restringido y recortados a la región de sus hojas (se cruza una
  arista del borde y se pasa de fuera a dentro).
- Nunca se quitan los vértices ni las aristas de quiebre (también contorno y huecos) ni el borde
  de la tesela, que se queda a resolución completa: cualquier corte del árbol, aunque mezcle
  niveles, encaja con sus vecinas sin grietas. Las cimas y los fondos sobreviven como extremos de
  su celda.
- Cada tesela lleva su caja 3D y su error geométrico en metros (la mayor diferencia vertical en
  los vértices quitados, sumada a la de sus hijas).
- Cada malla es indexada con vértices compartidos: `vertices` son índices a los puntos del TIN
  (quien dibuja resta el origen en `f64` y luego baja a `f32`) e `indices`, tres por triángulo.
  Una tesela pesa pocos MB en GPU, muy por debajo de los 256 MB por búfer.
- Selección: `TerrainPyramid::select_tiles(&LodView { eye, pixels_per_radian, tolerance_px,
  frustum }, presupuesto) -> Vec<SelectedTile { node, level }>` refina primero donde el error en
  pantalla es mayor, sin pasar del presupuesto de triángulos, y deja fuera lo que no está en el
  tronco de visión; `select_within_budget(presupuesto)` es el corte sin cámara; `tile_mesh(t,
  nodo)` da la malla y `display_terrain(t, presupuesto)` el terreno armado con el corte.
- Se construye al importar la topografía (en la CLI) y se guarda en `.redes-teselas`; al abrir se
  lee de ahí. Si no está, la app la construye en un hilo aparte (los terrenos de hasta 400 000
  triángulos, al abrir, para que `--snap` sea determinista) y la deja en su archivo.
- El pintor dibuja el corte de la pirámide con 30 000 triángulos en vez de la copia aligerada de
  ~23 700, que perdía cimas (`thinned` queda solo mientras se construye la pirámide).
- `z_at`, el perfil y `validar` leen siempre el TIN completo (prueba
  `levels_of_detail_do_not_change_heights_profile_or_validation`).

### Parte B: las teselas en la GPU (`--gpu3d`)

La escena 3D (`scene3d::Scene`) ya **no lleva el terreno**: a 5 M puntos su malla entera pedía
5,6 GB de RAM y 1,2 GB de GPU. El terreno va aparte, por teselas (`redes_core::terrain_tiles`, lo
que no depende de la GPU, y `redes-app/src/terrain_gpu.rs`, los búferes):

- **Selección por frame.** `Geometry::set_camera` arma el `LodView` de la cámara
  (`terrain_tiles::lod_view`: cinco planos del tronco, el de detrás y los cuatro laterales, llevados
  de la exageración vertical a la cota real y de local a absoluto; píxeles por radián multiplicados
  por la exageración, porque el error de una tesela es vertical) y el compositor elige
  `select_tiles(vista, 1 000 000 triángulos)` con 1,5 px de tolerancia.
- **Búferes por tesela.** Cada tesela en su nivel es una malla indexada con vértices compartidos de
  16 bytes (posición `f32` con el origen restado en `f64`, normal octaédrica en 2 × snorm16 desde
  F21-01; antes 4 × snorm8) e índices `u32`:
  unos 21 bytes por triángulo. `tile_chunks` la parte en trozos si algún búfer pasaría del
  `max_buffer_size` del dispositivo (prueba `no_tile_buffer_passes_a_small_device_limit`, con un
  límite de 4 KB). Una tesela de 32 768 triángulos pesa ~0,7 MB.
- **Caché LRU.** Cada tesela se sube una vez, la primera vez que se elige. `TileResidency` lleva los
  bytes y el último frame en que se dibujó cada una; para admitir otra desaloja las menos
  recientes, nunca una que dibuja el frame actual ni la raíz (fijada: es el respaldo de último
  recurso). Presupuesto `tile_cache_budget`: la mitad del `max_buffer_size` del dispositivo, entre
  64 y 256 MB (wgpu no informa la memoria de vídeo; con los 256 MB que pide Rune son 128 MB, unas
  seis veces la selección más grande).
- **Subidas repartidas.** Un hilo aparte arma las teselas (normales y bytes) y el compositor sube
  como mucho 6 por frame o 12 MB (`UPLOAD_CAP`; una tesela mayor va sola), con 12 pedidas en
  vuelo. Mientras una tesela no llega se dibuja su antecesora residente más cercana, que tapa a
  sus descendientes (`tiles_to_draw`, sin solapes). El compositor pide frames (`animating`) hasta
  que todo lo elegido está en la GPU. Una captura `--snap` es un solo frame: ahí las teselas se
  arman y suben todas antes de dibujar (`Streaming::Immediate`).
- **Normales.** `TerrainShading` calcula una normal por vértice sobre el TIN completo (media
  ponderada por área), partida en las líneas de quiebre: un vértice de quiebre tiene una normal por
  cuña entre sus aristas de quiebre, así la quebrada y el corte conservan la arista viva. Al salir
  del TIN completo y no de cada tesela, un vértice compartido sombrea igual en todas las teselas y
  niveles: sin costuras (prueba `a_shared_vertex_has_the_same_normal_in_every_tile`). El sombreado
  es el de F21-01 (abajo), con la normal corregida por la exageración.
- **La red encima**, en el mismo pase con profundidad: primero el terreno y luego la escena. Apagar
  la capa Terreno (o `--sin-terreno`) lo quita, como antes, para ver lo enterrado.
- **Pruebas:** `the_camera_view_sees_what_is_in_front_and_not_behind`,
  `the_camera_selection_stays_within_budget_and_view`,
  `the_lru_keeps_its_budget_and_what_this_frame_draws`, `the_upload_cap_spreads_the_tiles_over_frames`,
  `a_missing_tile_is_drawn_by_its_nearest_resident_ancestor_without_overlap`,
  `a_far_from_origin_terrain_keeps_its_millimetres` (sitio a 9 800 km del ecuador, < 0,1 mm),
  `a_breakline_keeps_a_sharp_edge_in_the_normals`, `the_tile_cache_is_sized_from_the_device` y, en
  la app, `the_terrain_goes_as_selected_tiles_not_in_the_scene`. Cifras en docs/21 §4.16.

### F21-11: la vista GPU por omisión, en la GPU que haya

- **Vista principal.** El pase 3D ya no se pide con `--gpu3d`: la app arranca con él
  (`gpu3d::wanted`, `gpu_choice::gpu_view_wanted`). El pintor queda para `--cpu`/`REDES_GPU3D=0`,
  para los modos que solo él dibuja (corte, explosión y rayos X: `needs_painter`; mientras uno está
  activo `State::draws_on_gpu` es falso, el lienzo deja de ser transparente y el compositor solo
  dibuja la interfaz) y para un equipo donde Rune no llega a dar dispositivo: la ventana espera
  20 s (`NO_ADAPTER_AFTER_S`; un hilo la despierta) y pasa al pintor con el aviso. Las pruebas
  unitarias de la app no tienen compositor y siguen en el pintor.
- **Adaptador.** Rune crea el instance y el dispositivo: en Windows solo DX12 (`Gpu::wgpu_instance`,
  con WARP como adaptador por software del mismo instance) y elige por `WGPU_ADAPTER_NAME`,
  `WGPU_POWER_PREF` o la GPU de la pantalla; si un adaptador no da dispositivo prueba los demás.
  La app no edita Rune: antes de arrancar fija `WGPU_POWER_PREF=high` (si el usuario no eligió) para
  que DXGI dé la dedicada y, si no, la integrada. Elegir Vulkan o GL no es posible sin cambiar Rune
  (ticket F21-11b). El compositor lee el adaptador del dispositivo (`Device::adapter_info` y
  `limits`) en su primer frame: `gpu_choice::AdapterSummary` (nombre, clase, backend, búfer y
  textura mayores) va al panel **Rendimiento** y al banco (`rendimiento`).
- **Clase y detalle inicial** (`detail.rs`). `DeviceClass::of`: `Cpu` → sin tarjeta gráfica;
  `DiscreteGpu` → dedicada; integrada, virtual u otra → integrada. Escalera de siete niveles, de
  100 000 triángulos y 4 px a 2 M y 1 px; el nivel 4 (1 M, 1,5 px) es el corte fijo de F21-06. Sin
  tarjeta empieza en 200 000 (3 px), la integrada en 1 M y la dedicada en 2 M, bajando si una
  selección no cabe en la cuarta parte de la caché de teselas de ese dispositivo
  (`starting_level`, 16 B por triángulo).
- **Detalle adaptativo.** `DetailController` recibe el `dt` de cada frame del compositor: 8 frames
  seguidos de más de 22 ms bajan un nivel; 90 seguidos de 17,5 ms o menos (60 fps con vsync) suben
  uno; entre los dos umbrales no cuenta nada (banda de histéresis); tras un cambio no cuenta 30
  frames (llegan las teselas nuevas) y el nivel que fue lento queda vedado 1 800 frames (~30 s).
  Un hueco de más de 1 s es la ventana volviendo de reposo, no un frame. Solo cambian el presupuesto
  y la tolerancia en píxeles de `select_tiles`: `z_at` y el perfil no (D21). A mano: automático,
  bajo (nivel 1), medio (4) o alto (6), en el panel o con `REDES_DETALLE`. La red (F14-05) sigue con
  su LOD por tamaño en pantalla: ajustarlo a los fps queda como ticket (F21-11c).
- **Primer frame 3D.** A 5 M, abrir gastaba 1,5 s en el índice de `z_at` y el primer frame 0,7 s
  en las normales del TIN completo. Ahora un terreno leído de disco arma el índice en su primera
  consulta (`Terrain::prepare_height_index` lo adelanta) y las normales viven en el terreno
  (`Terrain::shading`, compartidas por los clones como la pirámide); la app lanza las dos en hilos
  al abrir (`prepare_terrain_in_background`), y una captura arma sus teselas en todos los núcleos
  (`Source::build_all`). Las cotas no cambian (prueba
  `the_height_index_is_built_once_and_shared_by_clones`). Captura de 5 M: 4,1 s → 2,3 s.
- **Pruebas:** en `detail.rs` (clase, presupuesto por clase, límites reducidos, convergencia,
  histéresis, sin parpadeo, huecos), en `gpu_choice.rs` (vista por omisión, `--cpu`, aviso, espera
  del adaptador, línea de Rendimiento) y en la app (`a_software_adapter_warns_and_starts_low`,
  `a_graphics_card_opens_without_the_warning`, `without_an_adapter_the_painter_draws`,
  `painter_only_modes_draw_with_the_painter`, `slow_frames_lower_the_automatic_detail_only`).
  Mutaciones `clase-cpu-como-integrada`, `detalle-sin-limites`, `detalle-sin-histeresis`,
  `detalle-salta-con-un-frame`, `warp-sin-aviso` y `sin-adaptador-sin-pintor`. Cifras en docs/21
  §4.17.

### F21-01: sombreado del terreno (*hillshade* y rampa hipsométrica)

Solo presentación (D21, D4): `z_at`, el perfil y `validar` no cambian. Todo el aspecto sale de
`redes_core::terrain_look::TerrainLook`, que usan igual el pase GPU y el pintor.

- **Bandeado de F21-06 B: causa y arreglo.** Las normales iban en 3 × snorm8: pasos de 1/127
  (~0,45°). La exageración vertical (×2 a ×3 en la app) divide la componente vertical y multiplica
  esos pasos, y con luz rasante cada paso es un salto de uno o dos niveles de gris: en una ladera
  lisa vista de lejos salen franjas paralelas a las curvas de igual pendiente. Además la luz se
  calculaba por vértice y se interpolaba. Arreglo: normal **octaédrica en 2 × snorm16**
  (`terrain_tiles::encode_normal`/`decode_normal`; el vértice sigue en 16 bytes, error < 0,01°),
  luz **por píxel** (`fs_terrain`) y medio nivel de gris de *dither* fijo al píxel, porque un
  destino de 8 bits muestra en escalones un degradado lento. Pruebas
  `a_packed_normal_keeps_a_hundredth_of_a_degree` y `a_smooth_slope_shades_without_bands` (con
  snorm8 el error pasa de un nivel de gris; ahora queda en menos de un cuarto).
- ***Hillshade*.** Luz desde azimut y altura (por omisión NO, 315°, a 45°, la convención
  cartográfica); brillo = ambiente 0,45 × (0,7 + 0,3·n_z) + sol 0,75 × max(0, n·l): el suelo llano
  queda en ≈ 1 y una ladera de espaldas no baja de ~0,3. Sin sombreado, brillo plano 0,95. La
  normal es la del espacio exagerado que ve el usuario. La GPU usa las normales por vértice
  partidas en los quiebres (arista viva en quebradas, cunetas y taludes); el pintor, la normal de
  cada triángulo.
- **Rampa hipsométrica.** `sin` (color único), `hipsometrica` (por omisión), `verde-ocre` (la de
  antes) y `grises`, con 2 a 5 paradas lineales. Ajustada a la cota mínima y máxima del terreno (de
  la raíz de la pirámide, sin recorrer los puntos) o a las que fije el usuario; fuera de ellas
  toma el primer o el último color. La opacidad mezcla la rampa con el color único. Colores
  apagados a propósito: ninguno queda a menos de 0,2 (RGB) del naranja del alcantarillado, el azul
  del agua ni el verde de la selección, con luz o en sombra (prueba `no_ramp_hides_the_network`).
- **GPU.** El uniforme crece de 96 a 256 bytes (`TerrainLook::gpu_uniform`: luz, rampa, pesos,
  color único y 6 paradas) y lo leen el vértice y el fragmento. La prueba
  `the_gpu_uniform_gives_the_painters_colour` repite en Rust los pasos del WGSL y los compara con el
  color del pintor; `the_gpu_pass_shades_the_terrain_by_the_light` dibuja una colina con WARP y mide
  la luminancia de sus cuatro caras (NO claras, SE oscuras, cada cara pareja; sin sombreado ni
  rampa, un solo color). En el pintor, `the_painter_shades_the_terrain_by_the_light`.
- **Ajustes y persistencia.** Sección **Terreno** del panel izquierdo; se guardan en el `.redes`
  como `vista_terreno` (campo opcional: sin él, los valores por omisión; no cambia
  `redes.project/6`). Para capturas: `--sombreado si|no`, `--luz <azimut>,<altura>`,
  `--rampa <nombre>`, `--rampa-cotas <mín>,<máx>`, `--rampa-opacidad <0..1>`; no se guardan salvo
  que el usuario cambie luego el aspecto en la app. Con rampa se ve la leyenda (cota ↔ color) abajo
  a la izquierda de la vista.
- **Color igual que el pintor (F21-01b).** La vista GPU salía más oscura y saturada que el pintor
  y que los cuadros de la leyenda. Causa: los colores de la app son lineales, como el `Color` de
  Rune, y Rune mezcla en sRGB por omisión: dibuja en una vista **no** sRGB del destino
  (`format.remove_srgb_suffix()`) y codifica cada color a sRGB antes de escribirlo. El pase 3D
  escribía el valor lineal tal cual en esa misma vista, así que un 0,5 lineal se veía como un 0,5
  codificado (≈ 0,21 lineal). Arreglo: el WGSL codifica a sRGB (`srgb_encode`, `to_target`) cuando
  el formato del destino no es `*Srgb`, y no lo toca si lo es (el hardware codifica); el color de
  borrado se codifica igual y sale de la misma constante que pinta el pintor
  (`gpu3d::CANVAS_BACKGROUND`). Prueba `the_gpu_pass_shows_the_colours_of_the_painter`: un parche
  plano del terreno y el lienzo, dibujados con WARP en `Rgba8Unorm` y en `Rgba8UnormSrgb`, dan los
  bytes del pintor (`Color::premul_srgb`) con ±2 niveles; sin el arreglo, el suelo salía ~65
  niveles más oscuro (114 en vez de 179 en el rojo).

### F21-09: terreno alrededor de las obras (ventana de obras)

Solo presentación (D4, D21): el terreno, `z_at`, el perfil y `validar` no cambian, no se calcula
ninguna excavación ni se dibuja un talud o un fondo que no existe. Opción elegida (del
orquestador, ratificada por el usuario el 03/12 con D21): **(a) ventana local**, el terreno no se dibuja sobre la
huella de cada obra; la (b) translúcida queda como ticket propuesto (F21-09b), porque necesita un
segundo pase del terreno con mezcla y sin escribir profundidad.

- **Huellas** (`redes_core::works_window`). Un nodo: la caja en planta de lo que se dibuja para él,
  su pieza horneada (malla del `.glb`, girada como se coloca, `bake::model_placement`) o la
  paramétrica (`view::pieza_con_detalle`), más el margen. Un tramo: un rectángulo por segmento de su
  trazado, del ancho del diámetro exterior (cero si el origen no trajo el DN: no se inventa) más el
  margen a cada lado: la zanja sigue al tubo. Alcance: **no**, **alrededor de la selección** (el
  objeto elegido y lo que conecta: sus tramos, o los dos extremos de un tramo) o **todas**, con las
  capas que estén encendidas. Margen por omisión 1 m, de 0 a 20 m.
- **Máscara.** Las huellas se rasterizan en una rejilla en planta de un byte por celda
  (`WorksMask`, celda de 0,2 m y como mucho 4096 por lado; si no cabe, la celda crece). Una celda
  cuenta si la huella la toca, así que con celdas gruesas una zanja estrecha no desaparece. Se rehace
  solo cuando cambia lo que la define (proyecto, alcance, selección, margen, capas, biblioteca),
  no al mover la cámara.
- **GPU.** La máscara sube como textura `R8Unorm`; el terreno se dibuja con otro *pipeline*
  (`fs_terrain_cut`) que lee una celda por píxel (`textureLoad`) y descarta el fragmento si cae
  dentro. Sin ventana se usa el de siempre: un shader que puede descartar pierde la prueba de
  profundidad temprana en algunas GPU. El uniforme no crece (esquina y 1/celda van en los huecos
  del `vec4` de la exageración). Por el hueco se ve lo enterrado y, debajo, el fondo del lienzo.
- **Pintor.** Deja fuera el triángulo del terreno que la máscara toca en alguna de diez muestras
  (vértices, puntos medios, centro e interiores): recorta por triángulo, no por píxel. Rayos X,
  corte y explosión siguen igual (los dibuja el pintor, con la ventana si está activa).
- **Pruebas.** `works_window::tests`: huella de nodo y de pieza horneada girada, zanja con el ancho
  justo, alcance, máscara frente a huellas, lado máximo, el pintor quita solo los triángulos de la
  ventana y `the_window_never_changes_heights_or_the_profile` (`z_at`, perfil y proyecto idénticos).
  En la app, `the_works_window_leaves_out_the_ground_over_the_works` (WARP): un cuadrado de 40 m en
  la cima de la colina sale del color del lienzo dentro de su imagen y el resto de píxeles es igual
  byte a byte al dibujo sin ventana.

### F21-09b, c y d: terreno translúcido, bordes sin escalera y zanjas en el pintor

Decisiones del orquestador (02/12), ratificadas por el usuario el 03/12 con D21: el modo **translúcido** es el de por
omisión de «Obras visibles» y el **hueco** queda como opción (**Terreno → Obras visibles →
Translúcido / Hueco**, `--obras-estilo translucido|hueco`); opacidad del suelo sobre las obras
0,3 (`works_window::TRANSLUCENT_ALPHA`); las curvas de nivel no se dibujan dentro de la ventana en
ninguno de los dos modos.

- **Translúcido (F21-09b).** Tres pases sobre la misma profundidad: el terreno de fuera de la
  ventana opaco (`fs_terrain_cut`, escribe profundidad), luego las obras, luego el terreno de dentro
  (`fs_terrain_window`) con mezcla alfa, prueba de profundidad y **sin escribirla**: el suelo que
  queda delante de una obra la vela al 30 %, el que queda detrás lo tapa la obra. El tercer pase
  solo dibuja las teselas cuya caja toca la de la máscara (`TerrainTiles::draw_overlapping`), así
  que fuera de las obras no cuesta nada. En el borde la opacidad sube de 0,3 a 1 en píxel y medio
  desde el contorno, así que no hay costura con el suelo opaco.
- **Bordes sin escalera (F21-09c).** La máscara ya no es «dentro/fuera» por celda: es un **campo de
  distancia con signo** al contorno de las huellas (`WorksMask`, un byte por celda, 128 en el
  contorno, 32 pasos por celda, alcance de ±4 celdas, unión por máximo, margen de 4 celdas alrededor).
  La GPU lo lee con filtro bilineal (`textureSampleLevel` con muestreador lineal) y corta donde la
  distancia cruza cero: un lado recto sale recto aunque la celda mida varios píxeles. Una huella más
  estrecha que ¾ de celda se ensancha hasta ahí, para que una zanja fina no desaparezca con celdas
  gruesas. `WorksMask::distance_m` lee el campo igual que la GPU.
- **Pintor (F21-09d).** Ya no quita triángulos enteros de 30 m: cada triángulo del terreno se
  recorta contra las huellas cercanas (rejilla de 64 × 64 cubos) por semiplanos
  (Sutherland–Hodgman), con la cota interpolada en el plano del triángulo; los trozos de fuera se
  dibujan opacos y los de dentro translúcidos (o nada, en modo hueco).
- **Pruebas.** Núcleo: `the_painter_cuts_a_triangle_along_the_trench` (los trozos cubren el
  triángulo una vez, cada uno a su lado y en su plano), `the_painter_draws_the_window_translucent_or_as_a_hole`
  y `the_window_edge_follows_the_outline_between_cells` (borde inclinado con celdas de ~1 m: error
  < 0,15 celda). App (WARP): `the_works_window_is_translucent_by_default` (el píxel de la ventana es
  0,3 · suelo + 0,7 · fondo) y `the_works_window_edge_has_no_steps` (celdas de ~6 m, el borde en
  pantalla se aparta < 1,2 px de una recta). Siguen en verde `the_works_window_leaves_out_the_ground_over_the_works`
  (ahora en modo hueco) y `the_window_never_changes_heights_or_the_profile`.

### F21-02: curvas de nivel en la vista

Solo presentación (D21, D4): `z_at`, el perfil y `validar` no leen nada de esto
(`redes_core::terrain_contours`).

- **Trazado.** Se trazan sobre los triángulos del **TIN completo** de cada tesela hoja de la
  pirámide, nunca sobre una malla simplificada: por eso siguen las líneas de quiebre (el TIN
  restringido no las cruza) y se cortan en el contorno y en los huecos, donde no hay triángulos. Cada
  triángulo se corta con cada cota `k · intervalo` entre su vértice más bajo y el más alto; un
  vértice en la cota cuenta como encima, así que un triángulo plano sobre la cota no da segmento y una
  arista sobre ella sale una vez. Los segmentos se encadenan en polilíneas por la arista que cruzan
  (o por el vértice, si cruzan en él).
- **Niveles de detalle.** Una tesela padre toma las polilíneas de sus hijas simplificadas
  (Douglas–Peucker) a media separación de su nivel y sin los anillos más pequeños que esa tolerancia;
  los extremos se conservan, así que se siguen tocando en el borde de tesela. Las curvas se dibujan
  con la tesela del terreno que la cámara elige, así que lejos van pocas y simplificadas y cerca a
  resolución completa.
- **Caché.** `ContourSet` (una por superficie e intervalo) guarda cada tesela trazada en memoria
  (`OnceLock`): se traza bajo demanda, las hojas de una tesela en todos los núcleos y luego los padres.
  Cambiar de intervalo hace otra; apagarlas la suelta. No se guardan en el archivo de teselas: con
  5 M puntos trazar todo tarda lo que dice docs/21 §4.20 (ticket propuesto si pesa).
- **GPU.** Por cada tesela de terreno dibujada, un búfer de segmentos (28 bytes: dos extremos y si es
  maestra), las maestras primero; un hilo traza las que faltan y se suben unas pocas por frame, en un
  LRU de 48 MB como el de las teselas. Cada segmento se ensancha en pantalla a un quad (maestras 1,6 px,
  intermedias 0,9 px, marrón oscuro con 90 % y 50 % de opacidad), con mezcla, prueba `LessEqual` y sin
  escribir profundidad, después de las obras. Para no hundirse en el suelo, la cota sube el error
  geométrico de su tesela y además 2 px de altura a su profundidad. **Densidad según el zoom:** una
  tesela dibuja sus intermedias solo si a su distancia un píxel mide ≤ 0,8 × intervalo; más lejos,
  solo las maestras.
- **Rótulos.** Cota de las maestras, horizontal, cada ~320 px de recorrido en pantalla, sin solaparse,
  fuera de la ventana de obras y como mucho 60. En la vista GPU se recalculan al mover la cámara y
  cuando llegan teselas nuevas.
- **Pintor.** Dibuja las mismas teselas que elegiría la cámara (sobre el TIN completo) como líneas
  encima del suelo, con la misma regla de zoom y los mismos rótulos.
- **DXF.** `redes exportar dxf --curvas 1 [--curvas-maestra 5]` añade las curvas a resolución
  completa como polilíneas 3D a su cota en las capas `CURVAS_MAESTRAS` y `CURVAS_INTERMEDIAS`
  (reproyectadas con `--crs`, como la red); la ida y vuelta no las lee como objetos. Con
  `--terreno` (F18-08, D67) va además el TIN tal cual: un `3DFACE` por triángulo en la capa
  `TERRENO` (color 8, escrito antes que la red, el cuarto vértice repite el tercero como pide R12),
  a la cota de sus vértices y movido solo al CRS pedido; `exportar geojson --terreno` lo da como un
  `MultiPolygon` de triángulos con Z. La ida y vuelta tampoco lo lee como objetos
  (`export::tests::the_terrain_goes_out_as_its_triangles`).
- **Pruebas.** `terrain_contours::tests`: plano (una recta por cota, en su sitio), cono (un anillo
  cerrado por cota a su radio, dentro de la flecha de las cuerdas), valle en V con línea de quiebre
  (cada punto sobre la superficie; sin la línea, la curva se aparta), contorno y hueco, caché (misma
  tesela, padre simplificado, otro intervalo, otra superficie), Douglas–Peucker, maestras, zoom,
  segmentos de GPU y ajustes opcionales en el `.redes`. App (WARP):
  `the_gpu_pass_draws_the_contours_where_the_terrain_says`. Núcleo:
  `the_contours_go_to_their_layers_and_the_round_trip_holds`.

### F21-04: calidad y densidad del levantamiento

Solo informa y marca (D4, D21): nada se mueve, rellena, suaviza ni reclasifica, y `z_at`, el
perfil y `validar` leen el mismo TIN (`redes_core::terrain_quality`).

- **Informe al importar.** `assess` corre sobre el TIN ya triangulado y lo que la importación sabe
  y el TIN ya no muestra (los puntos repetidos que entraron una vez y los tramos de quiebre con su
  nombre). Cada comprobación da `total` y las 10 peores ubicaciones: **duplicados** (planta y cota
  a 1 mm), **casi coincidentes** (aristas del TIN de menos de `--tolerancia-planta` con más de 1 mm
  de cota), **triángulos largos** (lado mayor que `--lado-max`, en el centroide), **espigas** (un
  vértice por encima del más alto de sus vecinos o por debajo del más bajo, más que `--espiga`; los
  vecinos salen de las esquinas de sus triángulos), **quiebres fuera** (un tramo cuyo cuarto, mitad o
  tres cuartos no tiene cota) y **densidad** (vértices por celda de `--celda-densidad` con el centro
  sobre la superficie: mín., mediana, máx., las más escasas y las vacías; la celda crece si saldría
  más de un millón). Los números de punto de espigas y casi coincidentes se buscan por planta al
  milímetro en el levantamiento, en una sola pasada. La CLI pone el bloque en `data.calidad` y un
  `W_TOPO_*` por comprobación con algo, con la lista en `details`; `ok` sigue en `true`.
- **Capa «Densidad».** `SparseMask` marca en una rejilla en planta (coordenadas locales, ≤ 4096
  celdas por lado, como la ventana de obras) las celdas cuyo centro cae en un triángulo del **TIN
  completo** más largo que el umbral, más la del centroide de cada uno. Sale del TIN completo y no de
  las teselas: una tesela lejana tiene triángulos largos donde el levantamiento es denso. Lleva
  además la rejilla de densidad de 1 ha que lee el inspector. Se rehace solo si cambian el umbral o
  la superficie.
- **GPU.** Un *pipeline* propio dibuja otra vez las teselas de terreno de este frame con el mismo
  `vs_terrain` (posición `@invariant`), `LessEqual` y sin escribir profundidad, y en el fragmento lee
  la máscara (grupo 1: textura `R8Unorm` y su esquina, celda y color) y descarta fuera de lo marcado
  y dentro de la ventana de obras. Lo marcado lleva un rayado diagonal en pantalla (9 px, magenta
  `SPARSE_COLOUR` con opacidad 0,8 y 0,3). Funciona con cualquier corte de teselas y nivel de
  detalle porque la máscara está en planta. Con la capa apagada el terreno usa el *pipeline* de
  siempre.
- **Pintor.** Tiñe (55 %) los triángulos de su corte de la pirámide cuyo centroide cae en una celda
  marcada.
- **Leyenda e inspector.** La leyenda de la vista añade «Pocos puntos: lado > N m» con el número de
  triángulos marcados del TIN levantado y «sin rellenar» (antes de F21-05, «sin rellenar ni
  suavizar»: con la vista suavizada la capa sigue marcando el TIN levantado); el inspector de un nodo da «densidad
  levantamiento» en puntos/ha. Bajo el cursor no: la app no desproyecta el cursor sobre el terreno
  (F21-04b).
- **Aligerado.** `Terrain::thinned` (la copia del pintor mientras se construye la pirámide de un
  terreno grande, y el ejemplo `rediseno`) guarda ahora la cota más alta y la más baja de cada celda
  además de los vértices de quiebre; antes guardaba el primer punto de la celda y podía perder la
  cima.
- **Pruebas.** `terrain_quality::tests` (fixture escaso con avisos en el hueco, duplicados y espiga
  con coordenadas y números, hoyo y cima en ladera, quiebre fuera, celdas vacías, umbral del
  usuario, máscara, pintor, `z_at` y perfil intactos), `terrain::tests::the_display_copy_never_loses_the_summit_or_the_sink`,
  `redes-cli/tests/calidad_topografia.rs` (binario real: `importar topografia`, `reimportar`,
  `E_ARG_INVALID`, `esquema`) y en la app `the_terrain_panel_turns_the_density_layer_on` y
  `the_gpu_pass_marks_the_sparse_zone_and_nothing_else` (WARP).

### F21-03: ortofoto sobre el terreno

Solo se dibuja (D4, D21): `z_at`, el perfil, `validar`, las cantidades y las salidas leen lo mismo
que sin ella, y el DXF no la lleva (`redes-cli/tests/ortofoto.rs` lo comprueba con el binario).

- **Entrada.** `redes importar ortofoto <imagen> [--world <archivo>] --crs <EPSG|PROJ|WKT>
  [--transformacion …]`: PNG o JPEG con su world file (`.pgw`, `.jgw`, `.tfw`, `.wld`, extensión +
  `w`, junto a la imagen o en `--world`) o GeoTIFF RGB(A) de 8 o 16 bits, o YCbCr de 8 bits con compresión JPEG (RD-T8, D70: 16 bits
  a 8 por valor / 257, YCbCr a RGB por JFIF, dicho en `formato_origen`) (`ModelTransformation`, o
  `ModelPixelScale` + `ModelTiepoint`, con `PixelIsPoint` respetado) con los códecs que ya trae Rune
  (`image` 0.25 y `tiff` 0.11, sin crates nuevos). El CRS sale del `GeoKeyDirectory` (EPSG
  proyectado o geográfico; «definido por el usuario» no cuenta) o de `--crs`; ninguno es `E_CRS`
  (D25) y dos distintos también. El `.prj` no se lee: la skill lo traduce a `--crs`
  (`skills/redes-ingesta/references/ortofoto.md`). Hasta 600 M píxeles (`E_ORTOFOTO_GRANDE`, que se
  comprueba antes de decodificar).
- **Colocación.** En el CRS del proyecto y al norte, sin rotación: si la entrega ya lo está (mismo
  CRS, `B = D = 0`) los píxeles entran tal cual; si no, se remuestrea una vez: la huella es el
  contorno reproyectado (64 puntos por lado), el píxel conserva el área del entregado en el centro
  (`√|det J|`), y cada píxel toma el color bilineal (ponderado por alfa) del punto que da una
  rejilla de control reproyectada exactamente cada 16 px (`CONTROL_STEP_PX`). El sobre dice el
  error máximo de esa rejilla frente a la reproyección exacta en el centro de sus celdas (centésimas
  de píxel entre dos husos UTM: la prueba exige < 0,01 px). Fuera de la imagen, transparente.
  **Sin remuestreo si la reproyección no mueve la imagen** (F21-03g): una foto al norte cuya
  reproyección desplaza sus esquinas, los medios de sus lados y su centro menos de 0,01 px
  (`NULL_SHIFT_TOLERANCE_PX`) entra tal cual, y `remuestreo` lo dice con el desplazamiento medido.
  Es la entrega habitual en Ecuador: foto en WGS 84 / UTM 17S sobre un proyecto en SIRGAS 2000 /
  UTM 17S, con la transformación nula de EPSG entre los datums (solo cambia el elipsoide, de WGS 84
  a GRS80). Antes se remuestreaba con error de 10⁻⁸ px, +2 s, +630 MB de pico y 1 px más por lado
  (docs/21 §4.28); ahora el archivo de teselas es el mismo, byte a byte, que en un proyecto 32717
  (prueba `a_photo_across_a_null_transformation_goes_in_untouched`).
- **Archivo `redes.ortofoto/1`** (`ortho_file`): `<nombre>.<hash16>.redes-ortofoto` junto al
  `.redes`, escrito atómico en flujo. Cabecera `REDESORT` + versión + índice (colocación, niveles,
  por tesela desplazamiento, largo, códec y hash de 16 bytes) con su blake3 (el `.redes` cita ese
  hash, `datos.blake3`), luego las teselas. Pirámide por mitades (2×2 ponderado por alfa) hasta que
  el nivel cabe en una tesela; teselas de 256 px con 4 px de borde copiados del vecino (264 × 264,
  así el filtrado bilineal no deja costura), JPEG calidad 90 si es opaca y PNG si tiene
  transparencia; una tesela del todo transparente no se guarda. Cada nivel se codifica en paralelo.
  Guardar el proyecto en otro sitio copia el archivo; los viejos se borran. Un archivo que falta o
  no casa con el hash no impide abrir: `ortofoto.problema` lo dice (`E_ORTOFOTO_INVALIDA`), la app lo
  muestra en el panel y el proyecto abre sin foto. No sube el esquema (`redes.project/6`): el campo
  `ortofoto` y `vista_terreno.ortofoto` son opcionales.
- **Memoria.** La app nunca carga la imagen: abre el índice y lee teselas sueltas (verifica su hash)
  cuando la selección las pide. El pintor compone una sola vez el nivel que cabe en 2048 px.
- **Selección** (`ortho_lod`): las mismas reglas que el resto de la escena (F21-12). Una tesela se
  refina mientras un píxel suyo ocupe en pantalla más de la tolerancia (1 px a la tolerancia de
  referencia, escalada por el controlador como la red: `tolerancia/1,5`) a su distancia mínima al
  ojo (caja: planta de la tesela y cotas del suelo bajo ella; sin la exageración vertical, que la
  foto está en el suelo), primero donde el tamaño en pantalla por `focus_boost` del pivote es
  mayor, con histéresis del 20 %, sin refinar lo que no se ve ni lo transparente y dentro de las
  ranuras de la GPU. El corte cubre siempre toda la imagen. **F21-03k:** el píxel que cuenta es
  el del dispositivo, no el punto de la maqueta (`PhotoView::new(…, device_px_per_point)`, la
  escala de la ventana: 2 en todo `--snap` y en una pantalla HiDPI; antes la foto se quedaba un
  nivel corta), y las cotas de cada caja son las del suelo bajo la tesela (`TileHeights`: una
  pasada por los triángulos del TIN al abrir la foto o cambiar el terreno; la tesela que el
  terreno no alcanza usa todo su rango). Con todo el rango para cada tesela, un ojo sobre una
  cumbre veía el suelo 500 m más abajo «a la altura del ojo» y gastaba allí las ranuras.
- **GPU** (`ortho_gpu`, texturas virtuales): un `Texture2DArray` `Rgba8UnormSrgb` de ranuras de
  264 × 264 con dos mips (132 y 66) y un índice `R32Uint` con una celda por tesela del nivel 0 que
  dice `ranura | nivel << 16` de quien la dibuja: la elegida si ya está en la GPU, si no su
  antecesora residente más cercana (la raíz queda fija): lo grueso se queda hasta que llega lo fino,
  sin huecos ni saltos. Ranuras: tantos bytes como la caché de teselas del terreno, dentro de las
  capas del dispositivo (`photo_slots`: 256 ranuras, 89 MB, con los límites de Rune; **F21-03m**,
  D93: con un cuarto, 91 ranuras, una vista cercana de montaña dejaba las laderas lejanas a 2,4 m/px
  y pedía 235 teselas; más ranuras no cambian el tiempo de cuadro, docs/21 §4.37), LRU por frame en que se dibujaron (las antecesoras que suplen ceden
  la ranura a una elegida que llega). Dos hilos leen y reducen teselas (12 en camino), se suben 6 por
  frame en el orden de carga (niveles gruesos primero, luego pivote); `--snap` las lee todas antes
  del frame. Los *pipelines* de terreno (`fs_terrain`, `_cut`, `_window`) llevan el grupo 1 de la
  foto (atlas, índice, muestreador con mip lineal y anisotropía 4, uniforme con oeste/norte locales
  restados en `f64`, píxeles por metro, tamaño del índice, opacidad y sombreado). El fragmento
  calcula las derivadas al empezar (control uniforme) y muestrea con `textureSampleGrad`; de
  cerca, donde un píxel entregado ocupa varios de pantalla, `crisp_texel` lo pinta con su propio
  color y lo funde con el vecino solo en el último píxel de pantalla (el bilineal lo emborronaba
  entero), sin inventar detalle: de lejos es el bilineal de siempre (F21-03k). Hay dos
  juegos de esos *pipelines*: con la foto en la GPU, los que la llevan (`override PHOTO = true`); sin
  foto (no hay, está apagada o no se pudo abrir), los compilados con `PHOTO = false`, en los que el
  muestreo y sus derivadas desaparecen, con un grupo vacío. Así un proyecto sin ortofoto dibuja como
  antes de F21-03 también en WARP (docs/21 §4.23). La capa Densidad, las curvas y la ventana de obras
  siguen igual encima.
- **Mezcla** (`colour_with_photo`, igual en GPU y pintor): `a = cobertura × opacidad`; «Sola»
  (por omisión: una foto ya trae sus sombras) `base·luz·(1−a) + foto·a`; «Con sombreado»
  `mezcla(base, foto, a)·luz`.
- **Pintor.** Un color por triángulo: media (ponderada por cobertura) de la foto gruesa en el
  centroide y los tres puntos medios. Textura por píxel en el pintor: F21-03c.
- **App.** Panel Terreno → «Ortofoto» (no/sí, opacidad, «Sola» / «Con sombreado»), guardado en
  `vista_terreno.ortofoto` (`mostrar`, `opacidad`, `sombreado`; omitido si es el de omisión).
  Leyenda: fuente · m/px · CRS y «Sintética: no es una fotografía» cuando lo es. Capturas:
  `--ortofoto si|no`, `--ortofoto-opacidad 0..1`, `--ortofoto-sombreado si|no`.
- **Demo.** `redes proyecto cadena --ortofoto-sintetica <m/px>` pinta con
  `demo_orthophoto` una imagen **sintética** (cobertura por cota y pendiente, parcelas, sol de media
  mañana, caminos sobre los tramos y explanadas bajo las obras), la escribe con su `.pgw` junto al
  proyecto y la importa como cualquier entrega; el proyecto lo dice en `ortofoto.nota`. **No sirve
  para juzgar la alineación foto–red** (F21-03j): sus caminos y explanadas salen de la propia red,
  así que siempre «casan» con ella. La alineación se juzga con una ortofoto real (docs/21 §4.28).
- **Pruebas.** `ortho_file::tests` (pirámide, bordes exactos, JPEG/PNG/vacía, mitades por alfa,
  hash dañado o ajeno, copia y limpieza), `ortho_lod::tests` (raíz de lejos y nivel 0 bajo el ojo,
  ranuras, pivote, histéresis, suplente, transparentes, ranuras por presupuesto, orden de carga,
  píxeles del dispositivo, cotas bajo cada tesela y suelo muy por debajo del ojo),
  `orthophoto::tests` (world file, GeoTIFF y su CRS, colocación directa píxel a píxel, reproyección
  entre husos, CRS y georreferencia exigidos, cobertura y red fuera, `--dry-run`, mezcla, pintor,
  guardar/abrir/copiar/archivo perdido), `redes-cli/tests/ortofoto.rs` (binario real) y en la app
  `the_gpu_pass_drapes_the_photo_where_it_lies` y `a_delivered_pixel_seen_close_keeps_its_colour`
  (WARP).

### F21-07: varias superficies

Solo se dibuja (D4, D21): ninguna superficie se compara con otra; no hay superficie de diferencias,
volúmenes, corte ni relleno. Lo que cambia es **qué superficie lee las cotas**.

- **Modelo.** `Project.terrain` es la **superficie de referencia** (la que leen `z_at`, `validar`,
  recubrimiento y profundidad, la rasante del perfil, el sombreado, las curvas, la densidad y la
  ortofoto). Las demás van en `Project.other_surfaces` (`superficies` en el `.redes`, solo si hay),
  cada una con su nombre (`Terrain.name`, único, ≤ 64 caracteres), su archivo `redes.terreno/1` y su
  pirámide `.redes-teselas` propios. El `.redes` cita los archivos en el orden de `surfaces()`
  (referencia primero) y al guardar se borran los de una superficie quitada. Cada `Fuente` del
  levantamiento lleva `superficie`. Esquema `redes.project/7` (sin migración: nada en producción).
- **Referencia.** Con una sola superficie, esa es la referencia. Si se quita la referencia y quedan
  varias, **ninguna** lo es: nada lee cotas del terreno, `validar` y `perfil` avisan
  `W_SUPERFICIE_SIN_REFERENCIA` y `importar topografia` sin `--superficie` es
  `E_SUPERFICIE_AMBIGUA`; si queda una, pasa a ser la referencia. `superficie referencia <nombre>`
  intercambia la elegida con la anterior.
- **CLI.** `redes importar topografia <archivo> --superficie <nombre> [--agregar]` crea o reemplaza
  esa superficie (la primera de un proyecto es la referencia); sin `--superficie` reemplaza la
  referencia y conserva su nombre. `--agregar` une los puntos, quiebres y huecos nuevos a los de la
  superficie y retriangula: necesita su levantamiento guardado, no vale con rejillas ni con dos
  contornos (`E_SUPERFICIE_AGREGAR`), el datum debe coincidir (`E_DATUM`) y un número de punto
  repetido es `E_TOPO_PUNTO`. `redes superficie listar|referencia <nombre>|quitar <nombre>`. El plan
  (`importar plan`) y `reimportar` reemplazan solo la referencia. Códigos en `redes esquema`.
- **Perfil.** `Perfil.superficies` trae una línea por superficie no de referencia, muestreada en los
  mismos puntos que la rasante, con `—` donde la superficie no llega. El SVG de `redes perfil` y el
  panel de la app las dibujan en su color con leyenda («Rasante (referencia)» y los nombres).
- **App.** El panel Terreno lista las superficies (con dos o más): la referencia dice «referencia ·
  sombreada» (es la que lleva sombreado, ortofoto, curvas y densidad); cada otra tiene su color,
  «Visible/Oculta» y «Referencia». Elegir la referencia cambia el proyecto (se guarda); ocultar o
  mostrar es de la vista (no se guarda; `--superficies-ocultas a,b` para capturas). Las otras se
  dibujan **translúcidas** (opacidad 0,55) en su color (`surfaces::SURFACE_COLOURS`), iluminadas
  como el suelo: en la GPU con sus propias teselas (`surface_gpu`, *pipeline* `fs_surface` sin
  escribir profundidad, después de la escena) y en el pintor con un corte aligerado propio.
- **Presupuesto.** Solo las superficies visibles van a la GPU. Todas las visibles se reparten **el
  presupuesto de una**: triángulos del escalón de F21-11 y caché de teselas
  (`terrain_tiles::split_budget`, a partes iguales), con la misma regla de nivel de F21-12; al
  ocultar una, lo que ya no cabe sale de la GPU (`TileResidency::set_budget`). Banco en docs/21
  §4.24.
- **Salidas.** DXF, GeoJSON y `cantidades` no cambian (prueba con el binario).
- **Demo.** `redes proyecto cadena --superficie-proyectada-sintetica` renombra el terreno a
  «existente» y añade «proyectada» (`demo_surface`): **sintética**, la existente con una plataforma
  bajo la planta y el corte de un camino con taludes 1,5:1. Su `Fuente` lo dice.
- **Pruebas.** `surfaces::tests` (nombres, referencia, quitar, ambigüedad, guardar/abrir con dos
  archivos), `redes-core/tests/superficies.rs`, `perfil` (línea con huecos), `view` (translúcida en su
  color), `terrain_tiles` (reparto y desalojo), `redes-cli/tests/superficies.rs` (binario real) y en
  la app `another_surface_tints_the_ground_in_its_colour` (WARP) y
  `visible_surfaces_share_one_surface_budget`.

### F21-05: vista suavizada (solo presentación)

Un levantamiento escaso (estación total cada 30–50 m, un MDT de 30 m) se ve facetado de cerca: cada
triángulo es un plano. La **vista suavizada** dibuja, solo en la vista GPU y solo cerca, una malla
más fina que pasa por los puntos levantados. Es una ayuda de lectura, no un dato (D4): **nada la
lee**. `z_at`, el perfil, `validar`, las cantidades, las exportaciones, las curvas de nivel y la capa
Densidad siguen sobre el TIN levantado (prueba `redes-core/tests/vista_suavizada.rs`, byte a byte con
la vista encendida, guardada y reabierta). Apagada por omisión; encendida, la vista lo dice.

- **Esquema** (`redes_core::terrain_smoothing`, decisión del orquestador, ratificada por el usuario el 03/12 con D21).
  Triángulos curvos punto-normal (PN triangles, Vlachos et al. 2001) **solo en altura**: el plano de
  cada punto nuevo es la interpolación lineal del triángulo levantado y solo su cota sale de un
  parche cúbico de Bézier cuyos puntos de control se mueven en vertical sobre el plano tangente de
  cada vértice (la normal de sombreado de F21-01, partida en los quiebres). Se eligió frente a Loop
  o Catmull–Clark porque **interpola**: cada vértice levantado queda en su sitio con su normal (los
  esquemas de aproximación los mueven), es local (un triángulo y sus tres normales; no hace falta la
  vecindad ni otra pasada) y determinista; y frente a la teselación en la GPU porque wgpu no la tiene
  y una malla por tesela en la CPU encaja con la caché de F21-06. Las normales de los puntos nuevos
  son las cuadráticas de PN (la del medio de una arista curva se refleja en el plano normal a ella).
- **Qué se parte.** Una arista de más de **10 m** en planta (`MIN_SPLIT_EDGE_M`) se parte en tramos
  de unos **5 m** (`SEGMENT_M`), como mucho 8 (`MAX_SEGMENTS`: ≤ 64 triángulos por triángulo
  levantado); las más cortas no, así que un levantamiento denso queda igual y en uno mixto solo
  cambian las zonas escasas. Un triángulo con aristas de cuentas distintas se arma con una rejilla
  interior y una franja por arista que cose sus puntos con los de dentro.
- **Sin grietas.** Los puntos de una arista dependen solo de la arista (se calculan desde su vértice
  de menor número): los dos triángulos que la comparten dan los mismos. Las aristas del **borde de la
  tesela** (contorno, huecos y las que comparte con la tesela vecina) **no se parten**: una tesela
  suavizada encaja con su vecina sin suavizar, o con el contorno, exactamente como antes (prueba
  `the_smoothed_tile_has_no_cracks_and_keeps_its_border`: aristas con un solo triángulo solo en el
  borde levantado, área en planta igual, ningún triángulo volteado).
- **Quiebres.** Una arista de quiebre (toda restricción del TIN) se parte pero **recta en 3D**: no se
  suaviza a través de ella, y cada lado conserva su normal (arista viva). Prueba
  `breaklines_stay_straight_and_sharp`.
- **Tope.** La cota mostrada nunca se aparta del plano del triángulo levantado más de
  **mín(5 % de su lado mayor; 2 m)** (`offset_bound`; en una arista, el 5 % de su largo): un
  triángulo de 40 m puede curvarse 2 m como mucho y uno de 15 m, 0,75 m. Pruebas
  `the_smoothed_surface_stays_within_its_bound` y `a_folded_survey_is_held_at_the_bound` contra `z_at`.
- **Con el detalle por distancia.** Solo se suavizan las **hojas** de la pirámide que la cámara
  elige (las de cerca; un padre nunca), cada una una vez en el hilo de las teselas
  (`smoothed_tile_chunks`) y guardada en la misma caché LRU con su propia clave (el número de la
  tesela con el bit alto: la versión levantada y la suavizada no se pisan). Dentro del presupuesto de
  triángulos del escalón de F21-11: en el orden de la selección (primero el pivote, F21-12) una hoja
  pasa a suavizada solo si el total sigue dentro (`choose_smoothed`); la que no cabe se dibuja
  levantada. Una hoja que aún no llega se dibuja levantada mientras tanto, y una sin nada que partir
  no se vuelve a pedir. `--snap` las arma todas antes del frame (determinista).
- **Encima del suelo.** Las curvas de nivel siguen sobre el TIN levantado (son casi un dato); con la
  vista suavizada, las de una hoja suben además el tope de suavizado de esa hoja
  (`smoothing_lift`) para que el suelo curvado no las tape: pueden quedar un poco por encima del
  suelo dibujado, nunca dentro. La capa Densidad, la ventana de obras y la ortofoto van en planta y
  se dibujan igual sobre la malla suavizada; la Densidad sigue marcando los triángulos largos del
  TIN levantado (prueba de la app `the_gpu_pass_smooths_the_sparse_zone_and_nothing_else`, WARP: el
  suelo denso sale idéntico, el hueco cambia y el rayado sigue en el hueco). Las otras superficies
  (F21-07) no se suavizan.
- **Pintor.** No suaviza: es para capturas y equipos sin GPU y su presupuesto es de 30 000
  triángulos. Con la vista encendida, la leyenda y el panel dicen «solo en la vista GPU; aquí, el TIN
  levantado».
- **Rótulo.** Panel **Terreno → Vista suavizada: No / Sí** con la nota de qué hace; leyenda de la
  vista «Vista suavizada · solo presentación: no es terreno levantado» mientras está encendida
  (también en las capturas); línea en **Rendimiento**. Se guarda en `vista_terreno.suavizado`
  (opcional, sin subir el esquema); para capturas, `--suavizado`.
- **Pruebas.** `terrain_smoothing::tests` (partición y tope, bytes de los vértices levantados,
  tope contra `z_at` y en un terreno plegado que el parche cúbico pasaría, quiebres rectos y vivos, sin grietas y con el borde, levantamiento denso
  intacto, determinismo y búferes pequeños, presupuesto por pivote), `redes-core/tests/vista_suavizada.rs`,
  `project_io` (se guarda y se lee) y en la app `the_terrain_panel_labels_the_smoothed_view` y
  `the_gpu_pass_smooths_the_sparse_zone_and_nothing_else`. Cifras en docs/21 §4.25.

### F21-08: curvas de nivel como entrada

Cuando el único terreno son **curvas de nivel** (un DXF de Civil 3D con maestras e intermedias),
las traduce el **agente** con la skill (`skills/redes-ingesta/references/curvas.md`; D5, D18): cada
vértice un punto `quiebre` a la cota de su curva, los tramos densificados a ≤ 5 m a esa misma cota
(la curva está a esa cota en toda su longitud: no se inventa nada), cada polilínea una línea de
quiebre, los rótulos comprobados contra la cota y lo dudoso preguntado (intervalo, curvas sin cota,
maestras e intermedias, curvas que se cruzan, cotas puntuales). En la app y en la CLI **no hay
lector de curvas**: entran por `importar topografia` como cualquier `redes.topografia/1`.

- **Terrazas falsas.** En el codo de una curva (fondo de quebrada, cresta de loma) Delaunay une a
  menudo tres puntos de la misma curva: un triángulo plano donde el terreno no es llano. Las líneas
  de quiebre no lo evitan (la cuerda del codo no cruza ninguna curva). El informe de calidad
  (`terrain_quality`, F21-04) los cuenta en `calidad.terrazas` con las 10 de más área (centroide,
  cota y área en `valor`) y avisa con **`W_TOPO_TERRAZAS`**. Umbral: los tres vértices a la misma
  cota a 1 mm (`tolerancia_cota_m`, la misma regla que los puntos repetidos). Solo informa (D4): el
  TIN queda tal cual.
- **`--sin-terrazas` (opcional).** `importar topografia --sin-terrazas` voltea, en el TIN recién
  triangulado y antes del informe y de la pirámide (`redes_core::terrain_terraces`), la arista de
  cada triángulo plano hacia el vecino cuando: no es una restricción (curva, quiebre, contorno), el
  vértice opuesto del vecino tiene **otra cota** y el cuadrilátero es convexo; entre varias, la más
  larga (la cuerda del codo). Cada volteo deja dos triángulos que tienen ese vértice, así que el
  número de planos baja uno y nunca sube; se repiten pasadas hasta que una no voltea nada (un
  abanico de planos en un codo se abre desde fuera). No añade ni mueve puntos ni toca ninguna
  restricción: la cota de cada punto levantado sigue igual en `z_at`; cambia la interpolación entre
  curvas. Por eso es opción del usuario (D21, del orquestador, ratificada por el usuario el 03/12): el sobre lo
  dice en `topografia.sin_terrazas` (`triangulos_planos_antes`, `triangulos_planos_despues`,
  `aristas_volteadas`) y en `avisos`, y `fuentes[].triangulacion` lo guarda en el `.redes`. El TIN
  volteado es el que se guarda en el archivo de terreno; con `--agregar` la unión se triangula de
  nuevo y vale la opción de ese comando.
- **Lo que queda plano** no tiene otra cota en la que apoyarse: dentro de la curva más alta (una
  cima cerrada) o de la más baja, y en el borde del casco convexo. Solo lo resuelve una cota puntual
  **del origen** (la skill la añade como `terreno` si el DXF la trae; nunca la inventa).
- **Fixture.** `crates/redes-cli/tests/fixtures/curvas_civil3d/`: `curvas_civil3d.dxf` (un sitio
  inventado de 400 × 300 m en EPSG:32717 con una quebrada y una loma afiladas; 13 maestras
  LWPOLYLINE con 38 y su rótulo, 49 intermedias POLYLINE 3D, una curva 2511 con cota 0),
  `curvas_civil3d.topografia.json` (lo que escribe la skill: 3217 puntos, 60 quiebres, sin la 2511)
  y `generar_curvas.py`, el generador determinista de los dos (solo de la prueba, como la pieza de
  F20-15). Con el TIN tal cual, **246** triángulos planos; con `--sin-terrazas`, 237 aristas
  volteadas y quedan **9** (las curvas 2485 y 2522, sin nada debajo ni encima, y astillas de
  puntos alineados en el borde del casco); el error máximo contra el terreno del que salieron las
  curvas baja.
- **Pruebas.** `terrain_terraces::tests` (el codo plano y su volteo, cotas, restricciones, sentido
  y área intactos, cima plana que se queda, una restricción no se voltea, un cuadrilátero no convexo
  no se voltea, aviso con ubicación, la tolerancia de 1 mm), `redes-core/tests/curvas_entrada.rs`
  (la fixture: terrazas avisadas, con la opción ≤ 10, `z_at` igual en los 3217 puntos y con el
  índice rehecho, ningún triángulo doblado, más cerca del terreno de origen, `fuentes`) y con el binario `redes-cli/tests/curvas_entrada.rs` (aviso y `details`,
  `sin_terrazas` en el sobre y `triangulacion` en el `.redes` guardado, la traducción conserva cada
  vértice con su cota, deja fuera la curva sin cota y no inventa cotas) y `calidad_topografia.rs`
  (`esquema` lista `W_TOPO_TERRAZAS` y `--sin-terrazas`). Capturas en `out/f21-08`.

### F21-08c: `--sin-terrazas` en `importar plan` y `reimportar`

Un `redes.plan/1` con `terreno` de curvas daba `W_TOPO_TERRAZAS` al reimportarlo y no había cómo
voltearlas. Ahora `importar plan` e `importar reimportar` aceptan `--sin-terrazas`, con el mismo
volteo que la topografía (`terrain_terraces::flip_flat_triangles`).

- **Contrato.** `importar_plan` y `reimportar` ganan el campo opcional `sin_terrazas` (booleano,
  fuera del JSON si es falso), como ya lo tenía `importar_topografia`: la lista de `op` no cambia y
  cada comando de importación lleva lo que pide su orden (D55 b; D89, ratificada por el usuario el
  09/12). `base::COMMAND_SPECS` lo publica
  en `redes esquema` y un lote `redes aplicar --comandos` lo acepta.
- **Orden.** El terreno del plan se triangula y se voltea **antes** de leer los nodos
  (`ingest::import_plan_flipping`), así que un nodo sin `cota_terreno` la toma del TIN volteado; en
  `reimportar`, la entrega se lee igual en su proyecto aparte (`reimportar::preparar`) y la
  `calidad` del sobre cuenta lo que queda plano.
- **Constancia.** El sobre dice lo hecho en `sin_terrazas` (`importar plan`) o en
  `importacion.sin_terrazas` (`reimportar`), con planos antes y después y aristas volteadas; la
  fuente del plan guarda `triangulacion` como la de la topografía, y el journal guarda
  `sin_terrazas: true`.
- **Pruebas.** `ingest::tests::a_plan_without_terraces_gives_its_nodes_the_flipped_ground` (el
  nodo toma la cota del TIN volteado, la fuente lo dice) y con el binario
  `redes-cli/tests/curvas_entrada.rs::a_reimported_plan_flips_its_terraces_when_asked` (las curvas
  de la fixture como `terreno` de un plan: `importar plan --sin-terrazas`, `reimportar` sin y con la
  opción, `calidad`, `fuentes` y journal).

### F21-06e: `--sin-terrazas` sin el mapa de todas las aristas

El volteo armaba un `HashMap` con cada arista del TIN y un `Vec` de triángulos por arista: a 20 M
puntos (~60 M aristas) son unos 4 GB, más que el resto de la importación. Ahora solo guarda las
aristas de los **triángulos planos** (`FlatEdges`): una lista ordenada de `[u32; 2]` con, por
arista, sus dos triángulos en `u32` y si es restricción, que se busca por bisección. Basta con eso
porque un volteo deja dos triángulos con otra cota, que nunca vuelven a ser planos ni se preguntan,
y toda arista que tiene un triángulo que sigue plano ya era suya al empezar. Las restricciones
también se miran solo en esas aristas (antes, un `HashSet` con todas).

- **Memoria.** 17 bytes por arista de triángulo plano (clave, dos dueños y la marca) en vez de
  unos 70 por arista del TIN (entrada del mapa más el `Vec` de cada una): a 20 M puntos (~40 M
  triángulos) con un 10 % de planos, como mucho 12 M aristas, unos 200 MB en vez de ~4 GB. Es una
  cifra por tamaño de las estructuras, no medida: el banco de 20 M no tiene la opción y su
  levantamiento sintético no es de curvas de nivel (queda pendiente medirlo con un levantamiento de
  curvas grande).
- **Mismo TIN.** `the_compact_neighbourhood_flips_the_same_tin_as_the_map_of_every_edge` compara,
  triángulo a triángulo, con el algoritmo de antes (copiado en la prueba) en las curvas de la fixture de F21-08 (246 planos,
  237 volteos); `the_neighbourhood_holds_only_the_edges_of_the_flat_triangles` mira que
  la vecindad guarde solo esas aristas, con sus dueños y sus restricciones.

### F21-06c: importar 20 M puntos en 6 GB

`importar topografia` de un levantamiento de 20 M puntos pasaba de 9 GB (el pico estaba en la
triangulación, con el levantamiento y el plan aún en memoria). Ahora importa, revisa la calidad,
arma la pirámide y guarda en **4,0 GB**, y el proyecto de 20 M se abre y se dibuja en la vista GPU
en **2,9 GB** (cifras en docs/21 §4.26). Los formatos no cambian: `redes.topografia/1` se lee igual
y el archivo `redes.terreno/1` sale igual byte a byte (las pruebas de los demos comparan su hash).

- **Levantamiento por columnas** (`redes_core::survey_points`). `SurveyPoints` guarda E, N y Z en
  tres `Vec<f64>`, la clase en un byte, la descripción como índice en una tabla en orden de
  aparición (`TN`, `borde`… se repiten millones de veces) y los números de punto en un solo texto
  con sus finales. Se lee del JSON en streaming directo a las columnas, con los mismos errores que
  el derivado de serde (campo desconocido, que falta o repetido). Las cadenas (quiebres, contorno,
  huecos) se guardan como índices de punto, no como números. Los índices por número y por planta
  son tablas de direccionamiento abierto de `u32`, no `HashMap` de 20 M cadenas.
- **Triangulación por bloques** (`redes_core::tin_blocks`), solo a partir de **8 M puntos**
  (`BLOCKS_FROM_POINTS`): por debajo, el TIN sale del mismo CDT entero de `spade` de antes, idéntico
  triángulo a triángulo. Por encima, el plano se corta en rectángulos de ~1 M puntos (columnas y
  filas por cuantiles) que se triangulan en paralelo (como mucho 4 a la vez) con las restricciones
  que los alcanzan. Un triángulo cuyo círculo circunscrito queda dentro del bloque, con 1 mm de
  holgura a sus lados, es del CDT entero (todo punto y toda restricción dentro de ese círculo está
  en el bloque) y se guarda. Lo que ningún bloque guardó, una banda a lo largo de los cortes, se
  triangula una vez más con el borde de lo guardado como restricción. **En posición general el TIN
  es el CDT entero triángulo a triángulo** (las pruebas lo comparan en un levantamiento de 6 000
  puntos con quiebres y tres tamaños de bloque, y en el banco de 5 M con `--ignored`); donde cuatro
  o más puntos son concíclicos cualquiera de las diagonales es de Delaunay y los bloques pueden
  elegir otra, pero la cota en cada punto levantado es la suya en ambos casos. Cambia el orden de
  los triángulos (bloque a bloque). Si `spade` rechaza un bloque o la banda, se triangula el
  levantamiento entero como antes. Los cruces de quiebres se informan igual (`E_TOPO_GEOMETRIA`) y
  el tope de 50 M y `E_TOPO_GRANDE` siguen.
- **Abrir.** El archivo de terreno se lee a las columnas sin una `String` por punto, y las cadenas se
  resuelven buscando solo los números que citan.
- **Pruebas.** `tin_blocks::tests` (igual al CDT entero; la mayoría de triángulos se guardan en su
  bloque; una rejilla de puntos concíclicos da una triangulación de Delaunay sin solapes; un cruce
  de quiebres en otro bloque se informa; los duplicados exactos se unen al primero como en `spade`;
  la holgura de 1 mm; la banda conserva el borde donde `spade` tomaría la otra diagonal),
  `survey_points::tests` (columnas, tabla de descripciones, errores del derivado, índice de
  números), `terrain_file::tests::the_survey_chains_come_back_by_point_number` y las de siempre de topografía, calidad, archivo de terreno y demos,
  que pasan sin cambios. Banco: `redes-app --banco-terreno importar|gpu` con `etapas` (pico y RAM
  actual al cerrar leer, plan, triangular, calidad, pirámide y guardar). Captura en `out/f21-06c`.
### F21-06d: nubes LAS y mallas grandes

Una nube LiDAR clasificada y una malla de millones de celdas entran como terreno de
`redes.terreno/1`, con la misma pirámide de teselas, la misma vista y las mismas superficies
(`--superficie`, F21-07). Cifras en docs/21 §4.27.

- **LAS nativo, LAZ por la skill** (decisión del orquestador en D21, ratificada por el usuario el 03/12).
  `importar topografia --archivo nube.las` lee el estándar ASPRS (`redes_core::las`): versiones
  1.2, 1.3 y 1.4, formatos de punto 0 a 10 con sus bytes extra, escala y desplazamiento de la
  cabecera, registros variables normales y extendidos. No es un adaptador por programa (D5, D18):
  la clase ya viene en el archivo y la app no clasifica ni interpreta nada del productor; entran
  los puntos de `--clases` (2 por omisión) que no estén marcados *withheld*, como `terreno`, con su
  número de registro y la descripción `LAS clase N (nombre ASPRS)`. El precedente es la ortofoto,
  que lee GeoTIFF nativo (F21-03). La nube se lee por bloques de 65 536 registros: nunca entera
  en memoria. LAZ (bit de compresión en el formato o el registro `laszip encoded`) da `E_LAS_LAZ`
  con la orden para descomprimirla: no hay un decodificador LAZ en el workspace y no se añade
  ninguna dependencia (la skill descomprime con PDAL, LAStools o `laspy`).
- **CRS y datum vertical** de la nube: el WKT (también el compuesto: `COMPD_CS` de WKT 1, cuyo
  `VERT_CS` da el datum, o `COMPOUNDCRS` de WKT 2, cuyo `VERTCRS` lo da por su `ID["EPSG",…]`,
  RD-T12; EPSG 3855 = egm2008, 5773 = egm96; el CRS horizontal de un WKT 2 se lee por su
  `ID["EPSG",…]`) o las claves GeoTIFF (3072, 2048 con 1024 = 2, y 4096);
  si no, `--crs` y `--datum-vertical`. Nube y orden distintos → `E_CRS` o `E_DATUM`; iguales (el
  mismo sistema aunque uno sea WKT y el otro un código) cuentan como una declaración. Luego la
  reproyección de siempre (D25).
- **Aligerado solo si se pide**: `--paso <m>` conserva el punto más bajo de cada celda (empate: el
  primero del archivo), en el orden del archivo; queda en `topografia.las.aligerado` y en
  `fuentes[].aligerado`. Sin `--paso` entran todos.
- **Sobre**: `topografia.las` con versión, formato, software, puntos del archivo, `por_clase`
  (clase, nombre ASPRS, puntos, conservada), clases pedidas, retenidos, conservados, descartados,
  límites E/N/Z de lo conservado, origen del CRS y del datum. `fuentes[].formato = "las"`.
  Errores: `E_LAS_FORMATO` (otra versión, formato fuera de su versión, registro corto, escala
  nula, archivo cortado), `E_LAS_LAZ`, `E_LAS_SIN_CLASES` (dice qué clases trae) y
  `E_ARG_INVALID` (`--clases`, `--paso` o `--datum-vertical` sobre un `redes.topografia/1`).
- **Malla sola, sin Delaunay** (`redes_core::grid_tin`). Una `malla` sin `puntos` se triangula
  celda a celda: dos triángulos por celda con la diagonal noroeste–sureste, y solo los que tienen
  sus tres nodos con cota. Un nodo `sin_dato` deja sin triángulos las celdas que toca, en vez del
  puente que tendía el Delaunay sobre él (D4); el sobre avisa cuántos son y dice la triangulación
  en `triangulacion_malla` y en `fuentes[].triangulacion`. `z_at` lee ese TIN: dentro de una celda,
  el plano de la mitad en la que cae el punto. Con `puntos` la malla sigue la regla de mezcla y el
  CDT de siempre. El tope de nodos sube de 1,5 M a 16 M (`E_TOPO_MALLA`). El terreno de
  `proyecto cadena` (GLO-30 de Guamote, malla sola) pasa a esta triangulación.
- **Datos sintéticos** (`redes_core::demo_las` y `demo_terrain::write_grid_json`, solo para
  pruebas, banco y capturas; ningún comando escribe LAS): el sitio del banco con suelo (clase 2),
  techos de una urbanización (6), tres estratos de vegetación en dos bosques (3, 4, 5), ruido bajo
  (7, 15 m bajo el suelo) y retornos retenidos 30 m sobre el suelo, en LAS 1.4 formato 6 con WKT
  compuesto o LAS 1.2 formato 3 con claves GeoTIFF; y la malla del mismo sitio con un estanque sin
  dato. Banco: `redes-app --banco-terreno generar|importar|gpu --entrada las|malla --puntos N`.
- **Pruebas.** `las::tests` (los once formatos en las tres versiones con y sin bytes extra,
  versiones y formatos fuera del estándar, archivo cortado, LAZ, clases pedidas y retenidos,
  nube sin suelo, `--paso`, CRS por WKT y por claves con su datum, nube contra `--crs`, datum contra
  `--datum-vertical`, WKT compuesto, el sitio sintético conserva su suelo y nada más),
  `grid_tin::tests` (dos triángulos antihorarios por celda, `z_at` es el plano de la mitad, sin
  dato), `tests/topografia.rs` (malla sola) y `redes-cli/tests/nube_las.rs` con el binario real
  (suelo solo, CRS de la orden, LAZ, sin clases y versión vieja, aligerado en `fuentes`, opciones de
  nube sobre un JSON, malla sola, esquema).

## F21-12 — Detalle por distancia en todo lo que se ve

Una sola regla de nivel de detalle para todo lo que dibuja la vista GPU: piezas paramétricas,
modelos horneados (pozos, válvulas, accesorios, captación, plantas), tubos y teselas del terreno
(`redes_core::scene_lod`). Absorbe F21-11c.

- **Niveles.** Cada objeto tiene tres: caja, simple y completo. Las piezas paramétricas ya los
  tenían (F14-05). Un modelo `.glb` ahora también: la caja es su caja propia girada como el modelo
  (antes, la caja del mundo) y el simple sale de su malla completa por agrupación de vértices en una
  rejilla (`scene_lod::reduced_model`, determinista: la misma malla da siempre el mismo nivel). No
  se hornea un nivel por receta en Blender: el formato `.glb`, la comprobación del despiece y la
  clave de la caché de la biblioteca no cambian, y una pieza propia del usuario también tiene
  niveles. La app reduce cada pieza una vez y la guarda en `modelos::Cache` por id de pieza; la
  clave es la misma que la de la malla (el id), porque la reducción es función pura de la malla.
  Los niveles horneados en Blender quedan para F21-12b.
- **Tubos estáticos.** Las celdas de la rejilla 16×16 llevan dos mallas: la fina (tubos de 6 caras,
  y los de material de 12 de cerca) y una gruesa con los tubos como prismas de 3 caras
  (`parts::FAR_PIPE_SIDES`). Una celda usa la gruesa cuando el tubo más grueso de la escena, puesto
  en su esquina más cercana, mide en pantalla menos que el umbral simple.
- **Regla de selección.** El nivel sale del radio en pantalla contra dos umbrales (14 y 3 px en el
  detalle de referencia), escalados por la tolerancia del escalón de F21-11 que tiene el controlador
  (`tolerancia / 1,5`): con menos detalle, un objeto tiene que verse más grande para ganar
  triángulos. Si la suma pasa el presupuesto de triángulos del escalón, todo empieza en su caja y el
  presupuesto se reparte por prioridad. Ningún objeto baja de su caja: nunca falta nada.
- **Prioridad.** Tamaño en pantalla × `focus_boost`, que vale 4 en el pivote de la órbita (el
  centro de la pantalla, adonde va el zoom) y 1 lejos de él (2,5 a una distancia del ojo). El
  terreno ordena por el mismo peso el refinado de `select_tiles` (la prueba de tolerancia no
  cambia: sin presión de presupuesto el corte es el mismo) y la subida de las teselas que faltan.
- **Sin saltos.** Histéresis del 20 %: un objeto sube de nivel al pasar el umbral siguiente por un
  20 % y baja al quedar un 20 % por debajo del suyo (`LodMemory`, que se olvida al reconstruir la
  escena). Un nivel cuyas mallas recortó el tope de GPU cae al más cercano que sí está.
- **Panel y entorno.** «Rendimiento» añade la línea «Piezas: N completas, N simplificadas, N en
  caja · tubos simplificados en N celdas · N esperan detalle (presupuesto)». `REDES_DETALLE` y el
  control manual fijan el escalón, que ahora manda también sobre la red. El banco
  (`--banco-terreno`) informa `red_triangulos_max` y `red_niveles_ultimo_frame`.
- **Solo presentación.** Cantidades, despiece, DXF, GeoJSON y glTF leen el proyecto y las mallas
  completas. `--snap` sigue siendo determinista: el plan es función pura de la escena, la cámara y
  el escalón (fijado con `REDES_DETALLE` o por la clase del adaptador), con la memoria de niveles
  vacía en el primer y único frame. Prueba: `tests/detalle_presentacion.rs`, que
  dibuja una cadena con una pieza horneada en los siete escalones, de cerca y de lejos, y compara
  byte a byte cantidades, despiece y exportaciones.
- **Fuera.** El pintor (vista CPU) sigue con su regla de F14-05; pasarlo a `scene_lod` es un
  ticket aparte, igual que el fundido entre niveles y el radio del tubo por celda.
- **Pruebas.** `scene_lod::tests` (umbrales, histéresis, foco, presupuesto, reducción
  determinista y caras opuestas), en `scene3d::tests` `a_model_goes_down_in_detail_like_a_piece`,
  `far_pipe_cells_draw_coarse_and_near_ones_fine`, `the_budget_gives_the_detail_to_the_pivot_first`,
  `a_coarser_detail_draws_less_but_everything` y `hysteresis_holds_the_level_across_a_threshold`;
  en `terrain_tiles::tests` `a_tight_budget_refines_the_pivot_first` y
  `missing_tiles_stream_nearest_the_pivot_first`; en la app
  `the_detail_level_drives_the_network_levels`, `the_levels_are_described_in_spanish` y la caché de
  reducciones en `modelos`.

## RD-I2 — El tubo se coloca desde la referencia de su Z (D27)

Las cotas del trazado de un tramo son las que declaró el origen, en su referencia (`eje`, `solera`
o `clave`), y no se tocan. `pipe_layout::drawn_axis` (lo comparten el pintor, la escena de la GPU,
el glTF y los tubos horneados) sube el trazado al eje solo para dibujar: + DI/2 sobre una solera,
nada sobre un eje, − DI/2 bajo una clave, con el DI declarado, el de la fila del catálogo (D22) o el
DN (`pipe_layout::drawing_bore_m`). `Link::drawing` decide qué se dibuja: un tubo si hay cotas,
referencia y diámetro; una línea fina de su color a la cota declarada si falta la referencia o el
diámetro (`LineReason`, que el inspector y la leyenda «Tuberías como línea» muestran); la línea gris
de siempre si no hay cotas. La boca de una estructura horneada y el accesorio en línea se ponen
donde llega ese tubo dibujado (`bake::drawn_invert_at`). Pruebas: `tests/referencia_z.rs`.

## F19-04 — Planta 2D en DXF para planos (D68)

`redes exportar planta` (`export::plan_view`, en `api::exportar` como `PlanExport`,
`export_plan_as`, `plan_text`, `PlanSymbol`, `PlanWritten`) escribe un DXF R12 aparte del de la ida y
vuelta: el modelo 3D sigue saliendo por `exportar dxf`, y la planta es el dibujo sobre el que se
arman las láminas en AutoCAD, sin cajetín.

- **Plano Z = 0.** Inserciones, polilíneas 2D, textos y curvas a Z = 0, con las coordenadas en UTM
  absoluto (`f64`, `{:.4}`) como el otro DXF. Sin `REDES_INFO` ni `OBSERVACIONES`: el estado va en
  el nombre de la capa.
- **Capas** `<AP|SAN|PLU|COMB|COM>_<familia>_<ESTADO>` (nodos) y `…_<familia>_DN<dn>_<ESTADO>`
  (tramos con DN declarado), con el color ACI del sistema; rótulos en `<sistema>_ROTULOS` con su
  tono claro; `CURVAS_MAESTRAS`, `CURVAS_INTERMEDIAS`, `CURVAS_ROTULOS` y `LEVANTAMIENTO_BORDE`.
  Cada nombre pasa por `export::r12::SymbolNames` (F19-06, D94): mayúsculas sin tildes, solo
  `A–Z 0–9 $ - _` y ≤ 31 caracteres, acortado sin palabras de relleno y recortando las palabras
  más largas sin cifras (`AP_TB_TUBE_AGUA_POTA_DN200_PEND`), con 4 cifras de hash si aun así no
  cabe o choca; lo mismo en `exportar dxf` (capa y bloque de nodo) y `exportar perfiles`.
- **Bloques** de geometría unitaria en la capa 0 (toman la capa del `INSERT`): `REDES_POZO`,
  `REDES_VALVULA`, `REDES_HIDRANTE`, `REDES_UNIDAD`, `REDES_NODO`. La familia elige el símbolo por
  `Family` (`PlanSymbol::of`). El pozo se escala a su diámetro interior declarado, la unidad de
  planta a `largo` × `ancho` (o su diámetro) y gira por `giro`; la válvula se alinea con su primer
  tramo. Sin medida declarada, escala 1.
- **Rótulos** con estilo `REDES_PLANTA` (romans.shx, alto 1 m), centrados (72 = 1, 73 = 2). Del
  tramo, código, DN y material encima del eje y longitud y pendiente **declaradas** debajo
  (`Link::declared_length`, atributo `pendiente`); nada medido ni derivado. Colocación: cada rótulo
  prueba sus sitios (nodo: cuatro lados; tramo: 50, 35, 65, 20 y 80 % de su longitud) contra una
  rejilla de 10 m de cajas ya ocupadas (símbolos y rótulos) y toma el primero libre o, si no hay, el
  que menos toca (`crowded_labels`, `data.rotulos_apretados`); la cota de una maestra que no cabe se
  omite.
- **Bordes del levantamiento**: el anillo exterior y los huecos de `Terrain::boundary`/`holes` como
  polilíneas cerradas, solo si el terreno los declara.
- **Pruebas**: `export::plan_view::tests` (Z = 0 en todo, capas por red/familia/DN/estado, bloques
  por familia, huella de una unidad de planta, rótulos solo con lo declarado, colocación libre antes
  que apretada, bordes, alcance) y contrato con el binario en `redes-cli/tests/planta.rs` (capas de
  la tabla, bloques insertados, textos con su estilo, Z = 0 y negativas) y `esquema.rs`. El
  validador R12 de `redes-cli/tests/r12` (F19-06) pasa por la planta, el DXF de ida y vuelta y los
  perfiles de `cadena` y `ciudad` (`dxf_r12.rs`). Abrirlo en AutoCAD/BricsCAD es F18-09.

## F19-05 — Perfiles longitudinales en DXF (D73)

`redes exportar perfiles` (`export::profile_view`, en `api::exportar` como `ProfileExport`,
`ProfileScales`, `ProfilesWritten`, `DrawnProfile`, `collectors`, `collector_of`, `profiles_text`,
`export_profiles_as`) dibuja el perfil que ya arma el núcleo para `redes perfil` y la app
(`perfil::desde_tramos`) sobre el mismo `Sheet` de la planta (capas, `TEXT` centrado, colocación
con la rejilla de cajas ocupadas), con su propio estilo.

- **Qué colectores.** `--colector <tramo>` toma el colector que `redes perfil` sigue desde ese tramo
  (`perfil::colector_de`); `--todos` recorre los tramos en el orden del proyecto y dibuja cada uno una
  vez, sin acometidas: un ramal acaba en el pozo donde llega al colector ya dibujado, y un tramo que
  `--solo-aprobados` o `--red` dejan fuera corta el colector (`collectors`).
- **Geometría.** Todo a Z = 0. X = origen del perfil + abscisa (planta, por los vértices declarados);
  Y = cota × exageración (`escala-h / escala-v`, ×10 por omisión), así que la cota se lee como
  Y / exageración. Los perfiles van uno junto a otro desde X = 0, separados por `--separacion`
  (10 cm de papel por omisión) más la columna de títulos de la guitarra.
- **Capas.** `PERFIL_TERRENO` (la rasante: cota de terreno del pozo o muestreo del TIN cada
  `--paso`, cortada donde no hay ninguna), `PERFIL_RETICULA` (horizontales cada 1 cm de papel a la
  escala vertical, redondeado a 1-2-5, con su cota a la izquierda, y una vertical por pozo),
  `PERFIL_GUITARRA`, `PERFIL_TITULO`, y por sistema `<sigla>_PERFIL_TUBO` (solera y clave, o el eje
  declarado de un tramo a presión, D27), `<sigla>_PERFIL_POZO` (rectángulo de la tapa al fondo con
  el ancho del diámetro interior declarado o 1 m) y `<sigla>_PERFIL_ROTULOS` (código del pozo).
- **Guitarra.** Por pozo, en vertical: abscisa `k+mmm.mm`, cota de terreno, de tapa y de solera,
  profundidad (las de `redes perfil --json`) y la cota del eje si algún tramo la declara; por tramo,
  centrados: código, DN, longitud declarada (`Link::declared_length`) y pendiente declarada (atributo
  `pendiente` o dato). Lo que falta, `—`. Nunca la longitud medida ni la pendiente entre soleras.
- **Texto.** Estilo `REDES_PERFIL` (romans.shx), alto `escala-h` × 0,002 m (2 mm de papel). El título
  dice el colector (pozos y tramos de los extremos) y `ESCALA H 1:1000 V 1:100 (EXAGERACIÓN
  VERTICAL ×10)`.
- **Pruebas**: `export::profile_view::tests` (guitarra igual al perfil, longitud y pendiente solo
  declaradas, cota × exageración y Z = 0, rasante, cada tramo una vez y perfiles uno junto a otro,
  corte por alcance, negativas, paso de la retícula) y contrato con el binario en
  `redes-cli/tests/perfiles.rs` (capas, estilo, la guitarra contra `redes perfil --json`, `--todos
  --red`, negativas y `--dry-run`) y `esquema.rs`. Abrirlo en AutoCAD/BricsCAD es F18-09.

## F19-01 — Escena de Blender del proyecto (D75)

`redes exportar blender --salida x.blend` (`blender_scene`, en `api::escena_blender`) escribe el
texto `redes.escena_blender/1` (junto al `.blend`, `x.escena.json`) y Blender sin ventana lo convierte
con `tools/blender/build_scene.py` (contrato `build_scene.escena.json`, lanzado como `hornear`).

- **Qué lee.** El proyecto y su biblioteca por el puerto `Storage` (la CLI le da `DiskStorage`): el
  núcleo no abre archivos ni lanza Blender. El mismo proyecto da el mismo texto byte a byte
  (`BTreeMap` en todo, números redondeados a 0,1 mm, ángulos a 1e-6°).
- **Coordenadas.** E y N menos el origen en `f64` (docs/15) y, desde F19-01c (D95), la cota menos
  un origen de cota: el metro entero bajo el punto más bajo de la caja de la red (`LocalCoordinates`,
  `blender_scene/local_view.rs`), restado al final a objetos, terreno, ejes, cámaras y vista
  (`SceneDoc::lower_heights`). El texto lo lleva en `coordenadas_locales` (`origen` [E, N, Z],
  `aviso`, `rotulo`); las propiedades `redes_*` de los objetos guardan las cotas reales. El origen,
  el CRS, el datum vertical y la procedencia son propiedades de la escena (`redes_origen` =
  [E, N, Z], `redes_origen_z`, `redes_coordenadas` con el aviso), que además escribe el texto
  `LEEME` (abierto en los editores de texto) y un vacío «Coordenadas locales: …» en «cámaras y luz»;
  el sobre de la CLI trae `origen` y `W_ESCENA_COTA_LOCAL`. La escena del IFC
  (`blender_scene_whole_terrain`) no resta la cota ni lleva `coordenadas_locales` ni `vista`.
- **Vista al abrir (F19-01c).** `vista` en el texto (objetivo en el centro de la caja, posición
  desde la dirección iso a la distancia que la abarca con 50 mm, recorte 0,1 m a distancia + 1,5
  diagonales) y `build_scene.py` la aplica a toda `SpaceView3D` de todas las pantallas
  (`lens`, `clip_start`, `clip_end`, `region_3d` en perspectiva). Sin ella el `.blend` guardaba las
  vistas de fábrica, mirando al origen con 1000 m de recorte, y la red de 3 000 m no se veía.
  `redes-cli/tests/fixtures/blender_vista/comprobar_vista.py` relee el `.blend` con Blender y dice,
  por vista, el recorte y si el centro de la red cae dentro de su cono.
- **Piezas.** Un nodo con su `.glb` va con `model_placement` (giro y cota de su z = 0); un tramo con
  segmento horneado, con un vacío por segmento comercial que estira, inclina y gira como
  `LaidPiece::place` (`escala_x`, `inclinacion_deg` sobre −Y, `giro_deg` sobre Z), y solo el cuerpo
  en el tramo cortado. Las anclas de los nodos horneados recortan el eje de los tramos igual que en
  el visor. Cada `.glb` se importa una vez en `plantillas` (excluida) y se copia con malla compartida.
- **Respaldo.** Sin pieza, con el `.glb` ausente o con un segmento que no se tiende, el objeto lleva la
  malla paramétrica del visor (la de `CachePiezas` a detalle 2, o `tuberia_de_material` por el eje
  dibujado) y `redes_respaldo` dice por qué.
- **Pruebas.** `blender_scene::tests` (determinismo, colecciones, origen y posiciones locales, terreno,
  propiedades con fuente, respaldo y su motivo, pieza horneada colocada como el visor, `.glb` ausente,
  segmento que no se tiende, cámaras, foco inexistente, materiales) y con el binario
  `redes-cli/tests/exportar_blender.rs` (sin Blender, `--dry-run`, foco inexistente y, con Blender 5.1
  instalado, la escena de la demo dos veces con el mismo texto y el `.blend` abierto sin ventana) y
  `esquema.rs`.

### F19-01b — El render se lee como una red (D76)

A ~2 km un tubo DN 200 es menos de un píxel: el render iso de F19-01 mostraba terreno. Ahora:

- **La cámara iso encuadra la red.** `iso_distance` pone la cámara, desde la misma dirección
  suroeste, a la distancia en la que las ocho esquinas de la caja de la red (nodos, ubicaciones y
  ejes dibujados de los tramos) caben en el cuadro con un 15 % de margen (sensor de 36 mm ajustado
  al ancho, que la escena fija en Blender con `sensor_mm`). El tamaño del terreno no cuenta.
- **El terreno se recorta.** Solo quedan los triángulos con algún vértice dentro de la caja de la red
  más un margen del 25 % de su lado mayor (50 m como mínimo); los vértices conservan su orden. El
  terreno dice su recorte en `redes_recorte` y los triángulos del levantamiento en
  `redes_triangulos_superficie`. El IFC (F19-02) lee la misma escena con el terreno entero (`blender_scene_whole_terrain`).
- **Líneas de revisión.** Un objeto `eje · <código>` por tramo en la colección `ejes de revisión`: una
  curva por el eje dibujado (el de `drawn_axis_local`, recortado por las anclas como el tubo), con un
  material emisivo por red (agua azul, saneamiento naranja, común gris) y un grosor de pantalla de
  4 px. El grosor es por cámara: cada cámara lleva `radio_eje_m` (el ancho de un píxel a la distancia
  de su objetivo, o la escala ortográfica entre el ancho del render, por 2) y la curva lo tiene como
  clave en el fotograma de esa cámara; de cerca la línea queda dentro del tubo. Son presentación: la
  geometría verdadera sigue en los tubos, y cada curva lo dice (`redes_presentacion`, `redes_eje_de`).
- **Cámaras por obra.** Además de iso, planta y foco, una cámara `obra · <código>` por cada nodo que la
  planta dibuja como unidad (`PlanSymbol::PlantUnit`: unidades de tratamiento, captación y estructuras
  con huella), desde la dirección iso a 3,5 veces su tamaño (el de su pieza horneada o el de su malla
  de respaldo). Cada cámara tiene su fotograma con un marcador que la activa: `-f 1` renderiza la iso
  y `-a` todas, sin guion.
- **Pruebas.** `the_iso_camera_frames_the_network_not_the_terrain` (sobre la demo con el terreno
  estirado diez veces: cada nodo cae en el cuadro, la red llena más del 60 % y el levantamiento se sale),
  `the_terrain_is_cut_around_the_network`, `every_link_has_a_review_line_a_few_pixels_wide_in_every_camera`,
  `every_works_gets_its_camera_and_every_camera_its_frame` y, con Blender 5.1, el `.blend` de la demo con
  una curva por tramo, un marcador por cámara y el radio de la curva en los fotogramas iso y planta.

## F19-02 — IFC 4.3 para Bonsai (D77 ratificada por el usuario el 08/12)

`redes exportar ifc --salida x.ifc` (`ifc_scene`, en `api::ifc`) escribe el texto
`redes.escena_ifc/1` (junto al `.ifc`, `x.ifc.json`) y `tools/blender/export_ifc.py` (contrato
`export_ifc.escena.json`) lo convierte con IfcOpenShell dentro de Blender sin ventana.

- **Sin duplicar la escena.** El texto lleva dentro la escena de F19-01 tal cual (`escena`:
  objetos, colocación, piezas horneadas y segmentos tendidos, respaldo paramétrico, terreno,
  propiedades con su fuente) y añade `ifc`: la clase de cada objeto en el mismo orden, los sistemas y
  la georreferencia. Nada se coloca dos veces; Blender solo importa los `.glb` (como
  `build_scene.py`) para leer sus mallas.
- **Georreferencia.** `IfcProjectedCRS` con `Name` = `EPSG:<código>` (o el nombre del CRS si se
  declaró por PROJ o WKT, que va completo en `Description`), el datum geodésico de `crs` y el vertical
  del proyecto solo si se declaró; `IfcMapConversion` de la representación `Model` al CRS con
  `Eastings`/`Northings` = el origen local en `f64`, `OrthogonalHeight` 0 (Z es la cota),
  `XAxisAbscissa` 1, `XAxisOrdinate` 0 y `Scale` 1. Un CRS que no se lee es `E_CRS`.
- **Clase por familia** (`ifc_class`, un `match` exhaustivo sobre `Family`, así que una familia
  nueva no compila sin su fila):

  | Familias | Entidad IFC 4.3 | `PredefinedType` |
  |---|---|---|
  | tuberías de agua y alcantarillado, acometidas, canal, sifón | `IfcPipeSegment` | `USERDEFINED` (subtipo en `ObjectType`) |
  | accesorio | `IfcPipeFitting` | codo/curva `BEND`, tee/cruz `JUNCTION`, reducción/ampliación `TRANSITION`, unión/brida `CONNECTOR`, tapón `OBSTRUCTION`; si no, `USERDEFINED` |
  | pozo | `IfcDistributionChamberElement` | `MANHOLE` |
  | caja de revisión | `IfcDistributionChamberElement` | `INSPECTIONCHAMBER` |
  | cámara de alcantarillado, arqueta, cámara de conducción | `IfcDistributionChamberElement` | medidor `METERCHAMBER`, válvula(s) `VALVECHAMBER`, inspección `INSPECTIONCHAMBER`; si no, `USERDEFINED` |
  | válvula, llave | `IfcValve` | compuerta `ISOLATING`, retención `CHECK`, aire `AIRRELEASE`, reducción de presión `PRESSUREREDUCING`, alivio `PRESSURERELIEF`, reguladora de caudal `REGULATING`, corporación/banqueta `STOPCOCK`; si no, `USERDEFINED` |
  | tanque | `IfcTank` | `STORAGE` |
  | medidor / aforador | `IfcFlowMeter` | `WATERMETER` / `USERDEFINED` |
  | hidrante | `IfcFireSuppressionTerminal` | `FIREHYDRANT` |
  | sumidero | `IfcWasteTerminal` | `GULLYSUMP` |
  | trampa de grasa / arenero | `IfcInterceptor` | `GREASE` (separador de aceites `OIL`) / `USERDEFINED` |
  | filtro / reja | `IfcFilter` | `WATERFILTER` / `STRAINER` |
  | cuerpo receptor | `IfcGeographicElement` | `USERDEFINED` |
  | descarga, captación, bocatoma, planta, bombeos, tapa, escalera, dado de anclaje, cruce, hito, mezcla, floculador, sedimentadores, reactor, laguna, filtro percolador, desarenador, desinfección, compuerta, lecho de secado, caseta (23; el filtro percolador desde F20-07b) | `IfcBuildingElementProxy` | `USERDEFINED`, con `Redes_Objeto.clase_ifc_respaldo` que dice por qué |

- **Geometría.** Cada pieza horneada es un `IfcRepresentationMap` (una `IfcTriangulatedFaceSet` por
  parte, con el estilo de su material) y un tipo (`<Entidad>Type`, nombre = id de la pieza) que
  comparten sus ocurrencias por `IfcMappedItem`; un tubo lleva un `IfcMappedItem` por segmento
  comercial con `IfcCartesianTransformationOperator3DnonUniform` (el estirado `escala_x` y el giro e
  inclinación de `LaidPiece`), y solo el cuerpo en el tramo cortado. El respaldo paramétrico es una
  malla indexada; el terreno, un `IfcGeographicElement` `TERRAIN` con su TIN.
- **Propiedades.** `Redes_Proyecto` en el `IfcProject` (CRS, origen en texto, revisión, fuentes),
  y en cada objeto `Redes_Objeto` (código, clase, familia, subtipo, red, estado, material, dibujo,
  respaldo), `Redes_Atributos`, `Redes_Datos`, `Redes_Tramo` y `Redes_Observaciones`, cada valor como
  lo escribe el inspector y con su `_fuente`. No se usa `Pset_`: ese prefijo es de buildingSMART.
- **Identidad.** El `GlobalId` de un objeto es un UUID v5 del id del proyecto y de su clase y código;
  el de las relaciones, del orden en que se crean, que es determinista.
- **Pruebas.** `ifc_scene::tests` (determinismo, la escena embebida igual a la de F19-01, una clase
  por objeto en su orden, tabla y subtipos, proxy que dice por qué, georreferencia con y sin EPSG,
  datum vertical solo si se declaró, CRS ilegible, sistemas), con el binario
  `redes-cli/tests/exportar_ifc.rs` (sin Blender, sin IfcOpenShell con un Blender de mentira,
  `--dry-run` y, si Blender importa IfcOpenShell, la demo exportada dos veces y releída: esquema,
  CRS, origen, entidades, sistemas, cero errores de validación y `GlobalId` estables) y `esquema.rs`.
- **Fuera de F19-02.** Puertos y conexiones (`IfcDistributionPort`, `IfcRelConnectsPorts`), etapas
  4D (F19-03), alineamientos `IfcAlignment` y otras superficies u ortofoto.

## F19-03 — IFC preparado para 4D (D79, ratificada por el usuario el 09/12)

El IFC agrupa los objetos por la **etapa constructiva que declara la entrega**, para que el
cronograma (`IfcWorkSchedule`, `IfcTask`, `IfcRelAssignsToProcess`) se arme en Bonsai. Redes no
planifica: ni tareas, ni fechas, ni duraciones, ni etapas deducidas.

- **De dónde sale.** El atributo común `etapa` (texto, sin unidad, opcional y sin valor por
  omisión, D71 c): el registro lo declara una vez en `atributos_comunes` de `familias.json` y cada
  familia lo tiene al leerse (una familia que lo declare por su cuenta es `E_REGISTRO_FAMILIAS`).
  La ingesta lo escribe en `attrs.etapa` solo si el origen lo da (`skills/redes-ingesta/references/plan.md`
  §5). El inspector lo lista en «Atributos» como cualquier otro (`—` si falta).
- **En el texto.** `redes.escena_ifc/1` lleva `ifc.etapas`: una entrada por etapa, en orden de
  nombre, con `nombre` (el texto declarado, sin los blancos de los extremos), `entidad`
  (`IfcGroup`) y `miembros` (índices de `escena.objetos`). Un texto en blanco, un número con
  decimales o un booleano no son etapa; un entero se toma como su texto. Un objeto sin etapa no
  está en ningún grupo; el resumen da `etapas` (objetos por etapa) y `sin_etapa`.
- **En el `.ifc`.** Un `IfcGroup` por etapa (`Name` = la etapa, `ObjectType` =
  `ETAPA_CONSTRUCTIVA`, `Redes_Etapa` con la etapa y su fuente) con sus objetos por
  `IfcRelAssignsToGroup`, y `GlobalId` estable a partir de su nombre. Por qué `IfcGroup` (D79):
  `IfcZone` en IFC 4.3 agrupa solo espacios y zonas (`IfcSpace`, `IfcSpatialZone`, `IfcZone`), y
  `IfcBuiltSystem` (antes `IfcBuildingSystem`) es un sistema funcional de elementos construidos, no
  una fase de obra; los objetos ya van en su `IfcDistributionSystem` por red. En Bonsai se
  selecciona el grupo y se asignan sus objetos como salidas de la tarea.
- **Pruebas.** `ifc_scene::tests` (grupos por etapa con sus miembros y clase, sin etapas no hay
  grupos, una etapa en blanco, booleana o de un objeto borrado no se inventa),
  `families::registry_file` (cada familia tiene `etapa`; una familia no repite un atributo común) y,
  con IfcOpenShell, `exportar_ifc.rs` relee el `.ifc` de la demo con dos etapas: dos `IfcGroup` con
  2 y 1 objetos y `GlobalId` estables.

## F18-19 y F18-20 — La luz del rediseño sobre el cuadro real (D88 h)

El prototipo aprobado (`out/rediseno/`) se iluminaba con rune-light sobre un dibujo 2D de la vista.
En la app la vista es el pase 3D con profundidad, así que el orden es: **3D primero, interfaz
encima, luz al final**.

- **Cuadro lineal.** Con la luz encendida, `Compositor3d` dibuja el pase 3D en un `Rgba16Float`
  del tamaño de la ventana (`lighting::FrameLight`). Codifica a sRGB igual que la interfaz
  (`scene_encodes` sigue a `Frame::srgb_blend`, no al formato: un `Rgba16Float` no es sRGB, pero
  Rune mezcla en sRGB por omisión y escribe colores codificados). La interfaz se dibuja encima con
  `LoadOp::Load` y los glifos de primer nivel en un segundo objetivo, para que rune-light los
  ilumine sin bajarlos de su color de diseño (`TextPolicy`). Un pase propio (`lighting::Decode`)
  quita el premultiplicado, decodifica a lineal y vuelve a premultiplicar las dos copias, porque
  rune-light espera luz lineal; rune-light escribe el resultado (codificado) en el objetivo de la
  ventana o de `--snap`.
- **Luces.** Una fría y alta sobre la esquina de arriba a la izquierda y una cálida a 90 px
  (de dispositivo, × escala) sobre el centro del halo de la selección (`selection_glow`, clave
  `luz-seleccion`): acento sin hallazgo, ámbar con un aviso, rojo con uno grave de la última
  validación. Ambiente 0,86 (oscuro) o 0,94 (claro), sin iluminación global.
- **Paneles.** La barra de vidrio, la tarjeta del inspector y la leyenda llevan su `mark`; el fondo
  de cada uno (el primer rectángulo de su tramo marcado) es un panel flotante que proyecta sombra
  suave sobre la vista. Lo que contienen hereda la marca y no proyecta.
- **Sin cambiar el modelo.** La luz solo sombrea píxeles que el pase ya escribió; la profundidad,
  las cotas y la geometría de las piezas y del terreno son las de siempre.
- **Intensidad.** La mitad de la del prototipo y escalada con el cuadrado de la escala (la
  intensidad de rune-light es irradiancia 1 a 200 px de dispositivo), para que 1280 × 800 y
  2560 × 1600 se vean igual; los paneles flotan 4–12 px (el prototipo, 10–26) para que la sombra
  de la tarjeta no caiga sobre el perfil.
- **Con el marco de RD-I7f (D91 a).** Conviven: las esquinas verdes dicen qué pieza está
  seleccionada y cuánto ocupa; el halo y la luz cálida dicen dónde mirar y, con su tono, si tiene
  un hallazgo. Ninguno sustituye al otro.
- **Cuándo no.** La luz se enciende con el detalle **Alto** y, con **Automático**, solo en una
  tarjeta dedicada (`lighting::wanted` con la clase del adaptador, leída una vez): en la integrada
  de referencia cuesta 5,2 / 17,3 ms por cuadro a 1280 × 800 / 2560 × 1600, muy por encima de los
  1–3 ms del ticket. Con **Medio**, **Bajo** o Automático en una integrada o en WARP el compositor dibuja como antes y suelta los objetivos de la luz. Con el pintor (`--cpu`, corte,
  rayos X, explosión) la interfaz que pinta la vista recibe la misma luz encima.
- **Coste.** `--banco-terreno gpu` mide, tras la órbita, pares alternos del pase 3D solo y con la
  luz encima a la cámara del último cuadro, a 1280 × 800 y a 2560 × 1600 (`luz` en el informe;
  cifras en docs/21 §4.36).
- **Pruebas.** `lighting::tests` (cuándo se enciende; luz fría siempre y cálida en su tono; un
  panel proyecta desde su fondo y el texto de una capa aislada se queda en ella; en WARP la luz
  calienta y aclara el cuadro bajo la selección y lo tiñe de rojo con un hallazgo grave, y un
  cuadro codificado en sRGB sale igual que uno lineal),
  `selection_glow::tests` (el hallazgo más grave del objeto da el tono; el medio de un tubo; la
  luz cuelga del centro del halo en la ventana a escala 2) y
  `gpu3d::tests::the_3d_pass_writes_the_lit_frame_linear`.

### F24-02: luz por píxel de las piezas y tono (R1, R8)

- **Antes.** El vértice de las piezas y tubos se iluminaba con `0.78 + 0.30·|n·l|`: por vértice,
  de dos caras y con 78 % de ambiente. Arriba y abajo de un tubo, o la brida y el cuerpo de una
  válvula, quedaban a menos de un 28 % uno de otro y el detalle de F17 no se leía.
- **Ahora** (`gpu3d.rs`, `piece_light`). El vértice pasa al fragmento el color, la normal y la
  posición; el fragmento normaliza la normal interpolada y suma un hemisferio (cielo `SKY` arriba,
  rebote del suelo `BOUNCE` abajo, por `n.z`), el sol (`SUN · max(n·l, 0)`) y un brillo
  Blinn-Phong (`SHININESS` 48, `HIGHLIGHT` 0,25). La cara que da la espalda al ojo se voltea (el
  interior de una boca abierta se ve). El sol es el del terreno (`TerrainLook::light`, por omisión
  NO a 45°, y `--luz` lo mueve), así que piezas y suelo se alumbran desde el mismo lado.
- **Ojo.** El uniforme gana `eye` (16 bytes al final): la cámara en los metros del pase, sin la
  exageración vertical (`eye_before_exaggeration`: la matriz estira las cotas alrededor de la del
  objetivo y el ojo vuelve por el estiramiento inverso). `draw_scene` recibe un `SceneView`
  (matriz, ojo y sol) en vez de la matriz sola.
- **Tono.** `tone`: identidad hasta la rodilla 0,6 y por encima un hombro de Reinhard sobre el
  canal más alto, conservando el matiz. Lo usan las piezas, el terreno y las otras superficies en
  vez del `min(c, 1)`: un color como se diseñó (bajo la rodilla) sigue siendo el del pintor y la
  leyenda (`the_gpu_pass_shows_the_colours_of_the_painter`), y un brillo se va hacia el blanco sin
  que un canal se corte primero. Después, la salida sRGB de siempre (`to_target`) y medio nivel de
  gris de *dither*.
- **Luz del rediseño.** No cambia: el pase sigue escribiendo valores lineales hasta 1 en el
  `Rgba16Float` de rune-light (D88 h, D121 b) y sus pruebas siguen igual.
- **Lo que no cambia.** El pintor de CPU (Rayos X, Corte, Explosión, `--cpu`) conserva su
  sombreado hasta F24-07 y F24-16.
- **Prueba.** `gpu3d::tests::the_pieces_are_lit_per_pixel_on_the_interpolated_normal` (WARP): una
  tira gris cuyos bordes tienen la normal inclinada a uno y otro lado del sol; por vértice su medio
  era la media de los bordes, por píxel es lo más claro. Cifras en docs/21 §4.38; capturas en
  `out\f24-02\`.

## Estado final de las cinco fases

| Fase | Estado |
|---|---|
| 1 — catálogo 29 familias / 216 subtipos con dibujo | cerrada |
| 2 — foco, corte, explosión | cerrada |
| 3 — etiquetas, leyenda, ficha paramétrica, deshacer | cerrada |
| 4 — glTF verificado | cerrada |
| 5 — pase 3D con profundidad (opt‑in) | cerrada |
| 6 — acabado visual (tapa legible, poché, carriles) | pendiente |
| — — DXF ida y vuelta, contrato del CLI | pendiente |
