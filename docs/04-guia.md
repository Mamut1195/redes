# 04 — Guía de uso

> Para quien va a **ver, revisar y entregar** una red: ingeniería municipal, consultoría,
> delineación. 20 minutos de lectura; el arranque son 5.

---

## 1. Qué es y qué no es

**Es** un visor 3D de redes ya diseñadas: importa el modelo de otra aplicación, lo muestra sobre
el terreno, permite aprobarlo objeto por objeto y lo devuelve al CAD en DXF.

**No es** un programa de cálculo. No hay hidráulica, ni hidrología, ni cómputos. Si necesita un
caudal, una presión o un volumen, vienen del archivo de origen y la app los muestra con su
procedencia (`SWMM`, `Civil 3D`…). Si el origen no los trae, el inspector muestra `—`.

---

## 2. Antes de empezar

| Requisito | Versión |
|---|---|
| Windows | 10/11 con toolchain MSVC |
| Rust | 1.95 o superior (`rustup` con `x86_64-pc-windows-msvc`) |
| GPU | Cualquiera con DirectX 12 (integrada sirve) |
| Espacio | ~3 GB de `target/` la primera compilación |

```powershell
git clone <repo> ; cd rune-alcantarillado-agua-potable
cargo build --release          # la app necesita release para interactuar fluido
```

La primera compilación tarda varios minutos (compila Rune y wgpu). Es normal.

---

## 3. Arranque en cinco minutos

```powershell
# 1. Un proyecto de ejemplo con terreno, alcantarillado y agua potable
cargo run -p redes-cli --release -- proyecto demo --salida out\la-esperanza.redes

# 1b. La ciudad de demostración (ladera, calles, manzanas y redes)
cargo run -p redes-cli --release -- proyecto ciudad --salida out\ciudad.redes

# 2. Ver el resumen
cargo run -p redes-cli --release -- -p out\la-esperanza.redes proyecto info --pretty

# 3. Abrir el visor
$env:REDES_PROJECT = "out\la-esperanza.redes"
cargo run -p redes-app --release
```

Dentro del visor:

| Acción | Cómo |
|---|---|
| Girar | Arrastrar con el botón izquierdo |
| Girar con el teclado | Flechas ← y → (15° alrededor del eje vertical por pulsación), ↑ y ↓ (5° de elevación, entre 2° y 88°), sin modificadores; mientras se escribe en un campo, las flechas son del campo (F18-05). Con `F` (sin modificadores) hace lo que el botón **Foco** (F18-22) y con `H` lo que el botón **Halo** (VR-08); son las únicas teclas de la vista: el aviso de **Foco** («rueda para acercar, flechas para girar») dice solo lo que hacen |
| Revisar un objeto | Clic para seleccionarlo (la cámara no se mueve: se leen sus datos sin perder la vista) y **Foco**, `F` o **Acercar** de la tarjeta del inspector para su **vista de revisión**. El clic elige lo que se ve: un tramo por su recorrido dibujado, segmento a segmento y con la exageración de la vista, aunque un extremo quede detrás de la cámara, hasta 14 pt más allá del borde del tubo dibujado; un nodo, solo si el clic cae sobre lo que se dibuja de él (fuera de eso gana el tramo); de lejos un nodo es un rombo, un símbolo y no su pieza, y cede al tramo que pasa más cerca del clic (en la isométrica de 1280 × 800 el medio de CL-403 cae junto al rombo de TF-001 y elige CL-403); un clic que no toca nada deselecciona (VR-02). La rejilla que hace barato el clic se arma al primer clic de cada cámara y sirve para los siguientes mientras la cámara y el proyecto no cambien. La vista de revisión: un nodo o unidad de planta de cerca en isométrica con los tramos que llegan y salen; un tramo entero desde detrás de su primer extremo, con los pozos de sus dos lados; si «Obras visibles» estaba en «no», pasa a «selección» y el terreno se vuelve translúcido sobre lo enterrado; la elevación sube lo justo para que el borde de la zanja no tape lo enterrado y la etiqueta del objeto, también la de un tramo, siempre se ve (F18-22, F18-22b, D69, docs/11) |
| Buscar un objeto | `Ctrl K` o el campo **Buscar** de la barra lateral, bajo el nombre del proyecto: lista por código (los que empiezan por lo escrito: «PZ-2» da PZ-201, PZ-202…, en orden natural), por familia («pozo») y por red («agua», «alcantarillado»), hasta 60 resultados; flechas y Enter o clic eligen, `Esc` cierra. Elegir **selecciona** el objeto y lo **encuadra con su vista de revisión**, como **Foco**; si el filtro lo ocultaba, quita el filtro y lo avisa (F18-21); tras elegir, el teclado vuelve a la vista: flechas y `F` (F18-21c) |
| Filtrar | Cinta → **Revisión** → **Filtro** (aprobados, pendientes, observados y una familia de las que tiene el proyecto), o los tres contadores de la tarjeta **Revisión** de la barra lateral; pulsar otra vez el mismo estado lo quita. Lo que el filtro deja fuera **se oculta** en la vista (pintor y GPU, etiquetas incluidas) y no se puede seleccionar con un clic; la leyenda de la vista dice el filtro y cuántos objetos quedan a la vista. Al activarlo, la cámara encuadra lo que queda y cada objeto lleva su etiqueta aunque esté lejos (F18-21b); lo lejano se marca con un rombo de su color de revisión y la etiqueta nunca sale del lienzo: junto al borde derecho va a la izquierda del objeto (F18-21d). Es solo de la vista: no es un comando ni entra en el journal (F18-01, D74) |
| Desplazar | Arrastrar con el botón derecho (o central) |
| Acercar / alejar | Rueda del ratón |
| Encuadrar todo | Cinta → **Vista** → **Cámara** → **Encuadrar**; con un filtro activo, encuadra lo que el filtro deja a la vista (F18-21b) |
| Ver por dentro | **Foco**, **Corte** y **Explosión** sobre el objeto seleccionado (docs/11); con un tramo seleccionado, **Corte** lo abre a lo largo; **Girar corte** (o `Alt + rueda`) gira el plano en planta y `Shift + rueda` lo desplaza |
| Exageración vertical | Cinta → **Vista** → **Inspección** → **Vertical ×N**: ×1, ×2, ×5, ×10 y vuelta a ×1; solo el dibujo, las cotas del inspector y del perfil son las declaradas (F18-04) |
| Ver lo enterrado | **Rayos X** en la barra de vidrio o en cinta → **Vista** → **Inspección** (o `--rayos-x` al arrancar): solera, fuste y escalera translúcidos, y el objeto seleccionado entero, para ver su interior (lo dibuja el pintor, F18-24); **Terreno → Obras visibles** abre el terreno alrededor de la selección o de todas las obras (ver abajo); o apagar la capa Terreno (`--sin-terreno` al arrancar) |
| Detalle del terreno | Cinta → **Vista** → **Rendimiento** → **Detalle … ⌄**: automático, bajo, medio o alto (`REDES_DETALLE`) |
| Aspecto del terreno | Cinta → **Terreno** (superficies, luz, rampa, ortofoto, curvas, densidad, suavizado y obras visibles; cada grupo muestra sus opciones y sus ajustes caen de su **⌄**, y la pestaña cabe entera a 1280 px, F18-14b): sombreado, luz (azimut y altura), rampa por cota, cotas mínima y máxima, opacidad, obras visibles y su margen (ver abajo) |
| Vistas fijas | La **barra de vidrio** arriba a la izquierda de la vista (F18-16): **Planta**, **Isométrica**, **Perfil** · **Foco**, **Corte**, **Rayos X**, **Explosión**, con la tecla en vigor encendida (la de la cámara, mientras no se gire); o cinta → **Vista** → **Cámara** (también **Encuadrar**) e **Inspección**. Las dos llaman a la misma función |
| Apagar una capa | Barra lateral → **Capas** (clic en la fila; el ojo dice si se ve): Agua potable, Alcantarillado, Estructuras comunes y Terreno (las familias `comun.*`: rejas, desarenadores, aforadores, tapas, accesorios…), cada una con cuántos objetos tiene (el terreno, con sus puntos); cinta → **Vista** → **Capas**: Nodos (las piezas de los nodos y sus etiquetas; los tramos quedan) y Edificios (F18-13, F18-14) |
| Tema oscuro o claro | Cinta → **Vista** → **Tema**: **Oscuro** o **Claro**; sin elegir, el del sistema; para capturas, `--tema oscuro\|claro`. Los valores del inspector van en cifras tabulares y alineados por el punto decimal; la vista 3D mantiene su fondo oscuro en los dos (F18-13) |
| Seleccionar un objeto | Clic sobre el pozo o la tubería |
| Leer su ficha | Panel derecho (**Inspector**) |
| Aprobar / observar / reabrir | Botones del inspector, o cinta → **Revisión** → **Objeto** (**Aprobar**, **Observar**, **Reabrir**), que hacen lo mismo sobre lo seleccionado; sin selección, la cinta lo dice y no cambia nada (F18-14) |
| Deshacer / rehacer | Cinta → **Proyecto** → **Archivo**: **Deshacer** y **Rehacer**, 20 pasos: observar, cerrar una observación, aprobar, el modelo asignado, la superficie de referencia y cada ajuste del aspecto del terreno. Cada cambio es un comando del proyecto, el mismo que escribe la CLI, y queda en el journal; deshacer devuelve también el journal (D46 P7, F15-14c) |
| Guardar la revisión | Cinta → **Proyecto** → **Archivo** → **Guardar** (aparece `Guardar *` si hay cambios). Se guarda en segundo plano: mientras escribe, el botón dice «Guardando…» y la barra «guardando…», y la ventana sigue respondiendo. Lo que se edite mientras tanto queda como «cambios sin guardar»; cerrar la ventana espera a que termine. La app retiene el `.redes` solo mientras escribe: si otro proceso (una orden de la CLI, otro agente) lo guardó después de que la ventana lo abriera o lo guardara, el guardado se rechaza sin escribir nada y la barra dice «El .redes cambió en disco (revisión R; esta ventana abrió la B): no se guardó nada; sus cambios siguen en la ventana»; la ventana sigue con «cambios sin guardar» (D147) y, si se cierra, esos cambios quedan en el rescate (abajo). `Ctrl S` hace lo mismo que el botón, con sus avisos; sin archivo, el mismo aviso. Un fallo interno del guardado (`E_INTERNO`) se dice en la barra y la ventana sigue viva con sus cambios: se vuelve a guardar (D148) |
| Deshacer y rehacer con el teclado | `Ctrl Z` deshace y `Ctrl Y` rehace, lo mismo que los botones de la cinta y con sus avisos («Nada que deshacer»). Con el foco en un campo de texto (el de la observación), las teclas son del campo y no tocan el proyecto (D148) |
| Cerrar sin guardar: el rescate | Al cerrar o salir con «cambios sin guardar» (también si el último guardado falló), la app espera los guardados en curso y escribe junto al `.redes` el archivo de rescate `<nombre del .redes>.rescate` (de `la-esperanza.redes`, `la-esperanza.redes.rescate`; esquema `redes.rescate/1`: la revisión de la que partió la ventana y el proyecto completo). Nunca escribe el `.redes` y no se autoguarda nada mientras se revisa. Sin cambios, o en la demostración sin archivo, no escribe nada. Al abrir, si el rescate partió de la revisión que el `.redes` tiene en disco, la app pregunta antes de dejar revisar: **Recuperar** pone esos cambios en la ventana, todavía sin guardar (el rescate se borra al guardar bien); **Descartar** lo borra y abre el `.redes` como está. Si alguien guardó el `.redes` después, el rescate no se carga: **Conservar** lo deja en disco (el próximo cierre con cambios lo reemplaza) y **Descartar** lo borra. Uno que no se puede leer se dice en la barra con su ubicación y se deja. Mientras exista un rescate, guardar el `.redes` (app o CLI) no borra los archivos de terreno u ortofoto que cita. La CLI solo lo lee para mostrarlo con `redes proyecto rescate` (§ 5.1): nunca lo carga, lo borra ni lo cambia; Recuperar, Descartar y Conservar son de la ventana. Límite: si escribir el rescate falla al cerrar (disco lleno, carpeta de solo lectura), Rune no deja avisar; no queda un rescate a medias y el `.redes` no se toca (D148) |

### Vista GPU, pintor y tarjeta gráfica (F21-11)

La app dibuja con la **vista GPU** (pase 3D con profundidad) en cualquier tarjeta: dedicada,
integrada o ninguna. Antes había que pedirla con `--gpu3d`; ahora es la de siempre y `--gpu3d` o
`REDES_GPU3D=1` no cambian nada.

- **Forzar el pintor por CPU:** `--cpu` o `REDES_GPU3D=0`. El pintor sigue para las capturas que
  lo piden, para los modos que solo él dibuja (**Corte**, **Explosión** y **Rayos X**: mientras
  uno está activo dibuja el pintor y al salir vuelve la vista GPU) y para un equipo donde no
  aparece ningún adaptador (a los 20 s de abrir la ventana sin GPU, la app pasa al pintor).
- **Qué tarjeta usa:** la más potente (dedicada, si no la integrada): la app pide a Rune alto
  rendimiento (`WGPU_POWER_PREF=high`). Para elegir otra, `WGPU_ADAPTER_NAME=<parte del nombre>`
  (p. ej. `AMD`, `NVIDIA` o `Microsoft Basic Render` para el adaptador por software) o
  `WGPU_POWER_PREF=low`. Solo hay DX12 (Rune lo fija en Windows); sin tarjeta, DX12 trae WARP, su
  adaptador por software.
- **Rendimiento** (cinta → **Vista** → **Detalle … ⌄**): nombre del adaptador, clase (dedicada, integrada o
  «sin tarjeta gráfica»), backend y límites (búfer y textura mayores), y el detalle del terreno
  con sus botones **automático / bajo / medio / alto** (también `REDES_DETALLE=automatico|bajo|medio|alto`).
  Bajo dibuja hasta 200 000 triángulos de terreno (3 px de error en pantalla), medio 1 M (1,5 px,
  el corte fijo de F21-06) y alto 2 M (1 px). En automático empieza según la tarjeta (sin tarjeta
  200 000, integrada 1 M, dedicada 2 M, menos si sus búferes son pequeños) y se ajusta a los fps:
  baja si los frames tardan más de 22 ms (8 seguidos) y sube si sostiene 60 fps (90 seguidos), sin
  volver durante unos 30 s al nivel que fue lento. El mismo escalón manda sobre la red y las piezas
  (F21-12): cada pieza, modelo horneado y celda de tubos se dibuja completa, simplificada o como
  caja según su tamaño en pantalla, con prioridad a lo que está cerca del punto de órbita. La línea
  «Piezas: N completas, N simplificadas, N en caja» dice qué se dibuja con la cámara actual. El
  detalle solo cambia lo que se dibuja: la cota, el perfil y `validar` leen siempre el TIN
  completo, y las cantidades, el despiece y las salidas, las mallas completas (D21).
- **Sin tarjeta gráfica** (WARP u otro adaptador por software, o ninguno): al abrir aparece arriba
  del lienzo «Este equipo no tiene tarjeta gráfica: los terrenos y redes grandes irán lentos.», que
  no bloquea nada y se cierra con **Entendido**. La app arranca en detalle bajo y se puede subir.

### Aspecto del terreno (F21-01)

El terreno se dibuja con **sombreado** (luz rasante, como el *hillshade* de un mapa) y una
**rampa de color por cota**. Es solo presentación: no cambia ninguna cota, ni el perfil, ni
`validar` (D21). Cinta → pestaña **Terreno** (los ajustes de cada grupo caen de su **⌄**):

- **Sombreado**: encendido o apagado (apagado, el relieve solo se lee por la rampa).
- **Luz, azimut** (de 15° en 15°, desde el norte en sentido horario) y **Luz, altura** (de 5° en 5°,
  entre 5° y 90°). Por omisión 315° y 45°: luz del noroeste, la convención cartográfica.
- **Rampa por cota**: **Color único** (sin rampa), **Hipsométrica** (por omisión: verdes en el
  valle, ocres en ladera, pardos y casi blanco en las cumbres), **Verde-ocre** y **Grises**. Los
  colores son apagados para que la red (naranja, azul y la selección en verde) siga leyéndose.
- **Mínima** y **Máxima**: la rampa se ajusta sola a la cota más baja y más alta del terreno
  («·auto»); con − y + se fijan otras (paso redondo de ~1/20 del desnivel). Debajo de la mínima
  todo toma el primer color y encima de la máxima el último. **Cotas del terreno** vuelve al ajuste
  automático.
- **Opacidad** de la rampa sobre el color único, de 10 % en 10 %.

Con rampa, abajo a la izquierda de la vista aparece la **leyenda** (cota ↔ color). Cada ajuste
entra en el proyecto como un cambio (`aspecto_terreno`, F15-14c): queda en el journal, **Deshacer**
lo devuelve y se escribe en el `.redes` (campo `vista_terreno`) al **Guardar**. Para capturas y demos, sin tocar el
proyecto: `--sombreado si|no`, `--luz 315,45`, `--rampa sin|hipsometrica|verde-ocre|grises`,
`--rampa-cotas 2400,2600` y `--rampa-opacidad 0.7`. Para leerlo o cambiarlo en el proyecto desde la
CLI, como los chips: `redes terreno aspecto` (§5.2, después de «Varias superficies»).

### Obras visibles (F21-09)

La ladera tapa lo enterrado: la bocatoma, las cámaras, la planta y las zanjas. En **Terreno →
Obras visibles** el terreno deja de dibujarse sobre la huella de las obras, como una ventana:

- **No** (por omisión): el terreno entero.
- **Selección**: el objeto seleccionado y lo que conecta (sus tramos; o los dos extremos de un
  tramo). Se mueve con la selección.
- **Todas**: todas las obras y tramos de las capas encendidas.
- **Margen** (de 0,5 m en 0,5 m, entre 0 y 20 m; 1 m por omisión): cuánto se abre alrededor.

Con «No», **Foco** y el ir a un hallazgo (la lista de **Validación** y `--scene validar`) la pasan a
**Selección**, para que un tubo enterrado se vea bajo su anillo (F18-16e, D121 a); otra elección se respeta.

- **Translúcido** (por omisión, F21-09b) o **Hueco**: en la ventana el suelo se ve al 30 % de
  opacidad, como referencia, y las obras se ven a través de él; o no se dibuja y por el hueco se ve
  lo enterrado y, debajo, el fondo de la vista.

La huella de un objeto es la caja en planta de su pieza (la horneada si la tiene) y la de un
tramo, una franja a lo largo del tubo del ancho de su diámetro exterior; las dos crecen con el
margen. El borde de la ventana sigue el contorno de la huella sin escalones (F21-09c). Es solo
presentación: no se excava nada, no se calcula movimiento de tierras y la cota, el perfil y
`validar` siguen leyendo el terreno entero (D4, D21). La vista GPU recorta por píxel; el pintor
(`--cpu`, **Corte**, **Rayos X**, **Explosión**) recorta cada triángulo del terreno contra las
huellas (F21-09d). No se guarda en el `.redes`. Para capturas: `--obras-visibles
no|seleccion|todas`, `--obras-estilo translucido|hueco` y `--margen-obras 2`; la escena `--scene
obra --objeto <código>` encuadra un objeto con el terreno encendido y lo selecciona.

### Curvas de nivel (F21-02)

En **Terreno → Curvas de nivel: No / Sí**, con **Intervalo** (0,5 · 1 · 2 · 5 · 10 · 20 m),
**Maestra cada** (4, 5 o 10 curvas) y **Rótulos de cota** en las maestras. Se trazan sobre el TIN
completo, así que siguen las líneas de quiebre y se cortan en el contorno y en los huecos. De lejos
solo se ven las maestras; al acercarse aparecen las intermedias. No se dibujan dentro de la ventana
de obras. Los ajustes se guardan con el aspecto del terreno (`vista_terreno.curvas`) al
**Guardar**. Para capturas: `--curvas 1`, `--curvas-maestra 5` y `--curvas-sin-rotulos`. Para el
CAD: `redes exportar dxf --salida x.dxf --curvas 1 --curvas-maestra 5` las añade como polilíneas 3D
a su cota en las capas `CURVAS_MAESTRAS` y `CURVAS_INTERMEDIAS`. Son solo presentación (D21).

### Densidad del levantamiento (F21-04)

En **Terreno → Densidad del levantamiento: No / Sí**, con **Lado máximo** (5 a 200 m, 50 m por
omisión). La capa marca, con un rayado magenta en la vista GPU y un tinte en el pintor, los
triángulos del TIN completo con un lado más largo que ese umbral: las zonas donde el levantamiento
tiene pocos puntos y la cota es una interpolación larga. La leyenda dice el umbral y cuántos
triángulos marca, y el inspector de un pozo da la densidad del levantamiento a su alrededor en
puntos por hectárea. **No rellena nada**: `z_at`, el perfil y `validar` leen el mismo TIN, y con
la vista suavizada la capa sigue marcando los triángulos levantados. El umbral es una convención de revisión, no una norma (una malla de 30 m tiene diagonales de
42 m). Se guarda con el aspecto del terreno (`vista_terreno.densidad`) al **Guardar**. Para
capturas: `--densidad 50`.

### Vista suavizada (F21-05)

Un levantamiento escaso (puntos cada 30–50 m, un MDT de 30 m) se ve facetado de cerca. **Terreno →
Vista suavizada: No / Sí** (apagada por omisión) dibuja, en la vista GPU y solo en las teselas
cercanas, los triángulos de lados de más de 10 m curvados entre sus puntos: cada punto levantado
queda en su sitio, las líneas de quiebre siguen rectas y vivas, y la superficie dibujada no se aparta
del triángulo levantado más del 5 % de su lado mayor (2 m como mucho). Mientras está encendida, la
leyenda dice «Vista suavizada · solo presentación: no es terreno levantado». **Es solo un dibujo**:
cotas, perfil, `validar`, cantidades, salidas, curvas de nivel y la capa Densidad siguen leyendo el
TIN levantado (las curvas pueden quedar un poco por encima del suelo curvado). El pintor (`--cpu`,
Corte, Rayos X, Explosión) no la dibuja y lo dice. Se guarda con el aspecto del terreno
(`vista_terreno.suavizado`) al **Guardar**. Para capturas: `--suavizado`.

### Ortofoto (F21-03)

Con una ortofoto importada (`redes importar ortofoto`, §5.2), **Terreno → Ortofoto: No / Sí**,
con **Opacidad** y **Sola / Con sombreado** (el relieve del terreno encima de la foto; por omisión
sola, que la foto ya trae sus sombras). Se dibuja sobre el terreno en la vista GPU con más detalle
cerca y menos lejos, como el terreno: al acercarse, las teselas finas llegan en unos frames y
mientras tanto se ve la más gruesa del mismo sitio. El pintor la dibuja con un color por
triángulo. La leyenda dice de dónde sale (archivo · m/px · CRS) y «Sintética: no es una
fotografía» cuando lo es. **Solo se ve**: cotas, perfil, `validar`, cantidades y salidas no
cambian, y no va al DXF. Se guarda con el aspecto del terreno (`vista_terreno.ortofoto`). Para
capturas: `--ortofoto si|no`, `--ortofoto-opacidad 0.6`, `--ortofoto-sombreado si`.

---

## 4. La ventana

Desde F18-14 (D84) la ventana sigue el rediseño aprobado (`out/rediseno/principal.png`):

```
┌──────────────┬────────────────────────────────────────────────────────────┐
│ Redes        │ ● Alcantarillado › Pozo de inspección › PZ-302   Validar  Exportar DXF │
│ <proyecto>   ├────────────────────────────────────────────────────────────┤
│ CRS · datum  │ Revisión │ Vista │ Terreno │ Proyecto          (la cinta)   │
│ [Buscar ⌘K]  │ [Objeto] [Proyecto] [Validación] [Filtro]   (alto fijo)    │
│              ├──────────────────────────────────────────┬─────────────────┤
│ Revisión     │ [Planta|Isom.|Perfil ‖ Foco|Corte|RX|Ex] │ Inspector       │
│ ▓▓▓▓░░ 31 %  │            vista 3D                      │  código         │
│ aprob. pend. │                                          │  familia/tipo   │
│ observ.      │                                          │  estado …       │
│ Capas        │                                          │                 │
│ ● Agua    👁 │                                          │                 │
│ ● Alcant. 👁 │                                          │                 │
│ ● Comunes 👁 │                                          │                 │
│ ● Terreno 👁 │                                          │                 │
│ RED  90 obj. │                                          │                 │
│ ▾ Alcant. 33 │                                          │                 │
│   ▸ Pozo 12  │                                          │                 │
│     PZ-302 ● ├──────────────────────────────────────────┴─────────────────┤
│              │ az -55° el 32° d 884 m · 115 objetos …  revisión al día     │
└──────────────┴────────────────────────────────────────────────────────────┘
```

- **Barra lateral**: la marca y el estado del proyecto, su nombre, el CRS y el datum, **Buscar**
  (`Ctrl K`), la tarjeta **Revisión** (barra de avance y los tres contadores, que filtran), las
  **Capas** con su conteo y su ojo, y el **árbol de la red** (F18-15) en lo que queda: red › familia
  › objeto, cada red y familia con cuántos objetos tiene y cada objeto con el punto de su estado de
  revisión y un ▲ si la última validación lo encontró incumpliendo (no por un dato que falta). Elegir
  un objeto en el árbol lo selecciona y lo encuadra como la búsqueda; lo que se selecciona en la
  vista, la búsqueda o un hallazgo se revela en el árbol (abre su familia y lleva su fila a la
  vista, sin dejar cortada la de arriba). Las flechas recorren el árbol y escribir salta a un código.
- **Cabecera del panel principal**: la ruta de la selección (red › familia › código; sin selección,
  el nombre del proyecto), lo que encontró la última validación, **Validar** y **Exportar DXF**, que
  llaman a la misma función que su botón de la cinta.
- **La cinta** (F18-14, D84), con una pestaña por lo que se quiere hacer; pulsar la pestaña abierta
  la pliega y pulsarla otra vez la despliega. En una ventana de menos de 900 puntos de alto, como la
  de 1280 × 800 con que abre la app, arranca **plegada en sus pestañas** para que la vista tenga el
  alto que pide la revisión; un clic en una pestaña la abre (F18-18b, D88 g). Para capturas,
  `--pestana revision|vista|terreno|proyecto`, `--cinta-abierta` y `--cinta-plegada`. Tiene el mismo alto en todas las pestañas (dos filas de botones y el rótulo
  del grupo): lo que no cabe cae de la **⌄** de su grupo, como en la cinta de Civil 3D, y la vista
  ocupa siempre todo el alto que deja, abierta o plegada (F18-14b, F18-14d, F18-14e):

| Pestaña | Grupo | Acciones |
|---|---|---|
| **Revisión** | Objeto | Aprobar, Observar, Reabrir (sobre lo seleccionado, como el inspector) |
| | Proyecto | Aprobar proyecto |
| | Validación | Validar y el recuento; tras validar, **Hallazgos ⌄** con la lista |
| | Filtro | aprobados, pendientes, observados y la familia |
| **Vista** | Cámara | Planta, Isométrica, Perfil, Encuadrar, Foco |
| | Inspección | Corte, Girar corte, Vertical ×N, Rayos X, Explosión, Salir del modo |
| | Capas | Nodos, Edificios, Halo (`H`) |
| | Tema | Oscuro, Claro |
| | Rendimiento | **Detalle … ⌄**: adaptador, detalle automático / bajo / medio / alto, piezas |
| **Terreno** | Superficies ⌄, Luz (Sombreado y ⌄ azimut y altura), Rampa (⌄ rampa, cotas y opacidad), Ortofoto, Curvas, Densidad, Suavizado (No / Sí y, encendidos, su ⌄), Obras visibles (alcance y ⌄ estilo y margen) | los controles de §3 |
| **Proyecto** | Archivo | Guardar (`Ctrl S`), Deshacer (`Ctrl Z`), Rehacer (`Ctrl Y`) |
| | Entrega | Reimportar… (y Reimportar aceptando bajas si se negó por bajas) |
| | Acta | Acta HTML, Acta CSV |
| | Exportar | DXF, GeoJSON, glTF, Cantidades CSV, Planta DXF, Perfiles DXF |

Cada acción está en un solo sitio de la cinta; cuando además la ofrece otro lugar (el inspector, la
cabecera, una tecla), los dos llaman a la misma función. La tarjeta con el resultado de la última
acción (acta, exportación, error) flota arriba a la derecha de la vista, sea cual sea la pestaña
abierta. La barra de estado acorta por el medio un aviso largo, como la ruta de un acta, con el nombre
del archivo entero, y «revisión al día» u «hay observaciones» quedan siempre a la vista (F18-02f).
Sobre la vista, arriba a la izquierda, la **barra de vidrio** (F18-16) repite con teclas las
vistas y los modos más usados: **Planta**, **Isométrica**, **Perfil** · **Foco**, **Corte**,
**Rayos X**, **Explosión**; cada tecla es el botón de la pestaña **Vista** con la misma clave y llama
a su función, y la que está en vigor va encendida. Lo que se dibuja sobre la vista (la barra, la
leyenda, las etiquetas, el anillo de un hallazgo) lleva los colores del tema oscuro también en el
claro, porque la vista sigue oscura (F18-14c).

**La luz** (F18-19, F18-20, D88 h). La vista y la interfaz se dibujan en un cuadro lineal y
rune-light las ilumina como en el prototipo: una luz fría tenue sobre la ventana, una cálida
colgada sobre la selección y la sombra suave de la barra de vidrio, la tarjeta del inspector y la
leyenda sobre la vista. Alrededor de lo seleccionado hay un **halo** y un anillo en el color del
acento; si la última validación encontró al objeto incumpliendo, el halo y la luz van en **ámbar**
(aviso) o **rojo** (grave). La luz solo sombrea lo que el pase ya dibujó: no cambia ninguna cota ni
la geometría. La luz se enciende sola en una tarjeta dedicada; en una integrada (donde costaría
5–17 ms por cuadro) hay que pedirla con el detalle **Alto** (`REDES_DETALLE=alto`). Con **Medio**
o **Bajo** se apaga y el cuadro se dibuja como antes; el halo sigue diciendo dónde está la
selección. El halo tapa lo que se mira de cerca: cinta → **Vista** → **Capas** → **Halo** (o `H`)
lo apaga y lo enciende, y el botón dice si está encendido; apagado, se va también la luz cálida
y la selección sigue marcada con su anillo, su color y su rótulo. Es solo presentación: no cambia
el `.redes`, su revisión ni su journal (VR-08, D-4); `--sin-halo` lo apaga al arrancar. La
ventana **recuerda** el halo entre sesiones en un archivo de preferencias del usuario,
`%APPDATA%\Redes\preferencias.json` (junto a la capa de usuario de la biblioteca, D142), que la
variable `REDES_PREFERENCIAS` mueve a otro archivo (las pruebas la apuntan a una carpeta temporal).
Es la primera preferencia de la app y no es del proyecto: nunca va al `.redes`, solo guarda
`{"schema": "redes.preferencias/1", "halo": true|false}`, no pasa de 4 KiB y lo que no entiende
lo ignora. Si falta o está vacío, la app arranca con halo; si está ilegible (no es JSON, otro
`schema`, pasa de 4 KiB), también arranca con halo y la barra de estado dice «Preferencias
ilegibles (el halo arranca encendido y no se guarda): <causa>: <archivo>», en español, con la línea
y la columna si no es JSON y sin copiar nada de lo que el archivo dice; el archivo no se toca nunca:
**Halo** y `H` siguen apagando y encendiendo el halo, pero esa sesión no lo recuerda. La app solo
escribe un archivo que falta, que está vacío o que se lee como `redes.preferencias/1`. Si no se puede
guardar, la barra lo dice y el halo cambia igual. Las capturas (`--snap`, `--video`, `--script`, `--tree`) nunca leen ni escriben
la preferencia guardada, para que la misma orden dé siempre lo mismo; `--preferencias <archivo>`
les pasa un archivo a mano (lo lee al arrancar y lo escribe al pulsar **Halo**). Con
`--cpu` el pintor recibe la misma luz encima. En `--scene validar` la etiqueta del objeto anillado se aparta del anillo, a su derecha
(o a su izquierda junto al borde, F18-16d).

El **inspector** es una tarjeta que flota sobre la derecha de la vista (F18-17), con el tema de la
ventana: arriba, si la última validación encontró al objeto incumpliendo, la tarjeta del
**hallazgo** (mensaje, **Medido** y **Umbral** con su unidad, la regla y de dónde sale el umbral);
debajo, familia · red, el código grande con el chip de su estado y el subtipo; **Aprobar** (verde)
y **Observar**, que van al journal, y **Reabrir**; justo debajo, como en el prototipo, la
**Geometría** con las cifras tabulares y la unidad en gris, latitud y longitud incluidas (con «°»
aparte, F18-17b, F18-17c), donde cada medida de un nodo dice de dónde sale: «Altura tapa − solera»
(o «terreno − solera» sin tapa) son sus cotas, y un nodo con pieza de biblioteca suma «Pieza
horneada», largo × ancho × alto medidos en su `.glb`, que no tiene por qué coincidir con las
cotas (F20-07c, D91 c); y después lo de siempre (observaciones con su campo, ficha, despiece, catálogo, pieza horneada, datos
importados, atributos), con la **Procedencia** (los archivos leídos y lo que el origen no trajo) y el
**Historial** de revisión del objeto (qué, cuándo y quién, D2) al final; lo que no cabe se
desplaza dentro de la tarjeta. Sin selección, el proyecto.
La barra de vidrio y la tarjeta tapan una franja de la vista: la vista de revisión, el anillo de un
hallazgo y las etiquetas van en lo que dejan libre, nunca debajo (F18-16b). El nodo seleccionado
lleva cuatro esquinas verdes alrededor de su pieza, encima de todo, para leerlo aparte de los tubos
que llegan (RD-I7f, D91 a). Las etiquetas se reparten con la caja con que se dibujan, a la derecha
de su objeto (a la izquierda junto al borde), en carriles de un renglón, y ninguna tapa el punto de
otro objeto nombrado; la que no cabe se calla (F18-21e, D91 b). En el árbol de la red, lo seleccionado en la vista se revela con su red y su familia encima; si están lejos, el objeto va en el medio y su red › familia queda fijada sobre el árbol (F18-15b).

Bajo la vista, el **perfil longitudinal** del colector o la conducción de la selección está siempre
a la vista (F18-18): de la cabecera a la descarga, con el terreno, los tubos entre solera y clave y
los pozos de tapa a solera, solo con las cotas importadas (lo que falta queda en hueco); la selección
va en el acento y lo que la última validación encontró incumpliendo en ámbar, con «Hallazgo» en la
leyenda. El tubo elegido se lee aparte de los que incumplen aunque sea uno de ellos: una banda sobre
su tramo, su línea con un borde de la tinta y su código encima; en la vista 3D, de lejos, su línea
va en el verde de la selección como su tubo, no en el naranja de la red (F18-18e). Un clic en un
tubo o un pozo del perfil lo selecciona y lo encuadra, como el árbol. **Tabla ▴** despliega la
tabla de pozos (abscisa, terreno, tapa, solera, profundidad) y tramos (DN, longitud, pendiente,
soleras) del recorrido, la misma de `redes perfil` (F18-18c). El título dice la exageración vertical
del dibujo, la misma abierto o plegado y antes del resumen, que en una ventana estrecha se corta
(F18-18d). **Plegar ▾** lo deja en su cabecera y la vista
gana el alto; para capturas, `--perfil-plegado`.

**Colores:** naranja = alcantarillado; azul = agua potable; verde = objeto seleccionado; rojo =
objeto con observación. El terreno se colorea por cota y se sombrea por pendiente; la exageración
vertical por defecto es 2× (un relieve de 8 m en 600 m no se leería de otro modo); con ciudad es
2,6×.

**Ficha** (F20-09): bajo el estado del objeto elegido, el inspector dice qué ficha de referencia
(D20) cubre su familia y subtipo y en qué estado está (`saneamiento.pozo.inspeccion.md · aprobada
por el usuario`); el botón **Ficha** la abre con el programa que el sistema tenga para `.md`. Si
ninguna la cubre dice «sin ficha». Las fichas se buscan en `docs/familias/fichas/` junto al
ejecutable (el paquete las trae) o en la carpeta actual y sus padres; sin ventana (`--snap`) la
línea muestra el archivo igual. La ficha orienta: la app no corrige nada con ella.

**Atributos** (F18-03, D63): al final del inspector de un nodo o de un tramo, «Atributos (N de M
declarados)» lista todos los atributos de su familia: primero los que trajo la entrega, con su unidad
y una línea «fuente: …» tras cada grupo de una misma fuente (la entrega de red del proyecto como
«App (archivo)», o «la entrega (ver Procedencia del proyecto)» si hay varias); después, bajo «sin
dato en el origen», los que no trajo, con —. Las cotas de terreno, tapa y solera y el DN se leen
del mismo dato que «Geometría». El tramo da además sus extremos (desde, hasta), sus vértices y las
soleras que declara en cada extremo, y sus longitudes con su origen: la 3D «de los vértices
declarados» (o — y por qué), la de planta y, al lado, cada longitud que declara la entrega
(`datos.longitud_origen`…) con su fuente. Ninguna se corrige; compararlas es de `redes validar`.

**Acciones del proyecto** (F18-02, D78 ratificada por el usuario el 09/12; en la cinta desde F18-14):
**Aprobar proyecto** está en la pestaña **Revisión** y lo demás en la pestaña **Proyecto** de la cinta
(**Archivo**, **Entrega**, **Acta** y **Exportar**); hacen desde la ventana lo que estas órdenes hacen en la CLI, con la
misma función del núcleo, el mismo archivo, el mismo código `E_*` y la misma entrada de journal:

| Botón | Orden de la CLI |
|---|---|
| **Aprobar proyecto** | `redes proyecto aprobar` (falla con `E_STATE_PENDING` o `E_STATE_OBSERVED`) |
| **Reabrir** (inspector) | `redes objeto reabrir --codigo <selección>` (falla con `E_STATE_OBS_ABIERTAS`) |
| **Reimportar…** | `redes importar reimportar --archivo <elegido>`; negada por `E_STATE_BAJAS_CON_REVISION`, aparece **Reimportar aceptando bajas** (`--aceptar-bajas`) |
| **Acta HTML**, **Acta CSV** | `redes acta --salida <proyecto>.acta.html` / `.acta.csv` |
| **DXF**, **GeoJSON**, **glTF** | `redes exportar dxf\|geojson\|gltf --salida <proyecto>.dxf\|.geojson\|.glb` |
| **Cantidades CSV** | `redes cantidades --csv <proyecto>.cantidades.csv` |
| **Planta DXF**, **Perfiles DXF** | `redes exportar planta --salida …` / `redes exportar perfiles --todos --salida …` |

Cada archivo se guarda donde diga el diálogo del sistema, que abre en la carpeta del proyecto con
el nombre de la tabla; si no hay diálogo, se escribe junto al proyecto con ese nombre y el aviso lo
dice; cancelar no escribe nada. Las opciones (`--solo-aprobados`, `--red`, `--crs`, `--curvas`,
`--terreno`), Blender e IFC siguen en la CLI. Aprobar, reabrir y reimportar se deshacen con
**Deshacer**; el acta y las exportaciones no cambian el proyecto. Un error sale como
`E_*: mensaje` en rojo en la tarjeta de la acción, arriba a la derecha de la vista, y en la barra de estado; tras un acta la tarjeta
resume revisión, estado del proyecto, emisión, objetos por estado y observaciones.

**City context:** cuando el proyecto trae `entorno` (calles y manzanas), la capa **Edificios**
permite apagarlo para ver las redes bajo la ciudad. Los pozos se dibujan como rombos de tamaño
fijo para que sigan visibles en planta general.

### Cómo se garantizan las cotas

En la ciudad de demostración (`redes proyecto ciudad`) las cotas no son decorativas:

| Regla | Cómo se cumple | Prueba |
|---|---|---|
| La tapa sale a la calle | `z_rim` = cota del terreno en el eje de la calle | `la_tapa_del_pozo_esta_en_la_calle` (±0,35 m) |
| La clave va enterrada | profundidad (tapa − solera) entre 1,1 y 6 m; recubrimiento del tubo (rasante − (solera + DI + espesor)) > 0,5 m | `la_profundidad_del_pozo_es_razonable`, `el_recubrimiento_del_tubo_es_positivo` |
| Todo colector baja | clave decreciente; pendiente ≥ 0,4 % | `todos_los_colectores_bajan` |
| Los laterales acometen al troncal | cada lateral termina en el pozo de su calle | sin arcos colgantes en la importación |

El troncal se diseña aguas abajo (cada pozo baja al menos 0,6 % y nunca queda a menos de 1,2 m de
la tapa); los laterales se diseñan aguas arriba con la clave del troncal como condición de borde.

---

## 5. La CLI

Lo que la app cambia en el proyecto lo cambia la CLI, y lo que la app muestra de él lo lee la CLI
(D23, D154), con dos clases de excepciones, que la guardia PARIDAD de las pruebas
(`redes-app/src/paridad.rs`) mantiene al día botón por botón y dato por dato:

- **Decidido:** deshacer y rehacer son de la ventana (docs/25 §2.2); en la CLI se mira antes con
  `--dry-run`. Recuperar, descartar o conservar un rescate también son de la ventana; la CLI solo lo
  muestra (`proyecto rescate`, D148).
- **Presentación:** lo que es estado de la ventana y no del proyecto: cámara, Foco y **Acercar**,
  modos de inspección (corte, rayos X, explosión), capas de vista, tema, **Halo** y la preferencia de
  la app (D152), superficie visible u oculta, obras visibles, plegar el perfil, el orden y el tope de
  la lista de búsqueda. Cada una figura en la tabla con su motivo.

Leer el `.redes` o un GeoJSON exportado a mano no cuenta como camino: el contrato es el sobre. La
CLI es la interfaz para agentes: cada respuesta es un sobre JSON.

```json
{
  "schema": "redes.envelope/1",
  "ok": true,
  "command": "proyecto.info",
  "project": { "name": "Redes La Esperanza", "revision": 1, … },
  "data": { … },
  "diagnostics": [],
  "warnings": [],
  "meta": { "exit_code": 0, … },
  "error": null
}
```

Regla dura: **`ok:false` ⇔ código de salida ≠ 0**.

Cada código `E_*` tiene una sola fila (`redes_core::error::ErrorCode`, F15-06): el código de
salida del sobre y el de `redes esquema` (`codigos_error`, filas `[código, descripción, salida]`)
salen de ella, así que no pueden diferir. Un archivo que no se puede leer o escribir da
`E_IO_NOT_FOUND` si no existe, `E_IO_PERMISSION` si el sistema niega el permiso (en Windows, también
al leer una carpeta como si fuera un archivo) y `E_IO_FALLO` en otro caso (disco lleno, ruta
inválida, archivo en uso); los tres salen con 7.

**Un solo escritor por `.redes`** (D147, C4). Toda orden que abre un proyecto lo retiene desde antes
de abrirlo hasta después de guardar (o de decidir que no guarda), así que dos órdenes lanzadas a la
vez sobre el mismo `.redes` se siguen una a otra y ninguna pierde lo que guardó la otra; con
`--dry-run` no se retiene (no se escribe). La que llega mientras otra trabaja espera sin imprimir
nada distinto de su sobre final; si el mismo dueño retiene el `.redes` más de 10 s (una orden larga:
`hornear`, `exportar blender`, una topografía grande), termina con `E_IO_BLOQUEADO` (salida 7),
nombra el archivo de cerrojo y pide volver a correr la orden. El cerrojo es del sistema operativo:
si el proceso que lo tenía muere, el siguiente lo toma al instante. Junto al `.redes` quedan
`<x>.redes.cerrojo` (vacío, no se borra) y, mientras alguien lo retiene, `<x>.redes.cerrojo-dueno`
(solo el número de proceso y un contador, sin nombre de usuario: D2); en un repositorio git conviene ignorarlos (`*.redes.cerrojo`, `*.redes.cerrojo-dueno`). Al guardar, si el `.redes` en disco ya no es la revisión que se
abrió, se rechaza con `E_PROJ_CAMBIO_EN_DISCO` (salida 5) y no se escribe ningún archivo; la pista
dice que se vuelva a correr la orden, que abrirá la revisión vigente.
Si el cerrojo no se puede tomar (una carpeta de solo lectura, una ruta de red sin bloqueos), solo
corre sin él una orden que no escribe nada: `validar`, `proyecto info`, `proyecto historial`, `proyecto rescate`, `objeto lista`,
`objeto ver`, `superficie listar`, `terreno aspecto` sin cambios, y `cantidades`, `perfil` y `acta` sin archivo de salida; responde con el
aviso `W_SIN_CERROJO` y el motivo. Una que guardaría el proyecto o escribiría un archivo (`vista`,
`exportar`, `biblioteca hornear`, `cantidades --csv`, `perfil`/`acta --salida`), aunque sea en otra
carpeta, falla con ese error antes de escribir nada (C4-R3). Un `.redes` retenido por otro no
cuenta: se espera como arriba. Con `-p` a un
proyecto que no existe sale `E_IO_NOT_FOUND` sin crear ninguna carpeta ni cerrojo (C4-R1).

`redes esquema` también lista cada orden que corre (`comandos`, con sus `argumentos`: nombre,
requerido y ayuda), las opciones globales (`opciones_globales`) y todos los avisos `W_*`, que salen
con 0. Una prueba de contrato con el binario real (F15-16) vigila que coincida con el `-h` de cada
orden y con todo código que el programa puede emitir. La ayuda (`--help`) de las órdenes de revisión
nombra los códigos con que se niegan (`proyecto aprobar`: `E_STATE_PENDING` y `E_STATE_OBSERVED`;
`objeto aprobar` y `objeto reabrir`: `E_STATE_OBS_ABIERTAS`; `importar reimportar`:
`E_STATE_BAJAS_CON_REVISION`), y otra prueba (F18-11) provoca cada negativa con el binario y
exige que su ayuda la nombre; todo código que nombre una ayuda está en `codigos_error`.

**Ficha de una familia** (F20-09), sin proyecto:

```powershell
redes ficha saneamiento.pozo inspeccion --pretty   # ruta y estado de la ficha
redes ficha saneamiento.reactor                    # la ficha de toda la familia
redes ficha agua.tanque contacto --fichas C:\otra\carpeta\fichas
```

`data.ficha` trae `archivo`, `ruta`, `estado` (`borrador`, `aprobada por el consejo` o `aprobada
por el usuario`, leído de la cabecera de la ficha) y `estado_cabecera` (la celda tal cual);
`data.estado` es `sin ficha` y `data.ficha` es `null` si ninguna cubre ese subtipo (con `ok:true`).
`data.fichas_de_la_familia` lista cada ficha de la familia y sus subtipos. Familia o subtipo que
no están en el registro: `E_ARG_INVALID` (código 2); sin la carpeta o sin su `indice.json`:
`E_IO_NOT_FOUND`. La carpeta se busca junto al ejecutable y en la carpeta actual y sus padres
(`docs/familias/fichas/`), o se da con `--fichas`.

### 5.1 Proyecto

```powershell
redes proyecto nuevo --nombre "Alcantarillado Norte" --crs EPSG:32717 --salida norte.redes
redes proyecto demo --salida la-esperanza.redes
redes proyecto info --pretty
redes proyecto historial --codigo VL-111   # el journal, la más nueva primero (--limite N, 100 por omisión)
redes proyecto rescate          # el rescate que dejó la app junto al .redes, sin tocarlo
# proyecto info: capas {agua, comun, saneamiento} = la lista «Capas» de la app;
# terreno.nodos_malla = «de ellos, nodos de malla» del inspector (null si el terreno no viene de una malla)
redes proyecto aprobar          # falla si quedan objetos pendientes (E_STATE_PENDING) u observados, con observaciones abiertas (E_STATE_OBSERVED)
```

Resolución del proyecto: `--project` / `-p` → `$REDES_PROJECT` → el primer `*.redes` de la
carpeta o de sus padres.

**Historial del proyecto: `proyecto historial [--codigo X] [--limite N]`** (Paridad CLI–app,
`command` `proyecto.historial`). Lista las entradas del journal, la más nueva primero, sin cambiar
nada; corre sin cerrojo (`W_SIN_CERROJO`, D147):

```json
{ "codigo": "VL-111", "total": 1, "truncado": false,
  "entradas": [ { "revision": 32, "cuando": "2026-12-17T09:25:15Z", "usuario": null,
                  "op": "observar",
                  "comando": { "op": "observar", "codigo": "VL-111", "texto": "Revisar la cota" } } ] }
```

- `comando` es el comando tal como lo guarda el journal: se pega tal cual en un lote
  `redes.comandos/1` y `aplicar --comandos` hace lo mismo que la orden que lo anotó (§ Lotes).
  `usuario` es `null` si el journal no lo anotó (D2); `cuando`, `null` si no trae fecha. Las rutas
  que cita un comando salen como texto: nunca se abren.
- `--codigo X`: solo los cambios de revisión de ese objeto (aprobar, observar, cerrar una
  observación, reabrir, fijar su elemento), los mismos y en el mismo orden que la sección
  «Historial» de su ficha en la app (que muestra las 6 más nuevas: `--limite 6`). Lee solo el
  journal: un código que ya no está en el proyecto lista sus entradas; uno sin cambios da la lista
  vacía con `ok:true`. El código no distingue mayúsculas, como el resto de la CLI (D11):
  `--codigo vl-111` da lo mismo que `--codigo VL-111`. Si el objeto está vivo, `data.codigo` es su
  código tal como está en el proyecto (`VL-111`, como `objeto ver`) y las entradas son las del
  inspector; si ya no está, `data.codigo` es lo tecleado y se buscan en el journal sin distinguir
  mayúsculas. Un código que ni está vivo ni aparece en el journal (mal tecleado) da también la lista
  vacía con `ok:true`, y el aviso `W_HISTORIAL_CODIGO_DESCONOCIDO` con la pista de buscarlo con
  `objeto lista`.
- `--limite N` (100 por omisión): las N más nuevas; `total` cuenta todas las que corresponden y
  `truncado` dice si quedaron fuera. `--limite 0` o negativo: `E_ARG_INVALID` (código 2).

**Rescate de la app: `proyecto rescate`** (Paridad CLI–app, `command` `proyecto.rescate`, D148).
Dice si hay un rescate junto al `.redes` abierto (`<nombre del .redes>.rescate`, la ruta sale del
`.redes`: no hay opción para darla), de qué revisión partió, la del `.redes`, si la app lo
ofrecería para **Recuperar** y qué cambia por objeto frente al `.redes`, con la forma de
`proyecto diff` (`a` es el `.redes`, `b` el rescate; tolerancias por omisión). Solo lee: nunca lo
carga en el proyecto, ni lo borra, ni lo cambia; corre sin cerrojo (`W_SIN_CERROJO`, D147):

```json
{ "existe": true, "archivo": "C:\\obra\\p.redes.rescate",
  "revision_base": 0, "revision_redes": 0, "recuperable": true, "cambios": 2,
  "diferencias": { "a": { "archivo": "C:\\obra\\p.redes", "nombre": "Redes La Esperanza", "revision": 0 },
                   "b": { "archivo": "C:\\obra\\p.redes.rescate", "nombre": "Redes La Esperanza", "revision": 2 },
                   "resumen": { "altas": 0, "bajas": 0, "modificados": 2, "cambios_revision": 3, … },
                   "altas": [], "bajas": [], "modificados": [ … ] } }
```

- `recuperable` es la regla de la ventana: el rescate partió de la revisión que el `.redes` tiene
  en disco (`revision_base` = `revision_redes`). Si alguien guardó después, `false`: la app lo
  ofrece solo para Conservar o Descartar. `cambios` cuenta las revisiones que lleva sobre su base.
- Sin rescate: `existe:false`, `ok:true`, `revision_base`, `cambios` y `diferencias` en `null`.
- Uno que no se puede leer falla con el código que da leerlo, el mismo que abrir un `.redes`
  dañado (`E_FMT_PARSE`, `E_PROJ_SCHEMA`…), salida distinta de 0; el archivo queda como estaba.

### 5.2 Importar

```powershell
# El contrato de la skill: todo lo que viene de otra aplicación entra así (D5)
redes importar plan --archivo plan.json

# La vuelta del DXF que exportó Redes (capa REDES_INFO)
redes importar dxf --archivo plano-devuelto.dxf

# Topografía de levantamiento redes.topografia/1 (la escribe la skill, D18)
redes importar topografia --archivo topografia.json

# Catálogo del fabricante redes.catalogo/1 para una red (D22)
redes importar catalogo --archivo pvc.catalogo.json --red agua
```

**Sistema de coordenadas (F12-13, F17-12, F21-10, D25).** El proyecto está en un CRS proyectado
en metros: un código EPSG de la tabla, una cadena PROJ o un WKT 1. La tabla (`redes esquema` →
`crs.admitidos`):

| Datum | Geográfico | Proyectados |
|---|---|---|
| WGS 84 | 4326 | UTM norte 32601–32660, sur 32701–32760 |
| SIRGAS 2000 | 4674 | UTM 31965–31976 (11N–22N), 31977–31985 (17S–25S) |
| SIRGAS 1995 | 4170 | 31992 (UTM 17S) |
| MAGNA-SIRGAS | 4686 | 3114–3118 (orígenes Oeste Oeste, Oeste, Bogotá, Este Central, Este) |
| MAGNA-SIRGAS 2018 | 20046 | 9377 (Origen-Nacional), 11114–11118 (los cinco orígenes) |
| PSAD56 | 4248 | UTM 24817–24821 (17N–21N), 24877–24882 (17S–22S) |

Otro código da `E_CRS` con esa lista. Lo que no tiene código (TMQ y otras transversas locales)
entra como cadena PROJ (`+proj=tmerc … +datum=WGS84` o `+ellps=… +towgs84=…`) o WKT, con la
definición completa que da el usuario (D25: sus parámetros aún no están verificados contra EMAAP-Q
o el IGM). `proyecto nuevo` **exige** `--crs` con un CRS proyectado: sin él da `E_CRS` y no escribe
nada; Redes nunca supone EPSG:32717 ni otro. SIRGAS-ECU no tiene código EPSG: se confirma con
quien hizo la entrega antes de declararlo como 31977.

El plan **declara** su CRS en `proyecto.crs`, la topografía en `crs`, el DXF de Redes lo lleva en
`REDES_INFO` (`REDES|1|CRS|`); si el archivo no lo dice, `--crs` en `importar plan|topografia|dxf`
(y `reimportar`). Redes **reproyecta una vez al importar** al CRS del proyecto y guarda en
`fuentes` el CRS de la entrega y la transformación usada (`proyecto info`, `reproyeccion` en el
sobre); las cotas no cambian. De cada entrega, `fuentes`, `catalogos` y el journal guardan solo el
nombre del archivo, nunca la carpeta de la que se leyó (D86): un `.redes` se comparte sin
enseñar `C:\Users\…`; qué entrega fue lo dice su huella (`bytes` y `blake3`). Los datums SIRGAS y MAGNA pasan a WGS 84 por las transformaciones
nulas de EPSG (1 m). **PSAD56 exige la transformación** (`proyecto.transformacion`,
`transformacion` o `--transformacion`): EPSG:3990 o 3971 (IGM Ecuador, 7 parámetros, 5 m),
1206 (DMA Ecuador, 7 m), 1208 (Perú, 16 m), 1205 (Colombia, 26 m) o 1201 (media, 42 m). Sin ella,
`E_CRS` con las opciones: Redes no elige. Un `+towgs84`/`TOWGS84` que declara el usuario no tiene
exactitud publicada: `reproyeccion` lo dice («exactitud no publicada», RD-T9) y no suma una
exactitud parcial con los demás pasos. El cambio de datum se hace a **altura elipsoidal 0**
(RD-T11): las cotas conservan su datum vertical y no entran en la transformación. Medido con el
propio `crs.rs` en un punto a 3000 m de los Andes ecuatorianos (PSAD56 / UTM 17S → WGS 84 / UTM
17S, E 722 000, N 9 680 000): 0,013 m con EPSG:3990 y 0,21 m con EPSG:1206, dentro de sus 5 m y
7 m publicados; las transformaciones nulas de SIRGAS no mueven nada. Coordenadas en grados entran si se declaran con un CRS
geográfico (`e` = longitud, `n` = latitud). Devuelven `E_CRS` sin tocar el proyecto: CRS ausente,
ilegible o fuera de la tabla; grados bajo un CRS proyectado (|E| ≤ 180 y |N| ≤ 90) o metros bajo
uno geográfico; PSAD56 sin transformación o una transformación que sobra; `crs` del archivo y
`--crs` distintos; la `malla` de una topografía en otro CRS que el del proyecto. Un proyecto vacío
adopta el CRS proyectado de la primera entrega (se avisa); uno con contenido nunca lo cambia.

**Época de las coordenadas (RD-T10).** Los marcos SIRGAS se mueven con la placa unos centímetros
al año: dos levantamientos del mismo punto en épocas distintas no dan las mismas coordenadas. La
entrega declara su época en año decimal (`proyecto.epoca` del plan, `epoca` de la topografía, p. ej.
`2016.43`) o con `--epoca` en `importar plan|dxf|topografia|ortofoto`; queda en `fuentes[].epoca`.
Una entrega con otra época que otra del proyecto **entra** con `W_EPOCA_DISTINTA` (una por cada
época distinta, con sus archivos): Redes no traslada coordenadas entre épocas (no tiene el modelo
de velocidades), así que las lleva a la misma época quien hizo la entrega, si a la escala del
proyecto importa. Una entrega sin época no se compara. Archivo y `--epoca` distintos, o una época
fuera de 1900–2200, dan `E_CRS`. El DXF propio la lleva en `REDES_INFO` (`REDES|1|EPOCA|2016.43`)
cuando todas las entregas que declaran época coinciden, así que la ida y vuelta no la pide; con dos
épocas distintas no escribe ninguna (RD-T10b, D83). Una nube LAS la declara si su WKT 2 es
`COORDINATEMETADATA[<crs>,EPOCH[2016.43]]`; el `FRAMEEPOCH` de un datum dinámico no es la época de
las coordenadas y no se lee.

```powershell
redes -p norte.redes importar plan --archivo catastro-psad56.json --crs EPSG:24877 --transformacion EPSG:3990
redes -p norte.redes exportar geojson --salida red-wgs84.geojson --crs EPSG:4326
redes -p norte.redes exportar dxf --salida red-psad56.dxf --crs EPSG:24877 --transformacion EPSG:3990
```

`exportar dxf` admite solo CRS proyectados; `exportar geojson` también geográficos (las
longitudes y los datos siguen en metros del proyecto). El inspector de un nodo muestra E, N y su
latitud y longitud en el datum del proyecto. El primer plan, DXF o topografía que entra en un
proyecto vacío fija también el **origen local** en el centro de lo importado (MAM-1176): la vista
resta ese origen en `f64` antes de bajar a `f32`. Las importaciones siguientes no lo mueven.

**Datum vertical (F17-12).** Plan (`proyecto.datum_vertical`) y topografía (`datum_vertical`)
dicen de qué superficie se miden las cotas: `egm2008`, `egm96`, `elipsoidal`, `nivelacion_igm` (red
nacional de nivelación del IGM de Ecuador, mareógrafo de La Libertad, D29) o `no_declarado`; `redes
esquema` los lista en `datums_verticales`.
`proyecto info` lo muestra con el terreno (`terreno.datum_vertical`) y el de la red
(`datum_vertical_red`); la app, en el inspector del proyecto. Dos datums declarados distintos
(plan en EGM2008 y levantamiento elipsoidal) dan `E_DATUM` (código 1) sin tocar el proyecto: Redes
no convierte. Uno no declarado frente a uno declarado entra con aviso. Entre superficies
(`--superficie`, F21-07) no se rechaza: una superficie con otro datum que otra del proyecto, o sin
datum frente a una que lo declara, entra con `W_DATUM_SUPERFICIES` (uno por cada otra superficie;
RD-T1), porque cada una se dibuja con sus cotas, pero las de las dos no casan entre sí.

**Área de uso del CRS (RD-T4, D37).** Un plan, una topografía o una ortofoto en una zona UTM de la
tabla cuyas coordenadas caen fuera del área de uso de EPSG de esa zona (su franja de 6° y su
hemisferio), con una zona vecina de margen al oeste, al este y al otro lado del ecuador, da
`E_CRS_FUERA_DE_AREA` (código 1) sin tocar el proyecto: son números de otra zona o del otro
hemisferio (17N declarada como 17S). El margen deja entrar Ecuador continental entero en 17S.

**Cotas imposibles (RD-T3).** Una cota de más de 100 000 m en valor absoluto en un punto que entra al
TIN, en un nodo de la malla que no es `sin_dato` o en una nube LAS da `E_TOPO_COTA` (código 3): es
un «sin dato» sin declarar o una unidad equivocada, y no se recorta. El `sin_dato` de la malla se
compara con tolerancia relativa (una millonésima): −9999,0001 con `sin_dato: -9999` es sin dato.

**Topografía (F17-11, D18).** El levantamiento (PNEZD de estación total, DXF, LandXML, MDT) lo
traduce un agente con `skills/redes-ingesta/references/topografia.md`, que clasifica cada punto
por su descripción (`terreno`, `quiebre`, `contorno`, `excluido`) y arma las líneas de quiebre, el
contorno y los huecos. `importar topografia` valida (números únicos, coincidentes con otra cota,
referencias, polígonos que se cortan, quiebres que se cruzan: códigos `E_TOPO_*`), triangula con
Delaunay restringido y guarda número, descripción y clase de cada punto. Fuera del contorno y en
los huecos no hay cota. El sobre trae además un bloque `calidad` (F21-04) con avisos que no
fallan (`ok: true`): `W_TOPO_DUPLICADOS` (puntos repetidos), `W_TOPO_CASI_COINCIDENTES` (a
menos de `--tolerancia-planta`, 5 cm, con otra cota), `W_TOPO_TRIANGULOS_LARGOS` (lado de más de
`--lado-max`, 50 m: zonas escasas), `W_TOPO_ESPIGAS` (un vértice `--espiga`, 2 m, por encima o
por debajo de todos sus vecinos), `W_TOPO_QUIEBRE_FUERA` (quiebre sin superficie debajo) y
`W_TOPO_ZONAS_SIN_PUNTOS` (celdas de `--celda-densidad`, 100 m, sin ningún punto), cada uno con
la cuenta y las 10 primeras ubicaciones (E, N, cota y números de punto) en `details`, y la
densidad en puntos por hectárea (mínima, mediana y máxima). Redes no corrige nada: la skill
enseña a leerlos y a preguntar. `reimportar` hace lo mismo si el plan trae `terreno`.

**Curvas de nivel como entrada (F21-08).** Si el terreno solo existe como curvas (un DXF de Civil 3D
con maestras e intermedias), el agente las traduce con `skills/redes-ingesta/references/curvas.md`:
cada vértice un punto `quiebre` a la cota de la curva, densificado a ≤ 5 m, y una línea de quiebre
por curva; pregunta el intervalo y las curvas sin cota. En los codos de las curvas Delaunay deja
triángulos planos (tres puntos de la misma curva): `calidad.terrazas` y `W_TOPO_TERRAZAS` dan
cuántos y dónde (las 10 de más área). Si el usuario lo pide, `--sin-terrazas` voltea esas aristas
hacia la curva vecina cuando se puede, sin mover ni añadir puntos ni tocar las curvas; cambia la
interpolación entre curvas, y por eso el sobre lo dice (`topografia.sin_terrazas`) y el `.redes`
lo guarda en `fuentes[].triangulacion`:

```
redes -p obra.redes importar topografia --archivo curvas.topografia.json --sin-terrazas
```

Un plan con `terreno` de curvas admite lo mismo al importarlo y al reimportarlo (F21-08c): el
volteo se hace antes de que los nodos sin `cota_terreno` la lean del TIN, el sobre lo dice en
`sin_terrazas` (`importar plan`) o en `importacion.sin_terrazas` (`reimportar`), `calidad` cuenta
lo que queda plano y el comando del journal guarda `sin_terrazas: true`:

```
redes -p obra.redes importar reimportar --archivo entrega-2.json --sin-terrazas
```

Lo que sigue plano (dentro de la curva más alta o la más baja) solo lo arregla una cota puntual
del origen.

El antiguo `importar terreno` ya no existe: leía las tres primeras
columnas como E, N, Z y un PNEZD entraba con el número de punto como E sin aviso. Un MDT en
rejilla entra como `malla`; ejemplo real: `demo/topografia/guamote-glo30.topografia.json`
(Copernicus GLO-30, EGM2008, con su atribución en el `LEEME.md`), el terreno de
`redes proyecto cadena` (docs/familias/F17-09-ejemplo-real.md). Una malla **sola** (sin `puntos`)
se triangula celda a celda con dos triángulos por celda y la diagonal noroeste–sureste, sin
Delaunay, y sin triángulos sobre los nodos `sin_dato` (sus celdas quedan sin cota); el sobre lo
dice en `triangulacion_malla`. Acepta hasta 16 M nodos (F21-06d).

**Nubes LAS (F21-06d).** Una nube LiDAR o fotogramétrica **ya clasificada** entra directa:

```powershell
redes -p obra.redes importar topografia --archivo vuelo.las
redes -p obra.redes importar topografia --archivo vuelo.las --crs EPSG:32717 --datum-vertical egm2008
redes -p obra.redes importar topografia --archivo vuelo.las --clases 2,9 --paso 1
```

Lee LAS 1.2, 1.3 y 1.4 (estándar ASPRS, formatos de punto 0 a 10). Entran los puntos de
`--clases` (2, suelo, por omisión) que no estén marcados como retenidos (*withheld*); cada uno con
su número de registro en el archivo y la descripción `LAS clase 2 (suelo)`. **Redes no clasifica**:
una nube sin puntos de esas clases da `E_LAS_SIN_CLASES` con las clases que trae. El CRS sale del
WKT o de las claves GeoTIFF de la nube, si no de `--crs` (los dos distintos → `E_CRS`), y el datum
vertical del WKT compuesto o de la clave vertical (3855 egm2008, 5773 egm96), si no de
`--datum-vertical`. `--paso <m>` aligera **solo si se pide**: conserva el punto más cercano al
centro de cada celda (RD-T5; con `--paso-mas-bajo`, el más bajo, la regla de `lasthin` para
suelo, que arrastra la superficie hacia abajo si la clase de suelo trae ruido bajo) y queda en el
sobre (`topografia.las.aligerado`, con la regla) y en `fuentes[].aligerado`. Los puntos con la
bandera de **solape** (*overlap*, LAS 1.4, formatos 6 a 10) se conservan y el sobre los cuenta
(`topografia.las.solape`); `--sin-solape` deja fuera los de las clases pedidas
(`solape_excluidos`, también en `fuentes[].aligerado`) (RD-T6). El sobre trae
`topografia.las` con los puntos por clase, conservados, descartados, retenidos, de solape, límites
y de dónde salieron CRS y datum. LAZ (comprimido) da `E_LAS_LAZ`: descomprímalo antes (`pdal translate
vuelo.laz vuelo.las` o `laszip -i vuelo.laz -o vuelo.las`). Otra versión o formato:
`E_LAS_FORMATO`. `--clases`, `--paso`, `--paso-mas-bajo`, `--sin-solape` y `--datum-vertical` con un `redes.topografia/1` →
`E_ARG_INVALID`. Cifras de 5 M puntos de suelo y de una malla de 4 M nodos en docs/21 §4.27.

**Terreno junto al proyecto (F21-06).** Los puntos, triángulos y el levantamiento no van dentro
del `.redes`: van en `<nombre>.<hash>.redes-terreno`, a su lado, y la pirámide de teselas que usa
la vista en `<nombre>.<hash>.redes-teselas` (docs/16). **Para copiar o mandar un proyecto, copie
también esos archivos**; sin el del terreno el proyecto no abre (`E_TIN_INVALIDO: falta el archivo
del terreno`). `importar topografia` lee el archivo en streaming y construye la pirámide; acepta
hasta 50 millones de puntos de TIN (más: `E_TOPO_GRANDE`). En la vista GPU el terreno se dibuja por
teselas que elige la cámara (más detalle cerca, menos lejos); al acercarse o girar, las teselas
nuevas llegan en unos pocos frames y mientras tanto se ve una versión más gruesa del mismo
sitio. Mientras la pirámide de un terreno grande se construye (la primera apertura sin
`.redes-teselas`) el pase 3D muestra la red sin terreno.

**Varias superficies (F21-07).** Un proyecto puede tener varias superficies de terreno con nombre
(por ejemplo «existente» y «proyectada»), cada una con su archivo junto al `.redes`:

```powershell
redes -p obra.redes importar topografia --archivo existente.json --superficie existente
redes -p obra.redes importar topografia --archivo proyectada.json --superficie proyectada
redes -p obra.redes importar topografia --archivo relleno.json --superficie existente --agregar
redes -p obra.redes superficie listar
redes -p obra.redes superficie referencia proyectada
redes -p obra.redes superficie quitar proyectada
```

La primera es la **de referencia**: la que leen las cotas del terreno, `validar` (recubrimiento y
profundidad), la rasante del perfil, el sombreado, las curvas, la densidad y la ortofoto. Sin
`--superficie`, `importar topografia` reemplaza la de referencia. `--agregar` suma los puntos a los
que ya tenía la superficie y la retriangula (no con mallas ni con dos contornos:
`E_SUPERFICIE_AGREGAR`; un número de punto repetido es `E_TOPO_PUNTO`). Si se quita la de
referencia y quedan varias, ninguna lo es hasta que se elija (`W_SUPERFICIE_SIN_REFERENCIA` en
`validar` y `perfil`; importar sin `--superficie` da `E_SUPERFICIE_AMBIGUA`). El perfil
(`redes perfil` y el panel de la app) dibuja una línea por cada otra superficie, con leyenda. En la
app, **Terreno → Superficies** las lista: cada otra superficie se ve translúcida en su color,
«Visible/Oculta» la muestra u oculta (solo la vista) y «Referencia» la elige: cambia el proyecto
con el mismo comando que `redes superficie referencia` (`elegir_superficie_referencia`), queda en
el journal y **Deshacer** devuelve la anterior (F15-14c).
Las superficies visibles se reparten el presupuesto de la GPU de una sola. Redes no compara
superficies: no calcula diferencias, volúmenes, corte ni relleno (D4).

**Aspecto del terreno: `terreno aspecto`** (Paridad CLI–app, `command` `terreno.aspecto`). Lee y
cambia el aspecto del terreno que se guarda en el `.redes` (`vista_terreno`), lo mismo que los chips
de la pestaña Terreno de la app (§3, «Aspecto del terreno» y siguientes). Es solo presentación: no
cambia ninguna cota (D21).

```powershell
redes -p obra.redes terreno aspecto                        # lo lee entero; no cambia nada
redes -p obra.redes terreno aspecto --curvas si            # enciende las curvas, como el chip
redes -p obra.redes terreno aspecto --rampa grises --rampa-min 2400 --rampa-max auto
redes -p obra.redes --dry-run terreno aspecto --densidad si --densidad-lado-max 30
```

```json
{ "aspecto": { "sombreado": true, "luz_azimut_grados": 315.0, "luz_altura_grados": 45.0,
               "rampa": "hipsometrica", "rampa_cota_min": "auto", "rampa_cota_max": "auto",
               "rampa_opacidad": 1.0,
               "curvas": { "visibles": true, "intervalo_m": 1.0, "maestra_cada": 5, "rotulos": true },
               "densidad": { "visible": false, "lado_max_m": 50.0 },
               "ortofoto": { "mostrar": true, "opacidad": 1.0, "sombreado": false },
               "suavizado": false },
  "densidad": { "lado_max_m": 50.0, "triangulos_largos": 0 },
  "cambiado": true, "dry_run": false, "guardado": true }
```

- `data.aspecto` trae todos los ajustes con los nombres de `vista_terreno`, también los que están por
  omisión (que el `.redes` no escribe); una cota de la rampa que sigue al terreno es `"auto"`.
  `data.densidad` es lo que dice la leyenda de la capa Densidad: el umbral y cuántos triángulos del
  TIN levantado de la superficie de referencia lo superan (`null` sin terreno), esté la capa
  encendida o no.
- Opciones, cada una con su campo: `--sombreado si|no`, `--luz-azimut` (grados, de 0 a menos de
  360), `--luz-altura` (de 5 a 90), `--rampa sin|hipsometrica|verde-ocre|grises`, `--rampa-min` y
  `--rampa-max` (cota en m, o `auto`), `--rampa-opacidad` (de 0 a 1), `--curvas si|no`,
  `--curvas-intervalo` (m, 0.1 o más), `--curvas-maestra-cada` (de 1 a 100), `--curvas-rotulos
  si|no`, `--densidad si|no`, `--densidad-lado-max` (m, mayor que 0), `--ortofoto si|no`,
  `--ortofoto-opacidad` (de 0 a 1), `--ortofoto-sombreado si|no` y `--suavizado si|no`.
- Con opciones parte del aspecto vigente y cambia solo lo pedido. Si el resultado difiere, aplica un
  solo `aspecto_terreno` por el canal de cambios (una entrada del journal, la revisión sube en 1) y
  lo guarda; si no, `cambiado:false` y no escribe nada. `--dry-run` devuelve el aspecto que quedaría,
  sin guardar. Para cambiar un ajuste ya no hace falta un lote con el `vista_terreno` entero (§5.3.2).
- Los rangos son los mismos con que Redes sanea un `vista_terreno` leído del `.redes`, pero aquí lo
  que queda fuera se **rechaza**, no se recorta: NaN, `--rampa-opacidad 1.5`, `--curvas-intervalo
  0`, una rampa que no existe o `--rampa-min` mayor que `--rampa-max` dan `E_ARG_INVALID` (código 2)
  con el rango admitido en la pista, y nada cambia. Lo que se rechaza es solo lo pedido: un número
  del `.redes` fuera de rango (un azimut `-1e-14` o `360` escrito a mano) se lee saneado (0) y
  no impide leer ni cambiar otro ajuste. Un `si|no` mal escrito es un error de uso
  (código 2, sin sobre). Sin cambios corre sin cerrojo (`W_SIN_CERROJO`); un cambio, no.

**Ortofoto (F21-03).** `redes importar ortofoto foto.png --crs EPSG:32717` (o `foto.jpg`, o un
GeoTIFF `vuelo.tif`, que trae su georreferencia y a veces su CRS). La georreferencia sale del world
file junto a la imagen (`.pgw`, `.jgw`, `.tfw`, `.wld`) o de `--world`; sin ella,
`E_ORTOFOTO_GEORREF`. El CRS se declara siempre (`--crs`, o el EPSG del GeoTIFF): sin él, `E_CRS`;
nunca se supone. Si viene en otro CRS o girada se remuestrea al CRS del proyecto (el sobre dice el
error, centésimas de píxel); si la reproyección no la mueve ni 0,01 px (foto en WGS 84 / UTM 17S
sobre un proyecto SIRGAS 2000 / UTM 17S), entra tal cual y `remuestreo` dice «ninguno» con el
desplazamiento medido (F21-03g). Un GeoTIFF con la etiqueta `GDAL_NODATA` deja **transparentes** los
píxeles cuyas bandas de color valen todas ese valor (el borde negro de una hoja): no son suelo
oscuro, son falta de imagen; el sobre da el valor (`sin_dato`) y cuántos píxeles (`px_sin_dato`), y
un valor que no es un número da `E_ORTOFOTO` (RD-T7). El sobre (`data.ortofoto`) da tamaño, m/px, extensión, niveles,
cobertura del terreno y puntos de la red fuera, con `W_ORTOFOTO_NO_CUBRE_TERRENO`,
`W_ORTOFOTO_NO_CUBRE_RED` o `W_ORTOFOTO_SIN_TERRENO`. Hasta 600 millones de píxeles
(`E_ORTOFOTO_GRANDE`). PNG y TIFF de 16 bits por canal entran llevados a 8 a escala completa
(valor / 257, sin estirar: una de 12 bits útiles se ve oscura y se estira en origen con
`gdal_translate -ot Byte -scale`), y el GeoTIFF YCbCr con compresión JPEG de GDAL entra pasado a
RGB; `formato_origen` dice la conversión (RD-T8, D70). Otro YCbCr da `E_ORTOFOTO` con la orden
`gdal_translate -co PHOTOMETRIC=RGB`. ECW y JPEG 2000 se convierten antes con GDAL
(`skills/redes-ingesta/references/ortofoto.md`). La foto va en `<nombre>.<hash>.redes-ortofoto`
junto al `.redes`: **cópielo también**; sin él el proyecto abre sin foto y `proyecto info` →
`ortofoto.problema` lo dice. Para ver la demo con una foto **sintética**: `redes proyecto cadena
--salida cadena.redes --ortofoto-sintetica 0.5`.

**Catálogo del fabricante (F20-00a, D22).** Las medidas de tubos y accesorios (diámetros
exterior e interior, espesor, SDR, serie S, PN, longitud de tubo, juntas, deflexión admisible por
junta, radio mínimo de curvatura; codos con su ángulo, tees, uniones con sus bocas y cotas de
inserción) son dato del fabricante que elige el ingeniero. Un agente copia la ficha técnica a
`redes.catalogo/1` y `importar catalogo --red agua|saneamiento` la valida **sin inventar**: un
campo ausente es `E_CATALOGO_FALTA` y el mensaje dice cuál y en qué fila («tubos[9] (DN 110, S 16
(0,80 MPa)): falta `espesor_mm`»); lo que la ficha no publica se declara `no_publicado` (o
`no_aplica`) y se informa en `sin_dato`; números incoherentes (no positivos, interior que no cabe
en el exterior, un tee sin tres bocas) o fuera de las listas cerradas son `E_CATALOGO_VALOR`, y
dos filas con el mismo DN y clase, `E_CATALOGO_DUPLICADO`. El proyecto guarda el catálogo entero
por **red y material** (otro de la misma red y material lo reemplaza, con aviso) y lo anota en
`fuentes`; `proyecto info` lo lista en `catalogos`. El radio de curvatura se guarda como lo
publica la ficha: metros o `{"veces_de": 25}`. Si la ficha publica la densidad del material, va
en `densidad` (opcional: `{"valor": 1.4, "unidad": "t/m3", "referencia": "p. 2"}`, `t/m3` o
`kg/m3`) y pesa el despiece de las piezas horneadas con el catálogo (F15-11c). Ejemplos con valores publicados y su página en
`demo/catalogos/` (PVC Plastigama E/C, PEAD Pavco Wavin NTP ISO 4427-2). La ficha la traduce un agente con
la skill `skills/redes-catalogo` (F20-00b).

**Juntas, bridas y pernos (F24-25a, D106, D116).** Si la ficha los publica, cada tubo puede llevar
la forma de su junta (`insercion`, `campana`, `anillo`) y el catálogo una lista `bridas` por DN y
taladrado (`"EN 1092-1 PN 10"`): número, diámetro y largo de pernos, tuercas y arandelas por perno,
círculo de pernos, Ø de agujeros y de brida, empaque y cara a cara. Cada dato es
`{"valor": 8, "unidad": "u", "referencia": "tabla 5, p. 12"}` (longitudes en `mm`, conteos en
`u`; `material` opcional). Son opcionales: sin ellos el catálogo vale igual y esas piezas salen «—».
Un dato sin valor, sin unidad, en otra unidad o sin referencia es `E_FMT_CAMPO` con la fila y la
clave («bridas[0] (DN 150, EN 1092-1 PN 10): `numero_pernos` sin `unidad`»); un conteo no entero
o un valor ≤ 0, `E_CATALOGO_VALOR`. Redes no trae ninguna norma de bridas: la del usuario se copia
como **otro archivo** de catálogo con solo `bridas` (`tubos` y `accesorios` vacíos) y se importa
igual; queda junto al de la línea sin reemplazarlo, ningún tubo ni accesorio se busca en ella, y el
informe dice cuántas filas trae en `bridas` (`skills/redes-catalogo/references/contrato.md` §3.1).

**Catálogo por zona y por tramo; campos obligatorios (F20-00e).** No todos los tramos de una red
llevan el mismo material o fabricante, y la asignación la dice la entrega, nunca la app:

```powershell
redes -p x.redes importar catalogo --archivo pvc.catalogo.json  --red agua                      # red y material
redes -p x.redes importar catalogo --archivo pvc2.catalogo.json --red agua --zona "Barrio Alto" # zona del plan
redes -p x.redes importar catalogo --archivo pead.catalogo.json --red agua --tramos TB-07,AX-03 # tramos sueltos
```

La zona es un grupo con nombre que declara el plan en `zonas` (por `codigos` de tramos y
accesorios o por un `poligono` en planta: entra lo que tiene todo su trazado dentro;
`skills/redes-ingesta/references/plan.md` §2.5). Un tramo toma el catálogo **de su tramo**, si no
**el de su zona** y si no **el de su red y material**; un accesorio, igual. `--zona` con una zona
que el plan no declara, o `--tramos` con un código que no existe, es de otra red o declara otro
material, es `E_CATALOGO_ASIGNACION` y no se asigna nada; un tramo con otro material que su
catálogo de tramo, o en dos zonas con catálogo del mismo material, queda sin catálogo con el
motivo (no se elige). El inspector (sección «Catálogo del fabricante») dice qué catálogo usa cada
tramo y accesorio y por qué nivel (`tramo`, `zona «X»` o `red y material`); `proyecto info` lista
la asignación de cada catálogo y las zonas. Cada fila de tubo publica al menos el **espesor o el
diámetro interior**: los dos declarados `no_publicado` son `E_CATALOGO_FALTA`. Obligatorios con
valor: DN, clase, diámetro exterior, juntas y espesor o DI; en un accesorio, tipo, ángulo si es
codo, y DN y junta de cada boca. Admiten `no_publicado`/`no_aplica` (se ven `—`): longitud, SDR,
serie S, PN, deflexión de junta, radio de curvatura e inserción.

**Zonas completas (F20-00f).** El plan también puede **nombrar el catálogo**: cada zona con
`catalogos` (`[{"archivo": "cat/pvc.catalogo.json", "red": "agua"}]`, ruta relativa al plan; la
red se dice, no se adivina por el material) y cada tramo o accesorio con `catalogo` (ruta relativa;
su red es la de su familia o la de sus tramos). `importar plan` importa y asigna esos catálogos con
**las mismas reglas y errores** que `importar catalogo --zona X` y `--tramos A,B` (los objetos que
nombran el mismo archivo en la misma red comparten una asignación, como `--tramos A,B`); el
proyecto queda igual que importando el plan y luego la CLI. Un catálogo que falta o no vale hace
fallar **todo** el plan con su propio código (`E_IO_NOT_FOUND`, `E_CATALOGO_*`, `E_FMT_*`) y no se
importa nada. La salida dice cuántos `catalogos` asignó. Las zonas viajan en el DXF propio (capa
`REDES_INFO`, líneas `REDES|1|Z|{zona en JSON}`) y vuelven idénticas al reimportarlo. `validar`
informa, sin corregir (D6): `zona_catalogo_doble`, un tramo o accesorio en dos zonas con catálogo
del mismo material de su red (queda sin catálogo de zona hasta que la entrega diga cuál), y
`zona_borde`, un tramo que cruza el borde de una zona de polígono con parte del trazado dentro (no
es de la zona: la pertenencia sigue siendo «todo el trazado dentro»), con el punto del cruce para
ir a él. En el inspector, un valor que la fila declara sin publicar se lee «profundidad de
inserción: no publicada por el fabricante» (sin `—` delante) y, si la receta lo dibujó con su
tabla, «longitud de tubo: 6 m · sin especificación de fabricante (no publicada por el
fabricante)»; los dos en ámbar.

**Trazado flexible o rígido (F20-00d, D22).** Cada catálogo declara `trazado`: `flexible` (PEAD:
el tubo se curva con su `radio_curvatura_min` y no lleva codos) o `rigido` (PVC, hierro dúctil,
hormigón: gira con un codo del catálogo o con la deflexión de la junta). Lo dice la ficha o el
ingeniero, nunca el material. `redes validar` (regla `cambio_direccion`) revisa cada cambio de
dirección en planta (más de 0,5°) de los vértices de un tramo y de los accesorios (`comun.accesorio`)
con dos tramos, con el catálogo de cada tramo:

- **Flexible**: el radio dibujado es el del arco que pasa por el vértice y por los puntos a la
  distancia del tramo más corto en los dos lados (exacto para una curva dibujada como polilínea de
  cuerdas iguales); menor que el radio mínimo (metros, o `veces_de` × diámetro exterior de la fila)
  → hallazgo en m.
- **Rígido**: un codo del catálogo con el ángulo dibujado (a grados enteros, como lo hornea la
  receta, F20-00c) cubre el giro en un accesorio `codo`; si no, el giro debe caber en la
  `deflexion_junta_grados` de la fila (`no_aplica`: la junta no admite deflexión, 0°) → hallazgo en
  grados que dice si faltó el codo.
- **Codo y junta** (decisión del usuario, 29/11): en un codo sin fila a su ángulo se toma el codo
  del catálogo de sus DN con el ángulo más próximo; si la diferencia cabe en la mayor deflexión de
  junta de sus tramos (47° con un codo de 45° y 2° de junta), el giro está cubierto y sale un
  hallazgo `informativo` que lo dice (no es incumplimiento); si no cabe, hallazgo en grados con la
  diferencia; con la deflexión `no_publicado`, `no_evaluable` con la diferencia que quedó sin juzgar.
- Sin catálogo, sin fila (DN y clase), o con el valor necesario `no_publicado`: `no_evaluable` con
  el motivo; nunca se supone un radio ni una deflexión.
- **En 3D** (F20-14): el tubo horneado de un tramo de catálogo `flexible` sigue su trazado dibujado,
  curva en planta y escalón en perfil, con el radio que trae el diseño (nunca el del catálogo); el
  rígido, o un tramo sin catálogo, se tiende en tubos rectos de longitud comercial por la cuerda.
  Los tubos comerciales que curvan se dibujan sin la soldadura a tope.

Solo informa (D6): no añade codos ni cambia el trazado.

**Curvas verticales y giros en piezas (F20-12).** Si las cotas del tramo son dato (no
interpoladas para dibujar), el giro se mide en el espacio: un cambio de pendiente es un cambio de
dirección más y se juzga con las mismas reglas del catálogo; el mensaje separa «en planta X°,
vertical Y°». Además de los accesorios, se juzga el giro de los dos tubos de una **pieza recta con
bocas** (válvulas de compuerta, mariposa, retención y aire: su receta dibuja un cuerpo recto,
`recto` en `build_valve`/`build_air_valve`), que no gira nada. **No** se juzga el giro dentro de
una estructura cuya receta toma `conexiones` (pozo de inspección, cámaras, bocatoma,
desarenadores, unidades de planta): la receta dibuja una boca por tubo en cualquier azimut y el
giro ocurre dentro de la obra. La tabla está en `crates/redes-core/src/pieces.rs` y una prueba la
mantiene igual a las recetas. Un nodo que ninguna receta describe (p. ej. un pozo de caída, una
arqueta) no se juzga: queda como decisión abierta (A4 de docs/22).

**Piezas con las medidas del catálogo (F20-00c, D22).** `biblioteca hornear` con las recetas de
tubería, codo, tee y reducción toma cada medida de la fila del catálogo que le toca al objeto:

- **Tubo**: la fila de su red (familia `agua.*` o `saneamiento.*`), su `material` (escrito como
  quiera: «PVC», «Hierro dúctil» = `pvc`, `hierro_ductil`; no se supone nada más), su DN y su
  `clase_tuberia` (igual a la `clase` del catálogo, sin distinguir mayúsculas). Da diámetro
  exterior, interior, espesor, longitud de tubo y la junta si la fila lista una sola.
- **Accesorio**: la red de sus tramos, su `material`, su tipo (`codo`, `tee`, `reduccion`), los DN
  de sus bocas y, en un codo, el ángulo con que está dibujado (al paso de la receta). Da el ángulo
  y la cota de inserción de cada boca.

Sin catálogo, o sin fila que cuadre, la pieza se dibuja como en F17-04/F17-05 (diámetro interior o DN
y espesor del tramo, tablas de forma de la receta) y se rotula **«sin especificación de fabricante»**. Lo que la
fila declara `no_publicado`/`no_aplica` no se inventa: el valor queda `—` si la pieza se dibuja
sin él (el interior de un PEAD con exterior y espesor), o la receta usa su tabla de forma para
**ese valor** (longitud, junta, inserción) y lo rotula. Una junta que la receta no dibuja
(electrofusión, brida, mecánica, roscada) o una fila con varias juntas cuenta igual. La fuente se
ve en tres sitios: la salida de `hornear` (`especificacion.de_catalogo` y la lista
`sin_especificacion` con el motivo de cada objeto; con `--parametros`, `fuente` por juego, que a
mano siempre es «sin especificación de fabricante»), el manifiesto (`horneado.especificacion` y
`horneado.especificacion.<parámetro>`) junto con el `.blend` de revisión (propiedad
`redes_specification` de la escena y `redes_fuente` de cada parte), y el inspector de la app
(sección «Pieza horneada»: cada valor en español con su unidad y su fuente detrás —«diámetro
interior: 103.2 mm · catálogo», «longitud de tubo: 6 m · …», «ángulo: 45° · …», «profundidad de
inserción: a 63 mm, b 63 mm · …»—, en ámbar lo genérico, y al final la línea de fuente con
catálogo, documento, edición y tabla/página; los nombres internos de la receta no se muestran, F20-00e). Como la fuente es parámetro, el mismo tubo con dos
catálogos da dos piezas, cada una con sus medidas.

La app **no adivina** formatos ajenos. Un DXF de Civil 3D, un GeoJSON de un SIG, un `.inp` o un
Excel los adapta un agente con la skill `skills/redes-ingesta`, que escribe un `redes.plan/1`.
`importar dxf` con un DXF que no exportó Redes devuelve `E_FMT_NOT_REDES` (y uno vacío o
truncado, `E_FMT_PARSE`) sin tocar el proyecto.

Cada importación devuelve cuántos entraron, **por qué** se descartó el resto y qué datos
faltaban en lo que entró:

```json
{ "formato": "plan", "nodos": 24, "arcos": 20, "descartados": 0, "detalle_descartes": [],
  "avisos": 1, "detalle_avisos": ["arco C7: sin diametro_nominal (se muestra «—» y se dibuja como línea sin dato)"] }
```

**No se rellena nada (F12-03).** Lo que el plan no trae queda ausente: sin `cota_terreno` no se
usa la solera, sin `cota` (solera) no se pone «terreno − 1,5», la tapa (`cota_tapa`) no se copia
del terreno y sin `diametro_mm` no hay DN 200. El inspector y `objeto lista` muestran `—` (o
`null`) y la vista dibuja «sin dato»: un disco gris plano para el nodo sin altura y una línea gris
fina para el tramo sin cotas. Un tramo con cotas pero sin diámetro, o con Z sin `referencia_z`, es
una línea fina de su color a la cota declarada, y la leyenda de la vista («Tuberías como línea»),
el inspector (`referencia de Z`, `dibujo`) y `objeto lista` (`referencia_z`,
`dibujo_como_linea`) dicen por qué (D27). La única cota que se completa es la de terreno desde el TIN
del propio plan, y se avisa. Un nodo sin ninguna cota se descarta con motivo.

**Cota de implantación (F23-01, D96).** Una estructura puede traer en `datos` la cota de su
plataforma (`cota_implantacion`, m) y, si el diseño los da, `margen_implantacion` (m),
`talud_corte` y `talud_relleno` (H/V), cada una con su fuente. No es la `cota_terreno` ni la
solera, y nunca se copia de ellas. Otra unidad (`ft`, `%`…), un margen negativo o un talud ≤ 0
rechazan el plan entero con `E_FMT_CAMPO`, que nombra el nodo y la clave; en un tramo estas claves
se descartan con un aviso. Vuelven iguales del DXF de ida y vuelta y el inspector las muestra en
«Datos importados» con su fuente. Contrato: `skills/redes-ingesta/references/plan.md` §2.6.

**Piezas de respaldo (RD-I3, RD-I7, RD-I7b, RD-I7c, RD-M10, D36, D45).** Un objeto sin pieza
horneada se dibuja con la de respaldo y con sus medidas declaradas: el `diametro_interior` de un
pozo o de un pozo de bombeo es el libre y la pared (`espesor_pared`) sale hacia fuera; la planta,
dentro de su `largo` × `ancho`; las cámaras (`saneamiento.camara`, también el tanque de tormenta),
arquetas, cajas, areneros y trampas de grasa, con su planta libre (`largo` × `ancho` o
`diametro_interior`) y la altura de sus cotas, sin topes; el tanque de agua, con su
`diametro_interior` o `diametro` (nunca con su volumen) y el elevado con el `diametro` de la cuba y
su `altura_fuste`; la descarga, con su DN. Un accesorio o una válvula en línea se centra en el eje
de su tubo (su `cota_eje`, si no el eje dibujado de sus tramos, si no su solera más medio DN) y gira
hacia sus tramos en planta; el `angulo` de un codo es cuánto desvía el flujo: un «codo de 45°» tiene
las ramas a 135°. Lo que la pieza toma de otro sitio lo dice el inspector en ámbar, en líneas
«dibujo: …»: «pared de 0.12 m de presentación: sin espesor de pared declarado», «DN 63 de los
tramos conectados» (un accesorio o válvula sin DN toma el de sus tramos solo si todos coinciden),
«desviación de 120° entre los tramos conectados», «centrado en el eje dibujado de los tramos
conectados». Si no hay de dónde leerlo, el símbolo plano «sin dato»: un accesorio sin DN nunca es un
DN 200, y su disco mide el doble del mayor diámetro exterior de sus tramos (0,30 m sin tramos con
diámetro), no 1,20 m.

**Respaldo de cerca (VR-04, VR-05, VR-07; D151).** En la vista GPU, de cerca, el tubo de respaldo es
el de 12 caras del pintor con su junta en anillo a la separación de su material, y las paredes
redondas (tubo, tanque, válvula, pozo) se ven lisas; lejos siguen los prismas de seis y tres caras
(el pintor, `--cpu`, sombrea siempre por cara). El codo, la tee, la cruz, la reducción y la unión de
respaldo tienen una boca por pata y el tubo termina en ella si va por la pata en planta; el codo es
curvo, con su `radio_curvatura` tal cual o 1 DN rotulado («sin especificación de fabricante»,
«radio declarado imposible»); un tubo que no va por ninguna pata llega al vértice y el hueco se ve,
porque es lo que `angulo_codo` marca. Cada quiebre de más de 0,5° de un tramo lleva una rótula de
cerca. La reja de respaldo (`comun.reja`) se dibuja dentro de su canal, del largo de la receta
(3,0 m, «forma de la receta, sin fuente»), con las barras inclinadas aguas abajo y los colectores
cortados en la cara del canal; si un colector entra aguas abajo de las barras, la nota lo dice y el
dibujo no se corrige. Para verlo: `redes proyecto cadena` (sin hornear) y, por ejemplo,
`redes-app --snap reja.png --scene validar --objeto RJ-002 --sin-terreno --distancia 8 --vista planta`;
la demo es `scripts/demo.ps1 respaldo-visual` (y `respaldo-visual-cli` para la CLI).

Las demás piezas de respaldo tampoco tienen medidas fijas (RD-M10b): el dado de anclaje es su
`largo` × `ancho` × `altura`; el hito, su `altura` (con la placa de `lado_placa` si se declara);
la tapa, su `diametro_tapa` o `diametro` (o `lado`, `lado_mayor` × `lado_menor`, `largo` × `ancho`);
la escalera, su `altura` o `longitud` con los peldaños cada `paso` (o `separacion_vertical`, o la
altura entre `numero_peldanos`) y su `ancho`; el cuerpo receptor, su `ancho`; el cruce, su
`longitud_cruce` (o `luz_apoyo`) con su `diametro_camisa`; la captación, su planta y su `altura`;
el sumidero, su `largo_util` × `ancho` hasta su solera; la descarga, su muro de cabeza
(`ancho_cabezal`, `altura_muro`, `espesor_cabezal`) y el zampeado que declare; el tanque, su losa
de cubierta (`espesor_losa`), su escalera solo con `material_escalera` y el elevado su fuste
(`diametro_fuste`). Sin la medida principal es el símbolo «sin dato»; lo secundario que falta se
dibuja de presentación y el inspector lo dice («tramo de 14.00 m de presentación: el cuerpo receptor
no declara largo», «sin diámetro de camisa declarado: dibujado como línea»).

#### Reimportar una entrega nueva sin perder la revisión (F13-06, D9)

```powershell
redes --dry-run importar reimportar --archivo plan-v2.json   # informe, sin escribir
redes importar reimportar --archivo plan-v2.json
redes importar reimportar --archivo plano-devuelto.dxf      # el formato sale de la extensión
redes importar reimportar --archivo plan-v3.json --aceptar-bajas
```

`importar plan` sobre un proyecto que ya tiene esos códigos los descarta como repetidos. Cuando
llega **otra versión del diseño** se usa `importar reimportar`: el diseño se sustituye entero por el
de la entrega (Redes no edita el diseño) y la revisión se traslada emparejando por **código**, con
la misma comparación que `proyecto diff` (tolerancia 0,001 m en cotas y `--tolerancia-pos`, 0,01 m
por defecto, en planta):

| Objeto | Estado | Observaciones |
|---|---|---|
| sin cambios de diseño | se conserva | se conservan |
| con cambios de diseño, **aprobado** | vuelve a **pendiente** (se aprobó otra cosa) | se conservan |
| con cambios de diseño, observado o pendiente | se conserva | se conservan |
| solo cambia la procedencia de un dato (`datos.X.fuente`) | se conserva (se informa) | se conservan |
| alta (código nuevo) | pendiente | — |
| baja (código que ya no viene) | sale del modelo; si tenía revisión, falla con `E_STATE_BAJAS_CON_REVISION` (salida 3) salvo `--aceptar-bajas` | van completas en `data.bajas` |

El sobre trae `data.resumen` (`altas`, `bajas`, `bajas_con_revision`, `cambiados`, `sin_cambios`,
`revision_conservada`, `revision_reiniciada`, `observaciones_conservadas`, `cambia_el_diseno`) y el
detalle en `data.altas`, `data.bajas` (con su estado y observaciones), `data.cambiados` (estado antes
y después, `revision: conservada|reiniciada` y los `cambios` por campo, como en `proyecto diff`),
`data.reiniciados`, `data.estado_proyecto` y `data.importacion` (descartes y avisos de la ingesta).
`--dry-run` hace todo en memoria y devuelve el mismo informe (con la revisión como quedaría) sin
escribir. Un error de la entrega (`E_FMT_*`, `E_CRS`) no toca el proyecto.

Se anota una única entrada en el journal con el pedido y la huella de la entrega leída (F15-14d,
D55): `{"op": "reimportar", "archivo": {"ruta": "plan-v2.json", "huella": {"bytes": 2310,
"blake3": "…"}}, "formato": "plan", "aceptar_bajas": false, "tolerancia_pos": 0.01,
"tolerancia_cota": 0.001}`, y la revisión del proyecto sube en uno; las altas, bajas, cambiados y reiniciados van en el sobre. Un proyecto
**aprobado** pasa a `en_revision` si cambió el diseño. Se conservan el terreno (salvo que la entrega
traiga uno), el entorno, la biblioteca y, en cada objeto que sigue con la misma familia, la pieza
de `biblioteca hornear`, aunque su diseño haya cambiado; no cuenta como cambio (F18-10, D64). El
elemento que se fijó con `biblioteca fijar` aún no se traslada al reimportar (pendiente: F25-24). Un objeto que vuelve con otra familia lo
pierde, y una pieza horneada cuyo parámetro cambió se apunta de nuevo con `biblioteca hornear`.

### 5.3 Revisar

```powershell
redes objeto lista --estado pendiente
# cada tramo: longitud_m (la principal de D30), longitud_medida («3D de cuadrícula (CRS del proyecto)»
# o «en planta de cuadrícula (CRS del proyecto); sin 3D: <motivo>») y longitud_planta_m; el GeoJSON igual
redes objeto lista --red saneamiento --codigo-prefijo pz   # filtros combinables con --familia y --estado
# cada objeto trae red: agua | saneamiento | comun (la capa del árbol de la app, por la categoría de su
# familia; los comun.* son su propia red); --codigo-prefijo no distingue mayúsculas, como la búsqueda;
# total cuenta lo filtrado; --red otra → E_ARG_INVALID (código 2)
redes objeto aprobar --codigo PZ-001
redes objeto observar --codigo CL-014 --texto "Revisar cota de salida en campo" [--ubicacion E,N,Z]
redes objeto observaciones --codigo CL-014            # historial: abiertas y cerradas
redes objeto cerrar-observacion --codigo CL-014 --id 1 --texto "Corregida en Civil 3D"
redes objeto aprobar --codigo CL-014 --cerrar-todas "Corregido en origen"
redes objeto reabrir --codigo PZ-001                  # aprobado → pendiente
redes objeto ver --codigo TB-112                      # la ficha: lo que muestra el inspector
```

**Ficha del objeto: `objeto ver --codigo X`** (Paridad CLI–app). Devuelve, sin cambiar nada, lo que
el inspector de la app muestra de un nodo o un tramo, armado por el núcleo con las mismas funciones
(`command` `objeto.ver`). El código no distingue mayúsculas; uno que no existe da
`E_STATE_NOT_FOUND` (código 4) con la pista `redes objeto lista`, y sin `--codigo` la orden no corre
(código 2, el error de clap en stderr). Corre sin cerrojo (`W_SIN_CERROJO`, D147). La forma (D-0):

```json
{ "codigo": "TB-112", "tipo": "tramo", "familia": "agua.tuberia",
  "subtipo": "distribucion_secundaria", "estado": "pendiente", "red": "agua",
  "desde": "VL-111", "hasta": "VL-112",
  "secciones": [ { "clave": "geometria", "titulo": "Geometría", "filas": [
      { "clave": "inspector-desde", "etiqueta": "Desde", "texto": "VL-111",
        "valor": "VL-111", "unidad": null, "fuente": null },
      { "clave": "inspector-dn", "etiqueta": "Diámetro nominal", "texto": "DN 150",
        "valor": 150.0, "unidad": "mm", "fuente": "Redes (cadena-demo.json)" },
      { "clave": "longitud-longitud_3d", "etiqueta": "longitud 3D", "texto": "120.06 m",
        "valor": 120.06, "unidad": "m", "fuente": "3D de los vértices declarados" } ] },
    { "clave": "atributos", "titulo": "Atributos (N de M declarados)", "filas": [ … ] } ] }
```

- `red` es `agua|saneamiento|comun` (la capa del árbol de la app, D-1); `desde` y `hasta` solo en un
  tramo (los códigos de sus nodos, `null` si falta uno).
- Cada fila: `clave` es la del elemento del inspector (la del `--tree`, lista abajo en «Claves de los
  valores del inspector»), `texto` lo que escribe el inspector («—» si falta) y, detrás, `valor`
  (número si es una cantidad, texto si no, `null` si la entrega no lo trajo, nunca rellenado: D4),
  `unidad` y `fuente` (de dónde sale; en una longitud 3D que falta, el porqué). Lo que falta lleva
  `valor`, `unidad` y `fuente` en `null`.
- Secciones en el orden del inspector (las que no aplican no salen):
  - `geometria` (nodo: Este, Norte, latitud y longitud en el datum del proyecto solo si su CRS las
    da, D25, cota de terreno, `inspector-densidad`, cotas de tapa y solera, medidas con su fuente,
    diámetro interior; tramo: Desde, Hasta, DN, cotas inicial y final, longitudes con su fuente, qué
    son, referencia de Z, campos del tramo y por qué se dibuja como línea). La densidad del
    levantamiento sale si el proyecto tiene terreno: pts/ha en su hectárea con el lado máximo de la
    capa Densidad del aspecto vigente (`vista_terreno.densidad.lado_max_m`, nombrado en `fuente`),
    lo mismo que el inspector con la capa encendida; fuera de la superficie, `null` y «—».
  - `dibujo` (nodo): `dibujo-nota-<i>`, cómo se dibuja (D149). Con elemento fijado, dónde van sus
    bocas y, si pasa el umbral, la discrepancia del apoyo, con `valor` en m (negativo: lo pondría más
    abajo) y la fuente de la cifra; se informa, no se corrige. Sin elemento, lo que dibuja la pieza
    de respaldo que no es dato.
  - `fichas`: `ficha-archivo` («archivo · estado», `valor` la ruta) y `ficha-tema-<archivo>` por cada
    ficha de tema que abre un atributo declarado (F20-09c), buscadas como `redes ficha`: `--fichas
    <carpeta>`, o por omisión docs/familias/fichas junto al ejecutable o en la carpeta actual y sus
    padres. Sin carpeta o sin ficha, «sin ficha» y por qué; las fichas solo se leen, nunca se abren.
  - `funcion` (aforador; «—» sin `funcion` declarada).
  - `elemento` (nodo): `elemento-referencia` («referencia · nombre · licencia»),
    `elemento-no-encontrado` o `elemento-ninguno`, y `elemento-fuente`. El mismo dato va en
    `data.elemento` de un nodo: `{"encontrado": true, "referencia", "nombre", "licencia", "fuente"}`,
    `{"encontrado": false, "pedido", "fuente"}` o `null` sin elemento (un tramo no lleva el campo).
  - `despiece`: `despiece-<componente>` con la cantidad, unidad y fuente (o `null` y el motivo en
    `fuente`) y, bajo un volumen, `despiece-peso-<componente>` en t con la fuente de la densidad, con
    los decimales de `cantidades --grupo despiece`; `despiece-sin` si la pieza no tiene despiece.
  - `pieza` (nodo): `pieza-biblioteca`, de qué biblioteca viene (compartida o propia) y su clave;
    `valor` es el modelo.
  - `catalogo` (tramos y accesorios, solo si el proyecto tiene catálogos): `catalogo-titulo` y
    `catalogo-nivel` («asignado por»), o `catalogo-nivel` «sin catálogo: motivo».
  - `pieza_horneada`: `pieza-valor-<i>` (cada valor con su fuente o «sin especificación de
    fabricante»), `pieza-forma-<i>` y `pieza-fuente`, numeradas como el inspector.
  - `datos_importados`, `peso` (toneladas con la fuente de la densidad declarada, o «— (motivo)»),
    `atributos` (`inspector-atributos` «Atributos (N de M declarados)» y cada atributo, los
    declarados primero).
  - `procedencia`: `procedencia-<i>` por archivo leído (`etiqueta` el archivo, `texto` «app · formato ·
    fecha») y `procedencia-sin-dato`, lo que el origen no trajo.
  - `historial`: las 6 entradas más nuevas del objeto (`historial-<revisión>`, como el inspector), o
    `historial-ninguno`.
- Este, Norte, cotas, DN y diámetro interior citan la entrega de la red (como los atributos, D63).
- No trae el hallazgo de la última validación (`validar`) ni las observaciones (`objeto
  observaciones`).

`--codigo` no distingue nodo de tramo: **un código vivo es de un solo objeto** (D11). Dar de alta un
nodo o un tramo con un código que ya usa otro objeto vivo, sea nodo o tramo, falla con
`E_STATE_DUPLICATE_NAME`; en una importación ese objeto se descarta y aparece en
`detalle_descartes`.

**Observaciones con historial (F13-03).** Cada objeto guarda una lista de observaciones que no se
sobrescriben: `observar` añade una nueva (`#1`, `#2`…) con fecha UTC, revisión del proyecto en que
se abrió y, si se da, el punto (`--ubicacion`). `--nota` sigue valiendo como alias de `--texto`;
el texto es obligatorio (`E_ARG_MISSING`).

- El estado se **deriva**: un objeto está **observado** si y solo si tiene alguna observación
  abierta. Cerrar la última lo deja **pendiente** (aprobarlo es otro acto).
- **Aprobar** con observaciones abiertas falla con `E_STATE_OBS_ABIERTAS`; con
  `--cerrar-todas "texto"` se cierran todas en el mismo comando y se aprueba. `reabrir` con
  abiertas también falla. Cerrar una ya cerrada da `E_STATE_OBS_CERRADA`; un id que no existe,
  `E_STATE_NOT_FOUND`.
- Cada `redes importar …` es también un comando del canal (F15-14d, D55): el journal guarda una
  entrada por importación con lo que pidió la orden (`--crs`, `--superficie`, `--zona`…; lo que va
  por omisión no se escribe) y la huella del archivo leído, su tamaño y su BLAKE3:
  `{"op": "importar_plan", "archivo": {"ruta": "plan.json", "huella": {"bytes": 18234, "blake3":
  "…"}}}`. Así se puede decir de qué entrega sale un `.redes`. Un plan que nombra catálogos es
  una sola entrada. La ortofoto se divide en teselas en memoria y las teselas se escriben al guardar, junto al
  `.redes`; con `--dry-run` no se escribe nada.
- El journal guarda el comando completo (desde `redes.project/9`, F15-14a): `{"op": "observar",
  "codigo": "CL-014", "texto": "…", "ubicacion": {…}}`, `{"op": "cerrar_observacion", "codigo":
  "CL-014", "id": 1, "texto": "…"}`, `{"op": "aprobar_objeto", "codigo": "CL-014",
  "cerrar_todas": "…"}`; las ids cerradas van en el sobre. `proyecto aprobar` exige cero
  pendientes (`E_STATE_PENDING`) y cero observados (`E_STATE_OBSERVED`) y anota
  `{"op": "aprobar_proyecto"}`; la regla vive en el núcleo, la misma para la CLI y la app.
- Cada una de estas órdenes es un `Comando` que la CLI aplica por el canal de cambios del núcleo
  (F15-14b, D50): si se rechaza, el `.redes` queda igual byte a byte; si se aplica, se guarda una
  vez. Con `--dry-run` se aplica sobre una copia que no se guarda: el sobre dice lo que haría
  (`data.estado`, `data.id`, `data.cerradas`, `data.dry_run: true`) y `project.revision` es la del
  archivo, que no cambia.
- **Sin autor (D2):** la observación solo guarda el usuario del sistema (`autor`, `autor_cierre`)
  si se arranca con `REDES_JOURNAL_USUARIO=1`, igual que el journal.
- El proyecto se guarda como `redes.project/11` (F25-06), la única versión que abre la app antes de v1
  (D10): un `.redes` de otra versión falla con `E_PROJ_SCHEMA` y se regenera reimportando la
  entrega (`redes proyecto nuevo` + `redes importar plan|dxf`). Un plan que no sea `redes.plan/1`
  falla con `E_FMT_VERSION`.
- En `objeto lista`, GeoJSON y la capa `OBSERVACIONES` del DXF, «nota» es el texto de la última
  observación abierta.

En el visor, el inspector muestra el historial (abiertas arriba, con su botón **Cerrar**), un campo
de texto y **Añadir observación**. El texto del campo sirve de observación nueva o de cierre; el
chip **Observar** con el campo vacío anota «Observado en revisión». **Aprobar** con abiertas no
aprueba: lo explica la barra de estado. Después, **Guardar**.

![Inspector con el historial de observaciones](img/observaciones.png)

#### Acta de revisión (`acta`, F13-04)

```powershell
redes acta --salida acta.csv                  # Excel: BOM UTF-8 y «;», las tildes se ven bien
redes acta --formato html --salida acta.html  # imprimible desde el navegador (o «Guardar como PDF»)
redes acta                                    # solo el resumen en el sobre JSON
```

El acta **lista** lo que hay en el proyecto, sin calcular ni valorar: cabecera (nombre, id, CRS,
revisión y estado del proyecto, fecha de emisión UTC), resumen (objetos pendientes, aprobados y
observados; observaciones abiertas y cerradas) y cada objeto —nodos y luego tramos, por código—
con familia, subtipo y estado. Por cada observación: `#id`, abierta/cerrada, fecha y revisión en
que se abrió, texto, ubicación (`E, N, Z`), y fecha, revisión y texto del cierre. Lo ausente sale
«—».

- `--formato` es `csv` o `html`; sin él se deduce de la extensión de `--salida` (`.csv`, `.html`,
  `.htm`). Otro formato da `E_ARG_INVALID` (código de salida 2). `--dry-run` no escribe.
- **CSV**: unas líneas de cabecera, una fila en blanco y la tabla (`codigo;elemento;familia;
  subtipo;estado;obs_id;obs_estado;abierta_utc;revision;texto;ubicacion;cerrada_utc;
  revision_cierre;cierre`): una fila por observación y una por objeto sin observaciones. Los
  textos con `;`, comillas o saltos de línea van entre comillas; un texto que empieza por `=`,
  `+`, `-` o `@` lleva un `'` delante para que Excel no lo ejecute como fórmula.
- **HTML**: un único archivo autocontenido (CSS en línea, sin JavaScript ni recursos externos),
  A4 apaisado al imprimir; el texto del usuario va escapado.
- **Sin autor (D2):** las columnas `autor` y `autor_cierre` solo aparecen si alguna observación
  las trae (se arrancó con `REDES_JOURNAL_USUARIO=1`). El acta no lleva firma.
- El sobre trae `data.resumen`, `data.revision`, `data.emitida_utc` y el archivo en `artifacts`.

#### Comparar dos entregas (`proyecto diff`)

```powershell
redes proyecto diff --a entrega-1.redes --b entrega-2.redes
redes proyecto diff --a entrega-1.redes --b entrega-2.redes --tolerancia-pos 0.05 --solo diseno --salida diff.csv
```

Empareja los objetos por **código** (el `ElementId` cambia entre entregas) y reporta altas, bajas y,
por objeto, los campos que cambiaron: familia y subtipo, posición, cotas (tolerancia 0,001 m), DN,
atributos, datos (valor, unidad y fuente), tramo (desde, hasta y vértices) y los datos ausentes:
un dato que aparece o desaparece (`—`) es un cambio. Un movimiento en planta menor que
`--tolerancia-pos` (0,01 m por defecto) no se reporta.

Los campos de revisión llevan `clase: "revision"`: `estado` y cada observación por su id
(`observaciones.2`, con `abierta: texto` o `cerrada: texto` antes y después; `—` si no existía); el resto es `clase: "diseno"`. `--solo diseno|revision` filtra por clase. Dos
proyectos con CRS distinto dan `E_STATE_CRS_DISTINTO` (código de salida 3).

El sobre `redes.envelope/1` trae `data.resumen` (altas, bajas, objetos modificados, cambios por clase
y `por_familia`) y el detalle en `data.altas`, `data.bajas` y `data.modificados[].cambios[]`
(`campo`, `antes`, `despues`, `clase`), en orden determinista (nodos antes que tramos, por código).
`--salida` escribe un CSV con BOM y `;`, una fila por cambio, alta o baja.

### 5.3.1 Validar la geometría (F13-01)

```powershell
redes validar                                     # todas las reglas, umbrales del proyecto o de referencia
redes validar --solo pendiente,recubrimiento      # solo esas reglas
redes validar --reglas umbrales.json              # umbrales propios (los que falten: proyecto → referencia)
redes validar --reglas umbrales.json --guardar    # y los deja en el proyecto (--dry-run no guarda)
```

Son las comprobaciones que el revisor haría a mano sobre los **datos importados**: no calcula
hidráulica ni verifica la norma. Es un informe: sale `ok:true` aunque haya hallazgos; solo falla
con una regla desconocida en `--solo` (`E_ARG_INVALID`, código 2) o un archivo de reglas ilegible,
con un campo que no existe (`E_FMT_CAMPO`) o con un umbral sin sentido (`E_FMT_PARSE`).

| Regla (`--solo`) | Qué mide | Umbral por defecto |
|---|---|---|
| `contrapendiente` | tramo de gravedad cuya solera sube en el sentido declarado (grave) | 0 |
| `pendiente` | (solera inicio − solera fin) / longitud en planta, por sistema | sanitario 0,5–15 %; pluvial y canal 0,3–15 %; combinado 0,3–15 % |
| `salto_pozo` | solera de llegada − solera del pozo, si el subtipo no es de caída (los que exigen `altura_caida`) | 0,75 m |
| `salida_sobre_llegada` | solera de salida de un tramo de gravedad en un nodo de alcantarillado por encima de la solera de llegada de otro tramo al mismo nodo (grave), o clave con clave si los dos declaran la clave (`referencia_z`); referencias distintas o sin cota → `no_evaluable`, nunca se convierten (RD-I6, D27) | 0 |
| `recubrimiento` | rasante − (solera + DI + espesor) en cada vértice y, con TIN de referencia, cada 1 m de abscisa entre vértices y en cada cruce del tramo con una arista del TIN (solera recta entre vértices con cota); rasante = terreno del nodo en los extremos o el TIN. Entre dos cruces el terreno y la solera son rectos, así que el menor recubrimiento es exacto aunque una quebrada sea más estrecha que 1 m (RD-I4b, D80). El hallazgo dice la **abscisa** (m en planta desde el inicio del tramo, campo `abscisa`) del peor punto (RD-I4) | alcantarillado 1,0 m; agua 0,8 m |
| `profundidad_pozo` | tapa (o terreno si no hay tapa) − solera | 5,0 m |
| `tapa_terreno` | rasante declarada del nodo (`cota_terreno`; sin ella, la `cota_tapa`) − cota de la superficie de referencia en su planta, en valor absoluto, mayor que la tolerancia; `medido` lleva el signo (negativo = bajo el TIN). La rasante va primero porque una tapa puede quedar sobre el terreno por diseño (la cubierta de un tanque). Sin rasante ni tapa, o sin TIN bajo el nodo → `no_evaluable` (F18-07, D62) | `tapa_terreno_tolerancia_m` (sin referencia) |
| `fuera_terreno` | nodo, o tramo con algún vértice o punto cada 1 m de abscisa, sin superficie de referencia debajo; el hallazgo de un tramo da la abscisa del primer punto fuera y cuántos lo están (F18-07, D62) | — |
| `separacion` | agua potable a menos de la horizontal de un colector, medida **entre ejes en planta** (no entre paredes; el hallazgo lo dice): se exige el agua por encima con la vertical mínima (fondo exterior del agua − clave exterior del colector); agua por debajo = grave | 3,0 m y 0,30 m |
| `dn_aguas_abajo` | DN de salida de un nodo menor que el de una llegada en gravedad | — |
| `tramo_huerfano` | tramo con un extremo inexistente o borrado (grave) | — |
| `nodo_aislado` | nodo de red sin tramos ni enlaces | — |
| `longitud` | longitud declarada contra la medida en planta o 3D (la más próxima); la 3D solo si las cotas del tramo son dato (D30): sin cotas o con vértices interpolados se compara solo con la de planta y el hallazgo dice por qué. Se lee de `datos.longitud_origen` (la que escribe la skill de ingesta), si no de `attrs.longitud` o `datos.longitud`; un dato en otra unidad que m no se convierte: «no evaluable (falta longitud declarada en m)» | máx(0,5 m; 1 %) |
| `angulo_codo` | `angulo` declarado de un codo − desviación en planta de sus dos tramos (180° − el ángulo entre ellos), en valor absoluto, mayor que la tolerancia; `medido` lleva el signo. Se dibuja el declarado (D45 a): no se corrige nada. Un codo sin `angulo` no se evalúa; con `angulo` y sin dos tramos con dirección en planta → `no_evaluable` (RD-I7d, D83) | `codo_angulo_tolerancia_grados` (sin referencia) |
| `cambio_direccion` | cambio de dirección en planta (vértice de un tramo o accesorio con dos tramos) que el catálogo del tramo (tramo → zona → red) no cubre: en un sistema `flexible`, radio dibujado < radio mínimo de curvatura; en uno `rigido`, giro > deflexión de junta sin codo del catálogo a ese ángulo (F20-00d). Un giro que no casa con un codo del catálogo se acepta si la diferencia con el codo de ángulo más próximo cabe en la deflexión de junta de sus tramos: sale como `informativo`, no como incumplimiento (47° con codo de 45° y 2° de junta). Una **válvula recta en un quiebre sin codo** cuyo giro el catálogo no puede juzgar es `aviso` (D150), no `no_evaluable`: `objetos` [válvula, tramo que llega, tramo que sale], `medido` el giro en grados y el mensaje dice qué dato faltó; la vista tiñe de ámbar el tubo que entra de costado (un quiebre solo de pendiente no lleva ámbar) y el inspector y `redes objeto ver` dicen «el tramo X entra de costado: la válvula es recta y el diseño no trae codo (D150)» | el del catálogo; en la válvula sin catálogo, 0,5° («referencia de Redes, no norma: una válvula es una pieza recta (D150)») |
| `zona_catalogo_doble` | tramo o accesorio en dos zonas que tienen catálogo del mismo material de su red (F20-00f) | — |
| `zona_borde` | tramo que cruza el borde de una zona de polígono con parte del trazado dentro; ubicación en el cruce (F20-00f) | — |
| `extremo_suelto` | extremo de un tramo que no llega a su nodo: más lejos que la planta declarada del nodo (mitad del diámetro, o de la diagonal de largo × ancho) más la tolerancia; ubicación en el extremo (F20-12) | `tolerancia_posicion_m` |
| `puerto_libre` | válvula, accesorio o hidrante con menos tramos que bocas (las de su receta o su tipo de accesorio), salvo `extremo_libre` en el plan (F20-12) | — |
| `union_incompatible` | tramo con otro DN (o, en un accesorio, otro material o clase) que la boca a la que llega, sin reducción ni adaptador. De una válvula solo se compara el DN: su `material` es el del cuerpo; la de aire va sobre la tubería y su DN es el de su salida (F20-12) | — |
| `brida_discrepante` | unión bridada (válvula, junta de desmontaje o adaptador con su tramo) cuyas dos caras declaran DN o `taladrado` distinto: aviso en la unión, nada se corrige y la lista de materiales dice «—» para su tornillería y empaque (F24-25b, D117) | — |
| `pieza_sin_especificacion` | `informativo`, uno por pieza: la tornillería, el empaque o el anillo de alguna de sus uniones no tiene cantidad o especificación con fuente; `falta` nombra el dato del plan (`taladrado`, `tipo_junta`) o el campo del catálogo (`bridas[DN 150, EN 1092-1 PN 10]`, `numero_pernos`, `diametro_pernos`, `largo_pernos`, `tuercas_por_perno`, `arandelas_por_perno`, `empaque`, `anillo`) que falta (F24-25b, D112 c) | — |
| `duplicado` | dos objetos con el mismo código, o dos de la misma familia a menos de la tolerancia (tramos: todos sus vértices) (F20-12) | `tolerancia_posicion_m` |
| `piezas_solapadas` | pieza dentro de otra (solape de sus plantas declaradas, mitad del diámetro o del lado menor, mayor que la tolerancia) sin un tramo que las una (F20-12) | `tolerancia_posicion_m` |
| `cruce_sin_nodo` | dos tramos de la misma red que se cruzan en planta lejos de un nodo que compartan; da las soleras si son dato (F20-12) | `tolerancia_posicion_m` |
| `elemento_apoyo` | elemento de biblioteca fijado con `apoyo` y tramos en sus bocas: altura que pediría el apoyo (solera − z del apoyo) − altura que le dan sus bocas en el eje dibujado de sus tramos, en valor absoluto, mayor que la tolerancia (aviso). Se dibuja en el eje (D149): no se corrige nada. Sin apoyo o sin tramos en sus bocas no hay dos alturas y no se evalúa. El inspector del nodo dice lo mismo con el mismo umbral (Vista de cerca, D-1 a) | `elemento_apoyo_tolerancia_m`: 0,01 m, referencia de dibujo de Redes (un centímetro no se distingue en la vista), no norma |

**Los umbrales por defecto son una referencia típica, no una norma: ajústelos a la suya.** El
archivo de `--reglas` usa las claves de `data.umbrales` de la respuesta (p. ej.
`{"profundidad_max_pozo_m": 6.0, "pendiente_sanitario": {"min": 0.004, "max": 0.12}}`).
`tolerancia_posicion_m` (F20-12) no tiene valor de referencia: depende de cómo se dibujó la
entrega, así que sin ella `extremo_suelto`, `duplicado` (por posición), `piezas_solapadas` y
`cruce_sin_nodo` dan **un** `no_evaluable` cada una para todo el proyecto (sin objeto) en lugar de
suponerla. Lo mismo `tapa_terreno_tolerancia_m` (F18-07, D62): la precisión del TIN y del
levantamiento la deciden, así que sin ella `tapa_terreno` da un `no_evaluable` para todo el
proyecto; y `codo_angulo_tolerancia_grados` (RD-I7d, D83), que depende de cómo se dibujó la
entrega: sin ella `angulo_codo` da un `no_evaluable` para todo el proyecto. `elemento_apoyo_tolerancia_m` sí tiene referencia (0,01 m) y se ajusta igual (`{"elemento_apoyo_tolerancia_m": 0.05}`); los proyectos que guardaron sus reglas antes de la clave la leen con la referencia. Sin superficie de referencia (proyecto sin terreno, o con varias y ninguna elegida)
`tapa_terreno` y `fuera_terreno` dan también un único `no_evaluable` («superficie de referencia
(TIN) en el proyecto»). Ninguna corrige nada: la cota declarada queda como vino. Con
`--guardar` se guardan en el campo `reglas_validacion` del proyecto (los `.redes` anteriores, sin
él, abren con los de referencia).

**Nunca un valor supuesto.** Si falta un dato para evaluar una regla en un objeto, el hallazgo es
`no_evaluable` con `falta` (p. ej. `espesor_pared`, `cota_solera`, `rasante (terreno del nodo o
TIN)`). El DN no se usa como diámetro interior ni se pone un espesor típico. Única excepción, la
**cota segura**: si aun sin contar lo que falta la regla ya se incumple (el recubrimiento sobre la
solera ya es menor que el mínimo), el incumplimiento es cierto y el mensaje dice qué no se contó.

Cada hallazgo trae `regla`, `severidad` (`grave`, `aviso`, `informativo`, `no_evaluable`), `objetos`
(códigos; el primero es el principal), `medido`, `umbral`, `unidad`, `mensaje`, `ubicacion` `[E, N]`
y `fuente_umbral` (D28, RD-I8): «referencia de Redes, no norma» si el umbral es el de omisión;
«archivo de reglas «umbrales.json» (--reglas)» si lo puso ese archivo (también después de
`--guardar`: el proyecto apunta el archivo de cada clave en `reglas_validacion.fuentes`); «umbral
del proyecto sin fuente declarada» si el proyecto guarda otro valor sin archivo; «sin umbral
ajustable: comparación geométrica entre datos» en las reglas que comparan dos datos entre sí
(`contrapendiente`, `salida_sobre_llegada`…) y «catálogo del fabricante asignado al tramo (D22)» en
`cambio_direccion`. El panel **Validación** lo muestra bajo cada hallazgo («umbral: …»), y el
hallazgo que cae a lo largo de un tramo lleva además su abscisa en una línea aparte («abscisa
10.37 m de TB-01», RD-I4c), para que un mensaje largo no la corte;
`resumen` da por regla los `evaluados`, `incumplen`, `no_evaluables` e `informativos`. Un hallazgo
`informativo` no es un incumplimiento: la regla se cumple, pero de un modo que conviene saber. La separación busca los pares cercanos
con una rejilla (no compara todos los tramos entre sí).

En la app, **Validar** está en la cabecera del panel principal y en la cinta → **Revisión** → **Validación** (los dos hacen lo mismo): muestra el recuento, y la lista de
hallazgos cae de **Hallazgos ⌄** sin alargar la cinta (F18-14d) (✕ grave, ▲ aviso, i informativo, ? sin dato; los sin dato, agrupados por regla); un clic
selecciona el objeto y lleva la cámara a la ubicación, más cerca cuanto más pequeño es lo implicado,
y rodea el punto del hallazgo con un **anillo magenta** a la altura del objeto (sobre la vista, con
y en la vista GPU: se ve aunque el tubo esté enterrado o dentro de otra pieza; F20-12).
`--scene validar` captura el primer incumplimiento, a escala real (sin exageración vertical), y lo
eligen `--objeto TB-01` y `--regla cruce_sin_nodo`; `--vista planta|perfil` (por defecto oblicua)
pone la cámara encima o al costado del tubo y `--distancia 25` la aleja o acerca (m); `--azimut` y `--elevacion` (grados) giran la cámara alrededor del hallazgo. Si lo que se captura es un nodo (el de `--objeto` o el del hallazgo), la cámara encuadra su pieza entera (el modelo horneado si lo tiene, si no la paramétrica) y el anillo dentro de la parte de la vista que no tapan la barra de vidrio ni la tarjeta del inspector, a la distancia justa para que quepa; con `--distancia`, el medio de la pieza va al medio de esa parte (F18-23). Un tramo sigue centrado en el anillo. Lo que dice el hallazgo va en la tarjeta del inspector, no sobre la vista (F18-17). El hallazgo elegido (en la captura o con un clic) encabeza la lista del panel, resaltado. Con
`--rayos-x` se ve lo enterrado con el pintor, y `--sin-terreno` lo deja ver también en la vista GPU.
`--distancia`, `--azimut` y `--elevacion` mandan también sobre la cámara de la escena `corte` y
sobre la vista de revisión de `--seleccion` (RD-I7e, D83 d): la captura se dibuja a la distancia
pedida. La lista es la de la última pulsación: tras editar, vuelva a validar. Captura:
`cargo run -p redes-app -- --snap docs\img\validacion.png --scene validar`.

![Panel Validación sobre la demo La Esperanza](img/validacion.png)

### 5.3.2 Lotes de comandos (`redes aplicar`, F15-14f)

Un agente que revisa cuarenta pozos no hace cuarenta llamadas: escribe un lote `redes.comandos/1`
y lo aplica de una vez. El lote es **todo o nada**: los comandos se aplican en orden sobre una
copia y, si uno falla, no se escribe nada (el `.redes` queda idéntico, byte a byte, con su
revisión) y el sobre dice cuál falló y por qué (D58, ratificada por el usuario (07/12)).

```json
{
  "schema": "redes.comandos/1",
  "comandos": [
    { "op": "importar_plan", "archivo": { "ruta": "plan.json" } },
    { "op": "observar", "codigo": "PZ-003", "texto": "falta la cota de tapa" },
    { "op": "cerrar_observacion", "codigo": "PZ-003", "id": 1, "texto": "corregida en la entrega 2" },
    { "op": "aprobar_objeto", "codigo": "PZ-003" },
    { "op": "aprobar_objeto", "codigo": "CL-007" }
  ]
}
```

```powershell
redes -p la-esperanza.redes aplicar --comandos entrega\lote.json --dry-run   # qué haría
redes -p la-esperanza.redes aplicar --comandos entrega\lote.json
```

- Cada comando es el mismo JSON que guarda el journal (`{"op": …}` y sus campos): los `op` son la
  lista cerrada del canal de cambios (D46 P2, D49) y **`redes esquema`** los publica en
  `data.comandos_lote` con cada campo, si es requerido y qué lleva. Un `op` que no existe es
  `E_FMT_UNSUPPORTED` (salida 7); un campo requerido ausente, `E_ARG_MISSING` (2); un campo que no
  es de ese `op`, `E_FMT_CAMPO` (7); un valor de otro tipo, `E_ARG_INVALID` (2). Un comando que el
  proyecto rechaza da su propio código (p. ej. `E_STATE_NOT_FOUND`, 4).
- El error lleva el lugar en el mensaje («comandos[3] (\`observar\`): …») y en `data.indice`
  (desde 0) y `data.op`.
- Las rutas relativas de las importaciones (`archivo.ruta`, `world`, y los catálogos que nombra un
  plan) se leen **desde la carpeta del lote**, no desde la carpeta actual; el journal guarda la ruta
  tal como la escribió el lote y la huella de lo que se leyó. Una `huella` escrita en el lote se
  ignora: se toma al leer.
- Cada comando es una entrada del journal y una revisión, igual que si se diera con su orden: un
  lote deja **el mismo proyecto** que sus comandos uno a uno (prueba
  `crates/redes-cli/tests/aplicar.rs`). Se guarda una vez, al final.
- `data.efectos` trae un efecto por comando (`indice`, `op`, `revision` y lo que hizo: códigos,
  estado del objeto, observación, contadores de la importación); los avisos (`W_*`) de cada
  comando van en los diagnósticos del sobre. `--dry-run` aplica el lote sobre una copia y no
  escribe nada, como toda orden (D50).
- `asignar_piezas_horneadas` entra en el lote como los demás (F15-14e); su `biblioteca` y su
  `receta` se leen desde la carpeta del lote, como toda ruta relativa del lote. `asignar_modelo`
  ya no existe (F25-06, D136): un lote que lo trae falla con `E_FMT_UNSUPPORTED`.
- `asignar_elemento` (F25-06) es lo que guarda `biblioteca fijar`: `{"op": "asignar_elemento",
  "elemento": "oficial/valvulas/compuerta-bridada@1.1", "codigos": ["VL-111"]}`, o `familia` (y
  `subtipo`) en vez de `codigos`. Busca el elemento en las capas que dan las variables, con la
  oficial siempre encendida (el lote no tiene `--sin-oficial`). Una entrada copiada del journal (el
  `comando` de `redes proyecto historial`) trae
  `huella`: si los bytes de esa versión cambiaron en la capa, el lote se rechaza
  (`E_BIB_VERSION_PUBLICADA`, con las dos huellas) y nada se escribe.

### 5.4 Grabar una demo (o una prueba de interfaz)

No hace falta Playwright: la app se graba a sí misma. Un guion de eventos y la bandera `--video`:

```powershell
# docs/demo/recorrido.json describe los clics, arrastres y rueda
cargo run -p redes-app --release -- --scene detalle `
  --script docs\demo\recorrido.json `
  --video out\demo.mp4 --duration 11 --pointer
```

- `--script` admite `click`, `drag`, `wheel`, `key`, `type` y `paste`, con `key` (nombre de un
  elemento) o `x`/`y` en puntos de la ventana.
- `--pointer` dibuja el ripple del clic; `--keys` superpone las teclas.
- `--snap` toma una foto en un instante y `--tree` vuelca el árbol de elementos: con eso se
  verifica una interfaz headless, sin abrir ventana.
- `--seleccion <código>` selecciona ese nodo o tramo **en cualquier escena** (o sin `--scene`) y
  el inspector muestra su ficha, también en el árbol de `--tree` (clave `inspector-codigo`); se
  aplica después de la escena, así que manda sobre lo que ella eligió (p. ej. `--scene unidad`,
  que deja la unidad sin selección). Pone la cámara en la **vista de revisión** del objeto, como
  **Foco**, sin cambiar los modos de la escena: la captura muestra lo que ve el usuario al revisarlo
  (F18-22, D69); si la escena ya fue a ese mismo objeto (`--scene validar --objeto CL-307
  --seleccion CL-307`), su cámara se queda, con el anillo en el medio de lo libre (F18-16c). El
  árbol de la red ya sale desplazado hasta su fila en la captura (F18-15c). Un código que el proyecto no tiene corta la app con
  `redes-app: --seleccion X: el proyecto no tiene ningún nodo ni tramo con ese código` y salida 2,
  sin escribir la captura (F18-05):
  `--snap out\tramo.png --scene iso --seleccion CL-302`.
- **Claves de los valores del inspector** (Paridad CLI–app, ticket 03): cada valor que muestra el
  inspector tiene una clave estable en `--tree` y en `--script`. Nodo: `inspector-este`,
  `inspector-norte`, `inspector-latitud`, `inspector-longitud`, `inspector-cota-terreno`,
  `inspector-cota-tapa`, `inspector-cota-solera`, `inspector-medida-altura`,
  `inspector-medida-caja_pieza`, `inspector-diametro-interior`. Tramo: `inspector-desde`,
  `inspector-hasta`, `inspector-dn`, `inspector-cota-inicial`, `inspector-cota-final` e
  `inspector-dibujo` (por qué se dibuja como línea). Pieza horneada: `pieza-valor-<i>` (valores del
  catálogo) y `pieza-forma-<i>` (medidas adaptables al sitio), en su orden desde 0, y `pieza-fuente`.
  Resumen de atributos: `inspector-atributos` (el encabezado «ATRIBUTOS (N DE M DECLARADOS)», en
  mayúsculas como se pinta). Historial: `historial-<revisión>` por entrada (la revisión del journal)
  o `historial-ninguno`. Sin selección: `proyecto-nombre`, `proyecto-crs`, `proyecto-datum-red`,
  `proyecto-datum-terreno`, `terreno-puntos`, `terreno-nodos-malla`, `proyecto-estado`,
  `proyecto-objetos` y `proyecto-procedencia-<i>`. Siguen las de antes (`attr-<clave>`,
  `dato-<clave>`, `longitud-…`, `tramo-…`, `despiece-…`, `elemento-…`, `catalogo-…`,
  `dibujo-nota-<i>`, `aforador-funcion`, `inspector-peso`, `inspector-densidad`…). Una fila de
  la geometría pinta el número y la unidad aparte: en el árbol es un grupo con su clave y tres
  etiquetas (rótulo, número, unidad); el texto que escribe el inspector es el número y la unidad
  unidos por un espacio, o el número solo si la unidad está vacía («3029.890 m», «DN 150»). Una
  fila rótulo–valor (`kv`) es un grupo con el rótulo y el valor.
- `--corte-tramo <código>` corta a lo largo de ese tramo, lo selecciona y encuadra de cerca su último
  extremo cortado, con el tubo que llega, desde el lado del corte (F18-04b); `--corte-angulo <grados>` fija la traza del corte en planta
  (grados desde el E local, antihorario; sin corte activo, por el objetivo de la cámara) y
  `--exageracion <k>` la exageración vertical (mayor que 0 y hasta 50). Se aplican después de la
  escena y de `--seleccion`, en ese orden; un tramo que no existe o un valor que no se lee cortan la
  app con el motivo y salida 2, sin captura (F18-04):
  `--snap out\corte.png --scene iso --corte-tramo CL-302 --exageracion 5`.
- `--filtro-estado pendiente|aprobado|observado` y `--filtro-familia <clave>` (p. ej.
  `saneamiento.pozo`) arrancan con ese filtro, después de la escena y de `--seleccion`, y encuadran lo que deja a la vista
  (con `--seleccion`, la vista de revisión del objeto se queda; F18-21b); un valor que
  no se lee corta la app con el motivo y salida 2 (F18-01):
  `--snap out\observados.png --scene iso --filtro-estado observado`.
- La búsqueda se captura con `--script`: el texto del campo es del combobox de rune-kit y no hay
  opción que lo llene. `[{"t":0.2,"type":"key","name":"k","cmd":true},{"t":0.4,"type":"type","text":"PZ-2"}]`
  abre la lista con «PZ-2» (`"cmd": true` es Ctrl en Windows; `"mods"` no vale para una tecla); con `{"t":0.8,"type":"key","name":"Enter"}` al final elige el primero
  y la captura muestra su vista de revisión (F18-21):
  `--snap out\buscar.png --script buscar.json --at 1.5`.
- `--objeto <código>` elige el objeto de las escenas `foco`, `corte`, `explosion` y `pozo-modelo`
  (sin él, el pozo de muestra); así se revisa de cerca cualquier pieza horneada, p. ej.
  `--snap out\dz.png --scene corte --objeto DZ-001`. La escena `captacion` encuadra las obras
  alrededor de la primera bocatoma; `ptap` y `ptar`, igual, las de la primera unidad de
  floculación y del primer reactor, con la huella de cada obra dentro del lienzo; `detalle`, las
  manzanas a 130 m del pozo de muestra, y `pueblo`, ese pozo de cerca con sus tubos (salen de los
  objetos, no de una cámara fija: siguen al demo sobre el terreno real de F17-09). `iso` encuadra
  la red, no el recorte de terreno que la rodea (F17-14).
- En la vista GPU, un tubo que en pantalla sería más fino que ~2 puntos se dibuja como línea encima
  de la imagen 3D, como en el pintor: la red se lee de lejos aunque esté enterrada (F17-14). De
  cerca vuelve a ser tubo.
- `--scene terreno-cerca` mira el centro del terreno a 400 m, oblicua: en la vista GPU se ven juntas
  las teselas cercanas a resolución completa y las lejanas más gruesas (F21-06).
- `--scene unidad` encuadra de cerca una unidad con modelo (sin terreno) y `--scene unidad-corte`
  la corta por su centro (la dibuja el pintor, F21-11). La unidad es la de `$REDES_OBJETO` (su código, p. ej.
  `SD-001`) o, sin ella, el primer objeto con modelo que no es un pozo (docs/familias/F17-07-planta.md).
- `--sin-halo` arranca con el halo de la selección apagado (y la luz cálida con él), con `--snap`,
  `--video` o `--script`: la selección sale desde el primer cuadro solo con su anillo, su color y
  su rótulo (VR-08). En un guion, `cinta-halo` (pestaña Vista) lo apaga y lo enciende.
- `--preferencias <archivo>` usa ese archivo de preferencias de la app (el halo recordado, VR-08)
  al arrancar, también con `--snap`, `--video` o `--script`, que sin él nunca leen ni escriben la
  preferencia guardada: con un archivo ilegible la captura muestra el aviso de la barra de estado y
  no lo escribe. La opción necesita su archivo: sin él, o seguida de otra opción, la app sale con 2
  y dice «--preferencias necesita el archivo de preferencias: --preferencias <archivo.json>». Ese
  archivo nunca se abre como proyecto, aunque termine en `.redes`.
- `--sin-terreno` arranca con la capa Terreno apagada, en cualquier escena: en la vista GPU el
  terreno tapa la red enterrada (tubos a 1,2–1,55 m, válvulas, fustes y cuerpos de las obras) y
  así se ve entera (recorrido de la cadena, docs/familias/F17-08-recorrido.md). En el pintor, lo
  enterrado se ve también con `--rayos-x`.
- Los chips y botones tienen claves estables para que un guion los encuentre, pero un guion solo
  pulsa lo que está **en pantalla** en ese instante (si no, Rune corta con `script: no element
  with key`). La ventana de 1280 × 800 de `--snap` y `--video` abre con la **cinta plegada**
  (menos de 900 px de alto), así que un botón de la cinta se pulsa después de su pestaña:
  `pestana-revision`, `pestana-vista`, `pestana-terreno` o `pestana-proyecto` (pulsar la pestaña
  ya abierta pliega la cinta). Por ejemplo `btn-guardar` (Proyecto), `btn-encuadrar` y `btn-salir`
  (Vista). La **barra de vidrio** está siempre a la vista con sus claves `vidrio-btn-planta`,
  `vidrio-btn-iso`, `vidrio-btn-vista-perfil`, `vidrio-btn-foco`, `vidrio-btn-corte`,
  `vidrio-btn-rayos-x` y `vidrio-btn-explosion`. La **tarjeta del inspector**, con algo
  seleccionado, tiene `btn-aprobar`, `btn-observar`, `btn-acercar` (la vista de revisión, como **Foco**; sin selección no aparece), `btn-anadir-obs`, `btn-cerrar-obs-N` y el
  campo `obs-texto` (en la cinta, `cinta-aprobar` y `cinta-observar`, pestaña Revisión).
- Los guiones de `docs/demo/` se reproducen en la prueba `versioned_scripts` de la app (F18-25)
  con su proyecto y su escena: una clave que no está en pantalla al pulsarla la hace fallar, y un
  guion nuevo en el repositorio necesita su fila en `WALKTHROUGHS`. La misma prueba falla si esta
  guía nombra, junto a `--snap`, `--scene`, `--tree`, `--script` o `redes-app`, una opción que la
  app ya no lee. `recorrido-modos.json` se graba con `--scene foco` y `recorrido-ciudad.json`
  con el proyecto de `redes proyecto ciudad` y `--scene calle`.

Resultado: [demo.mp4](img/demo.mp4) y su vista previa [demo.gif](img/demo.gif).

#### Banco de terreno grande (F21-00)

Mide cuánto aguanta la app con terrenos de 1 M, 5 M y 20 M puntos (quebrada, corte de vía, picos y
densidad desigual, generados sin azar) bajo la red de 20k tramos. No es un comando del producto:
es una opción de prueba del binario de la app, que lanza cada etapa en su propio proceso con un
tope de 120 s y 6 GB, y apunta «no termina» en vez de colgar la máquina.

```powershell
cargo build --release -p redes-app
target\release\redes-app.exe --banco-terreno todo --tamanos 1,5,20 --salida out\f21-00
# Opciones: --frames 120, --limite-s 120, --limite-ram-gb 6, --tambien nvidia (otro adaptador)
```

Deja `out\f21-00\resultados.json`, los terrenos y proyectos generados (cientos de MB a GB; no se
versionan) y las capturas. Una sola etapa: `--banco-terreno abrir|gpu|tin|importar --puntos N`;
`--adaptador fallback` usa el adaptador por software (WARP). La etapa `tin` mide también la
pirámide de teselas (`piramide_ms`, teselas, niveles y triángulos de la raíz) y `abrir` dice si la
pirámide vino de su caché (`piramide_en_cache`). Cifras y cuellos de botella en docs/21 §4.14 y,
tras F21-06 parte A, §4.15 (`--salida out\f21-06`). Desde la parte B la etapa `gpu` dibuja el
terreno por teselas como la ventana: el primer frame con todas las teselas elegidas (como una
captura) y la órbita subiéndolas de a pocas; anota los triángulos de terreno, las teselas en la
GPU (`teselas_gpu_mb`, su presupuesto y el búfer mayor) y cuántos frames dibujaron alguna tesela
de respaldo mientras llegaba la suya (`frames_con_teselas_en_camino`); §4.16. Desde F21-11 la
etapa `gpu` usa el detalle de la app: empieza por la clase del adaptador y lo ajusta con los
tiempos de la órbita (`detalle_nivel_inicial`, `_final`, `_minimo`, `detalle_cambios`, y la línea
`rendimiento`); `REDES_DETALLE` lo fija. Las capturas de la app ya no llevan `--gpu3d` (la del
pintor lleva `--cpu`) y `--adaptador` también elige el adaptador de la app
(`WGPU_ADAPTER_NAME`); §4.17.

### 5.5 Ver sin abrir la app

```powershell
redes vista --salida vista.svg --azimut -55 --elevacion 32
```

Es la misma escena 3D que dibuja la app, en SVG: se abre en el navegador y un agente puede
inspeccionarla o convertirla a PNG.

#### Perfil longitudinal

```powershell
redes -p red.redes perfil --desde PZ-001 --hasta PZ-008 --salida perfil.svg
redes -p red.redes perfil --tramos CL-001,CL-002,CL-003 --exageracion 20 --paso 5
redes -p red.redes perfil --colector CL-003      # o un pozo: el colector de su primer tramo
```

`--colector X` dibuja el colector que contiene el tramo X, o el del primer tramo del pozo X, de la
cabecera a la descarga: los mismos tramos que la tira de perfil de la app al elegir X, con el sobre
de `--tramos`. Un código que no existe (o un pozo sin tramos) da `E_STATE_NOT_FOUND` (código 4);
con `--tramos` o `--desde/--hasta` a la vez, `E_ARG_INVALID` (código 2) con la pista de elegir una
sola forma. Sin `--salida` no escribe nada y corre sin cerrojo.

Dibuja el perfil de un colector: rasante (cota de terreno de cada pozo y muestreo del TIN entre
pozos, cada `--paso` m, 10 por defecto; 0 = solo pozos), tubo entre solera y clave, pozos, y una
tabla con abscisa, terreno, tapa, solera, profundidad, y por tramo DN, longitud y pendiente
(S %). `--exageracion` es la exageración vertical (10 por defecto). El recorrido sigue el
**sentido declarado** de los tramos: `--desde/--hasta` busca el camino más corto aguas abajo y
`--tramos` exige tramos consecutivos; si no, error `E_TOPO_SIN_RUTA` o `E_TOPO_NO_CONSECUTIVO`.
El JSON del perfil va en `data.perfil` del sobre `redes.envelope/1`.

No calcula nada: la pendiente sale de las soleras declaradas del tramo y la clave es solera +
diámetro interior. Si falta una solera, el tramo queda sin tubo, sin pendiente (`—`) y marcado
«sin cota de solera»; un pozo sin cota muestra `—`. Nada se interpola como dato; la única cota
que no es de un objeto es la rasante muestreada del TIN (`origen: "tin"` en el JSON).

En la app, el perfil del colector de la selección (de la cabecera a la descarga; en una
bifurcación sigue el tramo de mayor DN) está siempre bajo la vista (F18-18, ver §4); su
**Tabla ▴** despliega la tabla de pozos y tramos (F18-18c). El SVG con rótulos completos sale de
la CLI.

### 5.6 Entregar

```powershell
redes exportar dxf --salida plano.dxf                     # todo el modelo
redes exportar dxf --salida aprobado.dxf --solo-aprobados # sólo lo aprobado
redes exportar geojson --salida red.geojson               # para SIG, con los datos de origen
redes exportar dxf --salida agua.dxf --red agua           # solo la red de agua potable
redes exportar dxf --salida alc.dxf --red saneamiento     # solo alcantarillado (sanitario, pluvial, combinado)
redes exportar dxf --salida sitio.dxf --terreno           # con el TIN del terreno (3DFACE)
redes exportar geojson --salida aprobado.geojson --solo-aprobados --red agua --terreno
```

`--solo-aprobados`, `--red` y `--terreno` valen igual en DXF y GeoJSON y se combinan entre sí y
con `--crs` (F18-08, D67). `--red` toma el sistema con que el DXF colorea cada objeto: `agua` es
agua potable y `saneamiento` reúne sanitario, pluvial y combinado (una acometida declarada de agua
potable va con el agua). Un nodo común (accesorio, cruce) sale con la red de sus tramos; uno sin
tramos de ninguna red (hito, caseta) solo sale en la entrega completa. `data.omitidos` cuenta lo
que la entrega deja fuera. `--terreno` escribe el TIN tal como está, sin suavizar ni recortar: en
el DXF un `3DFACE` por triángulo en la capa `TERRENO` (gris, a la cota de cada vértice, debajo de
la red) y en el GeoJSON un elemento `MultiPolygon` con Z (un anillo cerrado por triángulo) con
`capa: terreno`, nombre, fuente del levantamiento, datum vertical y cuántos vértices y triángulos
tiene; `data.terreno` dice cuántas caras o triángulos salieron. Un TIN de millones de triángulos
da un archivo de cientos de MB. Sin terreno en el proyecto, o con otra red, `E_ARG_INVALID` sin
escribir nada. El GeoJSON lleva un elemento por línea, sin sangría.

**Propiedades del GeoJSON** (D146). Cada elemento lleva `codigo`, `familia`, `subtipo`, `estado`,
`nota` y las cotas y longitudes de siempre (`cota_solera`, `diametro_mm`, `longitud_m`…). Los
atributos de la familia salen así:

- **numéricos** (entero o decimal) cuya familia declara unidad: `{ "valor": <número>, "unidad":
  "<símbolo>" }`, con el valor guardado y el símbolo del esquema de la familia (`redes esquema
  --familia X`), sin convertir: el `diametro` de un tanque sale `{"valor": 12000, "unidad": "mm"}`
  y el de un filtro `{"valor": 3, "unidad": "m"}`;
- **numéricos sin unidad** declarada (conteos, coeficientes): el número a secas (`"numero_valvulas": 2`);
- **texto y booleanos**: como texto, igual que en el DXF (`"material": "Hormigón"`, `"llave_muestreo": "true"`).

Cada `dato` de origen sale como `{ "valor", "unidad", "fuente" }`. Un SIG que lee el archivo no
tiene que adivinar si un `diametro` está en mm o en m.

El DXF es el que se abre en AutoCAD/Civil 3D/BricsCAD para el **detallado y el DWG final**
(R12 ASCII, `$INSUNITS = 6` metros, `$DWGCODEPAGE = ANSI_1252`, extensión declarada para que
«Zoom extensión» encuadre la red):

- **Nombres R12 (F19-06, D94)**: toda capa y todo bloque de los tres DXF (`dxf`, `planta`,
  `perfiles`) sale en mayúsculas, sin tildes, solo con `A–Z 0–9 $ - _` y en 31 caracteres como
  mucho, que es lo que AutoCAD admite en un R12. Un nombre largo pierde primero las palabras de
  relleno (`DE`, `LA`, `Y`…) y después letras de sus palabras más largas, nunca de un DN ni de un
  número: `AP_TB_TUBERIA_DE_AGUA_POTABLE_DN200_PENDIENTE` → `AP_TB_TUBE_AGUA_POTA_DN200_PEND`; un
  paréntesis o una barra pasan a `_` (`SD_SEDIMENTADOR_AGUA_POTABLE`, `TQ_TANQUE_RESERVORIO`). El
  acortado es siempre el mismo y dos capas distintas nunca acaban con el mismo nombre (la segunda
  lleva 4 cifras de un hash). El archivo entero es ASCII y ninguna cadena pasa de 255 bytes.
- **Capas** declaradas en la tabla LAYER, una por familia (`PZ_POZO`, `CL_TUBERIA`,
  `TB_TUBERIA_DE_AGUA_POTABLE`…), con color ACI por sistema: agua potable 5 (azul), sanitario 30
  (naranja), pluvial 3 (verde, sufijo `_PLU` cuando la familia es de saneamiento), combinado 6,
  común 8. Rotulación aparte en `ROT_<AP|SAN|PLU|COMB|COM>_TRAMOS` y `ROT_…_NODOS`.
- **Nodos**: bloque con círculo del diámetro interior declarado (radio = DI/2; sin DI declarado,
  símbolo a escala 1) y atributos ocultos `CODIGO`,
  `SUBTIPO`, `COTA_TAPA`, `COTA_SOLERA`, `PROFUNDIDAD`; punto en la solera; línea vertical que baja
  de la tapa a la solera. Rótulo: código, `CT` (tapa), `CS` (solera), `H` (profundidad) y `CE`
  (cota del eje de un nudo a presión). El bloque se inserta a la cota declarada que haya (tapa,
  solera, terreno o eje), nunca a una Z inventada (RD-B1, D35).
- **Tramos**: polilínea 3D cuando todas sus cotas son dato; si alguna Z es solo de dibujo
  (`sin_dato: cota_solera` o `cota_vertices`), polilínea 2D en planta, sin Z (RD-I1, D35). Rótulo `código DN200 PVC L=45.20 m i=0.50 %`. La pendiente es la
  declarada (atributo `pendiente`); si no hay, se deriva de las soleras declaradas del tramo
  (inicio y fin) y la longitud en planta y se marca `(soleras)`; si hay las dos y no cuadran, salen
  ambas (`i=2.00 % (soleras 0.00 %)`): es una discrepancia, no se corrige.
- **Solo lo que existe**: si falta un dato (DN, material, una cota) no se escribe; nunca se inventa.
- **`OBSERVACIONES`** (rojo): código, estado y última observación abierta de cada objeto
  observado; los observados llevan además un círculo (nube) alrededor.
- **`REDES_INFO`** (apagada): la carga de la ida y vuelta que lee `redes importar dxf` (familia,
  subtipo, código, atributos y datos de nodos y tramos). La línea de cada tramo es
  `REDES|1|L|familia|subtipo|código|estado|DN|trazado x,y,z;…|solera inicio|solera fin|nodo desde|nodo hasta|sin_dato`:
  los extremos se unen **por código de nodo**, nunca por cercanía, y el `sin_dato` (separado por
  comas) vuelve igual, así que la Z de dibujo no se convierte en dato. La cota del eje de un nudo a
  presión viaja en `DATOS` (`cota_eje`) y ubica el nodo si no trae otra, como en el plan. Un objeto
  que no entra (sin ninguna cota, un extremo que no está en el DXF, una línea incompleta de un DXF
  de otra versión) sale como aviso `W_OBJETO_DESCARTADO` con su motivo, uno por objeto;
  `data.descartados` los cuenta y el resto se importa (`ok:true`). Lo mismo en `importar plan` y
  `reimportar`.
- Texto de 1,0 m (2 mm a 1:500). Todo es ASCII: las tildes van como `\U+00ED`, que el CAD muestra
  como «í», también en la carga de `REDES_INFO` (`m\U+00B3`), que `importar dxf` decodifica. Una
  carga de más de 255 bytes va en trozos `REDES|1|+|<carga>|<trozo>|<trozos>|…` en el mismo punto, y
  la vuelta los junta; si falta un trozo, ese objeto no vuelve y la importación lo dice. La vuelta
  nunca lee el nombre de la capa, así que el acortado de D94 no le quita nada.

**Planta para planos (F19-04, D68).** `exportar dxf` es el modelo 3D con su ida y vuelta;
`exportar planta` es el dibujo en planta sobre el que se arman las láminas en AutoCAD (sin
cajetín):

```powershell
redes exportar planta --salida planta.dxf                          # toda la red, a Z = 0
redes exportar planta --salida agua.dxf --red agua --solo-aprobados
redes exportar planta --salida sitio.dxf --curvas 1 --curvas-maestra 5
```

- **Todo a Z = 0**, en las coordenadas UTM del proyecto (sin `--crs` por ahora). No lleva
  `REDES_INFO`: no se reimporta.
- **Capas** `<red>_<familia>_<ESTADO>` para los nodos y `<red>_<familia>_DN<dn>_<ESTADO>` para los
  tramos (`SAN_CL_TUBERIA_DN200_APROBADO`, `AP_PZ_…_PENDIENTE`); sin DN declarado, sin la parte
  `_DN`. Un nombre de más de 31 caracteres se acorta como dice D94
  (`AP_TB_TUBE_AGUA_POTA_DN200_PEND`): `data.capas` trae los nombres tal como quedan en el archivo. Rótulos en `<red>_ROTULOS`, curvas en `CURVAS_MAESTRAS`/`CURVAS_INTERMEDIAS` con la cota
  de las maestras en `CURVAS_ROTULOS`, y el borde y los huecos declarados del levantamiento en
  `LEVANTAMIENTO_BORDE` (solo si el terreno los trae; nunca se deriva un contorno).
- **Bloques**: `REDES_POZO` (círculo al diámetro interior declarado), `REDES_VALVULA` (corbatín a lo
  largo de su tubo), `REDES_HIDRANTE`, `REDES_UNIDAD` (unidades de planta, tanques, captaciones y
  estructuras: rectángulo a `largo` × `ancho` declarados, girado por `giro`) y `REDES_NODO` para lo
  demás. Sin la medida declarada, el símbolo sale a 1 m: es un signo, no un tamaño.
- **Rótulos** con estilo `REDES_PLANTA` (romans.shx, 1 m): el código junto a cada nodo; en cada
  tramo, `código DN200 PVC` encima y `L=45.20 m i=0.50 %` debajo, con la longitud **declarada**
  (`longitud_origen`, el atributo `longitud` o `datos.longitud`, con su unidad) y la pendiente
  declarada. Lo que falta no se escribe: la planta no mide el trazado ni deriva la pendiente de las
  soleras. Cada rótulo busca un sitio libre de símbolos y otros rótulos; si no hay, va donde menos
  toca y `data.rotulos_apretados` lo cuenta.
- `data` lista `capas`, `bloques`, `simbolos`, `rotulos`, `curvas` y `bordes_levantamiento`.
  `--red` desconocida o `--curvas` sin terreno: `E_ARG_INVALID` sin escribir nada.

**Perfiles para planos (F19-05, D73).** `redes perfil` da el perfil en SVG y JSON para revisar;
`exportar perfiles` lo dibuja en DXF para armar las láminas en AutoCAD (sin cajetín):

```powershell
redes exportar perfiles --colector CL-305 --salida perfil.dxf       # el colector de ese tramo
redes exportar perfiles --colector CL-101,CL-305 --salida dos.dxf    # varios, uno junto a otro
redes exportar perfiles --todos --red saneamiento --salida perfiles.dxf
redes exportar perfiles --todos --escala-h 500 --escala-v 50 --salida perfiles.dxf
```

- `--colector` recibe el código de **un tramo** y dibuja el colector que lo contiene, de la cabecera
  a la descarga, como lo sigue `redes perfil` (misma familia; en una bifurcación, el de mayor DN).
  `--todos` dibuja cada tramo una vez, sin acometidas; un ramal acaba donde llega al colector ya
  dibujado. `--solo-aprobados` y `--red` van solo con `--todos`: un tramo que queda fuera corta el
  colector en dos perfiles.
- **Escalas**: horizontal 1:1000 y vertical 1:100 por omisión. El dibujo va en metros a lo largo
  (abscisa en planta) y en **cota × exageración** en vertical (×10 por omisión): una cota se lee como
  Y / 10. Se imprime a la escala horizontal; el título de cada perfil la dice, con la vertical y la
  exageración. Los textos (estilo `REDES_PERFIL`) miden 2 mm de papel a esa escala.
- Cada perfil: rasante del terreno (`PERFIL_TERRENO`: la cota del pozo o el TIN cada `--paso` m),
  tubo por su solera y su clave (`SAN_PERFIL_TUBO`; el eje en un tramo a presión), pozos de la tapa
  al fondo (`SAN_PERFIL_POZO`) con su código encima, retícula de cotas (`PERFIL_RETICULA`) y la
  guitarra (`PERFIL_GUITARRA`): por pozo abscisa, cota de terreno, de tapa y de solera y
  profundidad (las mismas de `redes perfil --json`); por tramo código, DN, **longitud y pendiente
  declaradas**. Lo que el archivo no trae sale `—`: nunca se mide la longitud del dibujo ni se deriva
  la pendiente de las soleras.
- Van uno junto a otro desde X = 0, separados por `--separacion` (10 cm de papel por omisión).
  `data.perfiles` dice de cada uno sus tramos, pozos extremos, abscisa final y origen en X.
- Un tramo que no existe: `E_STATE_NOT_FOUND`. Sin `--colector` ni `--todos`: `E_ARG_MISSING`.
  Los dos juntos, el alcance con `--colector`, una escala ≤ 0 o un alcance sin colectores:
  `E_ARG_INVALID`. Nada se escribe si se niega; `--dry-run` lista los colectores sin escribir.

**Escena de Blender del proyecto (F19-01, D75).**

```powershell
redes -p cadena.redes exportar blender --salida out\cadena.blend [--foco PZ-001] [--recetas tools\blender] [--blender <blender.exe>]
```

- Blender 5.1 sin ventana (`--blender`, `$REDES_BLENDER`, la instalación estándar o el PATH, como
  `biblioteca hornear`) corre `tools/blender/build_scene.py` sobre el texto de la escena que arma el
  núcleo, que queda junto al `.blend` (`cadena.escena.json`, `redes.escena_blender/1`): dos
  exportaciones del mismo proyecto dan el mismo texto.
- La escena trae el terreno (el TIN de la superficie de referencia), cada pieza horneada colocada
  como en el visor (los `.glb` de la biblioteca, una malla compartida por pieza) y, donde no hay pieza
  o falta su `.glb`, la pieza paramétrica de respaldo con el motivo en `redes_respaldo`; un material
  por material declarado (`sin_material` si el objeto no lo declara); colecciones anidadas por red,
  familia y estado de revisión; cámaras `iso` (la del render), `planta` y `foco`; un sol, y Eevee a
  1280 × 720, así que `blender -b cadena.blend -o //cadena -F PNG -f 1` la renderiza sin tocar nada.
- El render se lee como una red (F19-01b, D76): la cámara `iso` encuadra la red, no el terreno, y
  el terreno se recorta alrededor de ella; cada tramo lleva una línea de revisión `eje · <código>`
  (colección `ejes de revisión`), emisiva y del color de su red, de 4 px en cada cámara y que de
  cerca queda dentro del tubo (solo presentación: el tubo conserva su DN). Hay además una cámara
  `obra · <código>` por unidad de planta, captación o estructura; cada cámara tiene su fotograma con
  un marcador, así que `-a` en lugar de `-f 1` las renderiza todas.
- Cada objeto lleva sus propiedades `redes_*`: código, familia, subtipo, red, estado, material, cómo
  se dibuja y cada atributo y dato con su fuente (`redes_atributo_<clave>`/`_fuente`,
  `redes_dato_<clave>`/`_fuente`, `redes_tramo_<clave>`).
- **Coordenadas locales (F19-01c, D95)**: en Blender, la posición es E, N **y cota** menos un
  origen; el de cota es el metro entero bajo el punto más bajo de la red (en la cadena demo,
  2 990 m), así que la red queda cerca de Z = 0. Una Z de Blender **no es una cota**: súmele el
  origen. Las propiedades `redes_*` sí guardan las cotas reales con su fuente. El origen está en la
  escena (`redes_origen` = [E, N, Z], `redes_origen_e`, `redes_origen_n`, `redes_origen_z`,
  `redes_crs`), en el texto `LEEME` que abre el editor de texto (pestaña Scripting), en un vacío
  «Coordenadas locales: E-… N-… Z-… m» de la colección «cámaras y luz» y en el sobre del comando
  (`data.origen` = {e, n, z} y el aviso `W_ESCENA_COTA_LOCAL`, también con `--dry-run`). El IFC no
  resta la cota: va georreferenciado en cotas reales (D77).
- **El `.blend` abre mirando la red**: toda vista 3D del archivo está en perspectiva desde la
  dirección iso sobre el centro de la red, con lente de 50 mm y recorte de 0,1 m hasta más allá de
  la red (la distancia más 1,5 diagonales); antes abría en el origen con 1000 m de recorte y no se
  veía nada.
- Sin Blender: `E_BLENDER_NO_ENCONTRADO` y no se escribe nada. Si Blender falla:
  `E_HORNEADO_FALLIDO` y el `.blend` anterior queda. `--dry-run` dice qué tendría la escena
  (`resumen`: objetos, horneados, respaldo, segmentos, terreno, foco) sin Blender y sin escribir.
  Un `--foco` que no existe: `E_ARG_INVALID`. Sin receta (`--recetas` o `tools/blender` junto a
  `redes.exe`): `E_IO_NOT_FOUND`.

**IFC 4.3 para Bonsai (F19-02, D77 ratificada por el usuario el 08/12).**

```powershell
redes -p cadena.redes exportar ifc --salida out\cadena.ifc [--ifcopenshell <carpeta>] [--recetas tools\blender] [--blender <blender.exe>]
```

- El núcleo arma el texto `cadena.ifc.json` (`redes.escena_ifc/1`, junto al `.ifc` y determinista):
  la misma escena de `exportar blender` (objetos, colocación, piezas horneadas o respaldo, cada
  propiedad con su fuente) más la clase IFC de cada objeto, los sistemas y la georreferencia.
  `tools/blender/export_ifc.py` lo escribe con **IfcOpenShell** dentro de Blender 5.1 sin ventana
  (Blender solo lee los `.glb`), lo vuelve a abrir con IfcOpenShell, lo valida contra el esquema y
  devuelve lo que leyó en `data.releido` (entidades, tipos, sistemas, materiales, CRS, este y norte
  del origen, errores de validación).
- Dónde se busca IfcOpenShell: primero en `--ifcopenshell <carpeta>` / `$REDES_IFCOPENSHELL` (una
  carpeta con el paquete para el Python 3.13 de Blender 5.1, p. ej. `pip install --target`), luego
  en el Python de Blender, donde lo deja la extensión **Bonsai** (`extensions\.local\lib\
  python3.13\site-packages`, que Blender carga aun con `--factory-startup`). Si Bonsai está
  habilitado pero sus wheels no se desplegaron (`import ifcopenshell` falla también en la consola de
  Blender), reinstale la extensión desde Blender.
- Qué trae el `.ifc` (IFC4X3_ADD2): `IfcProject` con unidades SI y georreferencia (`IfcProjectedCRS`
  con el EPSG o el nombre del CRS declarado, el datum geodésico y el vertical si se declaró;
  `IfcMapConversion` con el origen local como este y norte, altura 0, sin giro ni escala), `IfcSite`,
  un elemento por objeto con su clase por familia (tabla de D77 y de docs/16; lo que IFC 4.3 no
  cubre es `IfcBuildingElementProxy` con `Redes_Objeto.clase_ifc_respaldo`), las piezas horneadas
  como tipos (`IfcPipeSegmentType`…) con su geometría compartida (`IfcRepresentationMap`; los tubos,
  un `IfcMappedItem` por segmento comercial), el respaldo paramétrico como malla, el terreno como
  `IfcGeographicElement` `TERRAIN`, un `IfcMaterial` por material declarado (`sin_material`: ninguno),
  un `IfcDistributionSystem` por red (`WATERSUPPLY`, `SEWAGE`) y los conjuntos `Redes_Objeto`,
  `Redes_Atributos`, `Redes_Datos`, `Redes_Tramo`, `Redes_Observaciones` con cada valor y su fuente
  como los escribe el inspector. Coordenadas locales como el visor; Z es la cota.
- El `GlobalId` de cada objeto sale del id del proyecto y de su código: reexportar conserva la
  identidad en Bonsai.
- **Etapas para 4D (F19-03, D79 ratificada por el usuario el 09/12).** Si la entrega declara la etapa
  constructiva de cada objeto (el atributo común `etapa`, texto; ver la skill de ingesta), el `.ifc`
  lleva un `IfcGroup` por etapa (`Name` = la etapa tal cual, `ObjectType` `ETAPA_CONSTRUCTIVA`) con
  sus objetos; `resumen.etapas` y `data.releido.etapas` cuentan los objetos de cada una y
  `resumen.sin_etapa` los que no tienen. En Bonsai el cronograma (`IfcWorkSchedule`, tareas,
  fechas) se arma a mano seleccionando el grupo y asignando sus objetos a la tarea: Redes no
  planifica ni deduce etapas, y un objeto sin etapa no está en ningún grupo.
- **Etapa ilegible (D146).** La etapa se lee si es texto o un entero (un `3.0` cuenta como `3`).
  Un objeto cuya `etapa` es otra cosa (un decimal con fracción como `3.5`, un booleano) se exporta
  igual, fuera de todo grupo de etapa, sin redondear ni adivinar: el sobre lleva un aviso
  `W_IFC_ETAPA_ILEGIBLE` por objeto (código y valor leído, con la pista de pedir la etapa como texto
  o entero al proyectista), `resumen.etapa_ilegible` los lista (`clase`, `codigo`, `valor`) y cuentan
  en `resumen.sin_etapa`. También con `--dry-run`. Una etapa vacía o en blanco es «sin etapa», sin aviso.
- Sin Blender: `E_BLENDER_NO_ENCONTRADO`. Sin IfcOpenShell en su Python:
  `E_IFCOPENSHELL_NO_ENCONTRADO`. En los dos casos no se escribe nada. Si el guion falla:
  `E_HORNEADO_FALLIDO` y el `.ifc` anterior queda. Un CRS que no se lee: `E_CRS` (no se supone).
  `--dry-run` dice las entidades, el CRS y los sistemas sin Blender y sin escribir.

### 5.7 Hornear piezas de Blender (F17-02, D16)

Cada familia dibujada con Blender es una receta en `tools/blender/`: el guion `X.py` y su contrato
`X.receta.json`, que dice de dónde sale cada parámetro (`atributo` del objeto, `tapa_menos_solera`
o `forma`, un detalle de dibujo fijado por la receta). Una medida adaptable al sitio es un
`atributo_opcional` (F20-02, D20): si el diseño la trae se usa; si no, la receta dibuja con su forma
o sin el dato, y el inspector lo dice en «Pieza horneada» («tipo de cono: excentrico · forma de la
receta», en ámbar; «sistema constructivo: sin dato del diseño»). En el pozo son
`sistema_constructivo`, `tipo_cono`, `diametro_tapa` (paso libre de la boca), `tipo_tapa`,
`material_escalones` (sin él, `—`: es dato del producto), `altura_base` (base prefabricada),
`relacion_canal`, `pendiente_banqueta` y `junta_conexion` (la junta tubo–pozo que usa el proyecto,
p. ej. `anillo_epdm`: con ella el despiece cuenta una `junta_conexion` por tubo, que no se dibuja
porque ningún catálogo da su forma; sin ella no se cuenta nada, consejo del 30/11 sobre F20-03). La
tubería dibuja la junta que da su catálogo: campana con anillo (solo `elastomerica`; el material del
anillo es `—`) o sin él (cementada, o sin junta declarada), cordón de termofusión, manguito (`electrofusion`, `mecanica`) o dos bridas (`brida`);
`roscada` queda como hueco con su motivo. Una `forma` que ninguna fuente respalda lleva
`"sin_fuente": true` en la receta y sale en ámbar como «forma de la receta, sin fuente» (consejo del
30/11, ratificado por el usuario el 09/12); desde F20-04 también las de codo, tee, reducción, válvulas, ventosa,
purga e hidrante. Una válvula de compuerta o mariposa con `caja_valvula` (el material de su caja,
p. ej. `hierro_fundido`) y cota de tapa se hornea enterrada: dado de maniobra en vez de volante,
tubo guía de PVC de 6" y cubre válvulas al ras de la tapa, y el despiece cuenta `caja_valvula` y
`tubo_guia`; la profundidad sale de `tapa_menos_solera_si` (cota de tapa menos solera, leída solo
si el objeto declara la caja, para que las válvulas sin caja sigan siendo una sola pieza; el
inspector la rotula «tapa − solera (dato del diseño)»). Las medidas del cubre válvulas (mínimos de
AyA), el dado de operación y el tubo guía de 6" de PVC (EMCALI) no van en ámbar: la receta cita su
fuente y «Pieza horneada» la muestra («forma de la receta, según …»); la pared del tubo guía sí. Una
retención con `caja_valvula` no dibuja caja (va en cámara) y el despiece dice «caja declarada; la
retención va en cámara, no se dibuja» (consejo del 01/12, ratificado por el usuario el 09/12). El
hidrante con `diametro_boca_bomba` dibuja su primera boca, hacia la calle, con ese DN. En la planta
de potabilización (F20-06) el floculador lee el paso libre en el extremo de sus pantallas de
`paso_pantalla` y el filtro la grava de soporte de `espesor_grava`; sin ellos dibujan su forma en
ámbar. Los materiales que ninguna fuente da (pantallas, canaletas, falso fondo, purgas, bombas
dosificadoras, drenes) quedan `—` en el despiece y se dibujan en gris. El tanque apoyado cilíndrico
(F20-08) dibuja y cuenta sus accesorios solo si el diseño los declara: `material_escalera`
(escalera exterior), `lado_tapa_acceso` (brocal y tapa), `dn_ventilacion`, `dn_rebose` (a la
`cota_rebose`, que la receta lee siempre), `dn_desague` e `indicador_nivel` (se cuenta, no se
dibuja); sin ellos cada fila del despiece sale `—` con el atributo que falta. Sin `cota_rebose` el tanque
no se hornea y el aviso la nombra; la posición de los accesorios alrededor del tanque es colocación
del dibujo, no medida, y no sale en ámbar; la caseta de válvulas del tanque es otro nodo
(`agua.arqueta` · `valvula` o `agua.camara`) unido a él; la Parshall muestra «función» en el
inspector con el atributo opcional `funcion` (`aforo`/`mezcla`), o «función —» si el diseño no la
declara (consejo del 01/12 sobre F20-08, ratificado por el usuario el 09/12). Desde el consejo del 01/12
sobre F20-05: toda forma de receta dice su fuente o va en ámbar; los valores salen con los decimales
que hagan falta (una holgura de 0,005 m ya no se lee «0.01 m»); una fila del despiece sin material
dice «material —»; las cámaras de conducción solo tienen escalones si el diseño declara
`material_escalones`, y su boca de 600 mm sin `diametro_tapa` va en ámbar; el tubo de hormigón mide
2,44 m (ASTM C76M, ficha Concretec). En la PTAR (F20-07) la reja lee el ancho de sus barras de
`profundidad_barra` y el UASB la altura de sus bajantes de `altura_alimentacion` (sin ella, 0,20 m
con la fuente del RAS y la OS.090); los materiales de canal y barras, compuertas, purgas,
separadores, canaletas y bajantes quedan `—`; la receta de laguna dibuja también la `anaerobia`.
El séptico con filtro (`septico_con_filtro`) pide `largo_filtro` y `altura_filtro`, y el tanque
Imhoff lee, si el diseño los declara, `inclinacion_sedimentador`, `inclinacion_tolva`,
`abertura_ranura` y `traslape_ranura` (sin ellos, una forma en ámbar; F20-07b, D87).
`hornear` resuelve los parámetros de cada
objeto, busca su `.glb` en la caché y solo llama a Blender, en **un** proceso, para los que faltan.

```powershell
# Los pozos de inspección del proyecto: caché en biblioteca/horneado/, piezas en biblioteca.json
redes -p x.redes biblioteca hornear --receta tools\blender\build_manhole.receta.json
# Sin proyecto: juegos dados a mano (solo los parámetros de dato), p. ej. para probar una receta
redes biblioteca hornear --receta tools\blender\build_manhole.receta.json --parametros juegos.json
```

- Blender se busca en `--blender`, `$REDES_BLENDER`, la instalación estándar y el `PATH`. Si todo
  está en la caché no hace falta; si falta alguna pieza y no hay Blender: `E_BLENDER_NO_ENCONTRADO`,
  sin tocar nada. El visor nunca necesita Blender.
- Con `-p`, `--carpeta` debe quedar dentro de la carpeta del
  proyecto, escrita relativa o absoluta: el `.redes` la cita relativa; fuera, `E_PROJ_RUTA_FUERA`.
- Un objeto sin todos los datos de la receta **no se hornea ni se rellena**: sale en `sin_hornear`
  con `faltan`, avisa `W_PARAMETRO_FALTANTE` y se sigue viendo la pieza de respaldo.
- La clave de la caché cambia si cambia la receta, el conductor `redes_bake.py` o un parámetro;
  borrar `biblioteca/horneado/` obliga a rehornear. La pieza horneada **sustituye** a la de respaldo,
  en la vista GPU y en el pintor, apoyada en la cota de solera menos la losa (docs/17 §12.4).
- **Biblioteca compartida (F20-13).** Codos, tees, reducciones y válvulas en línea que no leen nada
  del sitio (una válvula sin caja) son la misma pieza en cualquier proyecto. La compartida solo se
  usa si se indica su carpeta con `$REDES_BIBLIOTECA` o `--compartida` (no hay carpeta por defecto
  hasta que se ratifique el consejo de F20-13): entonces `hornear` las busca primero ahí, las copia a
  la caché del proyecto sin Blender (`horneado.de_compartida`) y deja ahí las que hornea.
  `--sin-compartida` la apaga aunque `$REDES_BIBLIOTECA` esté puesta. Un codo de 45° a la izquierda
  y otro a la derecha son una pieza girada; uno de 45° y otro de 90°, dos. El juego de un catálogo
  se hornea sin proyecto con
  `redes biblioteca hornear --catalogo <archivo> --compartida <carpeta> --recetas tools\blender [--red agua|saneamiento] [--material-valvulas <m>]`
  (`--red` es `agua` por defecto; si el catálogo declara otra `red`, `E_CATALOGO_RED`) y se lista
  con `redes biblioteca lista --compartida`, que da en `origen` la misma línea que el inspector:
  «biblioteca compartida (catálogo, …) · clave …», «biblioteca compartida (sin catálogo: …) · clave
  …» si se dibujó sin fila de catálogo, o «biblioteca del proyecto · clave …». El manifiesto
  compartido se actualiza con cerrojo y se escribe por temporal y renombrado; si está dañado,
  `hornear` avisa `W_BIBLIOTECA_COMPARTIDA` y sigue con la biblioteca del proyecto (docs/17 §14).
  Un codo o una tee toma el catálogo que nombra **su propio código**, si no el de su zona y si no el
  de la red de sus tubos para su material; dos catálogos distintos dan dos piezas aunque la fila sea
  igual (F20-13d).
- **Limpiar la compartida (F20-13c).** `redes biblioteca limpiar --compartida` lista, sin borrar, las
  piezas que su manifiesto ya no anota (`piezas_huerfanas`), los temporales y el cerrojo de procesos
  que ya terminaron (`temporales`) y lo de procesos vivos que se conserva (`en_uso`, con
  `W_COMPARTIDA_EN_USO`); con `--proyectos a.redes,b.redes`, también las piezas que ninguno dibuja
  (`sin_uso`). `--borrar` lo quita (con otro `redes` vivo, solo lo de procesos muertos); `--dry-run`
  no borra. Nunca toca la caché de un proyecto.
- El pozo lleva un ancla por tubo (`entrada__<tramo>`, `salida__<tramo>`) a la cota de solera del
  tramo en el pozo. Un tramo sin esa cota no tiene ancla: sale en `sin_ancla` (`codigo`, `tramo`,
  `motivo`) y avisa `W_SIN_ANCLA`; el pozo se hornea igual. Con `--parametros`, cada juego trae
  `connections` (una lista, vacía si no hay tubos) junto a los demás parámetros de dato.
- El espesor de pared puede venir como atributo `espesor_pared` o como `Dato` `espesor_pared` en `m`
  con su fuente (así lo declara `redes proyecto cadena`, con fuente de demostración).
- Qué pide cada receta de estructura de la cadena (F20-08b, [informe](familias/F20-08b-cadena.md)):
  la **Parshall** (`build_parshall_flume`) dibuja la fila de la tabla normalizada que declara el
  diseño (`ancho_garganta` W, `longitud_garganta` F, `ancho_entrada` D, `ancho_salida` C,
  `longitud_convergente` B, `longitud_divergente` G, `altura_muro` E, `depresion_garganta` N,
  `desnivel_salida` K): la app no la calcula ni la elige, y corre a lo largo de su único tubo de
  llegada. La **desinfección** (`build_disinfection`) pide la losa (`largo`, `ancho`,
  `espesor_losa`) y el tanque (`diametro_tanque`, `altura_tanque`, `material_tanque`): no se
  dimensiona con `capacidad_tanque`. La **caseta** (`build_shed`), el **reservorio** apoyado
  (`build_tank`: `diametro_interior`, alto = tapa − solera, `espesor_losa`), la **laguna**
  (`build_pond`: largo y ancho en el borde interior de la corona, profundidad del fondo a la corona)
  y el **cabezal de descarga** al río (`saneamiento.descarga` · `emisario_muro`, DS-001 en la
  cadena; el río, `comun.cuerpo_receptor`, no tiene receta) (`build_outfall`: `ancho_cabezal`,
  `altura_muro`, `espesor_cabezal`,
  `longitud_zampeado`, `espesor_zampeado`) dibujan solo esas medidas; puertas, accesorios del
  tanque, revestimiento de la laguna o aleros quedan `—` en el despiece. La **purga**
  (`build_purge_valve`) se monta en la línea como la ventosa y la **reja manual** es la receta de la
  mecánica con plataforma de escurrido.
- Junto a cada `<clave>.glb` queda `<clave>.blend` para revisar la pieza en Blender (parámetros en
  la escena y entradas de Geometry Nodes editables); `--sin-blend` no lo guarda.
- **Sin el repo** (paquete portable, D23, F17-10): `--receta` acepta la ruta o solo el nombre
  (`--receta build_manhole`). Si la ruta no existe, se busca ese archivo en `--recetas <carpeta>`
  (o `$REDES_RECETAS`) y en `tools\blender\` junto a `redes.exe`; así la misma orden de una skill,
  `--receta tools\blender\build_manhole.receta.json`, funciona desde cualquier carpeta.
- El paquete trae la cadena ya horneada (`demo\biblioteca\horneado\`). Antes de llamar a Blender,
  `hornear` copia de ahí a la caché del proyecto las piezas con la misma clave: `redes proyecto
  cadena` seguido de las 29 recetas no necesita Blender.
- **La cadena demo del repo también va horneada** (VR-03, D151): `demo\cadena-completa.redes` cita
  `demo\biblioteca.json` y sus piezas en `demo\biblioteca\horneado\` (`.glb` y despiece, sin
  `.blend`), así que abre con las piezas de Blender sin Blender. Se regenera con
  `pwsh -File scripts\hornear-cadena.ps1` (`-Redes <redes.exe>` para otro binario; por omisión
  `target\release\redes.exe`): parte siempre de `redes proyecto cadena`, hornea cada receta de la
  capa oficial por nombre (`$REDES_BIBLIOTECA_OFICIAL=biblioteca-oficial`, `--sin-blend
  --sin-compartida`, el pozo primero y el tubo al final, como el paquete) en `out\hornear-cadena\`,
  y solo si todas salen bien reemplaza la cadena, su manifiesto y las piezas que el manifiesto
  cita. Si una pieza citada (su `.glb` o su despiece) no está en lo horneado, falla (salida 1),
  dice cuál y deja `demo\` como estaba; y solo dice «demo/ no cambia» si además `demo\` tiene cada
  pieza citada igual a la horneada (si le falta una, la repone). Blender solo corre para las piezas
  que no estén ya versionadas. Rehornear desde la caché no
  cambia el `.redes`: `asignar_piezas_horneadas` no anota nada cuando ningún objeto cambia de pieza
  y la biblioteca es la misma. La prueba `crates\redes-cli\tests\vista_de_cerca.rs` (CA-13, en
  `check`) rehornea una copia sin Blender y exige los mismos bytes: **si cambia una receta, un
  módulo compartido o `redes_bake.py` y no se corre el guion, `check` falla** y dice qué correr.

#### Despiece de cada pieza y lista de materiales (F20-10, F20-11, D24)

Junto a cada `<clave>.glb` la receta escribe `<clave>.despiece.json` (`redes.despiece/1`): una
fila por componente con `componente`, `descripcion`, `cantidad`, `unidad`, `material`, `dn_mm`,
`clase`, `fuente` y `motivo`. El contrato está en el `.receta.json`, bajo `despiece`, y dice cómo
se cuenta cada componente:

| `medida` | Cantidad | Ejemplo |
|---|---|---|
| `volumen` | m³ de los objetos de esa parte (lo dibujado) | losa de fondo, cuerpo, cono, muros, grava |
| `piezas` | unidades que la receta declara en el objeto (`redes_piezas`) | tapa, marco, escalones, bridas, compuertas |
| `sin_dato` | `—` con su `motivo` (y `unidad`, y `dn_de` si se sabe el DN) | pernos y empaques de brida sin catálogo de bridas |
| `no_se_cuenta` | no sale en la lista (con su `motivo`) | lámina de agua, embocaduras que van con el accesorio |

`fuente` es una lista de `diseño` (datos del proyecto), `receta` (forma fijada por la receta) o
`{"especificacion": "<parámetro>"}` (sale la línea de fuente de la fila del catálogo, o «receta (…)»
con lo que la receta usó en su lugar). **Fuente de cada medida de la receta (D31, D40, RD-M7):**
un componente puede nombrar en `forma` las formas de la receta que fijan su medida; al guardar la
pieza en el manifiesto, la fila cambia `receta` por «receta según <documento>» (el documento y la
sección que cita la `forma` con `fuente`) y añade «fuente: receta» si alguna no tiene fuente o el
contrato no las nombra (p. ej. la tapa del pozo: «diseño + receta según CONAGUA, MAPAS…; ESSMAR…
+ fuente: receta», porque el espesor de la tapa no tiene fuente). Lo dicen el sobre, el CSV y el
inspector. Redes no trae normas de ningún país: la del usuario se conectará con `redes.norma/1`
(propuesta en `docs/24-norma-del-usuario.md`, RD-M7b). En el `.blend` cada componente es un objeto con su nombre. Una parte dibujada que el
contrato no declara, o un componente obligatorio que la receta no dibujó, detienen el horneado;
un despiece que no cumple su contrato da `E_DESPIECE_INVALIDO` al guardarlo en el manifiesto
(`biblioteca.json`, campo `despiece` de cada pieza).

Qué trae cada receta:

- **Pozo** (`build_manhole`, F20-02): sigue el sistema constructivo que declara el diseño
  (`sistema_constructivo`). Vaciado en sitio (`fundido`): `losa_fondo`, `cuerpo`, `cono` (si el pozo
  mide más de 1,45 m), `losa_superior` y `banqueta` en m³. Prefabricado: `losa_fondo`, `losa_superior`
  y `banqueta` en m³, y `base_prefabricada`, `anillos` (de 1,00 m), `cono_prefabricado` y `ajuste` en
  unidades. Sin el dato, el cuerpo de una pieza en m³ y `anillos` `—` con el motivo: el sistema no se
  supone. En los tres, `escalones`, `marco` y `tapa` en unidades; `marco` y `tapa` llevan la clase de
  `tipo_tapa` si el diseño la trae. La cama de apoyo no se dibuja ni se cuenta (D4).
- **Tubería** (`build_pipe`): un tramo comercial es `cuerpo` (el tubo), `campana` o `cordon`
  (termofusión) y `junta` (anillo de la junta elastomérica, material `—`), 1 u cada uno. En el proyecto se multiplica por los
  tubos del tramo: ⌈longitud del tramo (3D si sus cotas son dato) / longitud de tubo del
  catálogo⌉. **Sin la longitud del catálogo el número de tubos es `—`** y lo dice.
- **Accesorios**: codo, tee y reducción, `cuerpo` 1 u y `empaques` `—`; válvula, `cuerpo`,
  `bridas` (2) y `accionamiento`; ventosa, `collarin` y `cuerpo`;
  hidrante, `zapata_y_tubo`, `columna`, `tapas` (una por boca) y `cuadradillo`.
- **Captación**: `losa_fondo`, `muros`, `losa_superior`, `vertedero` o `azud`, `toma`, `purga`,
  `tapa` y `escalones`.
- **Planta**: `losa_fondo`, `muros` (perimetrales y divisorios), `tolva`, `vertederos`,
  `banquetas`, lechos (`grava`, `arena`, `lecho`, `falso_fondo`) en m³, y `compuertas`,
  `canaletas`, `pantallas`, `barras`, `separadores`, `purga`, `puente` en unidades.

```powershell
redes -p x.redes cantidades --grupo despiece --csv materiales.csv
```

Las otras agrupaciones (`--grupo familia|longitud|volumen|area|peso|todo`) dan cada fila con su
`fuente`. **Longitudes (D30, RD-M5):** la principal es la **3D** cuando las cotas del tramo son
dato, con la de planta al lado (`cantidad_planta`); los tramos sin cotas, o con los vértices
intermedios interpolados para dibujar, van en otra fila medida en planta con el motivo en `medida`.
Todo se mide **en la cuadrícula del CRS del proyecto**, sin factor de escala ni de elevación; los
totales se dan por medida (3D y planta nunca se suman). **Peso (D26, F15-11b):** solo si el objeto
trae el dato `densidad` (t/m³ o kg/m³, con fuente) además de su volumen; la fila dice «volumen ×
densidad declarada (fuente)». Los objetos con volumen y sin densidad salen en `sin_peso` con el
motivo: Redes no tiene tabla de densidades. **Volumen y área (auditoría ING-02):** se suman por
familia y fuente solo los datos `volumen_m3` en m³ y `area_m2` en m² con su fuente; la fila nombra
esa fuente. Uno en otra unidad (litros, por ejemplo) no se convierte ni se pesa: sale en
`medidas_ilegibles` con `cantidad` «—» y el motivo, ni se compara con el volumen de su pieza en
`discrepancias` (ING-08). Con `--grupo volumen` o `--grupo area` salen las filas y las medidas
ilegibles de las dos, como van juntas (ING-10). Una fila que no suma todos los objetos de su
familia lo dice en la `clave` («saneamiento.pozo · 1 de 6 objetos», ING-05): una suma parcial no
pasa por el total de la familia. El CSV lleva
`grupo;clave;unidad;cantidad;medida;cantidad_planta;fuente`. **Peso del despiece (F15-11c, D51):**
una fila en m³ se pesa con la `densidad` del catálogo del fabricante (`redes.catalogo/1`, campo
opcional `{valor, unidad, referencia}`) si la pieza se horneó con ese catálogo y el componente es de
su material, con la fuente «catálogo fabricante · línea; documento (edición); referencia»; si no, con
la `densidad` que declare la fila del `<pieza>.despiece.json` de una pieza propia (con su fuente).
Una receta no declara densidades. Cada línea trae `peso` (`peso_t`, `densidades`, `motivos`) y
cada fila de `objetos`, `densidad` y `peso`; una línea con alguna fila sin densidad tiene
`peso_t` `null` con el motivo (nunca un peso a medias), y una línea en unidades no lleva peso. La de despiece
suma el despiece de todos los objetos por componente, material, DN y clase (la clase del tramo es
su `clase_tuberia`). Cada línea dice cuántos objetos suma, sus fuentes y, si la cantidad es `—`,
por qué; una cantidad conocida y una desconocida nunca se mezclan en la misma línea. La salida
trae también `objetos` (las filas de cada objeto, para comprobar las sumas) y `sin_despiece` (los
objetos sin pieza horneada o con una pieza sin despiece, con el motivo). El CSV (BOM, `;`; al final `peso_t;densidad;motivo_peso`) abre en
Excel. **Sin precios** (D3).

**Tornillería por unión (F24-25b, D112, D113, D117, D119).** Los pernos, tuercas, arandelas y el
empaque de una unión bridada son de la unión, no de las piezas: ninguna receta los declara y cada
unión los cuenta **una vez**, se dibujen o no. Una unión es una boca bridada de una válvula de
compuerta, mariposa o retención, de una junta de desmontaje o del adaptador brida–espiga (su brida
está en la boca de referencia) con el tramo que llega; la ventosa y la purga tienen su brida entre
el collarín o la te y el cuerpo, una unión dentro de la pieza. La brida se busca por DN y
`taladrado` (atributo de la pieza o del tramo, «EN 1092-1 PN 10») en el catálogo de la pieza y
luego en la norma de bridas del usuario (D116); sin fila, el `numero_pernos` del plan (D139). Cada
línea dice su fuente («catálogo … ; referencia», o «plan, AB-01: numero_pernos»); tuercas y
arandelas son pernos × `tuercas_por_perno` o `arandelas_por_perno`, y el empaque uno por unión con
su espesor y material. Lo que ninguna fuente da es `—` con el motivo y cuenta cuántas uniones lo
tienen, nunca un número. Si las dos caras declaran DN o taladrado distinto, la unión es una
discrepancia (`brida_discrepante`) y sus líneas `—`. En un codo, tee, reducción, unión o tapón,
cada boca con junta elastomérica cuenta su anillo (sección y material de `anillo` en la fila del
tubo; `tipo_junta` del tramo decide si el catálogo publica varias juntas). Las líneas entran en
`despiece` y en el CSV como las demás, y `data.uniones` da cada unión (`union`, `nodo`, `tramo`,
`discrepancia`, `falta`, `filas`). En la app, el inspector del objeto elegido muestra su «Despiece»; en
un tramo, ya multiplicado por sus tubos. Debajo de cada componente en m³ va su peso (F15-11d), con
la misma función y el mismo número que la fila de `objetos` de `cantidades --grupo despiece`
(seis decimales, sin ceros al final): «peso: 0.084 t · 1400 kg/m3 · <fuente de la densidad>», o
en ámbar «peso: — (<motivo>)» si el componente no tiene densidad. Un componente en unidades no
lleva peso.

**Piezas propias del usuario (F20-15, F25-06).** Una pieza que no tiene receta se modela en Blender
con la skill `skills/redes-modelado`, entra con su despiece al lado como elemento de la capa
usuario y se fija en los nodos:

```powershell
redes biblioteca importar --glb modelo\valvula.glb --familia agua.valvula --subtipo compuerta --capa usuario --licencia MIT --autor "Estudio X"
redes -p x.redes biblioteca fijar --elemento usuario/agua-valvula/valvula@1.0 --familia agua.valvula --subtipo compuerta
redes -p x.redes cantidades --grupo despiece
```

`importar` da la referencia del elemento en `data.referencia`. `biblioteca fijar --codigo VL-101
--codigo VL-102` lo fija solo en esos nodos (el código de un tramo da `E_ARG_INVALID`: un tramo se
dibuja con la pieza que hornea su receta, D64), como el selector «Elemento» del inspector; los dos
anotan el mismo `asignar_elemento` en el journal y se deshacen igual. Cada nodo cuenta las filas
del despiece del elemento con su fuente y su densidad (D51); el conteo por niveles del árbol es
F25-07. Si la pieza declara anclas `entrada`/`salida`, el tubo se dibuja naciendo en ellas, pero
sus vértices no se mueven: el `.redes`, el DXF y las cantidades siguen con los del diseño (D46 P1).
`redes biblioteca aplicar` y el selector «Modelos de la biblioteca» se retiraron con
`asignar_modelo` (F25-06, D136): la orden falla con `E_ARG_INVALID` y la pista de `fijar`.

`importar` busca `modelo\valvula.despiece.json` (`redes.despiece/1`) y lo comprueba contra los
objetos del `.glb`: componentes con objeto, objetos declarados, volúmenes dentro de máx(0,5 %;
1 cm³), mallas cerradas y múltiples, piezas exactas, unidades en metros y fuente en cada fila. `data.despiece.estado` dice
`valido`, `ausente` o `invalido` y cada problema sale como aviso `W_DESPIECE_*` (`ok` sigue en
`true`; con `--capa`, `biblioteca validar --elemento` da el estado). Un despiece que no está en
metros (`unidades`) o no es `redes.despiece/1` no entra en el elemento. Sin despiece válido la pieza
se dibuja, pero sale en `sin_despiece` con el motivo y no se cuenta; el inspector dice «sin
despiece: motivo» en ámbar.

**Elemento de la biblioteca jerárquica (F25-01, docs/28).** Un elemento es una carpeta
`<familia>/<nombre>/<MAYOR.MENOR>/` con su `elemento.json` (`redes.biblioteca/1`) y su `.glb`.
Se valida sin escribir nada:

```powershell
redes biblioteca validar --elemento oficial\pernos\hexagonal-iso4017\1.0
```

Comprueba el esquema, los campos obligatorios y ajenos, que `id` y `version` sean los de la
carpeta, el nivel (0–3; una pieza base sin `componentes`), `familia_redes`, la licencia, la ficha,
los parámetros, las conexiones (nombre único, eje unitario, DN, unión; a más de 1 cm fuera de la caja
del `.glb` es otra unidad), el despiece contra los objetos del `.glb` (las mismas reglas que una pieza
propia; un objeto puede llevar la `parte` de un componente) y que los triángulos declarados sean los
medidos. `data.estado` dice `valido`, `con_avisos` o `invalido`; `data.triangulos` trae
`declarados`, `medidos` y `tope`. Un error `E_BIB_ELEMENTO_INVALIDO`, `E_BIB_UNIDADES` o
`E_BIB_CONEXION` sale con `ok:false`, el archivo y el campo en `details`; los avisos
(`W_DESPIECE_*`, `W_BIB_TRIANGULOS` por encima de 20 000, 60 000 o 300 000 triángulos propios según
el nivel, D143) no cambian la salida. El `biblioteca.json` del proyecto pasa a
`redes.biblioteca.proyecto/1` (D135): uno con el esquema anterior da `E_BIB_SCHEMA` y se regenera.

**Elemento hostil (F25-02).** Un elemento de terceros solo trae datos y validarlo no ejecuta nada:
- Las rutas de `modelo`, `modelo_simple` y `origen.fuente` quedan dentro de la carpeta del
  elemento. Una absoluta, con unidad (`C:`), UNC, con `..` o con `:` da `E_BIB_RUTA_FUERA` y no se
  lee; también un enlace o una unión (junction) que lleve fuera, porque se mira la ruta canónica.
- Solo se admiten `.json`, `.glb`, `.txt` y `.md`, y en `fuente/` también `.blend`, `.sc` y `.py`.
  Otro archivo (un `.exe`, un `.bat`, un `.py` fuera de `fuente/`) da `E_BIB_ARCHIVO_NO_ADMITIDO`;
  un `.py` en `fuente/` es un dato y nunca se ejecuta al validar.
- `elemento.json` de más de 8 MB, `.glb` de más de 64 MB o carpeta de más de 256 MB dan
  `E_BIB_ELEMENTO_GRANDE`, y el archivo no se lee entero.
- Un `.glb` que pida medir más de 2 millones de triángulos, o leer más de 128 MB de accesores, da
  `E_BIB_ELEMENTO_GRANDE`. Eso pasa cuando miles de nodos o primitivas repiten una malla grande.
- Un `.glb` malformado da error, nunca pánico.

**Capas, versiones e índice (F25-03, D130, D140, D142).** Los elementos viven en tres capas, cada
una una carpeta de `<familia>/<nombre>/<MAYOR.MENOR>/`:

| Capa | Carpeta | Cómo se indica |
|---|---|---|
| `usuario` | `%APPDATA%\Redes\biblioteca` | `$REDES_BIBLIOTECA_USUARIO` la cambia |
| `empresa` | `elementos\` de la biblioteca compartida | `$REDES_BIBLIOTECA` (la misma de F20-13) |
| `oficial` | `biblioteca\` junto a `redes.exe` | `$REDES_BIBLIOTECA_OFICIAL` la cambia (en el repo, `biblioteca-oficial\`); `--sin-oficial` la apaga |

```powershell
redes biblioteca importar --elemento entrega\pernos\hexagonal-iso4017\1.0 --capa usuario
redes biblioteca lista --capa todas --versiones
redes biblioteca lista --nivel 1 --sin-oficial
redes biblioteca validar --capa D:\empresa\elementos --indexar
```

- `importar --elemento <carpeta> --capa usuario|empresa` valida el elemento como `validar
  --elemento`. Si nada lo rechaza, lo copia a la capa (el `elemento.json` el último) y lo anota en
  su `indice.json`. Si lo rechaza, la capa queda como estaba. La oficial no admite `importar`.
- Una versión publicada no se toca. Importar la misma versión con los mismos archivos no copia nada
  (`data.ya_estaba: true`); con otro contenido da `E_BIB_VERSION_PUBLICADA` (salida 5): publique
  otra versión. La versión es `MAYOR.MENOR` y se compara como número (`1.10` va después de `1.9`).
- Dos `importar` a la misma capa a la vez se turnan con el cerrojo del índice (`indice.json.lock`):
  ninguno pierde al otro.
- `lista` con `--capa oficial|empresa|usuario|todas`, `--nivel`, `--versiones` o `--sin-oficial`
  lista los elementos de las capas encendidas. Sin `--versiones`, solo la versión más alta de cada
  uno. Cada fila trae su `referencia` con capa (`usuario/pernos/hexagonal-iso4017@1.0`), nivel,
  familia, huella y `sombreado_por`: la capa más cercana que tiene la misma versión y gana sobre
  esta (usuario → empresa → oficial). Sin esas opciones, `lista` sigue listando las piezas del
  proyecto o de la compartida.
- Una capa sin carpeta (empresa sin `$REDES_BIBLIOTECA`, usuario sin variable ni `%APPDATA%`) o la
  oficial pedida con `--sin-oficial` da `E_BIB_CAPA` (salida 2). Una capa cuya carpeta aún no existe
  está vacía.
- `validar --capa <raíz>` valida cada elemento de la capa y su índice (`data.indice`: `ausente`,
  `al_dia` o `desactualizado`), sin escribir. Con `--indexar` escribe `indice.json`
  (`redes.biblioteca.indice/1`) si ningún elemento queda rechazado. Un `elemento.json` fuera de
  `<familia>/<nombre>/<MAYOR.MENOR>/` da `E_BIB_ELEMENTO_INVALIDO`.
- Con un índice al día, `lista` no abre ningún `elemento.json` (`data.capas[].indice: usado`). Uno
  que no cuadra con las carpetas o no se lee avisa `W_BIB_INDICE_DESACTUALIZADO` y Redes recorre la
  capa: más lento, mismo resultado. Un `elemento.json` que no se lee al recorrerla avisa
  `W_BIB_ELEMENTO_ILEGIBLE` y queda fuera.
- `validar --elemento|--capa … --estricto` falla también con avisos: sin errores pero con algún
  `W_*` sale `E_BIB_ESTRICTO` (salida 1) y `--indexar` no escribe. Así valida el CI la capa oficial.

**La capa oficial (F25-12, D128, D141).** Trae las 36 recetas de Blender como elementos de nivel 0
(tubo y accesorios) y 1 (válvulas, hidrante, pozo, obras de captación y unidades de planta), con
licencia CC-BY-4.0, la receta en `fuente/` y un modelo de muestra. La muestra no se cuenta (ficha de
dibujo): en un proyecto la pieza se hornea con los datos del plan como siempre.

```powershell
redes biblioteca lista --capa oficial
redes biblioteca validar --capa biblioteca-oficial --estricto
redes -p cadena.redes biblioteca hornear --receta build_elbow     # la toma de la capa oficial
redes biblioteca importar --glb mi_valvula.glb --familia agua.valvula --capa usuario --licencia CC-BY-4.0
```

- `hornear --receta X` busca la receta por nombre en `--recetas`, después en la capa oficial y por
  último en `tools\blender\` junto a `redes.exe`; las claves son las mismas en los tres sitios.
  Blender corre una copia de la receta: la capa oficial nunca se escribe.
- `importar --glb … --capa usuario|empresa` deja una pieza propia (F20-15) como elemento de esa capa:
  el `.glb` tal cual, su `<pieza>.despiece.json`, el `apoyo` de su ancla `solera`, la licencia
  (obligatoria) y `--nivel 0|1` (1 por omisión); se fija con `biblioteca fijar`. Sin `--capa` sigue
  entrando en la biblioteca del proyecto, que ninguna orden asigna ya a mano desde F25-06.

**Ensambles: `resolver` y `arbol` (F25-04, D129).** Un equipo, una sala o una instalación nombra
sus componentes por referencia (`"ref": "pernos/hexagonal-iso4017@1"`, con `cantidad`,
`parametros` e `instancias`), y Redes los resuelve en las capas hasta las piezas base. Las dos
órdenes solo leen manifiestos; no escriben nada ni necesitan proyecto:

```powershell
redes biblioteca resolver oficial/salas/camara-valvulas@1.0
redes biblioteca resolver valvulas/compuerta-bridada@1 --parametros p.json --sin-oficial
redes biblioteca arbol salas/camara-valvulas@1.0
```

- La referencia es `[capa/]familia/nombre@MAYOR.MENOR`, o `@MAYOR` para la menor más alta de esa
  mayor. Sin capa gana la más cercana, como en `lista`, y avisa `W_ELEMENTO_SOMBREADO`.
- `--parametros p.json` es un objeto `{"dn_mm": 150, "pn": 10}` con los parámetros del elemento
  pedido.
- `resolver` da `data.elementos`: cada elemento que usa el árbol, con capa, versión exacta, nivel,
  licencia y huella (BLAKE3 de su `elemento.json`). Es lo que el proyecto fijará (F25-06).
- `resolver` da también `data.instancias`: cada instancia dibujada con su `subpieza`
  `<parte>/<índice>`, su `ruta` (`valvula_2 1 › pernos_bonete 8`), su elemento y su `pos` y `giro`
  en el marco del elemento pedido. El índice corre sobre todo el árbol en el orden de los
  manifiestos y empieza en 1. El código del nodo se antepone al colocarlo (D114, F25-05). Los
  giros son cuaterniones `[x, y, z, w]`, y las transformaciones se componen en `f64`.
- `arbol` da el árbol por niveles: cada componente con su `cantidad` en el padre, su
  `cantidad_total` en todo el árbol (multiplicada nivel a nivel) y cuántas se dibujan
  (`dibujadas`). También trae la ficha con su fuente, el despiece propio y las uniones.
- `data.instancias_resueltas` cuenta por cantidad: un componente sin instancias se cuenta y no se
  dibuja (D119).
- `E_BIB_REFERENCIA` sale con el archivo y el campo en `details`. Pasa con:
  - una referencia mal formada, o un elemento o versión que no está en las capas encendidas;
  - un componente de nivel mayor que el elemento que lo usa (el mismo nivel vale: una bomba con su
    motor);
  - un parámetro que el componente no declara, o fuera de sus `valores` o de su `rango` con su
    paso. Nunca se ajusta;
  - una cantidad 0 o distinta del número de instancias, un giro que no es unitario;
  - una unión `<parte>.<conexión>` que nombra una parte o una conexión que no hay.
- `validar --elemento` y `importar --elemento` ya rechazan lo que se ve sin abrir otro elemento:
  referencia mal formada, cantidad, instancias y uniones a una parte que no existe.
- Un ciclo (A usa B y B usa A) da `E_BIB_CICLO` y nombra los elementos del ciclo.
- Más de 6 niveles de referencias, o más de 10⁶ instancias resueltas, da `E_BIB_ENSAMBLE_GRANDE`.
  Las instancias resueltas son la cantidad de cada componente por la de su padre. Se rechaza antes
  de armar el árbol.

**El elemento de un nodo desde el plan (F25-05, D132).** Un nodo del plan puede nombrar el
elemento que usa (`skills/redes-ingesta/references/plan.md`):

```json
"elemento": { "ref": "oficial/valvulas/compuerta-bridada@1.0",
              "parametros": { "dn_mm": 150, "pn": 10 },
              "fuente": "Civil 3D, Pressure Network «Red alta», parte VC-150" }
```

```powershell
redes -p red.redes importar plan --archivo plan.json [--sin-oficial]
```

- La importación lo busca en las capas encendidas, lo resuelve con su árbol y lo **fija**: el
  `.redes` guarda capa, versión, huella y archivos de cada elemento (`elementos`), y al guardar se
  copian sus `elemento.json` y `.glb` a `biblioteca\elementos\<huella>\` junto al proyecto. El
  proyecto se abre después sin ninguna biblioteca. El sobre trae `data.elementos_fijados` y
  `data.elementos_no_encontrados`.
- La versión va exacta (`@1.0`); `@1` cuenta como no encontrado.
- El elemento se gira hacia sus tubos: cada tubo va a la conexión de su DN y su rumbo, y se dibuja
  desde su boca. No se mueve ningún vértice del diseño.
- Si no está (referencia o versión que no hay, parámetro fuera de rango, elemento que no pasa
  `biblioteca validar`), la importación sigue (`ok:true`) con `W_ELEMENTO_NO_ENCONTRADO`; el nodo
  se dibuja con su pieza de respaldo, el inspector dice «elemento no encontrado» en ámbar,
  `validar` da `elemento_sin_biblioteca` y `cantidades --grupo despiece` una línea `elemento` sin
  cantidad («—», no suma).
- `validar` también avisa `elemento_conexion` (una conexión sin tubo o un tubo sin conexión) y
  `elemento_parametro` (un parámetro que contradice al nodo, como `dn_mm` frente a
  `diametro_nominal`): se muestran, no se corrigen.
- El elemento con tramos en sus bocas pone sus bocas en el eje dibujado de esos tramos (D149); su
  `apoyo` solo decide la altura si ningún tramo llega a sus bocas. Si el apoyo pediría otra altura
  más que `elemento_apoyo_tolerancia_m`, `validar` da `elemento_apoyo` (aviso, `medido` en m) y el
  inspector, en sus notas de dibujo, dice en el eje de qué tramos va y la discrepancia con su
  valor; no se corrige.

**Cambiar el elemento o la versión de un nodo: `fijar` (F25-06, D136).** Publicar una versión
nueva no cambia ningún proyecto: el revisor la pide a mano, nodo por nodo o por familia.

```powershell
redes -p red.redes biblioteca fijar --elemento oficial/valvulas/compuerta-bridada@1.1 --codigo VL-111
redes -p red.redes biblioteca fijar --elemento valvulas/compuerta-bridada@1.1 --familia agua.valvula --subtipo compuerta
redes -p red.redes biblioteca fijar --elemento usuario/valvulas/compuerta-bridada@1.1 --codigo VL-111 --dry-run
```

- `--elemento` es `[capa/]familia/nombre@MAYOR.MENOR`, con la versión exacta (`biblioteca lista
  --versiones` dice cuáles hay). Sin capa gana la más cercana y avisa `W_ELEMENTO_SOMBREADO`.
- Los nodos van por `--codigo` (se repite; un código repetido cuenta una vez) **o** por `--familia`
  `[--subtipo]`, nunca los dos ni ninguno. Un elemento se fija en nodos, no en tramos.
- Las capas son las de `lista` (mismas variables); `--sin-oficial` apaga la oficial en esta orden.
  Sin ninguna capa encendida solo vale una referencia con capa que el proyecto ya fijó.
- Resuelve el árbol una vez, valida cada elemento como `biblioteca validar` y comprueba los
  parámetros que el nodo ya tenía (los del plan, con su fuente, que se conservan) y su familia
  contra el elemento nuevo. Todo o nada: si un nodo no puede recibirlo, ninguno cambia.
- Guarda como toda orden: bajo el cerrojo del `.redes` (D147), con la copia del árbol nuevo en
  `biblioteca\elementos\<huella>\` y sin la del árbol que ya no usa ningún nodo (si ningún otro
  `.redes` ni rescate de la carpeta la cita). La carpeta de copias la comparten los `.redes` de la
  carpeta: cada guardado la retiene (`biblioteca\elementos.cerrojo`) mientras escribe y borra copias.
- Si una copia no se puede borrar (otro programa la tiene abierta), la orden sale igual `ok:true` y
  `data.copias_sin_borrar` dice cuál (`copia`: `biblioteca/elementos/<huella>`, y `motivo`); se
  puede borrar a mano.
- El sobre `biblioteca.fijar` trae `data.aplicados` (cuántos nodos cambiaron), `data.codigos`,
  `data.referencia` (la completa, con la capa que ganó), `data.huella` (BLAKE3 de su
  `elemento.json`), `data.revision` y `data.guardado`, y los avisos de las capas. Con `--dry-run` el
  sobre es el mismo con `guardado: false`, y no se escribe nada.
- Un nodo que ya tiene esa referencia no cambia: `aplicados: 0`, la revisión no sube y el journal no
  gana entrada.
- El journal gana una entrada `asignar_elemento` con la referencia completa, la huella y, si se pidió
  por código, los códigos. Esa entrada, copiada a un lote (§5.3.2), fija lo mismo en otro proyecto.
- Rechazos (`ok:false`, salida ≠ 0, nada escrito; el mensaje nombra la referencia y el nodo):
  `E_BIB_REFERENCIA` (referencia mal formada, `@MAYOR` sin menor, elemento o versión que no está en
  las capas encendidas, parámetro del nodo fuera de lo que declara el elemento; la pista dice
  `biblioteca lista --versiones`); el `E_BIB_*` de `validar` si el elemento no pasa; `E_ARG_INVALID`
  (familia del elemento distinta de la del nodo, un tramo, códigos y familia a la vez o ninguno);
  `E_STATE_NOT_FOUND` (un código que no existe, una familia sin nodos); `E_BIB_VERSION_PUBLICADA` (la
  huella pedida en un lote no es la de esa versión en la capa, o la del árbol que el proyecto ya
  fijó; la huella se compara sin distinguir mayúsculas). La pista depende de la causa: otra
  familia, un tramo, o cómo nombrar los nodos.

**`W_ELEMENTO_ALTERADO`: una versión fijada que la capa trae con otra huella (F25-06, D-1 (a)).**
Toda orden de la CLI que abre un proyecto con elementos fijados (`cantidades`, `validar`, `proyecto
info`, `fijar`…) compara la huella de cada elemento de cada árbol fijado con la que anota el
`indice.json` de su capa, con las capas de la orden (`--sin-oficial` apaga la oficial donde la orden
lo admite). Si difiere, alguien alteró una versión publicada, y el sobre trae el aviso con la
referencia, los nodos que la usan y las dos huellas (`details.referencia`, `details.nodos`,
`details.huella_proyecto`, `details.huella_capa`; el mensaje no nombra la carpeta de la capa).

- El proyecto sigue con su copia: se dibuja y se cuenta igual, y la orden no reescribe nada.
- Qué hacer: `redes biblioteca validar --capa <raíz>` dice qué cambió en la capa. Una versión
  publicada no se altera: se publica otra (`@1.1`) y se fija a mano con `biblioteca fijar`.
- Solo se lee el índice de cada capa, nunca un manifiesto: unos bytes cambiados sin rehacer el índice
  no dan el aviso (los ve `validar --capa`). Una capa sin índice o con el índice ilegible no avisa, ni
  una versión que la capa ya no tiene (en su índice o en su carpeta). Un proyecto sin elementos
  fijados no lee ninguna capa.
- Costo: leer el `indice.json` de cada capa de la que el proyecto fijó algo y buscar (sin abrirlo) el
  manifiesto de cada elemento fijado; sin recorrer la capa. Medido en release con la capa oficial y
  30 árboles fijados: +2 ms por orden (`docs/changes/archive/2026-12-15-fijar-elemento/evidencia/07-aviso-alterado.txt`);
  en una carpeta de red o con 5 000 elementos, sin verificar.
- Publicar `@1.1` sin fijarla no cambia nada: el proyecto sigue en `@1.0`, sin aviso.
- La app no lo comprueba al abrir (D-1 (a)).

**En la app: el selector «Elemento» del inspector (F25-06).** Con un nodo seleccionado, la sección
«Elemento» de la tarjeta dice qué elemento tiene fijado (o «sin elemento de la biblioteca») y trae
el botón **Cambiar elemento** (clave `elemento-elegir`).

- Las capas son las de la CLI: la app lee al arrancar `REDES_BIBLIOTECA_USUARIO` (o
  `%APPDATA%\Redes\biblioteca`), `REDES_BIBLIOTECA` (su `elementos\`) y `REDES_BIBLIOTECA_OFICIAL` (o
  `biblioteca\` junto al programa). La oficial no se apaga desde la app: esa preferencia es del
  panel Bibliotecas (F25-14).
- Abrir un proyecto no lee ninguna capa (D-1 (a)). La app las lee la primera vez que se pulsa
  **Cambiar elemento**, y una sola vez por sesión: si una capa cambia, se ve al volver a abrir la app.
- Lista los elementos de las capas encendidas cuya `familia_redes` es la del nodo, cada uno con sus
  versiones (`1.1 · oficial`), de la capa más cercana que la tiene. La fijada dice «(actual)».
  Cada versión tiene la clave `elemento-version-<capa>/<familia>/<nombre>@<versión>`.
- Elegir una aplica `asignar_elemento` con esa referencia (con capa) para el nodo, como
  `redes biblioteca fijar --elemento <ref> --codigo <nodo>`: deja el mismo proyecto, la misma entrada
  del journal y, al guardar, las mismas copias. `Ctrl Z` lo deshace (nodo, árbol fijado y entrada) y
  `Ctrl Y` lo rehace. El elemento nuevo se dibuja con su modelo cuando se guarda, porque se dibuja
  desde la copia junto al `.redes`; hasta entonces el nodo lleva su pieza de respaldo.
- Elegir la versión que el nodo ya tiene no cambia nada («VL-111 ya tiene …»).
- Un rechazo (parámetro del nodo fuera de lo que declara la versión, elemento que no pasa
  `validar`…) pone en la barra de estado «No se fijó <ref> en <nodo>: <motivo>», y el proyecto no
  cambia.
- Sin ninguna capa encendida dice «No hay bibliotecas encendidas», con las variables que las
  encienden. Una capa que no se puede leer da «No se pudieron leer las bibliotecas: <motivo>». Si
  ninguna capa trae elementos de la familia del nodo: «Ninguna biblioteca encendida trae elementos
  de <familia>».

### 5.8 Paquete portable (F11, F17-10)

`powershell -File scripts\empaquetar.ps1` (`-SinCompilar` para no recompilar) deja en
`out\paquete\redes-<versión>-windows-x64\` y en su `.zip`: `redes-app.exe`, `redes.exe`, las demos
(la cadena ya horneada con las 29 recetas y su `demo\biblioteca.json`), `tools\blender\` (recetas,
módulos compartidos y pilotos), `skills\` (con sus referencias), las fichas de familia con su índice (`docs\familias\fichas\`, F20-09: el botón **Ficha** y `redes ficha` las buscan ahí), la guía y la licencia. La cadena
se hornea al empaquetar con el `redes.exe` del paquete; la caché se guarda en `out\paquete\cache`
y Blender solo corre la primera vez o si cambia una receta. Sin `.blend` (es para quien hornea).

---

## 6. Flujo de aprobación

```
importar  →  revisar en 3D  →  aprobar / observar  →  proyecto aprobar  →  exportar
                │                     │
                │                     └─ observado: vuelve a la app de origen
                └─ pendiente: nadie lo ha mirado
```

1. Importar (los objetos nacen **pendientes**).
2. Recorrer el modelo con la lista de pendientes y la vista 3D.
3. Aprobar lo correcto; observar lo que debe corregirse en la herramienta de diseño.
4. `redes proyecto aprobar` verifica que no quede nada pendiente ni observado (ninguna
   observación abierta).
5. Exportar a DXF y entregar.

**Por qué por objeto y no un botón:** el acta de revisión debe poder decir qué se aprobó y qué
no. Un «aprobar todo» convierte la revisión en un trámite.

---

## 7. Entrada de datos desde otras aplicaciones

Los formatos ajenos los convierte un agente con la skill `skills/redes-ingesta` a un plan
`redes.plan/1`, que se valida e importa con `redes importar plan` (D5). La skill tiene una
referencia por formato en `skills/redes-ingesta/references/`:

| Origen | Camino | Referencia |
|---|---|---|
| DXF escrito por Redes (capa `REDES_INFO`) | `redes importar dxf` | — |
| Civil 3D / AutoCAD (DXF ajeno, LandXML) | skill → `importar plan` | `dxf-civil3d.md` |
| SWMM | skill → `importar plan` | `swmm.md` |
| EPANET | skill → `importar plan` | `epanet.md` |
| Excel / CSV / informes de Civil 3D | skill → `importar plan` | `tablas.md` |
| SIG (GeoJSON, Shapefile) | skill → `importar plan` | `geojson-sig.md` |
| Topografía (PNEZD/PENZD/NEZ, DXF, LandXML, MDT) | skill → `importar topografia` | `topografia.md` |
| Ortofoto (PNG/JPEG + world file, GeoTIFF; ECW o JP2 vía GDAL) | `importar ortofoto` (skill si hay que convertir o falta el CRS) | `ortofoto.md` |
| Ficha técnica o catálogo del fabricante (PDF, tabla, web) | skill `skills/redes-catalogo` → `importar catalogo` | `contrato.md`, `fichas.md` |
| Pieza propia modelada en Blender (`.glb`) | skill `skills/redes-modelado` → `biblioteca importar` con `<pieza>.despiece.json` | `modelado.md`, `despiece.md` |

Contrato del plan: `references/plan.md`. Procedimiento y reglas: `skills/redes-ingesta/SKILL.md`.

**Regla:** un nodo sin planta no se dibuja ni se coloca en (0,0): se pide la coordenada o se
descarta con su motivo. Sin planta no hay 3D.

---

## 8. Problemas frecuentes

| Síntoma | Causa | Solución |
|---|---|---|
| «E_CRS» al importar | La entrega no declara CRS, el código no está en la tabla, las coordenadas no casan con el CRS (grados con uno proyectado), PSAD56 sin transformación o `crs` y `--crs` distintos | Declarar el CRS real (`proyecto.crs` o `--crs`) y, desde PSAD56, la transformación publicada (`--transformacion EPSG:3990`…); si no consta, preguntar a quien hizo la entrega |
| «E_DATUM» al importar | Plan y topografía declaran datums verticales distintos | Convertir en origen y declarar el mismo `datum_vertical` |
| «E_TOPO_…» al importar topografía | Número repetido, misma planta con otra cota, referencia a un punto que no existe, polígono que se corta, quiebres que se cruzan | El mensaje cita los puntos: corregir la traducción o preguntar al usuario |
| El terreno rellena una quebrada o cubre un patio | Faltan líneas de quiebre o contorno en la topografía | Revisar la clasificación por códigos (`topografia.md` §4) |
| Todo apilado en un punto | El origen no traía coordenadas | Pasar `--coords` a la skill |
| «E_TOPO_ORPHAN_LINK» | Un arco apunta a un nodo que no entró | Revisar `desde`/`hasta` en el plan |
| «E_STATE_DUPLICATE_NAME» | Código repetido entre objetos vivos (uno dado de baja se puede reutilizar) | Renombrar en el origen |
| El pozo sale como un disco gris plano | Falta la solera, o faltan a la vez tapa y terreno | Declarar `cota` (solera) y `cota_terreno`/`cota_tapa` en el plan, o el TIN |
| El tramo sale como una línea gris fina | No trae cotas (ni las suyas ni las de sus nodos en su referencia) | Declarar `cota_solera_inicio/fin`, la Z de `vertices` con `referencia_z` o la `cota_eje` de sus nodos |
| El tramo sale como una línea fina de su color | Tiene cotas pero no `referencia_z`, o no tiene diámetro (D27) | Declarar `referencia_z` (`eje`, `solera` o `clave`) y `diametro_mm` o `diametro_interior_mm`; la leyenda y el inspector dicen cuál falta |
| `validar` da `recubrimiento` o `pendiente` «no evaluable» en una red a presión | Sus cotas son del eje (o de la clave) y no se convierten en solera (D27) | Es lo esperado: la app no deduce la solera |
| El inspector muestra `—` | El origen no traía ese dato | Es correcto: no se inventa |
| Un accesorio, válvula, planta, cámara, arqueta o tanque sale como un disco gris plano | Sin DN propio ni común a sus tramos, codo sin ángulo ni dos tramos, accesorio sin `cota_eje`, ni tramos con cotas, ni solera, o sin `largo` × `ancho` (ni `diametro_interior` o `diametro` en tanques y cámaras) (D36, D45); el inspector dice cuál en «dibujo: …» | Declarar `diametro_nominal` (y `angulo` del codo, la desviación), la `cota_eje` o las medidas en planta |
| Un nodo aparece en `detalle_descartes` «sin ninguna cota» | No trae solera, tapa ni terreno, y no hay TIN en su planta | Darle al menos una cota en el plan |
| La app va lenta al girar | Compilada en debug | `cargo build --release` y usar `--release` |
| «E_IO_BLOQUEADO» nombrando un `.redes.cerrojo` | Otra orden de `redes` (o el Guardar de la app) retiene ese `.redes` más de 10 s: una orden larga como `hornear` | Esperar a que termine y volver a correr la orden |
| «E_PROJ_CAMBIO_EN_DISCO» al guardar | Otro proceso guardó el `.redes` después de que se abriera | En la CLI, volver a correr la orden; en la app, los cambios siguen en la ventana y cada Guardar vuelve a rechazarse; al cerrar quedan en el rescate, que al abrir de nuevo se ofrece como de otra revisión (Conservar o Descartar). No hay «guardar de todos modos» ni fusión: se rehacen sobre el `.redes` vigente |
| «E_FMT_NOT_REDES» al importar un DXF | El DXF no lo exportó Redes (no trae la capa `REDES_INFO`) | Adaptarlo con la skill de ingesta e `importar plan` |

---

## 9. Glosario mínimo

| Término | Significado |
|---|---|
| **Pozo** | Cámara de registro de alcantarillado (manhole) |
| **Colector** | Tubería de alcantarillado por gravedad |
| **Emisario** | Tramo final hasta el cuerpo receptor |
| **Vertedero / descarga** | Estructura de entrega o alivio |
| **Llave** | Dispositivo en la frontera red–usuario (corporación, banqueta, hidrante) |
| **Válvula** | Dispositivo dentro de la red (compuerta, mariposa, retención, aire…) |
| **Cota de solera (invert)** | Fondo interior de la tubería o del pozo |
| **Cota de clave** | Punto más alto del interior de la tubería (clave = solera + DI). No es la solera |
| **Cota de tapa** | Boca del pozo / rasante |
| **CRS** | Sistema de referencia de coordenadas (UTM, origen MAGNA-SIRGAS, transversa local…) |
| **TIN** | Malla triangular del terreno |
| **Dato** | Número que vino de otra app, con unidad y fuente; nunca se recalcula |

---

## 10. Límites (leer antes de prometer)

1. **No calcula.** Ni hidráulica, ni hidrología, ni excavación, ni presupuesto.
2. **No verifica cumplimiento normativo.**
3. **No edita el diseño**: se corrige en la aplicación de origen y se reimporta.
4. **No genera DWG nativo**: entrega DXF; el DWG se guarda desde el CAD.
5. **No es colaborativo en tiempo real**: un archivo, un revisor.
6. La vista 3D usa algoritmo del pintor: con geometría que se cruza puede haber algún artefacto
   de orden; el detalle fino se ve en el CAD.
