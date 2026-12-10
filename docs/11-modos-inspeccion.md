# 11 — Modos de inspección y capa de lectura (fases 2 y 3)

> ⚠️ **Cifras corregidas.** Varios números de este documento se escribieron antes de que el
> código cambiara y ya no son ciertos. Las cifras vigentes, con cómo reproducirlas, están en
> [`21-cifras-medidas.md`](21-cifras-medidas.md). Este documento se conserva como historia.


> Lo que se implementó después del catálogo: ver la pieza por dentro, separarla y leer sus datos.
> Todo dentro del visor, sin otra aplicación. La app **no edita** el diseño (D12).

![Modos](img/modos.gif)

## 1. Foco

`Foco` (botón, o la tecla `F` sin modificadores) lleva la cámara a la **vista de revisión** del
objeto seleccionado (F18-22, D69; `crates/redes-app/src/review_view.rs`):

- **nodo** (pozo, accesorio, unidad de planta): isométrica cercana (acimut −55°, elevación 30°) de
  la caja entera de lo que se dibuja (el modelo horneado tal como se coloca, o la pieza
  paramétrica de la solera a la tapa), con los tramos que llegan y salen hasta 4 m más allá de la
  pieza y el terreno alrededor; una unidad de planta entra con su huella;
- **tramo**: desde detrás de su primer extremo, mirando a lo largo del tubo, que se aleja de la
  cámara hasta el nodo del otro extremo. Se prueban como objetivo el nodo del primer extremo y los
  puntos al 20 % y al 40 % del tramo, fuera del eje de 12° a 48° a uno u otro lado y a 20°, 30° o
  40° de elevación más lo que el tramo baja (entre 10° y 70°), y gana la vista en la que el tubo se
  ve **más grueso**: en la cadena demo el diámetro exterior del extremo cercano ocupa de 8 a 77
  puntos, también en los 110 m de CL-302. De cada nodo extremo entra la parte a 4 m de la junta: un
  pozo entero, de una laguna solo la entrada;
- la distancia es la **menor que deja todos los puntos del encuadre dentro de lo que la barra de
  vidrio y la tarjeta del inspector dejan libre del lienzo** (8 % de margen por lado), con el
  encuadre en el medio de esa parte o en el del lienzo, lo que deje el objeto más legible (un tubo
  largo visto de cerca se sale de la pantalla si se desplaza la cámara) (F18-16b, D88: antes la
  barra tapaba lo de arriba), medida con el mismo proyector que dibuja (`Camera::proyector`), y con el ojo
  al menos 1,5 m sobre la tapa más alta a 15 m del objetivo, para que el terreno de delante no tape
  el objeto: siempre finita, nunca la vista vacía de RD-M5c. Un tramo sin cotas se encuadra a la
  altura media de lo que sí la tiene;
- **lo enterrado se ve**: si «Obras visibles» está en «no», el foco la pasa a «selección», que abre
  el terreno (translúcido por omisión, F21-09) sobre el objeto y sus tramos; si el usuario eligió
  otra cosa, se respeta;
- **lo enterrado no queda tras el borde de la zanja** (F18-22b): la elevación de un nodo sube desde
  30° (hasta 75°) lo justo para que la línea de visión a la pieza y a la clave de sus tramos cercanos
  salga a la superficie dentro de la mitad de la ventana de obras; la caja de un nodo es la de su
  pieza tal como se dibuja, sobre la solera, con su tapa, y sus tramos entran 3 veces el ancho de la
  pieza más allá de ella (entre 1 y 4 m). La etiqueta del objeto seleccionado se acomoda primero y
  siempre se dibuja; un tramo seleccionado lleva la suya sobre su eje;
- **`z_scale = 1`** dentro del foco: se dibuja a escala real, sin la exageración vertical de la
  vista general (allí un pozo de 4 m se ve como uno de 10).

Un **clic** en la vista solo selecciona: la cámara se queda donde el usuario la tenía, para mirar
los datos de otro objeto sin perder la vista (D69). `--seleccion <código>` en una captura sí
encuadra como el foco, porque la captura muestra lo que ve el usuario al revisar ese objeto.

**Buscar** (`Ctrl K` o el campo del panel izquierdo, F18-21) es el otro camino al foco: elegir un
resultado selecciona el objeto y llama a esta misma vista de revisión. El **filtro** por estado de
revisión y por familia (F18-01, D74) oculta lo que deja fuera en la vista, en el pintor y en la GPU,
y la leyenda lo dice; el foco de un objeto oculto quita antes el filtro (`crates/redes-app/src/search.rs`). Activar el
filtro, o **Encuadrar** con él, encuadra lo que deja a la vista y lo nombra aunque esté lejos (F18-21b).
Tras elegir en la búsqueda, el teclado vuelve a la vista: las flechas y `F` siguen funcionando (F18-21c).

`Salir` vuelve al encuadre general y restaura `z_scale` (2,0 o 2,6 con ciudad).

## 2. Corte

`Corte` activa un **plano vertical** según la selección. No es transparencia: se recorta la
geometría contra el semiplano y se dibuja la **arista de corte** en amarillo.

- **Orientación** (F18-04, D66): con un **tramo** seleccionado el plano va **a lo largo** del tramo
  (por los extremos de su eje dibujado), así se ve el colector abierto por la mitad con los pozos
  de sus extremos; con un **nodo**, cruza el eje E local por su centro (traza sur-norte, como en
  F10-02); sin selección, por el objetivo de la cámara. Se quita el lado donde está la cámara, para
  mirar la cara de corte y no la espalda de lo que queda.
- `Girar corte` (cinta → **Vista** → **Inspección**, clave `btn-corte-girar`; sin corte activo solo lo avisa) gira la traza 15°
  en planta alrededor de su punto; `Alt + rueda` la gira 0,05° por punto de rueda. La barra de
  estado dice la traza: `corte 90° ·` (grados desde el E local, antihorario).
- `Shift + rueda` desplaza el plano a lo largo de su normal (2 cm por punto de rueda).
- Sirve para ver el interior real del pozo: espesor de pared, escalera, banqueo, tubos entrando.
- El recorte es por triángulo (Sutherland-Hodgman en el semiplano), así que también corta tubos y
  el terreno, que deja su **línea de terreno** sobre el plano (ocre, bajo la red): un colector se lee
  bajo el suelo en que va enterrado (F18-04).
- La cara de corte lleva **poché**: una trama de rayitas que la hace leer como sección (F10-02).
- El plano es vertical: la exageración vertical no lo mueve (con ×1 y ×5 corta lo mismo en planta).
- Para capturas: `--corte-tramo <código>` corta a lo largo de ese tramo, lo selecciona y encuadra de
  cerca su último extremo cortado con el tubo que llega, desde el lado del corte (de frente o hasta
  40° de lado, a 10°–30° de elevación, donde el tubo se ve más grueso; F18-04b); `--corte-angulo <grados>` fija la traza (docs/04).

## 2.0 Exageración vertical

`Vertical ×N` (cinta → **Vista** → **Inspección**, clave `btn-exageracion`) pasa la exageración vertical
por ×1, ×2, ×5 y ×10 y vuelve a ×1 (F18-04). Solo cambia el **dibujo**: estira las cotas alrededor
de la del objetivo de la cámara. Las cotas que muestran el inspector y el perfil son las
**declaradas**, nunca escaladas (D66). Por omisión la vista general usa ×2 (×2,6 con ciudad) y
`Foco` ×1. Para capturas, `--exageracion <k>` (mayor que 0 y hasta 50).

## 2.1 Rayos X

`Rayos X` (barra de vidrio, clave `vidrio-btn-rayos-x`, o cinta → **Vista** → **Inspección**, clave `btn-rayos-x`; o `--rayos-x` al arrancar) dibuja
**translúcido lo enterrado** de cada pozo: solera, fuste y escalera pasan a opacidad 0,35, así se
ve lo que queda por debajo de la rasante sin cortar. El objeto seleccionado pasa entero a 0,35, para
ver su interior (el falso fondo, el medio y la columna de un filtro percolador; F18-24). El pintor
no pinta las caras de un modelo de la biblioteca que dan la espalda a la cámara (es una malla
cerrada con las caras hacia fuera): del muro del otro lado se ve solo la cara interior, sin los
dientes de sierra que dejaba ordenar por triángulo las dos caras de un muro delgado. El botón muestra `Rayos X *` mientras está
activo y la barra de estado lo avisa. No cambia el proyecto (F10-04).

## 3. Explosión

`Explosión` separa la pieza enfocada **por partes nombradas**, no por bandas de altura:

- Pozo: `solera`, `fuste`, `cono`, `marco`, `tapa`, `escalera` y el accesorio del subtipo
  (tubo de caída, resalto, bombas, cubeta de arenero, dado disipador).
- Válvula: `cuerpo`, `bridas`, `accionamiento` (volante, palanca, campana o diafragma).

El reparto es proporcional al número de partes: la pila se abre ~0,85 de la altura de la pieza,
así que con 6 partes la tapa queda a media altura y nada se sale de cuadro. `Shift + rueda` abre o
cierra el factor (0–2,5). Si el objeto no está despiezado, se muestra como una sola parte.

La lista de partes sale de `pozo_partes()` y `valvula_partes()` en `redes-core::parts`, y `pozo()`
/ `valvula()` las unen para el dibujo normal: la misma fuente para las dos vistas.

## 4. Etiquetas

Cada objeto cuya pieza ya se distingue en pantalla (radio proyectado > 9 px) o que está
seleccionado recibe una etiqueta con `código · subtipo`.

- Presupuesto: **24 etiquetas** como máximo, las más cercanas; la del objeto seleccionado se
  dibuja al final para que nada la tape.
- Se reparten en **7 carriles** sin solaparse; si una se mueve de su sitio, una línea guía la une
  a su pieza, y la que no cabe en ningún carril se omite en vez de pisar otra (F10-03).
- Se dibujan como texto real (capa superpuesta al canvas), no como parte de la malla: se leen a
  cualquier zoom y no engordan el triángulo.

## 5. Leyenda accesible

La leyenda del panel izquierdo usa **forma + texto**, no solo color:

| Glifo | Significado |
|---|---|
| ● | Alcantarillado (n objetos) |
| ◆ | Agua potable (n objetos) |
| ◇ | Aprobado |
| ○ | Pendiente |
| ✕ | Observado |

Los conteos salen del proyecto en vivo; al aprobar u observar, la leyenda cambia.

## 6. Ficha del objeto (solo lectura)

El inspector muestra los datos del objeto (geometría, datos importados con su fuente y
atributos) **sin controles para cambiarlos**. Hubo un bloque **Parámetros (en vivo)** con
`− DN`, `+ DN`, `− Ø`, `+ Ø`, `− prof.`, `+ prof.` que escribía en el proyecto (journal
`ui.parametro`) e inventaba un DN de 200 mm cuando faltaba el dato; se retiró el 27/11/2026
porque la app no edita el diseño (D12, `docs/22-decisiones.md`). Lo que no cuadra se marca como
observación y se corrige en la aplicación de origen. Prueba:
`el_inspector_no_edita_parametros_del_diseno`.

![Inspector de solo lectura](img/inspector-solo-lectura.png)

## 7. Deshacer

`Deshacer` recupera el proyecto anterior de una pila de **20 pasos** y `Rehacer` vuelve a aplicar
lo deshecho (un cambio nuevo vacía lo que se podía rehacer). Cubre la revisión hecha en el
inspector (observar, cerrar una observación, aprobar, **reabrir**), el modelo de biblioteca elegido,
con los extremos de tramo que ancla, y las acciones de la cinta que cambian el
proyecto: **Aprobar proyecto** (pestaña **Revisión**) y **Reimportar…** (pestaña **Proyecto**) (F18-02, D78). El acta y las exportaciones de la
pestaña **Proyecto** no cambian el proyecto y no dejan paso que deshacer. Una importación (reimportar) cambia
más de lo que siguen las diferencias (fuentes, nombre, CRS, zonas, superficie): su paso guarda los
dos proyectos enteros, compartidos con la sesión, y deshacer lo devuelve idéntico (D78 f).

Cada paso guarda **solo lo que cambió** (`redes_core::undo`, F14-08): los nodos, tramos y entradas
del journal distintos, antes y después, y la revisión y el estado del proyecto. Deshacer deja el
proyecto idéntico al anterior (misma serialización; el journal pierde la entrada, como antes) y
rehace los índices si el paso cambió altas, códigos o extremos. Con 20k tramos, 20 pasos ocupan
~15 kB en lugar de ~270 MB (`docs/21` §4.5).

![Barra con Deshacer y Rehacer](img/barra-deshacer-rehacer.png)

## 8. Verificación

Pruebas automáticas que sostienen estos modos:

| Prueba | Qué comprueba |
|---|---|
| `a_triangle_across_the_plane_splits_in_two_with_the_edge_on_the_plane` | el recorte devuelve 2 triángulos y una arista sobre el plano |
| `what_lies_wholly_past_the_plane_goes_and_what_lies_before_stays_whole` | nada sobrevive al otro lado del plano |
| `along_a_run_the_plane_holds_its_axis` | el corte a lo largo de un tramo contiene su eje (F18-04) |
| `a_chosen_orientation_turns_the_plane_about_its_point` | la orientación elegida gira la traza y el lado que queda |
| `the_vertical_exaggeration_does_not_move_the_cut` | la arista de corte con ×5 es la de ×1 con la cota estirada |
| `the_section_cuts_the_terrain_and_draws_the_ground_line` | el corte recorta el terreno y deja su línea de terreno |
| `the_exaggeration_does_not_change_the_values_shown` | la ventana muestra los mismos textos con ×1 y ×5 |
| `the_capture_options_set_the_section_and_the_exaggeration` | `--corte-tramo`, `--corte-angulo` y `--exageracion` |
| `el_corte_reduce_la_geometria_dibujada` | la escena cortada tiene menos triángulos |
| `la_explosion_separa_las_partes_del_objeto_enfocado` | mismos triángulos, geometría desplazada |
| `las_etiquetas_son_pocas_y_tienen_texto` | ≤ 28 etiquetas, texto y posición finitos |
| `el_boton_foco_acerca_la_camara` | distancia < 20 m y `z_scale = 1` |
| `el_boton_corte_activa_y_desactiva_el_plano` | ida y vuelta del plano |
| `el_boton_explosion_separa_la_pieza` | factor de explosión > 0 |
| `el_inspector_no_edita_parametros_del_diseno` | con selección no hay controles de DN, Ø ni profundidad (D12) |
| `salir_del_modo_vuelve_a_la_vista_general` | cámara y opciones limpias |

Escenas headless para revisar sin tocar el ratón: `--scene foco`, `--scene corte`,
`--scene explosion`; el corte por un colector, con `--corte-tramo <código>` sobre cualquier escena.

## 9. Lo que sigue

Lo que esta sección daba por pendiente ya está hecho en F10: el poché en la cara de corte (§2) y
las etiquetas en carriles sin solapes (§4). Se retiró «Ficha editable para todos los parámetros»:
la app no edita el diseño (D12).
