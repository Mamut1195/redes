# Ticket 06 en la tanda: marca ámbar del tubo de costado, inspector y PARIDAD

Primera tanda de «Compilación en tandas» (decisión de Jonnathan del 18/12): escrito **sin compilar
ni correr nada**. Solo se pasó `rustfmt --check`/`rustfmt` sobre los archivos tocados. Ninguna
prueba se vio en rojo ni en verde, ninguna mutación se corrió y no hay capturas: las hace el
integrador.

## Qué se escribió
- `routing` (núcleo): `SIDE_PIPE_AMBER` = `[0.867, 0.496, 0.084]`, el `pending` del tema oscuro de
  la app (oklch 0.82 0.135 82) pasado a luz lineal a mano, porque el pase 3D y Rune leen los
  colores en lineal. También:
  - `SidePipeEnd {link, at_its_end}` y `MarkedStretches {first, last}` con `marks(run, runs)`;
  - `SidePipeMarks::of(p, shown)`, que sale de `straight_piece_kinks` (la misma función del aviso
    del 05) y guarda, por cada tubo de costado que `shown` deja pasar, en qué extremo está su
    válvula;
  - `stretches_of(link)`, `ends()` e `is_empty()`.
- `view::side_pipe_marks(p, layers, pipes)`: las marcas de los tubos cuya capa está encendida,
  que el filtro de revisión deja y que no van horneados. La usan la escena GPU, el pintor y la
  ventana. No hay arista `view → validar`: `view → routing` es nueva y no cierra ningún ciclo.
- GPU (`gltf`):
  - `StaticPipes` lleva `marks`;
  - `runs_of` da el material ámbar al tramo recto marcado, así que los tres niveles salen de la
    misma marca: las celdas gruesas, las de seis caras y los tramos cercanos;
  - `static_triangles_around`, `coarse_static_pipes` y `near_pipe_runs` ganan el parámetro `marks`;
  - la exportación (`static_triangles`, `triangulos_con_cache`) pasa marcas vacías, así que el
    `.glb` no cambia.
- `scene3d::Scene::build_with_pipes` calcula las marcas una vez al armar la escena y las guarda
  en `Scene::side_pipe_marks`, que es un campo nuevo.
- Pintor (`view::dibujar_tramo`):
  - el tramo marcado lleva el ámbar en la línea y en el tubo;
  - el color de selección se aplica después y gana: `selected_line_colour` en la línea y `sel`
    en `push_pipe_pieces` en el tubo;
  - la capa apagada sale antes, por el `return` de siempre;
  - las marcas se calculan una vez por dibujo en `construir` y van en `Contexto`.

  El bucle de triángulos del tubo pasó tal cual a `push_pipe_mesh`, para que `dibujar_tramo` siga
  por debajo de las 150 líneas que exige `function_length.rs`.
- Fachada: `api::escena::SidePipeMarks` y `api::escena::side_pipe_marks`, que la app usa.
- App:
  - un módulo nuevo, `side_pipe_mark.rs`. Guarda en `State` un memo de las marcas que se rehace
    solo cuando cambia `ClaveMalla`, es decir, el proyecto, su revisión o las capas;
  - `rebuild` llama a `refresh_side_pipe_marks`;
  - sobre el lienzo, junto al halo, va un elemento sin dibujo por marca, con la clave
    `marca-quiebre-<tramo>`, donde el tubo toca su válvula;
  - `PARIDAD` gana la fila `prefix("marca-quiebre-", shown("marca del aviso `cambio_direccion` de
    `validar`: el tubo que entra de costado en una válvula, en ámbar (D154)"))`.
- La nota del inspector no cambió de camino: sale de `drawing_notes`, que el 05 ya amplió, con
  las mismas claves `dibujo-nota-{i}` que `objeto ver`.

## Pruebas nuevas
- `crates/redes-core/tests/respaldo_visual.rs`:
  - `ca12_the_gpu_scene_tints_the_side_pipe_amber_and_only_it`: las marcas de la escena son
    exactamente las de los avisos, y el tubo de costado de VL-108 y VL-109 está marcado y el otro
    no. Un tramo cercano ámbar por tramo marcado, sobre ese tramo. En los niveles de seis caras y
    grueso, los triángulos son los mismos que sin marcas y solo cambian de color los del tramo
    marcado, que salen ámbar y no azules.
  - `ca12_the_painter_tints_the_side_pipe_the_selection_wins_and_a_layer_off_has_no_mark`: desde
    lejos, con toda la cadena en líneas, sale una línea ámbar por tramo marcado. Si se selecciona
    el tubo de costado de VL-108, sus líneas dejan de ser ámbar y hay verde de selección. Con la
    capa de agua apagada no hay marcas, ni líneas ámbar, ni marcas en la escena GPU.
- `crates/redes-app/src/paridad/tests.rs`:
  `ca14_the_side_pipe_mark_has_its_row_and_the_note_is_objeto_ver`. Sobre la cadena sin hornear,
  con VL-108 seleccionada, todas las pestañas:
  - las claves `marca-quiebre-*` están en el árbol y su fila es «presentación» con el motivo;
  - ninguna clave queda sin fila;
  - la nota de dibujo nombra un tubo marcado y dice «la válvula es recta y el diseño no trae
    codo»;
  - todos los textos con dato son, carácter a carácter, los de `redes objeto ver --codigo VL-108`
    (con `text_differences` de la guardia).

## Mutaciones nuevas (`scripts/mutar.ps1`, BOM conservado)

| Nombre | Prueba que debe detectarla |
|---|---|
| `marca-en-el-tubo-alineado` | GPU |
| `marca-en-el-otro-extremo` | GPU |
| `marca-fuera-de-la-gpu` | GPU |
| `marca-gana-a-la-seleccion` | pintor |
| `marca-con-la-capa-apagada` | pintor |
| `marca-sin-clave-en-el-arbol` | app, `Paquete = "redes-app"` |

Cada patrón nuevo aparece exactamente una vez (expresión regular sobre el archivo, no con
`mutar.ps1`). Los que ya apuntaban a `view.rs`, `scene3d.rs`, `routing.rs`, `gltf.rs`, `api.rs`,
`main.rs` y `paridad.rs` dan el mismo número de coincidencias que en `HEAD`. Algunas de esas
mutaciones ya coincidían más de una vez antes de este ticket: `corte-tubos`, `tubo-sin-inclinar`,
`filtro-lineas-lejanas`, `rescate-abrir` y `clic-sin-exageracion`; `celda-cercana-armada-al-cargar`
no coincide ninguna. Esto no lo cambió el ticket. El bucle movido a `push_pipe_mesh` conserva el
texto de `corte-tubos`.

## Pruebas existentes que cambian
Ninguna. Las firmas públicas `gltf::static_triangles_around`, `coarse_static_pipes` y
`near_pipe_runs` ganaron un parámetro; solo las llama `scene3d`, no hay pruebas que las llamen.
El `.glb` y la huella CA-19 no deberían moverse por el 06, porque la exportación no lleva marcas.

## Capturas pendientes (para el integrador, con el binario release del commit)
```
redes proyecto cadena --salida <dir>\cadena.redes
$env:REDES_PROJECT = "<dir>\cadena.redes"
redes-app --snap out\respaldo-visual\06-vl108-quiebre.png --scene validar --objeto VL-108 --sin-terreno --distancia 3
redes-app --snap out\respaldo-visual\06-vl108-quiebre-planta.png --scene validar --objeto VL-108 --sin-terreno --distancia 3 --vista planta
redes-app --seleccion VL-108 --tree out\respaldo-visual\06-vl108.tree.json
```
Cada una con su `.commit`. Hay que mirar tres cosas: que el último tramo del tubo de costado sale
ámbar y el otro tubo no; que el ámbar se lee sobre el fondo de `--scene validar`; y que el árbol
trae `marca-quiebre-<tramo>` y la nota `dibujo-nota-*`. `--seleccion` y `--tree` son las de
docs/04, «Capturas».

## Riesgos de compilación y de prueba
- **`runs_of`** devuelve `impl Iterator + 'a`. En la edición 2024 captura además los tiempos de
  vida de `p`, `l` y del nuevo `&StaticPipes`. Los llamadores consumen el iterador en el acto, así
  que no debería chocar.
- **Árbol de accesibilidad.** No verifiqué que Rune ponga en el árbol un elemento con clave que
  no tiene contenido (2×2 puntos, sin relleno). Si no lo pone, la prueba de la app falla. El
  arreglo sería darle un nombre o un borde transparente.
- **Prueba del pintor.** Exige una línea por tramo marcado con toda la cadena en pantalla: una
  cámara a 88° de elevación y a 3 veces el lado más 300 m. Si algún tramo marcado queda fuera de
  pantalla, o mide cero y no se proyecta, el conteo difiere.
- **Color exacto.** `SIDE_PIPE_AMBER` se convirtió a mano desde oklch; puede diferir unas
  milésimas del `pending` que calcula Rune. Ninguna prueba compara las dos cifras, solo el tono.
  Queda para la captura.
- **`Scene { side_pipe_marks: marks, ..b.finish(budget) }`** construye un valor nuevo a partir de
  un temporal: compila, porque los campos se mueven.

## Dudas (con lo que hice)
- **Tubos horneados.** No llevan marca, ni en la GPU (allí son instancias aparte) ni en el
  pintor, y la ventana no los nombra. La spec pide la marca en la cadena sin hornear (CA-12). En
  la cadena versionada el aviso sigue saliendo en `validar` y la nota en el inspector, pero no
  hay ámbar. Recomiendo dejarlo así en este cambio. Teñir el tubo horneado es otra rebanada,
  pariente de VR-16.
- **Tubo sin cotas.** En el pintor el ámbar gana también al gris de «sin cotas», para que coincida
  con la GPU, que no tiene gris.
- **Rendimiento del pintor.** Las marcas se calculan una vez por dibujo, y el pintor ya rehace
  todo el dibujo con cada cámara. Su coste es el de juzgar las válvulas rectas del proyecto. En la
  GPU y en la ventana se calculan una vez por proyecto y capas. No lo medí.
- **Alcance de la marca.** El tramo marcado es el último tramo recto del eje dibujado del tubo
  hasta la válvula. Si la válvula está en los dos extremos de un tubo de costado, se marcan el
  primer tramo y el último.
