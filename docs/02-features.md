# 02 — Funciones: qué hace Redes, qué no y qué falta

> Inventario vigente, comprobado contra el código el **2026-12-04** (rama `main` en `8bf0ff0`, tras
> F15-15): `redes esquema` (comandos, opciones y códigos, que salen del propio código), `--help` de
> cada orden, `crates/redes-app/src/*.rs` (botones, paneles, escenas y opciones de arranque),
> docs/04, docs/18, docs/22 (D1–D47), docs/24 y docs/25. Es lo primero que lee un usuario o un
> colaborador nuevo. Si el código y este documento discrepan, manda el código: se corrige aquí en el
> mismo commit.

**Estado** de cada función (columna «Estado»):

- **usuario**: hecha y aprobada por el usuario, directamente o porque ratificó la decisión en que se
  apoya o la aprobación del consejo (D32, ratificada el 04/12).
- **consejo**: hecha y aprobada por el consejo de revisores; pendiente de que el usuario la ratifique.
- **hecho**: hecha y probada; pendiente del consejo o de aprobar sus capturas (lo dice la fila).
- **parcial**: funciona, con los límites que dice la fila.
- **ticket**: no existe todavía; el ticket está en [docs/18](18-backlog.md).

Las funciones de fases cerradas antes de que se registrara la aprobación (F6–F14) figuran como
**hecho**. Las decisiones D# están en [docs/22](22-decisiones.md). El 04/12 el usuario ratificó D32
(capturas aprobadas por el consejo), D35–D39 y D41–D45; antes, D21, D26 y D40. **D47 ratificada el 04/12.** Las capturas que aún esperan al consejo se dicen en cada fila (carpetas de `out/`).

Cada fila dice qué hace, cómo se usa (orden de la CLI o botón y panel de la app), sus límites (qué
no hace y qué muestra `—` o «sin dato»), los avisos `W_*` y errores `E_*` que da y la decisión en que
se apoya. El catálogo completo de códigos está en §12.3.

## Mapa de features

| Área | Qué cubre | Cuántas | Sección |
|---|---|---|---|
| Entrada | plan `redes.plan/1`, DXF propio, reimportar, catálogo del fabricante, zonas, `trazado`, referencia de Z | 2 formatos propios + catálogo | [§2](#2-entrada) |
| Revisión en 3D | vista GPU, pintor, detalle adaptativo y por distancia, capas, cámaras, foco, corte, explosión, rayos X, perfil, revisión, deshacer, guardar en segundo plano, capturas | 33 escenas de captura | [§3](#3-revisión-en-3d-app) |
| Inspector | geometría, latitud y longitud, ficha, todos los atributos con unidad y fuente, longitudes del tramo con su origen, despiece, catálogo, pieza horneada o de respaldo, biblioteca, datos, peso | — | [§4](#4-inspector) |
| Piezas de respaldo | dibujar solo lo declarado: DI interior, DN de los tramos, codos por desviación, accesorios en su eje, símbolo «sin dato», sin tamaños inventados | — | [§5](#5-piezas-de-respaldo-dibujar-solo-lo-declarado) |
| Validar | reglas geométricas y de integridad, umbrales del usuario con su fuente, panel Validación | 20 reglas | [§6](#6-validar) |
| Cantidades y despiece | `cantidades` (3D de cuadrícula y planta), despiece por pieza, lista de materiales sin precios, peso solo con densidad declarada | 7 grupos | [§7](#7-cantidades-y-despiece) |
| Biblioteca y recetas | recetas de Blender, horneado en lote con caché, biblioteca compartida, piezas propias, fichas, fuente de cada medida | 29 recetas · 46 familias / 312 subtipos | [§8](#8-biblioteca-recetas-y-fichas) |
| Terreno | topografía, LAS, TIN, teselas, sombreado, curvas, ortofoto, superficies, calidad del levantamiento | — | [§9](#9-terreno) |
| Coordenadas | CRS obligatorio, reproyección, PSAD56, datum vertical, época, área de uso | — | [§10](#10-coordenadas) |
| Salida | DXF, GeoJSON, glTF, perfil, vista SVG, acta, comparar entregas | 7 formatos | [§11](#11-salida) |
| CLI para agentes | sobre JSON, `esquema`, órdenes, códigos, variables de entorno | 43 órdenes · 102 códigos (79 `E_*`, 23 `W_*`) | [§12](#12-cli-para-agentes) |
| Skills | `redes-ingesta`, `redes-catalogo`, `redes-modelado` | 3 | [§13](#13-skills) |
| Proyecto y calidad | formato `.redes`, demos, paquete, journal, rendimiento, pruebas, capas internas | 1118 pruebas · 515 mutaciones | [§14](#14-proyecto-paquete-calidad-y-arquitectura) |
| Lo que NO hace | los límites duros | — | [§15](#15-lo-que-no-hace-por-decisión) |
| Lo que falta | tickets abiertos por área | — | [§16](#16-lo-que-falta) |

## 1. Qué es y para quién

Redes es un **visor y revisor 3D** de redes de agua potable y alcantarillado **ya diseñadas** en
otras aplicaciones (Civil 3D, SWMM, EPANET, Excel, SIG). Sirve a quien revisa un diseño: lo carga,
lo recorre en 3D, deja observaciones, lo aprueba y lo devuelve al CAD en DXF. Hay dos binarios:

- `redes-app`: el visor de escritorio (Rune, Windows 10/11 x64, DX12).
- `redes`: la CLI, con salida JSON `redes.envelope/1`, pensada para agentes.

Todo funciona con la app compilada y la CLI, sin el repo (D23). No calcula, no verifica normativa
y no edita el diseño (§15). Todo número es un `Dato{valor, unidad, fuente}`; lo que falta se muestra
`—` y nunca se inventa (D4). La app es global: no trae normas de ningún país; cada usuario trae la
suya (D40). Arquitectura: [docs/01](01-arquitectura.md). Uso paso a paso: [docs/04](04-guia.md).

## 2. Entrada

### 2.1 Entregas de la red

| Función | Estado | Cómo se usa | Límites, avisos y errores | Referencia |
|---|---|---|---|---|
| **Plan JSON `redes.plan/1`**: nodos y tramos con familia, subtipo, código, atributos, vértices y cotas; `datos` con fuente; terreno `[[E,N,Z],…]`; `zonas`; catálogos nombrados por zona y por objeto; `extremo_libre`; `crs`, `transformacion`, `epoca` y `datum_vertical` | hecho | `redes importar plan --archivo plan.json [--crs X] [--transformacion EPSG:N] [--epoca 2016.43] [--dry-run]`; lo escribe un agente con la skill `redes-ingesta` | contrato estricto: campo desconocido → `E_FMT_CAMPO` con el campo válido sugerido; otra versión → `E_FMT_VERSION`; JSON roto → `E_FMT_PARSE`; nada se rellena (lo ausente es `—`); un código repetido (también entre nodo y tramo) se descarta y lo dice `detalle_descartes` (D11); cada objeto que no entra da `W_OBJETO_DESCARTADO`; zonas mal formadas → `E_ZONA`; CRS → `E_CRS`, `E_CRS_FUERA_DE_AREA`; datum distinto del proyecto → `E_DATUM`; otra época → `W_EPOCA_DISTINTA` | D5, D11, D25, F12-03, F12-15, [skill plan](../skills/redes-ingesta/references/plan.md) |
| **DXF exportado por Redes** (capa `REDES_INFO`), ida y vuelta sin pérdida: familia, subtipo, código, atributos, datos, cotas (también la del eje: el nudo con solo `cota_eje` vuelve y se inserta a esa cota), extremos de tramo por código (`REDES\|1\|L`, campos 9 y 10, nunca por cercanía), `sin_dato` del tramo (campo 11), referencia de Z (campos 12 y 13), zonas (`REDES\|1\|Z`) y CRS (`REDES\|1\|CRS\|`) | usuario (D35 ratificada el 04/12) | `redes importar dxf --archivo x.dxf [--crs X] [--transformacion] [--epoca]` | un DXF de otra aplicación → `E_FMT_NOT_REDES`: lo adapta un agente con la skill; un DXF de Redes anterior a RD-B1 no trae los extremos y sus tramos no entran (se reexporta; sin legado); lo que no entra da `W_OBJETO_DESCARTADO` por objeto; la época no viaja en el DXF (RD-T10b) | D1, D35, F8-01, F20-00f, F21-10, RD-B1, RD-I1 |
| **Referencia de Z de cada tramo** (`referencia_z`: `eje`, `solera` o `clave`) con su fuente: el tubo se dibuja desde ella con el DI declarado, el del catálogo o el DN, sin convertirla; sin diámetro o sin referencia, línea a la cota declarada con el motivo en la leyenda («Tuberías como línea»), el inspector y `objeto lista`; viaja en el DXF (rótulo `Z=eje`), el GeoJSON, el perfil y `proyecto diff` | hecho (capturas en `out/rd-i2/` pendientes del consejo; D27 del usuario, sus precisiones del orquestador pendientes de ratificar) | plan: `"referencia_z": "eje"` en el arco (o la `cota_eje` de sus nodos); la skill pregunta qué es `Elev` en EPANET | las reglas que leen soleras (`contrapendiente`, `pendiente`, `salto_pozo`, `recubrimiento`, holgura de `separacion`) dan `no_evaluable` en un tramo de eje o de clave: no se deriva la solera | D27, RD-I2 |
| SWMM `.inp`, EPANET `.inp`, DXF de Civil 3D, GeoJSON/SIG, tablas Excel/CSV | hecho (por skill) | la skill [`redes-ingesta`](../skills/redes-ingesta/SKILL.md) escribe el plan → `importar plan` | sin adaptadores en el código (D5): la app no lee esos formatos | D5, [docs/03](03-skill-ingesta.md) |
| **Reimportar** una entrega nueva sin perder la revisión: empareja por código, conserva estados y observaciones, reinicia a pendiente el aprobado cuyo diseño cambió (cotas a 0,001 m, planta a `--tolerancia-pos`); el motivo va en el sobre (`cambiados[].cambios`, `reiniciados`) y en el journal | hecho | `redes importar reimportar --archivo nuevo.json [--formato plan\|dxf] [--aceptar-bajas] [--tolerancia-pos 0.01] [--crs X] [--transformacion] [--epoca] [--lado-max …]` | dar de baja objetos con revisión exige `--aceptar-bajas` (`E_STATE_BAJAS_CON_REVISION`); no escribe observaciones en nombre del revisor; conserva en cada objeto que sigue con la misma familia el modelo de `biblioteca aplicar`/`hornear` y sus datos `modelo:<id>` (F18-10, D64); cada reimportación añade una fuente; con terreno en el plan, avisos `W_TOPO_*`; `W_OBJETO_DESCARTADO` | D9, F13-06 |
| Importar o reimportar desde la app | ticket | hoy solo por CLI | — | F18-02 |

### 2.2 Catálogo del fabricante, zonas y trazado

| Función | Estado | Cómo se usa | Límites, avisos y errores | Referencia |
|---|---|---|---|---|
| **Catálogo `redes.catalogo/1`** por red y material: `fabricante`, `linea`, `norma` del producto, `material` (PVC, PEAD, hierro dúctil, hormigón, PRFV, acero, polipropileno), `trazado`, `unidad_dn` (mm o pulgadas), `fuente` (documento, edición, URL), `red` opcional, `densidad` del material opcional con su referencia (F15-11c); por tubo: DN, clase, DE y DI, espesor, SDR, serie S, PN, longitud, junta (elastomérica, cementada, termofusión, electrofusión, brida, mecánica, roscada) con su inserción, deflexión de junta y radio mínimo de curvatura (m o veces el DE); accesorios por tipo, ángulo y bocas | usuario (F20-00c/e), hecho (F20-00a/b) | `redes importar catalogo --archivo x.catalogo.json --red agua\|saneamiento [--zona Z] [--tramos A,B] [--dry-run]`; lo escribe un agente con la skill `redes-catalogo`; ejemplos reales en `demo/catalogos/` (PVC Plastigama, PEAD Pavco Wavin) | se valida sin inventar: falta un dato → `E_CATALOGO_FALTA` con campo y DN; lo no publicado se declara `no_publicado`/`no_aplica`; espesor o DI obligatorio por fila; `E_CATALOGO_VALOR`, `E_CATALOGO_DUPLICADO`, `E_CATALOGO_RED`; la densidad solo pesa el despiece de las piezas horneadas con el catálogo (D51) | D22, F20-00a, F20-00b, F20-13 |
| Asignación del catálogo **tramo → zona → red y material**, como la dice la entrega | usuario | `--tramos`, `--zona`, o `catalogo` del objeto y `catalogos` de la zona en el plan (todo o nada) | la app no elige catálogo; tramo de otra red o material, o zona no declarada → `E_CATALOGO_ASIGNACION` | F20-00e, F20-00f |
| **Zonas** del plan: grupo con nombre, por `codigos` o por `poligono` en planta | usuario (F20-00e), hecho (F20-00f) | `zonas` en `redes.plan/1`; viajan en el DXF propio | solo agrupan para asignar catálogo; la app no traza zonas; `E_ZONA` si están mal formadas; `validar` informa `zona_catalogo_doble` y `zona_borde` | F20-00e, F20-00f |
| **`trazado` flexible o rígido** (obligatorio en el catálogo): el flexible (PEAD) se curva con su radio mínimo y no pide codo; el rígido (PVC) solo gira con un codo del catálogo o dentro de la deflexión de su junta | usuario | lo lee `validar` (`cambio_direccion`) y la vista 3D curva el tubo flexible | solo informa lo que el catálogo no cubre (D6); no rediseña el trazado | D22, F20-00d, F20-14 |
| Piezas de tubo, codo, tee y reducción con las medidas de la fila del catálogo (red, material, DN, clase; ángulo y bocas en el accesorio), cada valor con su fuente | usuario | `redes biblioteca hornear` (`especificacion` en la salida y en el manifiesto) | sin fila, la pieza genérica rotulada «sin especificación de fabricante»; lo `no_publicado` queda `—` o usa la forma de la receta, rotulado | D22, F20-00c |

## 3. Revisión en 3D (app)

| Función | Estado | Cómo se usa | Límites | Referencia |
|---|---|---|---|---|
| **Vista GPU por omisión**: pase 3D con profundidad, instancias, 3 niveles por radio en pantalla y recorte por tronco, en la tarjeta que haya; pide la de alto rendimiento | hecho (pendiente del consejo; D21 ratificada) | se abre así; `WGPU_ADAPTER_NAME` o `WGPU_POWER_PREF=low` eligen otra; `--gpu3d` y `REDES_GPU3D=1` ya no cambian nada | solo DX12 (Vulkan/GL descartados por el usuario, F21-11b); búfer tope `min(512 MB, max_buffer_size)`, avisado en la barra | F14-05, F21-11, D21, [docs/16](16-fase-4-5-gltf-y-3d.md) |
| **Pintor por CPU** | hecho | `--cpu` o `REDES_GPU3D=0`; dibuja Corte, Explosión y Rayos X mientras están activos y toma el relevo si a los 20 s no hay adaptador | dibuja un corte de 30 000 triángulos del terreno; sombrea por cara; sin vista suavizada ni textura de ortofoto | F21-11 |
| **Detalle adaptativo** del terreno: empieza por la clase de tarjeta (sin tarjeta 200 000 triángulos, integrada 1 M, dedicada 2 M; menos con búferes pequeños) y sigue los fps con histéresis | hecho (pendiente del consejo; D21 ratificada) | panel **Rendimiento** (adaptador, clase, backend, límites) con **automático / bajo / medio / alto**; `REDES_DETALLE` | solo cambia lo que se dibuja: cotas, perfil y `validar` leen el TIN completo (D21) | F21-11, D21 |
| **Detalle por distancia en toda la escena**: piezas, modelos horneados, tubos y terreno con una sola regla por tamaño en pantalla (`scene_lod`), presupuesto del escalón, prioridad al pivote e histéresis | usuario (consejo 2-1 el 03/12, ratificado con D32) | panel **Rendimiento** («Piezas: N completas, N simplificadas, N en caja…»); `REDES_DETALLE` | solo presentación: cantidades, despiece y salidas leen las mallas completas; niveles de los modelos derivados en Rust (horneados en Blender: F21-12b); el pintor sigue con su regla (F21-12c) | F21-12, D21 |
| **Aviso sin tarjeta gráfica** (WARP u otro adaptador por software): banda no bloqueante, arranca en detalle bajo | hecho (pendiente del consejo) | botón **Entendido** la cierra | — | F21-11 |
| Cámara orbital | hecho | botón izquierdo gira, derecho o central desplaza, rueda acerca; flechas ← → giran 15° y ↑ ↓ 5° (sin modificadores, F18-05) | — | — |
| Cámaras fijas | hecho | barra: **Encuadrar**, **Planta**, **Isométrica**; panel «Cámaras»: Planta, Isométrica, Perfil (vista lateral rasante) | — | — |
| Capas | hecho | chips **Terreno**, **Alcantarillado**, **Agua potable**, **Nodos** (piezas y etiquetas de los nodos; F18-01), **Edificios** | — | [docs/11](11-modos-inspeccion.md) |
| **Buscar** por código, familia o red | hecho (capturas en `out/f18-21/` pendientes del consejo; D74 ratificada por el usuario el 08/12) | `Ctrl K` o el campo **Buscar** del panel izquierdo (combobox de rune-kit): los códigos que empiezan por lo escrito y después la familia o la red, en orden natural; Enter o clic **selecciona y encuadra** con la vista de revisión (Foco) y el teclado vuelve a la vista (F18-21c); `Esc` cierra; en capturas, con `--script` | hasta 60 resultados: con más, se escribe más | F18-21, D74, [docs/04](04-guia.md) |
| **Filtro** por estado de revisión y por familia | hecho (captura en `out/f18-21/` pendiente del consejo; D74 ratificada por el usuario el 08/12) | panel **Filtro**: Todos, Pendientes, Aprobados, Observados y una familia del proyecto; lo filtrado se **oculta** en la vista (pintor y GPU) y no se selecciona con un clic; la leyenda dice el filtro y «N de M objetos a la vista»; al activarlo, y con **Encuadrar**, la cámara encuadra lo que queda y lo nombra aunque esté lejos (F18-21b); `--filtro-estado` y `--filtro-familia` en las capturas | estado de la vista: no se guarda ni entra en el journal | F18-01, F18-21b, D74 |
| Leyenda por forma y color con conteos (red y estado de revisión) | hecho | panel izquierdo | — | — |
| Selección por clic con rejilla espacial | hecho | clic sin arrastrar; o **Buscar** (`Ctrl K`) | lo que el filtro oculta no se selecciona con un clic | F14-07, F18-21 |
| Foco: vista de revisión del objeto seleccionado (nodo o unidad de cerca en isométrica con sus tramos; tramo entero desde detrás de su primer extremo con grosor visible; distancia siempre finita; abre el terreno sobre lo enterrado y sube la elevación lo justo para verlo por la zanja; la etiqueta del objeto, también la de un tramo, siempre se dibuja, F18-22b) | hecho (capturas en `out/f18-22/` pendientes del consejo; D69 ratificada por el usuario el 08/12) | **Foco** o tecla `F`; el clic solo selecciona y no mueve la cámara; `--seleccion <código>` encuadra igual en las capturas; **Salir** vuelve a la vista general | — (desde F18-05 el aviso «rueda para acercar, flechas para girar» dice lo que hacen las teclas) | F6-07, F18-22, F18-22b, D69, [docs/11](11-modos-inspeccion.md) |
| Corte vertical orientable con poché: a lo largo del tramo seleccionado, a través del E local por un nodo o por el objetivo; quita el lado de la cámara; recorta también el terreno y dibuja la línea de terreno | hecho (captura en `out/f18-04/` pendiente del consejo; D66 ratificada el 08/12) | **Corte**; **Girar corte** (15°) o Alt + rueda lo gira; Shift + rueda lo desplaza; la barra dice la traza (`corte 90° ·`); `--corte-tramo <código>` (encuadra de cerca el último extremo del tramo, cortado, F18-04b) y `--corte-angulo <grados>` en las capturas | un tramo con quiebres se corta por su cuerda; solo lo dibuja el pintor | F10-02, F18-04, D66 |
| Rayos X (lo enterrado translúcido) | hecho | **Rayos X** o `--rayos-x`; en la vista GPU también **Terreno → Obras visibles**, apagar Terreno o `--sin-terreno` | — | F10-04, F21-09 |
| Explosión de la pieza enfocada | hecho | **Explosión**; Shift + rueda la abre | — | [docs/11](11-modos-inspeccion.md) |
| Curva del tubo flexible en 3D | usuario | automática con `trazado: flexible` | el tubo elegido aún no se tiñe de verde (ticket de F20-14) | F20-14 |
| Modelos `.glb` de biblioteca en su nodo **en lugar de** la pieza paramétrica, apoyados en su ancla | hecho | automático; el pintor dibuja la malla entera hasta 20 000 triángulos y un proxy por encima (con aviso) | — | F6-01…05, F17-03 |
| Perfil longitudinal en panel | hecho | botón **Perfil** del inspector de un tramo; **Cerrar perfil** | — | F13-02 |
| Estados pendiente / aprobado / observado (observado ⇔ alguna observación abierta) | hecho | panel «Revisión» con conteos; **Aprobar** y **Observar** en el inspector | aprobar con observaciones abiertas falla (`E_STATE_OBS_ABIERTAS`) | D7 |
| Observaciones con historial: añadir, cerrar, listar | hecho | inspector, sección «Observaciones»: texto, **Añadir observación**, **Cerrar** | nunca se sobrescriben; cerrar la última deja el objeto pendiente, no aprobado | D7, F13-03 |
| Reabrir, aprobar el proyecto, acta, exportar, reimportar | ticket | solo por CLI (§12) | — | F18-02 |
| Deshacer y rehacer 20 pasos: revisión, modelo asignado, superficie de referencia y aspecto del terreno, todos por la `Sesion` del núcleo y con su comando en el journal (la app cambia el proyecto por un solo camino, `State::apply`; F15-14c; el modelo, por `asignar_modelo` desde F15-14e) | hecho | **Deshacer**, **Rehacer** | — | F14-08, F15-14c, F15-14e, D46 P7, D57 |
| **Guardar en segundo plano**: un hilo trabajador escribe la instantánea del proyecto del momento de pulsar, atómica (temporal + renombrar) y sin NaN; un guardado a la vez y el último pedido en cola; la ventana queda limpia solo si no se editó durante el guardado; cerrar o salir espera al guardado en curso | hecho (captura en `out/f15-09/` pendiente del consejo; D44 ratificada) | **Guardar** (`Guardar *` con cambios; **Guardando…** mientras escribe, «guardando…» en la barra) | un fallo deja los cambios sin guardar y la barra dice «No se pudo guardar: E_X: …»; un fallo al cerrar se va con la ventana (F15-09b); banco de 20k tramos y 1 M puntos: 300 ms → 2 ms en el hilo de UI (docs/21 §4.29) | F15-09, D44 |
| Etiquetas de código con carriles anti-solape (hasta 28) | hecho | automáticas | — | F10-03 |
| Exageración vertical: solo el dibujo, las cotas mostradas son las declaradas | hecho (captura en `out/f18-04/` pendiente del consejo) | botón **Vertical ×N** (×1, ×2, ×5, ×10); por omisión ×2,0, ×2,6 con contexto urbano, ×1 en foco; `--exageracion <k>` en las capturas | el perfil del inspector conserva su ×10 propio (F18-18) | F18-04, D66 |
| Abrir proyecto | parcial | `redes-app --abrir x.redes` (o `-p`, `--project`, una ruta `.redes` suelta, `REDES_PROJECT`) | sin diálogo; sin nada abre el demo; si lo pedido falla abre un proyecto vacío **sin CRS** («—») y lo dice | D25 |
| **Capturas y árbol sin ventana** | hecho | `--snap out.png --scene <escena>`, `--tree arbol.json`, `--size`, `--scale` (Rune); `--objeto <código>` (o `REDES_OBJETO`) para las escenas de un objeto; `--seleccion <código>` selecciona un nodo o tramo en cualquier escena y el inspector lo muestra (clave `inspector-codigo` en `--tree`; código inexistente: salida 2 y sin captura, F18-05); opciones del terreno (§9) para cualquier escena. **33 escenas**: `iso`, `planta`, `perfil`, `perfil-colector`, `detalle`, `terreno-cerca`, `pueblo`, `ciudad`, `calle`, `catalogo`, `vitrina`, `pozos`, `captacion`, `obra`, `pieza`, `foco`, `corte`, `explosion`, `pozo-modelo`, `codo-modelo`, `tee-modelo`, `reduccion-modelo`, `valvula-modelo`, `hidrante-modelo`, `ptap`, `ptar`, `unidad`, `unidad-corte`, `tubo`, `tubo-corte`, `fuente`, `guardando`, `validar` (`--regla`, `--vista planta\|perfil`, `--distancia`, `--azimut`, `--elevacion`, `--rotulo arriba`) | escenas que no muestran el respaldo enterrado (RD-I7e), `fuente` vacía con un tramo sin cotas (RD-M5c), `validar --vista perfil` sin hallazgos (RD-I8b) | [docs/00](00-investigacion-rune.md), docs/18 (plantilla de capturas) |
| Banco de terreno grande | hecho | `redes-app --banco-terreno todo [--puntos …] [--frames 120] [--limite-s 120] [--limite-ram-gb 6] [--adaptador …] [--tambien nvidia]` y sus variantes (`--curvas`, `--densidad`, `--ortofoto-px`, `--segunda-superficie`, `--suavizado`) | herramienta de medida, no de uso | F21-00, [docs/21](21-cifras-medidas.md) §4.14 |
| **Solo lectura**: no hay controles para editar el diseño | hecho | prueba `el_inspector_no_edita_parametros_del_diseno` | la app solo escribe la revisión y el modelo 3D asignado | D12 |

## 4. Inspector

Panel derecho de la app; lo mismo sale por la CLI en `proyecto info`, `objeto lista`, `ficha` y
`cantidades`.

| Función | Estado | Qué muestra | Límites | Referencia |
|---|---|---|---|---|
| Cabecera del objeto | hecho | código, familia, subtipo, estado; **Aprobar**, **Observar** y sus observaciones | — | D7 |
| **Ficha** de referencia | consejo | archivo y estado de la ficha que cubre familia y subtipo, con botón **Ficha** que la abre con el programa del sistema; si no hay, «sin ficha» | la ficha orienta, no corrige ni certifica nada | D20, F20-09 |
| Geometría del nodo | hecho | E, N, **latitud y longitud** en el datum del proyecto (7 decimales), cotas de terreno, tapa y solera, altura, diámetro interior (`—` sin él) | sin latitud si el CRS no se puede leer | F21-10, F17-03 |
| Geometría del tramo | hecho (capturas en `out/rd-i8-m5-f15-11b/` pendientes del consejo; D30 y D39 ratificadas) | DN, **longitud 3D** de cuadrícula (cuando las cotas son dato) con «fuente: 3D de los vértices declarados» y **en planta** al lado («planta de los vértices declarados»), con la nota «longitudes medidas de cuadrícula (CRS del proyecto), sin factor de escala»; sin cotas o con vértices interpolados, la 3D es `—` y su fuente dice por qué; cada **longitud declarada** (`attrs.longitud`, `datos.longitud`, `datos.longitud_origen`) al lado con su fuente, sin corregir ninguna; cotas inicial y final; referencia de Z con su fuente en su propia línea (F18-03c); desde, hasta, vértices y soleras declaradas en cada extremo; botón **Perfil** | la comparación entre la declarada y la medida es de `redes validar` (regla `longitud`) | D12, D27, D30, D39, D63, RD-M5, F18-03 |
| Función del aforador | consejo | fila «función» (`aforo`/`mezcla`) de `comun.aforador`; `—` sin ella | nunca se deduce | D20 (F20-08 Q3) |
| **Despiece** de la pieza | usuario | una línea por componente con cantidad, material, DN y fuente; `—` en ámbar con su motivo; pieza propia sin despiece válido: «sin despiece: motivo»; debajo de cada componente en m³, su peso con la densidad y su fuente (el mismo número que `cantidades --grupo despiece`) o «peso: —» en ámbar con el motivo | citas largas repetidas (RD-M7d); una pieza de respaldo no tiene despiece y no pesa (decisión del usuario pendiente, F15-11d) | D24, D51, F20-10, F20-15, F15-11d |
| Biblioteca de la pieza | consejo | si viene de la biblioteca compartida o de la del proyecto, con el inicio de su clave | — | F20-13 |
| **Catálogo del fabricante** | usuario | catálogo del tramo o del accesorio y el nivel que lo asignó (tramo, zona, red y material) o «sin catálogo: motivo»; «no publicada por el fabricante» | solo si el proyecto tiene catálogos | F20-00e, F20-13 |
| Pieza horneada | usuario / consejo | valores de la pieza con su fuente; los genéricos o de forma de la receta en ámbar; «sin especificación de fabricante» | — | D20, D22, F20-00c, F20-02…08 |
| Pieza de respaldo (sin horneado) | hecho (capturas en `out/rd-i3-i5-i7/` y `out/rd-i7b-i7c-m10/` pendientes del consejo; D36 y D45 ratificadas) | en ámbar, líneas «dibujo: …» con lo que no es dato de la pieza (§5) | — | D36, D45 |
| Modelos de la biblioteca para la familia | hecho | chips para asignar un modelo (escribe `modelo` y datos con fuente `modelo:<id>`) | es la única escritura además de la revisión (D12); con anclas, hoy mueve el extremo de los tramos al puerto del modelo en el `.redes` (ver §8) | F6-06, D46 P1 |
| Datos importados (no calculados) | hecho | cada `Dato` con valor, unidad y fuente; la cota al milímetro y los demás números como se declararon, sin ceros de sobra (F18-03h, `api::inspector::imported_data`; antes dos decimales fijos) | — | D4, D65, D72 |
| **Peso** | hecho (capturas pendientes del consejo; D26 y D39 ratificadas) | con volumen: volumen × `densidad` declarada con su fuente (t/m³ o kg/m³), o «— (sin densidad declarada con fuente)» | Redes no tiene tabla de densidades | D26, D39, F15-11b |
| **Atributos** del nodo y del tramo | hecho (capturas en `out/f18-03/` pendientes del consejo; D63 ratificada el 07/12) | «Atributos (N de M declarados)»: todos los del registro de la familia, con la etiqueta del registro (con tildes, F18-03e) y los que la entrega trajo fuera de él, primero los declarados con su unidad y, tras cada tramo de filas de una misma fuente, «fuente: App (archivo)» una vez; luego «sin dato en el origen» con `—` sin unidad. Las cotas de terreno, tapa y solera y el DN salen del mismo campo que «Geometría»; toda cota se escribe al milímetro (`3028.570 m`) como en «Geometría» y los demás números como se declararon, sin ceros de sobra y al micrómetro (D65, D72: una pared de 0,0367 m sale completa) | el modelo no guarda la fuente de cada atributo: con varias entregas de red, «la entrega (ver Procedencia del proyecto)» | D63, D65, F18-03, F18-03d, F18-03e, F21-13 |
| Sin selección: proyecto | hecho | nombre, CRS (`—` si no hay), datum de la red y del terreno, puntos de terreno (y nodos de malla), estado, objetos, **Procedencia** (`fuentes`; bajo una malla sola, su «triangulación»: dos triángulos por celda, diagonal noroeste–sureste, RD-T13) | la procedencia larga se corta (F21-03h) | F17-12, F21-10 |

## 5. Piezas de respaldo: dibujar solo lo declarado

Una pieza sin `.glb` horneado se dibuja con la geometría paramétrica de `parts.rs` (la «pieza de
respaldo»). Desde la revisión de dominio del 03/12 dibuja solo lo declarado: lo que toma de otro
sitio lo dice el inspector («dibujo: …») y lo que no puede leer es el símbolo «sin dato». Es
presentación: no cambia ningún dato, ni el DXF, ni las cantidades.

| Función | Estado | Qué hace | Límites | Referencia |
|---|---|---|---|---|
| **DI del pozo es el interior** | hecho (capturas en `out/rd-i3-i5-i7/` pendientes del consejo; D36 ratificada) | el `diametro_interior` de un pozo o pozo de bombeo es el libre; la pared sale hacia fuera con `espesor_pared`, o una de presentación de 0,12 m, dicha; el pozo de bombeo usa su DI o su `diametro` leído como libre (ya no se ensancha a 1,8 m); sin ninguno, 1,20 m de dibujo, dicho | — | D36 (a), RD-I3, RD-M8 |
| **DN de los tramos conectados** | hecho (ídem) | un accesorio, válvula, llave, hidrante, medidor o descarga sin DN toma el de sus tramos **solo si todos lo declaran y coinciden** («DN 63 de los tramos conectados»); si no, «sin dato» | nunca un DN 200 supuesto; la ventosa y la purga no lo toman (su DN es el de su salida) | D36 (b), RD-I7 |
| **Planta dentro de `largo` × `ancho`** | hecho (ídem) | las unidades de planta se dibujan dentro de su planta declarada (altura declarada o 4 m de dibujo, dicho); nunca con el caudal | sin planta, «sin dato» | D36 (c), RD-M4 |
| **Tanque de tormenta** | hecho (ídem) | subtipo `saneamiento.camara:tanque_tormenta` (requerido `altura_util`) para el `STORAGE` sin bomba de SWMM, con su planta declarada | ficha sin fuentes leídas; la skill pregunta antes de usarlo | D36 (d), RD-I5 |
| **Codo por desviación** | hecho (capturas en `out/rd-i7b-i7c-m10/` pendientes del consejo; D45 ratificada) | el `angulo` del codo es cuánto desvía el flujo, como en el catálogo: un codo de 45° tiene las ramas a 135°; sin `angulo`, la desviación de sus dos tramos en planta («desviación de N° entre los tramos conectados»); con otro número de tramos, «sin dato» | si el `angulo` declarado no cuadra con los tramos se dibuja el declarado y nadie lo dice todavía (RD-I7d) | D45 (a), RD-I7b |
| **Piezas en línea giradas hacia sus tramos** | hecho (ídem) | codo, tee (paso por los dos tramos más en línea, derivación al tercero), reducción (lado pequeño al DN menor), tapón, cruz, unión y cuerpo de válvula giran en planta hacia sus tramos | sin tramos con dirección, queda como sale de `parts.rs` | D45 (b), RD-I7b |
| **Centradas en su eje** | hecho (ídem) | se centran en la `cota_eje` declarada; si no, en el eje dibujado de sus tramos (±1 cm); si no, en la solera más medio DN; el inspector dice cuál | sin nada de eso, «sin dato» a la cota conocida | D45 (c), RD-I7c |
| **Símbolo «sin dato» a escala** | hecho (ídem) | el de un accesorio, válvula, llave, hidrante, medidor o descarga mide 2 × su DN o el mayor diámetro exterior dibujado de sus tramos (0,30 m sin ninguno), no 1,20 m | el de pozo, cámara o tanque sigue siendo su diámetro de dibujo | D45 (d), RD-I7c |
| **Sin tamaños inventados** | hecho (ídem) | el tanque con su DI o `diametro` y pared hacia fuera, o caja con `largo` × `ancho` (el elevado, con cuba, `altura_fuste` y `altura_util`); cámaras, arquetas, cajas, areneros y trampas con su planta declarada y sin topes; la descarga con su DN, sin DN 250 mínimo; nunca una medida sacada del volumen | sin medidas, «sin dato»; quedan medidas fijas en otros respaldos (dado de anclaje, hito, tapa de 600, escalera, cuerpo receptor, cruce, captación, sumidero, muro de la descarga: RD-M10b) | D45 (e, f), RD-M10 |

## 6. Validar

| Función | Estado | Cómo se usa | Límites | Referencia |
|---|---|---|---|---|
| **22 reglas** sobre los datos importados. Geometría: `contrapendiente` (grave), `pendiente`, `salto_pozo`, **`salida_sobre_llegada`** (grave: solera de salida por encima de la de una llegada al mismo pozo, o clave con clave si es lo declarado), **`recubrimiento`** (en los vértices, una muestra cada 1 m de abscisa y cada cruce del tramo con una arista del TIN de referencia, con la solera recta entre vértices, así que el mínimo es exacto; el hallazgo trae `abscisa` y el peor punto), `profundidad_pozo`, **`tapa_terreno`** y **`fuera_terreno`** (frente al TIN de referencia, F18-07), `separacion`, `dn_aguas_abajo`, `tramo_huerfano`, `nodo_aislado`, `longitud` (la declarada en `datos.longitud_origen`, como la escribe la skill, o en `attrs.longitud`/`datos.longitud`; F18-03b). Catálogo y zonas: `cambio_direccion` (radio de curvatura, codo o deflexión de junta, también en curvas verticales y válvulas), `zona_catalogo_doble`, `zona_borde`. **Integridad**: `extremo_suelto`, `puerto_libre`, `union_incompatible`, `duplicado`, `piezas_solapadas`, `cruce_sin_nodo` | usuario (F20-00d, F20-12; D38 ratificada para RD-I4 y RD-I6; D80 de RD-I4b pendiente de ratificar), hecho (F13-01) | `redes validar [--solo pendiente,recubrimiento] [--reglas r.json] [--guardar]`; es un informe (`ok:true` con hallazgos); severidades `grave`, `aviso`, `informativo` (lo que se cumple de un modo que conviene saber) y `no_evaluable` con lo que falta (`falta`) | no es hidráulica ni norma (D6); sin cota o con referencias de Z distintas, `no_evaluable` (nunca se convierte, D27); una muestra fuera del TIN es «falta rasante»; las reglas de integridad necesitan `tolerancia_posicion_m` (no tiene valor de referencia); la separación se mide entre ejes en planta y el hallazgo lo dice (RD-M6); la regla `longitud` solo usa la 3D si las cotas son dato y rotula la medida (RD-M5b) | D6, D27, D38, D80, F13-01, F20-00d, F20-00f, F20-12, RD-I4, RD-I4b, RD-I6 |
| **Umbrales del usuario**: pendientes por sistema, salto sin caída, recubrimientos de alcantarillado y agua, profundidad de pozo, separaciones horizontal y vertical, tolerancias de longitud, `tolerancia_posicion_m` y `tapa_terreno_tolerancia_m`; los de fábrica son referencia, no norma | hecho (capturas en `out/rd-i8-m5-f15-11b/` pendientes del consejo; D28 y D39 ratificadas) | `--reglas r.json` (los que no traiga, del proyecto o de la referencia); `--guardar` los deja en el proyecto con el archivo de cada clave | **cada hallazgo dice de dónde sale su umbral** (`fuente_umbral`): «referencia de Redes, no norma», «archivo de reglas «x.json» (--reglas)» (también tras `--guardar`), «umbral del proyecto sin fuente declarada», «sin umbral ajustable: comparación geométrica entre datos» o «catálogo del fabricante asignado al tramo (D22)»; la norma del usuario con su cita será RD-M7b | D6, D28, D39, RD-I8 |
| **Panel Validación** con navegación a cada hallazgo | usuario (la línea «umbral: fuente», hecho con capturas pendientes) | botón **Validar** en el panel izquierdo: incumplen, sin dato (agrupados por regla) e informativos, cada uno con «umbral: fuente»; cámara al tamaño del hallazgo y anillo magenta | la abscisa va en el mensaje, no aparte (RD-I4c) | F13-01, F20-12, RD-I8 |
| **Rasante o tapa frente al TIN** (`tapa_terreno`) y **objetos fuera del terreno** (`fuera_terreno`) | hecho (F18-07; D62 ratificada el 07/12) | `redes validar --solo tapa_terreno,fuera_terreno --reglas r.json` con `tapa_terreno_tolerancia_m`; se compara la `cota_terreno` declarada del nodo o, sin ella, su `cota_tapa`, con el TIN de referencia; un tramo se mira en sus vértices y cada 1 m | la tolerancia no tiene valor de referencia: sin ella, o sin superficie de referencia, un único `no_evaluable` por regla; no corrige ninguna cota; la tapa de un nodo con rasante declarada no se compara | F18-07, D62 |
| `angulo` del codo frente a sus tramos | ticket | no hay regla | — | RD-I7d |

## 7. Cantidades y despiece

| Función | Estado | Cómo se usa | Límites | Referencia |
|---|---|---|---|---|
| **Cantidades con procedencia**: objetos por familia, longitudes por DN y material (**3D de cuadrícula** cuando las cotas son dato, con la de planta al lado; si no, en planta y dicho por qué), volúmenes, áreas, pesos, discrepancias declarado/medido | usuario (D30 del usuario, D39 ratificada) | `redes cantidades [--grupo familia\|longitud\|volumen\|area\|peso\|todo] [--csv c.csv] [--tolerancia 10]`; filas con `medida` y `cantidad_planta`, totales por medida; CSV `grupo;clave;unidad;cantidad;medida;cantidad_planta;fuente` (Excel, con acentos) | no valora (D3); sin factor de escala ni de elevación (D30); `objeto lista` y el GeoJSON aún dan la longitud en planta sin decirlo (RD-M5b) | D3, D30, D39, RD-M5 |
| **Peso solo con densidad declarada** | usuario (D26, D39 ratificadas) | `datos.densidad` del objeto con su fuente (t/m³ o kg/m³) | sin ella, el objeto sale en `sin_peso` con el motivo; Redes no tiene tabla de densidades (fuera los 2,4 t/m³) | D4, D26, D39, F15-11b |
| **Peso de los componentes del despiece** con la densidad del catálogo o de la pieza propia | hecho (06/12; D51 ratificada por el usuario (06/12)) | `densidad` opcional en `redes.catalogo/1` (`{valor, unidad t/m3\|kg/m3, referencia}`) y en las filas de volumen de un `<pieza>.despiece.json`; `cantidades --grupo despiece` da `peso` por línea (`peso_t`, `densidades`, `motivos`) y por fila de cada objeto, y el CSV `peso_t;densidad;motivo_peso` | solo filas en m³; la del catálogo solo en piezas horneadas con ese catálogo y componentes de su material, y manda sobre la de la fila; una línea con alguna fila sin densidad es `—` entera; una receta no declara densidades | D26, D40, D51, F15-11c |
| **Despiece** de cada pieza horneada: componente, cantidad, unidad, material, DN, clase y fuente; lo que no consta, `—` con su motivo | usuario | `<clave>.despiece.json` junto a cada `.glb` (contrato `despiece` del `.receta.json`; `E_DESPIECE_INVALIDO` si la receta lo rompe); sección «Despiece» del inspector | — | D24, F20-10 |
| **Fuente de cada medida de la receta**: lo que fija la receta dice «receta según <documento>» (todas sus formas con fuente) o «fuente: receta» (alguna sin fuente, o el contrato no nombra formas); lo del diseño dice `diseño` y lo del catálogo, el catálogo | hecho (capturas en `out/rd-m7/` pendientes del consejo; D40 ratificada) | automático al hornear (`forma` por componente del contrato `despiece`); se ve en el despiece y en la lista de materiales | cada componente medido con `receta` nombra sus formas en las 17 recetas con `origenes` (RD-M7c; una receta que no las nombra no se carga); desde RD-M7e también las losas de planta de espesor `floor_thickness_m` y los componentes de planta cuyo volumen o número fija una forma (tolva y canaletas del sedimentador, separadores del UASB, falso fondo y canaletas del filtro, vertederos del desarenador, rampa de la mezcla); las referencias de las recetas (ESSMAR, MAPAS, CYPE) son de dónde salió el valor de presentación, no la norma del usuario | D40, RD-M7, [docs/24](24-norma-del-usuario.md) |
| **Lista de materiales** del proyecto sumada por componente, descripción, material, DN y clase, sin precios; tubos de un tramo = ⌈longitud / longitud de tubo del catálogo⌉ con la misma longitud que `cantidades` (sin catálogo, `—`) | usuario | `redes cantidades --grupo despiece [--csv m.csv]`; volúmenes pequeños con tres cifras significativas en el CSV y 6 decimales en el sobre | sin precios (D3) | D24, F20-11 |
| Medir un `.glb` suelto (volumen, área, materiales, datos de Blender) | usuario (D26, D39) | `redes biblioteca cantidades --glb x.glb [--densidad 2.4 --fuente-densidad "ficha X"]` (t/m³) | sin densidad declarada, `peso.peso_t` es `null` con el motivo; errores `E_GLB_*` si el archivo no es un `.glb` legible | F7, F15-11b |

## 8. Biblioteca, recetas y fichas

| Función | Estado | Cómo se usa | Límites, avisos y errores | Referencia |
|---|---|---|---|---|
| **29 recetas** de Blender en `tools/blender/` (`X.py` + `X.receta.json`): pozo, tubería, codo, tee, reducción, válvulas (compuerta, mariposa, retención, con caja si el diseño la declara), ventosa, purga, hidrante, bocatoma, desarenador, cámaras de carga y de quiebre, unidades de PTAP y PTAR, reja, Parshall, desinfección, casetas, tanque con sus accesorios, laguna, descarga; cada una con su piloto versionado en `tools/blender/piloto/` | usuario (F17, F20-08b), consejo (formas y citas de F20-02…08) | ver la fila siguiente | toda `forma` cita `fuente`, `sin_fuente` (ámbar) o `dibujo`, o la receta no carga; subtipos sin receta siguen con la pieza de respaldo (§5); ninguna norma de un país dentro (D40) | D14, D15, D20, D40, F17-03…08, F20-02…08b |
| **Hornear sin ventana**, en lote y con caché por clave | usuario | `redes biblioteca hornear --receta build_manhole [--recetas <carpeta>] [--parametros p.json] [--carpeta …] [--blender …] [--sin-blend]`; sin el repo busca las recetas junto a `redes.exe` (`REDES_RECETAS`); Blender por `--blender`, `REDES_BLENDER`, instalación o PATH | un dato que falta no se rellena: pieza de respaldo y `W_PARAMETRO_FALTANTE` en la salida (`E_PARAMETRO_FALTANTE` con `--parametros`); `E_RECETA_INVALIDA`, `E_BLENDER_NO_ENCONTRADO`, `E_HORNEADO_FALLIDO` (la caché queda como estaba), `E_DESPIECE_INVALIDO` | D15, D16, D23, F17-02, F17-10 |
| Medidas adaptables al sitio: si el diseño las trae, la receta las usa; si no, dibuja su forma y el inspector dice «forma de la receta» o «sin dato del diseño» | consejo | `atributo_opcional` y `origenes` en `redes.receta/1` | — | D20, F20-02 |
| **Biblioteca compartida** entre proyectos para piezas comerciales que no dependen del sitio (codos, tees, reducciones, válvulas en línea): se busca ahí antes de llamar a Blender y se copia a la caché del proyecto | consejo | `--compartida <carpeta>` o `REDES_BIBLIOTECA` (lo lee la CLI, D43); `--sin-compartida`; `hornear --catalogo x.catalogo.json [--red agua] [--material-valvulas M]` hornea el juego de un catálogo sin proyecto; `biblioteca lista --compartida` | sin carpeta por defecto; cerrojo `biblioteca.json.lock` (`E_IO_BLOQUEADO` tras 10 s), escritura atómica; manifiesto dañado → `W_BIBLIOTECA_COMPARTIDA` y se sigue con la del proyecto; `E_BIBLIOTECA_COMPARTIDA`, `E_CATALOGO_INVALIDO`, `E_BIB_SCHEMA` | D17, F20-13 |
| Revisar e importar un `.glb` propio (normaliza base, centro y escala; licencia y autor) | hecho | `redes biblioteca revisar --glb x.glb [--familia F]`; `redes biblioteca importar --glb x.glb --familia F [--subtipo --dn --escala --carpeta --nombre --licencia --autor]` | `E_GLB_*` (corto, magia, versión, truncado, JSON, posiciones, sin mallas, ciclo); un tubo sin cuerpo o anclas → `E_TUBO_SIN_CUERPO`, `E_TUBO_SIN_ANCLAS`, `E_TUBO_SIN_LARGO` | F11-05, [docs/17](17-biblioteca-modelos.md) |
| **Pieza propia del usuario con despiece**: `importar` comprueba `<pieza>.despiece.json` contra los objetos del `.glb` (componentes con objeto `redes_parte`, objetos declarados, volumen con tolerancia máx(0,5 %; 1 cm³), malla cerrada, piezas exactas, unidades y fuente) | consejo | skill `redes-modelado`; `data.despiece.estado` | avisos `W_DESPIECE_AUSENTE`, `W_DESPIECE_INVALIDO`, `W_DESPIECE_NO_DECLARADO`, `W_DESPIECE_SIN_OBJETO`, `W_DESPIECE_CANTIDAD`; sin despiece válido se dibuja y sale en `sin_despiece` con su motivo; `aplicar` no la gira según sus tubos; sólidos solapados quedan fuera | D14, D24, F20-15 |
| **Aplicar un modelo** a unos nodos o a una familia: escribe `modelo` y el volumen y el área que mide el `.glb`, con fuente `modelo:<id>`, sin pisar otra fuente; anclas de conexión **solo de dibujo**: el tubo se ve nacer en el puerto del modelo (a la distancia en planta de su ancla) y sus vértices siguen siendo los del diseño en el `.redes`, el DXF y las cantidades | hecho | `redes biblioteca lista [--carpeta]`, `redes biblioteca aplicar --modelo M (--codigo C… \| --familia F [--subtipo]) [--carpeta]` (devuelve `aplicados`, `codigos` y `conservados_por_otra_fuente`; `volumen_m3`/`area_m2` `null` si el `.glb` no los mide); en la app, «Modelos de la biblioteca»; los dos anotan el mismo `asignar_modelo` por el canal (F15-14e) | no escribe peso ni 0 por una medida que falta (D39); quita los datos `modelo:<otro>` del modelo anterior; la cota del tubo es la del diseño aunque el puerto del modelo esté a otra altura (se ve, no se corrige); el código de un tramo → `E_ARG_INVALID` (un tramo lleva la pieza que hornea su receta), uno que no existe → `E_STATE_NOT_FOUND`; reimportar conserva el modelo (F18-10) | F6-06, F6-08, F7-01, F15-11b, F15-14e, D46 P1, D57, D64 |
| **Fichas** de referencia por familia y subtipo en `docs/familias/fichas/` con su `indice.json` y estado leído de la cabecera (borrador, aprobada por el consejo, aprobada por el usuario) | consejo | `redes ficha <familia> [subtipo] [--fichas <carpeta>]`; botón **Ficha** del inspector; el paquete las trae | familia o subtipo fuera del registro → `E_ARG_INVALID`; sin carpeta o índice → `E_IO_NOT_FOUND`; sin ficha → `ok:true` y `estado: sin ficha` | D20, F20-01, F20-09 |
| Registro de **46 familias / 312 subtipos** (15 de saneamiento, 19 de agua, 12 comunes) | hecho | `redes esquema` (`data.familias`: atributos, subtipos y requeridos) y `redes esquema --familia X` | el registro es dato: `crates/redes-core/data/familias.json` (`redes.familias/1`, F15-03, D52), un archivo malo da `E_REGISTRO_FAMILIAS`; forma canónica del archivo (una familia por bloque, un atributo o subtipo por línea) vigilada por prueba (F15-03b); enumerados y unidades que no casan (RD-M1, RD-M2); faltan junta de desmontaje, adaptador brida–espiga y alcantarilla de cruce vial (RD-M9) | [docs/20](20-familias-captacion-tratamiento.md) |

## 9. Terreno

| Función | Estado | Cómo se usa | Límites, avisos y errores | Referencia |
|---|---|---|---|---|
| **Topografía `redes.topografia/1`**: puntos con número, descripción y clase, líneas de quiebre, contorno, huecos y MDT en rejilla (`malla`), con `crs`, `datum_vertical` y `epoca` | usuario | `redes importar topografia --archivo t.topografia.json [--crs X] [--transformacion] [--epoca] [--superficie N] [--agregar]`; el levantamiento (PNEZD, DXF, LandXML, GeoTIFF) lo traduce un agente con la skill ([referencia](../skills/redes-ingesta/references/topografia.md)) | `E_TOPO_PUNTO`, `E_TOPO_COINCIDENTES`, `E_TOPO_REFERENCIA`, `E_TOPO_GEOMETRIA`, `E_TOPO_MALLA`, `E_TOPO_VACIA` (salida 3); más de 50 M puntos → `E_TOPO_GRANDE`; 20 M se importan en 4,1 GB y se abren en 2,9 GB (triangulado por bloques desde 8 M, docs/21 §4.26); malla sola triangulada celda a celda (diagonal NO–SE, sin triángulos sobre `sin_dato`), hasta 16 M nodos | D18, F17-11, F21-06, F21-06c |
| **Cotas imposibles** | usuario (D37 ratificada) | automático en `importar topografia` (puntos, malla y LAS) | \|z\| > 100 000 m en un punto que entra al TIN, un nodo de malla o un punto de suelo de LAS → `E_TOPO_COTA`; el `sin_dato` de la malla se compara con tolerancia relativa 1e-6 (−9999,0001 es −9999); nunca se recorta ni descarta una cota | D37 (c), RD-T3 |
| **Nube LAS clasificada como terreno**: LAS 1.2–1.4 (ASPRS, formatos de punto 0–10, lector propio), entran las clases pedidas y nunca los retenidos; CRS y datum de la nube (claves GeoTIFF, WKT 1 o WKT 2, también compuestos `COMPD_CS` y `COMPOUNDCRS`, RD-T12) o de la orden; aligerado solo si se pide: `--paso` conserva el punto **más cercano al centro de cada celda** (`--paso-mas-bajo`, el más bajo); puntos de solape (*overlap*) contados y fuera solo con `--sin-solape` | usuario (consejo 3-0 el 03/12 ratificado; D38 ratificada) | `redes importar topografia --archivo vuelo.las [--clases 2] [--paso m [--paso-mas-bajo]] [--sin-solape] [--crs X] [--datum-vertical egm2008]`; sobre `topografia.las` (por clase, conservados, retenidos, `solape`, `solape_excluidos`, límites, origen del CRS); `fuentes[].formato = las` y `aligerado` con la regla | la app no clasifica (`E_LAS_SIN_CLASES`); LAZ se descomprime fuera (`E_LAS_LAZ`, F21-06g); otra versión → `E_LAS_FORMATO`; sin quiebres ni contorno (casco convexo); dos nubes con `--agregar` chocan por número (F21-06i) | D18, D21, D38, F21-06d, RD-T5, RD-T6 |
| Terreno dentro del plan (`"terreno": [[E,N,Z], …]`) | hecho | en el plan | — | [skill plan](../skills/redes-ingesta/references/plan.md) |
| TIN restringido por los quiebres, recortado por contorno y huecos; solo entran los puntos de clase terreno | usuario | automático al importar (`spade`) | — | F17-11 |
| Cota y pendiente interpoladas en el TIN completo, solo dentro del casco (fuera: sin cota, nunca extrapola) | hecho | lo usan la vista, el perfil y `validar` | — | `Terrain::z_at`, F21-06 |
| **Archivo de terreno aparte**: `<nombre>.<hash>.redes-terreno` (`redes.terreno/1`, binario con hash BLAKE3) y caché de teselas `.redes-teselas` junto al `.redes` | hecho (pendiente del consejo) | automático; **al copiar un proyecto se copian también esos archivos** | un archivo incoherente → `E_TIN_INVALIDO`; un número no finito → `E_VALOR_NO_FINITO` | F21-06 |
| **Teselas y niveles de detalle**: pirámide (~32 000 triángulos por hoja) que conserva quiebres, cimas y borde; la vista GPU dibuja solo las que elige la cámara con caché LRU y subidas repartidas | hecho (pendiente del consejo) | automático; la pirámide se construye al importar o en segundo plano al abrir | 5 M puntos abren en ~2,8 s con 1,1 GB; pico de RAM al importar (F21-06f) | F21-06, D21 |
| Terreno en el perfil longitudinal | hecho | `redes perfil … --paso 10` | — | F13-02 |
| Ejemplo sobre topografía real (MDT Copernicus GLO-30 junto a Guamote, EGM2008, con atribución) | hecho (capturas por aprobar) | `redes proyecto cadena`; el recorte en `demo/topografia/` | — | F17-09, D17 |
| **Sombreado del terreno**: luz rasante (*hillshade*) por píxel (azimut y altura, por omisión 315° y 45°) con luz ambiente; normales partidas en los quiebres, octaédricas de 16 bits | usuario (02/12) | panel **Terreno**: **Sombreado**, luz (azimut, altura); `--sombreado si\|no`, `--luz <az>,<alt>` | el pintor sombrea por cara; solo presentación (D21) | F21-01, D21 |
| **Rampa hipsométrica** con leyenda: color único, hipsométrica (por omisión), verde-ocre, grises; ajustada a las cotas del terreno o a mínima y máxima del usuario; opacidad | usuario (02/12) | panel **Terreno**: rampa, mínima, máxima, **Cotas del terreno**, opacidad; se guarda en `vista_terreno`; `--rampa`, `--rampa-cotas <mín>,<máx>`, `--rampa-opacidad` | sin rampas propias; la leyenda tapa terreno (F21-04c) | F21-01, D21 |
| **Curvas de nivel**: maestras e intermedias a un intervalo elegido, trazadas sobre el TIN completo por tesela, simplificadas de lejos, rótulos de cota en las maestras; también al DXF | usuario (02/12) | panel **Terreno** → **Curvas de nivel** (no/sí, intervalo, maestra cada, **Rótulos de cota**); `vista_terreno.curvas`; `--curvas <m>`, `--curvas-maestra <n>`, `--curvas-sin-rotulos`; `redes exportar dxf --curvas <m> [--curvas-maestra <n>]` (capas `CURVAS_MAESTRAS`, `CURVAS_INTERMEDIAS`) | solo presentación; rótulos horizontales; solo en la superficie de referencia (F21-07c) | F21-02, D21 |
| **Obras visibles**: ventana en el terreno sobre la huella de cada obra y a lo largo de cada tubo (zanja del ancho de su diámetro exterior), con margen; suelo encima **translúcido** (por omisión) o **hueco**, borde sin escalones | usuario (02/12) | panel **Terreno** → **Obras visibles**: no / selección / todas, **Translúcido** / **Hueco**, margen; `--obras-visibles`, `--obras-estilo translucido\|hueco`, `--margen-obras`, `--scene obra --objeto <código>` | solo presentación: no excava ni calcula tierras, no cambia `z_at`, perfil ni `validar`; no se guarda en el `.redes` | F21-09, F21-09b/c/d, D21 |
| **Calidad del levantamiento** al importar: bloque `calidad` del sobre con cuenta, umbral y las 10 primeras ubicaciones (E, N, cota, números de punto) de cada aviso | usuario (consejo 3-0 el 03/12 ratificado) | `importar topografia` y `reimportar` (si la entrega trae terreno); umbrales `--lado-max` (50 m), `--espiga` (2 m), `--tolerancia-planta` (5 cm), `--celda-densidad` (100 m), convenciones de revisión y no norma | avisos `W_TOPO_DUPLICADOS`, `W_TOPO_CASI_COINCIDENTES`, `W_TOPO_TRIANGULOS_LARGOS`, `W_TOPO_ESPIGAS`, `W_TOPO_QUIEBRE_FUERA`, `W_TOPO_ZONAS_SIN_PUNTOS`, `W_TOPO_TERRAZAS`; solo avisa (`ok:true`); nunca corrige, rellena ni reclasifica (D4) | F21-04, D21 |
| **Capa «Densidad»**: marca los triángulos del TIN más largos que el umbral del usuario, con leyenda; el inspector da los puntos por hectárea | usuario (ídem) | panel **Terreno** → **Densidad del levantamiento** (no/sí, lado máximo); `vista_terreno.densidad`; `--densidad <m>` | solo presentación; máscara de ≤ 4096 celdas por lado; densidad bajo el cursor: F21-04b | F21-04, D21 |
| **Ortofoto sobre el terreno**: PNG/JPEG + world file o GeoTIFF en el CRS declarado, colocada al norte en el CRS del proyecto (remuestreada con su error si hace falta), en teselas `redes.ortofoto/1` junto al `.redes`; detalle por distancia; sola o con el sombreado, con opacidad; leyenda con fuente, m/px y CRS; el `GDAL_NODATA` de un GeoTIFF queda transparente | usuario (consejo 3-0 y prueba con datos reales el 03/12, ratificados; D38 ratificada) | `redes importar ortofoto --archivo <img> [--world x.pgw] --crs X [--transformacion] [--epoca]`; panel **Terreno** → **Ortofoto** (no/sí, opacidad, **Sola** / **Con sombreado**); `vista_terreno.ortofoto`; `--ortofoto`, `--ortofoto-opacidad`, `--ortofoto-sombreado`; demo `proyecto cadena --ortofoto-sintetica <m/px>` | solo presentación: no va al DXF; hasta 600 M píxeles (`E_ORTOFOTO_GRANDE`); 8 o 16 bits por canal (16 bits se llevan a 8 a escala completa, sin estirar) y el GeoTIFF JPEG-YCbCr de GDAL pasado a RGB, dicho en `formato_origen`; otro YCbCr u otro formato de píxel → `E_ORTOFOTO` (RD-T8); sin georreferencia → `E_ORTOFOTO_GEORREF`; archivo de teselas dañado al abrir → `E_ORTOFOTO_INVALIDA` (abre sin ella); avisos `W_ORTOFOTO_NO_CUBRE_TERRENO`, `W_ORTOFOTO_NO_CUBRE_RED`, `W_ORTOFOTO_SIN_TERRENO`; NODATA en `sin_dato` y `px_sin_dato`; ECW/JP2 vía GDAL fuera; textura en el pintor: F21-03c | F21-03, D21, D25, D38, RD-T7 |
| **Varias superficies** con nombre (existente, proyectada…), cada una con su archivo; una es la **de referencia** (cotas, `validar`, rasante del perfil, sombreado, curvas, densidad y ortofoto); añadir puntos a una superficie sin reemplazarla; las otras se ven translúcidas en su color y como líneas del perfil | usuario (consejo 3-0 ratificado) | `redes importar topografia --superficie <nombre> [--agregar]`, `redes superficie listar\|referencia --nombre N\|quitar --nombre N`; panel **Terreno → Superficies** (visible/oculta, **Referencia**); `--superficies-ocultas` en capturas | no compara superficies: sin diferencias, volúmenes, corte ni relleno (D4); `E_SUPERFICIE_NO_EXISTE`, `E_SUPERFICIE_NOMBRE`, `E_SUPERFICIE_AMBIGUA`, `E_SUPERFICIE_AGREGAR`; sin referencia → `W_SUPERFICIE_SIN_REFERENCIA` y ninguna cota del terreno; visibilidad no guardada (F21-07b); elegir la referencia aún no se deshace (D46 P7) | F21-07, D21 |
| **Datum vertical entre superficies** | usuario (D37 ratificada) | automático en `importar topografia` | una superficie con otro datum que otra del proyecto (o sin declarar frente a una declarada) **entra** con `W_DATUM_SUPERFICIES` (uno por cada otra); contra la red, el terreno del plan o la superficie a la que se agrega, `E_DATUM`; Redes no convierte cotas (D29) | D29, D37 (a), RD-T1 |
| **Vista suavizada**: de cerca, los triángulos largos se dibujan curvos (PN solo en altura) pasando por los puntos levantados, con quiebres vivos, rotulada en la leyenda | usuario (consejo 2-1 ratificado) | panel **Terreno** → **Vista suavizada**; `vista_terreno.suavizado`; `--suavizado` | solo presentación: cotas, perfil, `validar`, cantidades, salidas, curvas y Densidad leen el TIN levantado; desvío ≤ mín(5 % del lado; 2 m); solo en la vista GPU (F21-05b); hoja que no cabe (F21-05d) | F21-05, D21 |
| **Curvas de nivel como entrada**: un DXF de curvas entra como `redes.topografia/1` que escribe el agente (puntos `quiebre` a la cota de cada curva, densificados, una línea de quiebre por curva); las terrazas falsas se avisan y se pueden voltear | usuario (consejo 3-0 ratificado) | skill `redes-ingesta` ([referencia](../skills/redes-ingesta/references/curvas.md)) y `redes importar topografia [--sin-terrazas]` | la app no lee curvas (D5); `--sin-terrazas` no mueve puntos pero cambia la interpolación y queda en `fuentes`; terrazas solo en el sobre (F21-08b); no al reimportar (F21-08c) | F21-08, D21 |

## 10. Coordenadas

| Función | Estado | Cómo se usa | Límites, avisos y errores | Referencia |
|---|---|---|---|---|
| **CRS del proyecto obligatorio**: proyectado y en metros; nunca se supone | usuario (02/12) | `redes proyecto nuevo --nombre X --crs EPSG:32717 --salida x.redes` | sin `--crs` (o vacío) → `E_CRS` y no se escribe nada; un CRS en grados → `E_CRS`; las demos declaran el suyo | D25 |
| CRS admitidos: tabla EPSG embebida (WGS 84 y UTM; SIRGAS 2000 y UTM 11N–25S; SIRGAS 1995 y UTM 17S; MAGNA-SIRGAS y sus orígenes; MAGNA-SIRGAS 2018, Origen-Nacional y sus orígenes; PSAD56 y UTM 17N–21N, 17S–22S), cadena PROJ (`tmerc`, `utm`, `longlat`) o WKT 1 | hecho (pendiente del consejo) | `redes esquema` → `crs.admitidos` y `crs.transformaciones` | otro código → `E_CRS` con la lista; PROJ/WKT sin `towgs84` y datum desconocido → `E_CRS`; un `towgs84` del usuario entra con «exactitud no publicada» en `reproyeccion` (RD-T9) | D25, F21-10 |
| **Reproyección** una vez al importar al CRS del proyecto, con transformación de datum publicada; cada `fuentes[]` lleva `crs` y `reproyeccion` (códigos, autoridad, exactitud) | hecho (pendiente del consejo) | `--crs` y `--transformacion` en `importar plan\|dxf\|topografia\|ortofoto` y `reimportar`; el archivo puede declarar su `crs` | `crs` del archivo y `--crs` distintos → `E_CRS`; la `malla` debe venir en el CRS del proyecto; las cotas no cambian; se transforma a altura elipsoidal 0: a 3000 m en Ecuador mueve 0,013 m con EPSG:3990 y 0,21 m con EPSG:1206 (RD-T11, docs/04); comprobada contra PROJ 9.9.0 (`topo crs` de mamut-topo, fuera de línea) en 45 puntos de UTM 17N/17S/18S, SIRGAS 2000 y 1995, PSAD56 y WGS 84, a los dos lados del ecuador y en los bordes de zona: ≤ 1 mm, salvo el inverso de EPSG:3990 (3,2 mm: el de PROJ no deshace su directo; RD-T14) | D25, F21-10 |
| **Área de uso del CRS**: coordenadas fuera de la franja y el hemisferio de EPSG de la zona UTM declarada, con una zona vecina (6°) de margen | usuario (D37 ratificada) | automático en `importar plan\|topografia\|ortofoto` y al adoptar el CRS | `E_CRS_FUERA_DE_AREA` sin tocar el proyecto; los geográficos, los orígenes MAGNA-SIRGAS, PROJ y WKT no tienen área en Redes (RD-T4b) | D37 (d), RD-T4 |
| **Época de las coordenadas** declarada (`epoca` del plan y de la topografía, año decimal; `--epoca`) y guardada en `fuentes[].epoca` | usuario (D38 ratificada) | `importar plan\|dxf\|topografia\|ortofoto --epoca 2016.43`, `reimportar --epoca` | otra época que otra entrega → `W_EPOCA_DISTINTA` (la entrega entra); Redes no traslada entre épocas (sin modelo de velocidades); archivo y `--epoca` distintos o fuera de 1900–2200 → `E_CRS`; no viaja en el DXF (RD-T10b) | D25, D38 (f), RD-T10 |
| PSAD56 exige la transformación (EPSG:3990 o 3971 IGM Ecuador, 1206 DMA, 1208 Perú, 1205 Colombia, 1201 media) | hecho (pendiente del consejo) | `transformacion` en el archivo o `--transformacion` | sin ella, `E_CRS` con las opciones | D25 |
| SIRGAS y MAGNA → WGS 84 por las transformaciones nulas de EPSG (1 m; SIRGAS 1995, 2 m) | hecho (pendiente del consejo) | automático | **SIRGAS-ECU** no tiene código EPSG: la skill pregunta antes de usar 31977 | D25 |
| **TMQ** (Transversa de Mercator de Quito) | usuario (02/12) | solo como definición PROJ o WKT **completa que da el usuario** | parámetros sin verificar contra EMAAP-Q o IGM (F21-10b) | D25, F21-10b |
| Coordenadas en grados | hecho (pendiente del consejo) | entran si la entrega las declara geográficas; un proyecto vacío adopta el CRS proyectado de la primera entrega | grados bajo un CRS proyectado → `E_CRS` | D25 |
| Exportar en otro CRS | hecho (pendiente del consejo) | `exportar dxf --crs X` (solo proyectado) y `exportar geojson --crs X` (también EPSG:4326) | — | D25 |
| Latitud y longitud en el inspector, en el datum del proyecto | hecho (pendiente del consejo) | inspector de un nodo | nada si el CRS no se puede leer | F21-10 |
| **Datum vertical** declarado (`datum_vertical`: `egm2008`, `egm96`, `elipsoidal`, `nivelacion_igm` «nivelación IGM (La Libertad)», `no_declarado`) en plan, topografía y LAS | usuario | se guarda y se muestra; `redes esquema` → `datums_verticales`; `--datum-vertical` para LAS | mezclar datums con la red o el terreno → `E_DATUM`; entre superficies, `W_DATUM_SUPERFICIES` (§9); Redes no convierte cotas entre datums | F17-12, D29, D37, RD-T1, RD-T2 |
| Puntos de control publicados por IGM/IGAC en las pruebas | ticket | hoy se compara con los ejemplos de EPSG GN 7-2 y del Ordnance Survey y con una tabla de 45 puntos de PROJ 9.9.0 (RD-T14); EPSG:1201 no se puede aislar con `topo crs` | — | F21-10, RD-T14 |

## 11. Salida

| Función | Estado | Cómo se usa | Límites | Referencia |
|---|---|---|---|---|
| **DXF**: capa por familia con color, metros, bloques con atributos a su cota declarada (la del eje en redes a presión), polilíneas 3D (2D si la Z del tramo es solo de dibujo, D35), capa `OBSERVACIONES` y capa `REDES_INFO` (apagada) para la vuelta, con zonas, CRS y referencia de Z; curvas de nivel a pedido; una sola red (un nodo común va con la red de sus tramos) y el TIN del terreno como `3DFACE` en la capa `TERRENO` (F18-08) | parcial | `redes exportar dxf --salida x.dxf [--solo-aprobados] [--red agua\|saneamiento] [--terreno] [--crs X] [--transformacion] [--curvas <m> --curvas-maestra <n>]` | sin abrir aún en AutoCAD/BricsCAD (F18-09); la vuelta sin la época (RD-T10b); el anclaje de `biblioteca aplicar` sale como geometría del diseño (D46 P1) | D1, D35, D67, F8-01, F8-02, F12-08, F18-08, F21-02, F21-10 |
| GeoJSON con atributos, datos y referencia de Z como propiedades, un elemento por línea; solo lo aprobado, una sola red y el TIN del terreno como un `MultiPolygon` de triángulos con Z (F18-08) | hecho | `redes exportar geojson --salida x.geojson [--solo-aprobados] [--red agua\|saneamiento] [--terreno] [--crs X] [--transformacion]` | longitud en planta sin decirlo (RD-M5b) | D67, F8-05, F18-08, F21-10 |
| **Planta 2D en DXF** para armar planos (F19-04): todo a Z = 0, capas por red, familia, DN y estado (`SAN_<familia>_DN200_APROBADO`), pozos, válvulas, hidrantes y unidades de planta como bloques (`REDES_POZO`, `REDES_VALVULA`, `REDES_HIDRANTE`, `REDES_UNIDAD`, `REDES_NODO`) escalados a lo declarado, rótulos con estilo `REDES_PLANTA` (código, DN, material, longitud y pendiente **declaradas**, sin solapes graves), curvas de nivel con la cota de las maestras y bordes del levantamiento si el terreno los tiene; sin cajetín | hecho (pendiente del consejo) | `redes exportar planta --salida planta.dxf [--solo-aprobados] [--red agua\|saneamiento] [--curvas <m> --curvas-maestra <n>]` | sin abrir aún en AutoCAD/BricsCAD (F18-09); sin `--crs`; un rótulo sin sitio libre sale donde menos toca (`rotulos_apretados`) | D68, F19-04 |
| **Perfiles longitudinales en DXF** para armar planos (F19-05): uno por colector (`--colector <tramo>` o `--todos`, sin acometidas), uno junto a otro a Z = 0 con la cota × exageración en Y y su título con las escalas (H 1:1000, V 1:100 por omisión); rasante del TIN, solera y clave (o eje a presión), pozos de la tapa al fondo, retícula de cotas y guitarra con abscisa, cotas de terreno, tapa y solera, profundidad, DN, longitud y pendiente **declaradas** (`—` si faltan); capas `PERFIL_*` y `<sigla>_PERFIL_*`, estilo `REDES_PERFIL` | hecho (pendiente del consejo; D73 por ratificar) | `redes exportar perfiles --colector CL-1[,CL-9] \| --todos [--solo-aprobados] [--red agua\|saneamiento] --salida perfiles.dxf [--escala-h 1000] [--escala-v 100] [--separacion <m>] [--paso 5]` | sin abrir aún en AutoCAD/BricsCAD (F18-09); sin las otras superficies; un texto que pisa a otro se cuenta en `rotulos_apretados` | D73, F19-05 |
| **Escena de Blender** del proyecto (F19-01): Blender sin ventana arma el terreno, las piezas horneadas colocadas como en el visor (o el respaldo paramétrico, dicho en `redes_respaldo`), un material por material declarado, colecciones anidadas por red, familia y estado, cámaras iso (encuadra la red, F19-01b), planta, foco y una `obra · <código>` por unidad de planta, captación o estructura, cada una con su fotograma y marcador (`-f 1` la iso, `-a` todas); terreno recortado alrededor de la red; una línea de revisión emisiva por tramo, del color de su red y de 4 px en cada cámara (solo presentación, D76); un sol y Eevee 1280 × 720; propiedades `redes_*` con cada atributo y dato y su fuente; coordenadas locales con el origen en la escena; el texto `x.escena.json` es determinista | hecho (pendiente del consejo; D75 ratificada; D76 por ratificar) | `redes exportar blender --salida x.blend [--foco <código>] [--recetas] [--blender]` | sin Blender → `E_BLENDER_NO_ENCONTRADO`; sin contexto urbano, otras superficies ni ortofoto; el `.blend` no es byte a byte igual (fechas de Blender) | D75, D76, F19-01, F19-01b |
| **IFC 4.3 para Bonsai** (F19-02): IfcOpenShell en Blender sin ventana escribe el `.ifc` (IFC4X3_ADD2) desde la escena de F19-01: `IfcProject` georreferenciado (`IfcProjectedCRS` con el EPSG, `IfcMapConversion` con el origen local), `IfcSite`, un elemento por objeto con su clase por familia (`IfcPipeSegment`, `IfcDistributionChamberElement` `MANHOLE`, `IfcValve`, `IfcTank`, `IfcFlowMeter`…; `IfcBuildingElementProxy` donde IFC 4.3 no tiene clase, dicho en sus propiedades), piezas horneadas como tipos con geometría compartida, terreno `IfcGeographicElement`, materiales declarados, un `IfcDistributionSystem` por red y `Redes_*` con cada dato y su fuente; `GlobalId` estables; se relee y valida con IfcOpenShell | hecho (pendiente del consejo; D77 por ratificar) | `redes exportar ifc --salida x.ifc [--ifcopenshell <carpeta>] [--recetas] [--blender]` | sin Blender → `E_BLENDER_NO_ENCONTRADO`; sin IfcOpenShell en su Python (Bonsai o `--ifcopenshell`) → `E_IFCOPENSHELL_NO_ENCONTRADO`; sin puertos ni conexiones, etapas 4D (F19-03) ni alineamientos | D77, F19-02 |
| glTF binario `.glb` (piezas iguales comparten malla) | hecho | `redes exportar gltf --salida x.glb [--sin-terreno]` | > 4 GB → `E_IO_TOO_LARGE` | F14-05, [docs/16](16-fase-4-5-gltf-y-3d.md) |
| Perfil longitudinal SVG y JSON: rasante (superficie de referencia), otras superficies como líneas, solera, clave, pozos, DN y pendiente | hecho | `redes perfil --desde P1 --hasta P9 [--salida p.svg] [--exageracion 10] [--paso 10]` o `--tramos T1,T2` | `E_TOPO_NO_CONSECUTIVO`, `E_TOPO_SIN_RUTA`; rotula «pozo» también objetos de agua (F21-07h) | F13-02, F21-07 |
| Vista SVG sin GPU para agentes | hecho | `redes vista --salida v.svg [--azimut -55 --elevacion 32 --distancia 0 --ancho 1200 --alto 760]` | sin capas, corte ni foco | — |
| Acta de revisión CSV (Excel, BOM y «;») o HTML imprimible | hecho | `redes acta [--salida acta.html] [--formato csv\|html]` | sin autor salvo `REDES_JOURNAL_USUARIO=1` (D2); sin botón en la app (F18-02) | F13-04, D2 |
| Comparar dos entregas por código (diseño y revisión) | hecho | `redes proyecto diff --a a.redes --b b.redes [--solo diseno\|revision] [--tolerancia-pos m] [--salida d.csv]` | CRS distintos → `E_STATE_CRS_DISTINTO` | F13-05 |
| Cantidades y lista de materiales en CSV | usuario | §7 | — | F7, F20-11 |
| **IFC preparado para 4D** (F19-03): un `IfcGroup` por etapa constructiva declarada (atributo común `etapa` de todas las familias, texto, solo si la entrega lo trae), con su nombre tal cual y sus objetos, para armar el cronograma (`IfcWorkSchedule`/`IfcTask`) en Bonsai; el resumen da objetos por etapa y `sin_etapa` | hecho (pendiente del consejo; D79 por ratificar) | `redes exportar ifc --salida x.ifc` (las etapas salen solas si el plan declara `attrs.etapa`) | Redes no planifica: ni tareas, ni fechas, ni duraciones, ni etapas deducidas; un objeto sin etapa no está en ningún grupo | D19, D79, F19-03 |

## 12. CLI para agentes

### 12.1 Contrato

| Función | Estado | Cómo se usa | Referencia |
|---|---|---|---|
| **Lote de comandos** `redes.comandos/1`: una lista de `Comando` (el mismo JSON que el journal) que se aplica en orden **todo o nada** sobre una copia; cada comando es su entrada del journal y su revisión, así que el lote deja el mismo proyecto que sus órdenes una a una; las rutas relativas de sus importaciones se leen desde la carpeta del lote; `redes esquema` publica los 17 `op` con sus campos (`data.comandos_lote`) | orquestador (D58, ratificada por el usuario (07/12)) | `redes aplicar --comandos lote.json [--dry-run]` (docs/04 §5.3.2) | `op` desconocido `E_FMT_UNSUPPORTED`, campo requerido ausente `E_ARG_MISSING`, campo ajeno `E_FMT_CAMPO`, valor de otro tipo `E_ARG_INVALID`, un comando rechazado da su propio código; el error lleva `comandos[i]`, `data.indice` y `data.op`, y no se escribe nada; `asignar_modelo` y `asignar_piezas_horneadas` también entran en el lote, con su `biblioteca` y su `receta` relativas a la carpeta del lote (F15-14e) |
| Sobre único `redes.envelope/1` con sus claves siempre presentes; `ok:false` ⇔ salida ≠ 0; avisos `W_*` en el sobre con `ok:true` | hecho | toda la CLI; pruebas de contrato con el binario real | `envelope.rs`, F9-01 |
| **Introspección**: **43 órdenes** (con el alias `capacidades`), **102 códigos** (79 `E_*` y 23 `W_*`) con su código de salida y descripción, cada orden con sus argumentos y las opciones globales (`opciones_globales`), familias con atributos y subtipos, formatos de entrada y salida, CRS admitidos y transformaciones, datums verticales, versión del motor (0.1.0) | hecho | `redes esquema [--familia X]` | §17 (lo que el esquema aún no dice) |
| Opciones globales | hecho | `-p/--project` (o `REDES_PROJECT`, o el primer `*.redes` de la carpeta y sus padres), `--pretty`, `--dry-run` (valida y reporta sin escribir), `--quiet`, `--version` | — |
| **Errores tipados**: el núcleo devuelve `RedesError` con su `ErrorCode` (mensaje «`E_X: mensaje`», ruta y pista); la CLI elige la pista con `match` sobre el código; una sola tabla da el código, su salida y su descripción en `redes esquema` (`E_TOPO_*` sale con 3, como el binario); `E_IO_NOT_FOUND`, `E_IO_PERMISSION` o `E_IO_FALLO` según lo que diga el sistema | usuario (D41 ratificada) | toda la CLI; `redes esquema` → `codigos_error` | F15-06, RD-T4c, D41 |
| Fachada `redes_core::api` (hecha el 06/12: la CLI y la app solo importan de ahí, F15-13a–c, D48), canal único `Comando` → `aplicar` → `Efecto` (el núcleo y su `Sesion` listos en F15-14a, D49; la revisión de la CLI pasa por él desde F15-14b, D50; la app, `superficie` y `validar --guardar` desde F15-14c, con `aspecto_terreno`); `--pretty` automático en terminal | parcial | — | F15-13, F15-14, D46, D48, F16-12 |

### 12.2 Las 43 órdenes

Opciones obligatorias en **negrita**.

| Orden | Para qué | Opciones |
|---|---|---|
| `esquema`, `capacidades` | introspección | `--familia` |
| `ficha <familia> [subtipo]` | ficha de referencia y su estado (sin proyecto) | `--fichas` |
| `proyecto nuevo` | proyecto vacío | **`--nombre`**, `--crs` (obligatorio por D25: sin él `E_CRS`), `--salida` |
| `proyecto demo\|ciudad\|plantilla\|cadena\|catalogo\|catalogo-total` | proyectos de demostración (§14) | `--salida`; `cadena` además `--ortofoto-sintetica`, `--superficie-proyectada-sintetica` |
| `proyecto info` | resumen, fuentes con CRS, reproyección y época | — |
| `proyecto diff` | comparar entregas | **`--a`**, **`--b`**, `--tolerancia-pos`, `--solo`, `--salida` |
| `proyecto aprobar` | cerrar la revisión | sin pendientes (`E_STATE_PENDING`) ni observados (`E_STATE_OBSERVED`) |
| `importar plan` | plan `redes.plan/1` | **`--archivo`**, `--crs`, `--transformacion`, `--epoca` |
| `importar dxf` | DXF de Redes | **`--archivo`**, `--crs`, `--transformacion`, `--epoca` |
| `importar topografia` | `redes.topografia/1` o nube LAS | **`--archivo`**, `--crs`, `--transformacion`, `--epoca`, `--superficie`, `--agregar`, `--lado-max`, `--espiga`, `--tolerancia-planta`, `--celda-densidad`, `--sin-terrazas`; solo LAS: `--clases`, `--paso`, `--paso-mas-bajo`, `--sin-solape`, `--datum-vertical` |
| `importar ortofoto` | ortofoto (PNG/JPEG + world file, GeoTIFF) | **`--archivo`**, `--world`, `--crs`, `--transformacion`, `--epoca` |
| `importar catalogo` | `redes.catalogo/1` | **`--archivo`**, **`--red`**, `--zona`, `--tramos` |
| `importar reimportar` | entrega nueva sin perder la revisión | **`--archivo`**, `--formato`, `--aceptar-bajas`, `--tolerancia-pos`, `--crs`, `--transformacion`, `--epoca`, `--lado-max`, `--espiga`, `--tolerancia-planta`, `--celda-densidad` |
| `objeto lista` | objetos y su estado | `--familia`, `--estado` |
| `objeto aprobar` | aprobar | **`--codigo`**, `--cerrar-todas "texto"` (con observaciones abiertas; si no, `E_STATE_OBS_ABIERTAS`) |
| `objeto observar` | añadir observación | **`--codigo`**, `--texto`, `--ubicacion E,N,Z` |
| `objeto cerrar-observacion` | cerrar una observación | **`--codigo`**, **`--id`**, `--texto` (`E_STATE_OBS_CERRADA` si ya lo estaba) |
| `objeto observaciones` | historial | **`--codigo`** |
| `objeto reabrir` | volver a pendiente | **`--codigo`** |
| `exportar dxf` | DXF | **`--salida`**, `--solo-aprobados`, `--red`, `--terreno`, `--crs`, `--transformacion`, `--curvas`, `--curvas-maestra` |
| `exportar geojson` | GeoJSON | **`--salida`**, `--solo-aprobados`, `--red`, `--terreno`, `--crs`, `--transformacion` |
| `exportar planta` | planta 2D en DXF | **`--salida`**, `--solo-aprobados`, `--red`, `--curvas`, `--curvas-maestra` |
| `exportar perfiles` | perfiles longitudinales en DXF | **`--salida`**, `--colector` o `--todos`, `--solo-aprobados`, `--red`, `--escala-h`, `--escala-v`, `--separacion`, `--paso` |
| `exportar gltf` | `.glb` | **`--salida`**, `--sin-terreno` |
| `exportar blender` | `.blend` y su `x.escena.json` | **`--salida`**, `--foco`, `--recetas`, `--blender` |
| `exportar ifc` | `.ifc` (IFC 4.3) y su `x.ifc.json` | **`--salida`**, `--ifcopenshell`, `--recetas`, `--blender` |
| `biblioteca revisar` | revisar un `.glb` | **`--glb`**, `--familia` |
| `biblioteca importar` | importar un `.glb` (y su despiece) | **`--glb`**, **`--familia`**, `--subtipo`, `--dn`, `--escala`, `--carpeta`, `--nombre`, `--licencia`, `--autor` |
| `biblioteca cantidades` | medir un `.glb` | **`--glb`**, `--densidad` con `--fuente-densidad` |
| `biblioteca hornear` | hornear con Blender | `--receta`, `--catalogo`, `--red`, `--material-valvulas`, `--compartida`, `--sin-compartida`, `--recetas`, `--parametros`, `--carpeta`, `--blender`, `--sin-blend` |
| `biblioteca lista` | piezas del proyecto o de la compartida | `--carpeta`, `--compartida` |
| `biblioteca aplicar` | asignar un modelo a unos nodos o a una familia | **`--modelo`**, `--codigo` (repetible) o **`--familia`** con `--subtipo`, `--carpeta` |
| `cantidades` | cantidades y lista de materiales | `--grupo` (`familia`, `longitud`, `volumen`, `area`, `peso`, `todo`, `despiece`), `--csv`, `--tolerancia` |
| `perfil` | perfil longitudinal | `--desde`, `--hasta`, `--tramos`, `--salida`, `--exageracion`, `--paso` |
| `acta` | acta de revisión | `--salida`, `--formato` |
| `vista` | vista SVG | **`--salida`**, `--azimut`, `--elevacion`, `--distancia`, `--ancho`, `--alto` |
| `validar` | validación geométrica | `--solo`, `--reglas`, `--guardar` |
| `superficie listar` | superficies del terreno y cuál es la de referencia | — |
| `superficie referencia` | elegir la superficie de referencia | **`--nombre`** |
| `superficie quitar` | quitar una superficie (su archivo se borra al guardar) | **`--nombre`** |
| `aplicar` | lote de comandos `redes.comandos/1`, todo o nada (F15-14f, D58) | **`--comandos`** |

### 12.3 Códigos de `redes esquema`

El código de salida va entre paréntesis; todos los `W_*` salen con 0 (`ok:true`).

| Grupo | Códigos |
|---|---|
| Argumentos (2) | `E_ARG_MISSING`, `E_ARG_INVALID` |
| Proyecto (4) | `E_PROJ_NOT_FOUND`, `E_PROJ_SCHEMA` (no es `redes.project/9`), `E_STATE_NOT_FOUND` |
| Estado de la revisión (3) | `E_STATE_CRS_DISTINTO`, `E_STATE_DUPLICATE_NAME`, `E_STATE_DUPLICATE_ID`, `E_STATE_PENDING`, `E_STATE_OBSERVED`, `E_STATE_REFERENCED`, `E_STATE_OBS_ABIERTAS`, `E_STATE_OBS_CERRADA`, `E_STATE_BAJAS_CON_REVISION` |
| Topología y topografía (3) | `E_TOPO_ORPHAN_LINK`, `E_TOPO_SELF_LOOP`, `E_TOPO_NO_CONSECUTIVO`, `E_TOPO_SIN_RUTA`, `E_TOPO_COTA`, `E_TOPO_PUNTO`, `E_TOPO_COINCIDENTES`, `E_TOPO_REFERENCIA`, `E_TOPO_GEOMETRIA`, `E_TOPO_MALLA`, `E_TOPO_GRANDE`, `E_TOPO_VACIA` |
| Formato y archivos (7) | `E_FMT_PARSE`, `E_FMT_UNSUPPORTED`, `E_FMT_VERSION`, `E_FMT_CAMPO`, `E_FMT_NOT_REDES`, `E_IO_NOT_FOUND`, `E_IO_PERMISSION`, `E_IO_FALLO`, `E_IO_BLOQUEADO`, `E_IO_TOO_LARGE` |
| Coordenadas y datos (1) | `E_CRS`, `E_CRS_FUERA_DE_AREA`, `E_DATUM`, `E_TIN_INVALIDO`, `E_VALOR_NO_FINITO`, `E_ZONA` |
| LAS (1) | `E_LAS_FORMATO`, `E_LAS_LAZ`, `E_LAS_SIN_CLASES` |
| Catálogo (1) | `E_CATALOGO_FALTA`, `E_CATALOGO_VALOR`, `E_CATALOGO_DUPLICADO`, `E_CATALOGO_RED`, `E_CATALOGO_ASIGNACION`, `E_CATALOGO_INVALIDO` |
| Ortofoto (1) | `E_ORTOFOTO`, `E_ORTOFOTO_GEORREF`, `E_ORTOFOTO_GRANDE`, `E_ORTOFOTO_INVALIDA` |
| Superficies (1) | `E_SUPERFICIE_NO_EXISTE`, `E_SUPERFICIE_NOMBRE`, `E_SUPERFICIE_AMBIGUA`, `E_SUPERFICIE_AGREGAR` |
| Biblioteca y horneado (1) | `E_BIBLIOTECA_COMPARTIDA`, `E_BIB_SCHEMA`, `E_RECETA_INVALIDA`, `E_PARAMETRO_FALTANTE`, `E_BLENDER_NO_ENCONTRADO`, `E_HORNEADO_FALLIDO`, `E_DESPIECE_INVALIDO` |
| Modelos `.glb` (1) | `E_GLB_INVALIDO`, `E_GLB_CORTO`, `E_GLB_MAGIA`, `E_GLB_VERSION`, `E_GLB_TRUNCADO`, `E_GLB_JSON`, `E_GLB_POSICIONES`, `E_GLB_SIN_MALLAS`, `E_GLB_CICLO`, `E_TUBO_SIN_CUERPO`, `E_TUBO_SIN_ANCLAS`, `E_TUBO_SIN_LARGO` |
| Interno (1) | `E_INTERNO` (un caso que el código da por imposible; F15-10b) |
| Avisos (0) | `W_OBJETO_DESCARTADO`, `W_EPOCA_DISTINTA`, `W_DATUM_SUPERFICIES`, `W_SUPERFICIE_SIN_REFERENCIA`, `W_BIBLIOTECA_COMPARTIDA`, `W_DESPIECE_AUSENTE`, `W_DESPIECE_INVALIDO`, `W_DESPIECE_NO_DECLARADO`, `W_DESPIECE_SIN_OBJETO`, `W_DESPIECE_CANTIDAD`, `W_TOPO_DUPLICADOS`, `W_TOPO_CASI_COINCIDENTES`, `W_TOPO_TRIANGULOS_LARGOS`, `W_TOPO_ESPIGAS`, `W_TOPO_QUIEBRE_FUERA`, `W_TOPO_TERRAZAS`, `W_TOPO_ZONAS_SIN_PUNTOS`, `W_ORTOFOTO_NO_CUBRE_TERRENO`, `W_ORTOFOTO_NO_CUBRE_RED`, `W_ORTOFOTO_SIN_TERRENO`, `W_PARAMETRO_FALTANTE`, `W_SIN_ANCLA`, `W_GLB_PESADO` |

La prueba de contrato `crates/redes-cli/tests/esquema.rs` (F15-16) exige que todo `E_*`/`W_*` que el
código de la CLI y del núcleo puede emitir esté en este catálogo, y que cada orden salga con los
argumentos que muestra su `-h`.

### 12.4 Variables de entorno

`REDES_PROJECT` (proyecto de la CLI y de la app), `REDES_GPU3D` (`0` = `--cpu`), `REDES_DETALLE`
(automatico/bajo/medio/alto), `REDES_JOURNAL_USUARIO` (`1` anota el usuario del sistema, D2; lo leen
la CLI y la app y se lo pasan al núcleo, D43), `REDES_BLENDER` (Blender para hornear), `REDES_RECETAS`
(carpeta de recetas), `REDES_BIBLIOTECA` (biblioteca compartida; la lee la CLI, D43), `REDES_OBJETO`
(objeto de las escenas de `--snap`). De Rune/wgpu: `WGPU_ADAPTER_NAME`, `WGPU_POWER_PREF`.
`REDES_INFO` no es una variable: es la capa de datos del DXF.

## 13. Skills

Guiadas y sin guiones (D5): un agente las sigue, escribe un archivo del contrato y la CLI lo valida.

| Skill | Qué hace | Referencias | Estado | Referencia |
|---|---|---|---|---|
| [`redes-ingesta`](../skills/redes-ingesta/SKILL.md) | traduce una entrega (SWMM, EPANET, DXF de Civil 3D, SIG, tablas) a `redes.plan/1` y un levantamiento, una malla, una nube o unas curvas a `redes.topografia/1`; elige subtipo con la ficha; declara la referencia de Z de los tramos a presión (pregunta qué es `Elev` en EPANET); reconoce CRS, datum y época y **pregunta** lo que no conste (TMQ, SIRGAS-ECU); ortofotos por hojas (PixelIsPoint, CRS por hoja, cuarta banda que no es alfa); la salida de MAMUT Topo por formato (GeoTIFF sin CRS con las celdas IDW marcadas `sin_dato`, LAS con su clasificación automática declarada en `fuentes`, RD-T15) | `plan.md`, `swmm.md`, `epanet.md`, `dxf-civil3d.md`, `geojson-sig.md`, `tablas.md`, `topografia.md`, `curvas.md`, `crs.md`, `ortofoto.md`, `mamut-topo.md`, `fichas-familia.md` | hecho | D5, D18, D25, D27, [docs/03](03-skill-ingesta.md) |
| [`redes-catalogo`](../skills/redes-catalogo/SKILL.md) | lee fichas técnicas del fabricante (PDF, tablas, web) y escribe `redes.catalogo/1`; qué preguntar (DN/DE, S/SDR/PN, pulgadas) | `contrato.md`, `fichas.md`, `ejemplo-pvc.md`, `ejemplo-pead.md` (la CLI valida sus bloques JSON en una prueba) | hecho | D22, F20-00b |
| [`redes-modelado`](../skills/redes-modelado/SKILL.md) | modela en Blender una pieza propia: un objeto con `redes_parte` y material por componente, anclas, metros y Z arriba, medidas con fuente y `<pieza>.despiece.json` | `modelado.md`, `despiece.md`, `ejemplo-valvula.md` | consejo | D14, D24, F20-15 |
| `redes-norma` | leerá la norma o los planos tipo que trae el usuario y escribirá `redes.norma/1` | — | ticket | D40, RD-M7b, [docs/24](24-norma-del-usuario.md) |

Una prueba de contrato comprueba que todo `familia:subtipo` citado en las skills existe en el
registro (RD-I5).

## 14. Proyecto, paquete, calidad y arquitectura

| Función | Estado | Cómo se usa | Límites | Referencia |
|---|---|---|---|---|
| Archivo `*.redes` JSON `redes.project/9` con cada superficie del terreno en su `.redes-terreno` y la ortofoto en sus teselas; solo se abre la versión vigente | hecho | `redes proyecto nuevo --crs X`, `proyecto info` | otra versión → `E_PROJ_SCHEMA` con pista para regenerar; sin migraciones antes de v1 (D10); un número no finito no se escribe (`E_VALOR_NO_FINITO`); `redes.project/9` desde F15-14a: el journal guarda el comando completo (D46 P5, D49) | D10, F15-01, F21-06, F21-10 |
| Proyectos de demostración, cada uno con su CRS declarado (EPSG:32717) y sus datos de ejemplo rotulados | usuario (D42 ratificada) | `redes proyecto demo\|ciudad\|plantilla\|cadena\|catalogo\|catalogo-total --salida …`; `demo/` trae la cadena, la ciudad, la plantilla y el catálogo de piezas | datos de demostración; las demos viven tras la feature `demos` de `redes-core` (la activan la CLI y la app; el núcleo compila sin ellas y el CI lo comprueba) y devuelven `RedesError`, sin pánicos | F11-04, F17-08, F15-07, D42 |
| Cadena completa dibujada solo con piezas de Blender, con despiece; biblioteca horneada en el paquete | usuario (F17-08, F20-08b) | `redes proyecto cadena` (90 objetos: 54 nodos, 36 tramos); el paquete abre sin Blender | — | F17-08, F17-10, F20-08b |
| Paquete portable (zip con binarios, demos, recetas, pilotos, fichas, skills y lanzadores) | hecho | `powershell -File scripts/empaquetar.ps1` | instalador MSI/winget firmado: F16-06 | F11-03, F17-10 |
| **Journal** con revisión, **comando completo** (`comando`: un `Comando` con su `op` y sus campos, que se lee de vuelta tal cual; F15-14a) y fecha UTC; sin identidad salvo `REDES_JOURNAL_USUARIO=1`, que la CLI y la app inyectan al núcleo | usuario (D43 ratificada); forma: orquestador (D49, ratificada el 06/12) | automático | el núcleo no lee el entorno; guarda el pedido (código canónico, textos, ruta del archivo importado, opciones), no el resultado; crear un proyecto no anota nada; cada importación es una entrada con la huella (`bytes`, `blake3`) del archivo que leyó (D46 P4, F15-14d, D55) | D2, D43, F15-08 |
| Índices por id, código y nodo → tramos; red de 20k tramos fluida con banco y umbrales en el CI | hecho | `cargo test --release -p redes-core --test banco -- --include-ignored` | — | F14-01…10 |
| **Sin pánicos en producción**: clippy niega `unwrap`, `expect` y `panic!` fuera de pruebas en el núcleo, la CLI, la app y las demos; las entradas malformadas dan un error, no un cierre; tampoco hay `unreachable!` (clippy `unreachable`): un caso imposible del despacho da `E_INTERNO` | hecho | — | — | F15-10, F15-07, F15-10b |
| **Capas sin ciclos en `redes-core`** (interno): `base` (versión del formato, umbrales de `validar`, observaciones, catálogo y zona como dato, fecha de importación), `model::indice`, `family_schema`, y desde F15-15b `screen`, `glb`, `port_frame`, `recipe_params`, `works_footprints`, `terrain::lod`/`terrain::shading`; la prueba `tests/module_layers.rs` vigila que la capa baja no crezca, que las aristas quitadas no vuelvan y que no haya ningún ciclo | usuario (D47); orquestador (D60 ratificada el 07/12) | — | ninguna arista hacia arriba (F15-15b); no cambia nada para el usuario | F15-15, F15-15b, D47, D60 |
| **Una clave de familia, un sitio** (interno): el código distingue familias por el `enum` `Family` (`redes_core::family_key`, igual al registro por prueba), y la pieza paramétrica de cada familia es una fila de `GEOMETRY` (`view.rs`); la prueba `tests/family_keys.rs` falla con una clave literal fuera de la tabla | usuario (D56) | — | las demos escriben sus planes con claves literales (son datos, quedan fuera de la regla); no cambia nada para el usuario | F15-04, D56 |
| **Funciones cortas** (interno) | hecho | ninguna función de más de 150 líneas en `crates/*/src`, sin excepciones; la prueba `tests/function_length.rs` lo vigila | no cambia nada para el usuario (capturas, árboles, demos, SVG, vuelta DXF e importación de planes idénticos) | F15-05, F15-05b |
| **Idiomas** | planeado | hoy todo lo que se muestra está en español; F22 traduce la app, los mensajes, las descripciones de `redes esquema`, el CSV de cantidades y el acta a inglés y portugués | las órdenes, opciones, códigos `E_*`/`W_*`, claves JSON y formatos siguen en español | F22, D54 |
| Pruebas y mutación | hecho | `cargo test --workspace` (1118 pruebas en 64 binarios, 10 ignoradas, 06/12 tras F15-14e); `scripts/mutar.ps1` (515 patrones; `-Comprobar` mira sin compilar que todos aplican; pasada completa en verde el 04/12, la del bloque F15 pendiente) | las de Blender se saltan sin Blender | docs/18 (definición de terminado), docs/21 |

## 15. Lo que NO hace, por decisión

| No hace | Por qué | Decisión |
|---|---|---|
| Cálculo hidráulico, hidrológico, de caudales, presiones ni movimiento de tierras | dos motores dan dos verdades; el número lo firma quien lo calculó en su aplicación. Todo número entra como `Dato` con fuente | D4, [docs/01](01-arquitectura.md) §1 |
| Verificar normativa o decir «cumple» | `validar` marca discrepancias con umbrales del usuario y dice su fuente; las fichas orientan, no corrigen | D6, D20, D28 |
| Traer normas de un país dentro de la app, el registro o las recetas | la app es global: cada usuario trae su norma y un agente la conecta por archivo (`redes.norma/1`, ticket) | D40 |
| Editar o diseñar la red (DN, cotas, trazado, parámetros, zonas, catálogo de cada tramo) | se corrige en la aplicación de origen y se reimporta; la app solo escribe revisión y el modelo 3D asignado | D9, D12, D22 |
| Inventar, suponer o rellenar datos | lo ausente es `—` o «sin dato»; lo que no cuadra es discrepancia, no corrección; una receta sin dato da la pieza de respaldo, que solo dibuja lo declarado | D4, D16, D36, D45 |
| Sacar una medida del volumen o del caudal, o una densidad de una tabla propia | el tanque no sale del volumen, la planta no sale del caudal y el peso solo sale de una densidad declarada | D26, D36, D39, D45 |
| Suponer el CRS, el datum o la época, o trasladar entre ellos | sin `--crs` no hay proyecto; PSAD56 sin transformación publicada no entra; las cotas no se convierten entre datums; sin modelo de velocidades entre épocas | D25, D29, D37, D38 |
| Comparar superficies (diferencias, volúmenes, corte y relleno) | es cálculo de tierras | D4, F21-07 |
| Clasificar una nube LAS o leer curvas de nivel | lo hace un agente con la skill o el programa de origen | D5, D18 |
| Leer o escribir DWG | DXF basta; DWG exige licencia ODA | D1 |
| Adaptadores por programa (SWMM, EPANET, Civil 3D, SIG, Excel) en el código | los adapta un agente con la skill | D5 |
| Valorar cantidades o presupuestar | emite cantidades y lista de materiales sin precios | D3 |
| Identificar o firmar al revisor | el journal guarda revisión, comando y fecha | D2 |
| Abrir `.redes` de versiones anteriores | nada en producción; se regenera reimportando | D10 |
| Ejecutar Blender desde la app o producir piezas con un MCP | hornear es de la CLI, con scripts versionados | D15, D16 |
| Servidor MCP | versión de pago; no se construye ahora | D23 |
| Pedir configuración al usuario final | lo declara la skill o el archivo; la app solo pide lo que falta | D34 |
| Edición colaborativa en tiempo real | un archivo, un revisor | [docs/01](01-arquitectura.md) |

Decisiones abiertas: A1 (vertedero), A2 (pozo profundo), A3 (repo público), A4 (piezas que admiten
giro) en [docs/22](22-decisiones.md).

## 16. Lo que falta

| Área | Falta | Ticket |
|---|---|---|
| Arquitectura | fachada `redes_core::api` (F15-13a–d) y canal único `Comando` → `aplicar` → `Efecto` (F15-14a–f; **14a, 14b, 14c, 14d y 14f hechos el 06/12**: `Comando`, `Efecto`, `Sesion` y la revisión y la aprobación del proyecto en el núcleo, D49; la app y `superficie`/`validar --guardar` por la sesión, prueba CLI = app) según D46: anclaje de modelos solo de dibujo (P1), lista de `op` cerrada sin edición del diseño (P2), `redes aplicar --comandos lote.json` (P3), journal con el comando completo y la huella de cada archivo importado (P4) en `redes.project/9` (P5), elegir la superficie de referencia y el aspecto del terreno se deshacen (P7); orden F15-15 → 13a–c → 14a–e → 13d | F15-13, F15-14, D46, [docs/25](25-propuesta-fachada-y-comando.md) |
| Arquitectura | Un guardado que falla al cerrar; agregado `Project`; catálogo de familias como datos; sin `match` por cadena; funciones gigantes; aislar Rune | F15-09b, F15-02…05, F15-12 |
| Norma del usuario | `redes.norma/1` y la skill `redes-norma`: medidas de presentación por `familia:subtipo` y umbrales de `validar` con su cita; `redes importar norma` (`E_NORMA_INVALIDA`); precedencia diseño → catálogo → norma → receta | RD-M7b, D40, [docs/24](24-norma-del-usuario.md) |
| Despiece | citas largas en el inspector; densidad del catálogo en objetos sin pieza horneada (decisión del usuario) | RD-M7d, F15-11d |
| Piezas de respaldo | discrepancia `angulo` ↔ desviación del codo; medidas de dibujo que quedan; escenas que no muestran el respaldo | RD-I7d, RD-M10b, RD-I7e |
| Piezas horneadas | revisión de cerca «¿se ve como SolidWorks?» de todas las piezas; niveles horneados por receta | RD-V1, F21-12b |
| Registro | familias que faltan | RD-M9 |
| Revisión en 3D | buscar por código, filtrar por estado y familia, chip `nodos`, Ctrl K | F18-01, F18-21 |
| Revisión en 3D | botones de acta, reimportar, exportar, reabrir y aprobar el proyecto | F18-02 |
| Revisión en 3D | rediseño de la pantalla (tema, árbol de la red, barra, inspector flotante, perfil fijo, brillo de selección) | F18-13…F18-20 |
| Revisión en 3D | el pintor con la regla de `scene_lod`; fundido entre niveles; nivel en la barra de estado; capturas que prueben el cambio de nivel | F21-12c, F21-12d, F21-12e, F21-12f |
| Inspector | procedencia larga; inspector flotante del rediseño | F21-03h, F18-17 |
| Validar | recubrimiento exacto en las aristas del TIN; abscisa en el panel | RD-I4b, RD-I4c |
| Capturas | `validar --vista perfil` sin hallazgos; escenas cercanas y redes realistas en capturas | RD-I8b, F21-05e, F21-06k, F21-06l, F21-06m |
| Salida | DXF abierto en un CAD real; época en el DXF propio | F18-09, RD-T10b |
| Entrada | importar desde la app | F18-02 |
| Biblioteca | codos y tees en la cadena demo, limpieza de la compartida, qué catálogo manda; recetas de PTAR que faltan (séptico, FAFA, Imhoff, filtro percolador) | F20-13b, F20-13c, F20-13d, F20-07b |
| Terreno | LAZ nativo; `--sin-terrazas` a 20 M en 6 GB; pirámide sin pico; bordes sin suelo y dos nubes en una superficie; teselas en toda la órbita | F21-06g, F21-06e, F21-06f, F21-06h, F21-06i, F21-06j |
| Terreno | terrazas en la vista y al reimportar; vista suavizada en el pintor y hoja que no cabe; ortofoto en el pintor, fundido, sin remuestreo en la identidad, de cerca, ruta en `fuentes` | F21-08b, F21-08c, F21-05b…d, F21-03c…l |
| Terreno | varias superficies: visibilidad guardada, sombreado y curvas en otra superficie, manchas, RAM, pintor; leyenda que no tape | F21-07b…i, F21-04c, F21-14 |
| Coordenadas | verificar TMQ; área de los orígenes MAGNA-SIRGAS y geográficos | F21-10b, RD-T4b |
| Release | fixtures reales, cobertura, CI de publicación, instalador, CHANGELOG, licencias; dos proyectos vitrina | F16, F16-14 |
| Salidas BIM | puertos y conexiones en el IFC; abrir el IFC en Bonsai con ventana y armar el cronograma con sus etapas (consejo) | F19-02, F19-03 |

## 17. Contradicciones encontradas al verificar

- (corregido el 07/12, F18-05) El aviso del foco decía «Flechas para girar», pero la app no atendía
  el teclado; ahora las flechas giran la vista.
- (corregido el 07/12, F18-11) `redes proyecto aprobar --help` y su descripción en `redes esquema` dicen que exige «que no
  queden objetos pendientes»; también exige que no queden observados (`E_STATE_OBSERVED`). Ahora la
  ayuda nombra los dos códigos, y la de `objeto reabrir` e `importar reimportar --aceptar-bajas`
  los suyos; `redes-cli/tests/esquema.rs` provoca cada negativa y exige que su ayuda la nombre.
- (corregido el 06/12, F15-16) `redes esquema` no traía los `argumentos` de las órdenes de primer
  nivel, citaba `csv(E,N,Z)` en `formatos.entrada` (retirado en F17-11) y le faltaban
  `W_PARAMETRO_FALTANTE`, `W_SIN_ANCLA` y `W_GLB_PESADO`.
- (corregido el 07/12, F18-03) docs/18 F18-03 decía que la longitud del tramo en el inspector era «hoy
  en planta»: desde RD-M5 es 3D de cuadrícula con la de planta al lado.
- (corregido el 02/12) El esquema describía `W_DESPIECE_CANTIDAD` con un piso de 0,0001 m³; el
  código usa 1 cm³ desde el consejo de F20-15.
- (corregido el 02/12) `CLAUDE.md` contaba `REDES_INFO` entre las variables de entorno: es la capa
  del DXF.

## 18. Cifras clave

De [docs/21](21-cifras-medidas.md) y docs/23, que mandan sobre cualquier cifra:

| Medida | Valor |
|---|---:|
| Familias / subtipos | 46 / 312 |
| Recetas de Blender | 29 |
| Reglas de `validar` | 20 |
| Órdenes de la CLI / códigos (`E_*` + `W_*`) | 43 / 102 (79 + 23) |
| Escenas de `--snap` | 33 |
| Cadena completa (`redes proyecto cadena`) | 90 objetos |
| 20k tramos, release: ingesta / escena / abrir / reimportar | 182 ms / 7,0 ms / 115 ms / 349 ms |
| Guardar 20k tramos + 1 M puntos: hilo de UI antes / después | 300 ms / 2 ms |
| Terreno de 5 M puntos con la red: fps en la AMD integrada / NVIDIA / WARP | 333 / 594 / 9 |
| Importar / abrir 20 M puntos | 4,1 GB / 2,9 GB |
| Horneado: 100 pozos en un proceso / todo en caché | 7,2 s / 86 ms sin Blender |
| Pruebas (`cargo test --workspace`, 04/12) | 1023 |
| Mutaciones en `scripts/mutar.ps1` | 438 |
