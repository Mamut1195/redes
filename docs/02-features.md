# 02 — Funciones: qué hace Redes, qué no y qué falta

> Inventario vigente, comprobado contra el código el **2026-12-02** (rama `main` en `f4f244d` más
> el CRS obligatorio de F21-10): `redes esquema` (comandos, opciones y códigos, que salen del
> propio código), `--help` de cada orden, `crates/redes-app/src/*.rs` (botones, paneles, escenas y
> opciones de arranque) y docs/04. Es lo primero que lee un usuario o un colaborador nuevo. Si el
> código y este documento discrepan, manda el código: se corrige aquí en el mismo commit.

**Estado** de cada función (columna «Estado»):

- **usuario**: hecha y aprobada por el usuario.
- **consejo**: hecha y aprobada por el consejo de revisores; pendiente de que el usuario la ratifique.
- **hecho**: hecha y probada; pendiente del consejo o de aprobar sus capturas (lo dice la fila).
- **parcial**: funciona, con los límites que dice la fila.
- **ticket**: no existe todavía; el ticket está en [docs/18](18-backlog.md).

Las funciones de fases cerradas antes de que se registrara la aprobación (F6–F14) figuran como
**hecho**. Las decisiones D# están en [docs/22](22-decisiones.md).

## Mapa de features

| Área | Qué cubre | Sección |
|---|---|---|
| Entrada | plan `redes.plan/1`, DXF propio, reimportar, catálogo del fabricante, zonas, `trazado` | [§2](#2-entrada) |
| Revisión en 3D | vista GPU por omisión, pintor, detalle adaptativo, aviso sin GPU, capas, cámaras, foco, corte, explosión, rayos X, perfil, estados y observaciones, deshacer, capturas | [§3](#3-revisión-en-3d-app) |
| Inspector | geometría, latitud y longitud, ficha con su botón, despiece, catálogo, pieza horneada, biblioteca, datos y atributos | [§4](#4-inspector) |
| Validar | 20 reglas geométricas y de integridad, umbrales del usuario, panel Validación | [§5](#5-validar) |
| Cantidades y despiece | `cantidades`, despiece de cada pieza, lista de materiales sin precios | [§6](#6-cantidades-y-despiece) |
| Biblioteca y recetas | 29 recetas de Blender, horneado en lote con caché, biblioteca compartida, piezas propias con despiece, fichas | [§7](#7-biblioteca-recetas-y-fichas) |
| Terreno | topografía `redes.topografia/1`, TIN restringido, archivo de terreno, teselas y LOD | [§8](#8-terreno) |
| Coordenadas | CRS del proyecto obligatorio, reproyección al importar y exportar, PSAD56, datum vertical, latitud y longitud | [§9](#9-coordenadas) |
| Salida | DXF, GeoJSON, glTF, perfil, vista SVG, acta, comparar entregas | [§10](#10-salida) |
| CLI para agentes | sobre JSON, `esquema`, las 42 órdenes con sus opciones, variables de entorno | [§11](#11-cli-para-agentes) |
| Skills | `redes-ingesta`, `redes-catalogo`, `redes-modelado` | [§12](#12-skills) |
| Proyecto y paquete | formato `.redes`, demos, paquete portable, rendimiento | [§13](#13-proyecto-paquete-y-rendimiento) |
| Lo que NO hace | los límites duros | [§14](#14-lo-que-no-hace-por-decisión) |
| Lo que falta | tickets abiertos por área | [§15](#15-lo-que-falta) |

## 1. Qué es y para quién

Redes es un **visor y revisor 3D** de redes de agua potable y alcantarillado **ya diseñadas** en
otras aplicaciones (Civil 3D, SWMM, EPANET, Excel, SIG). Sirve a quien revisa un diseño: lo carga,
lo recorre en 3D, deja observaciones, lo aprueba y lo devuelve al CAD en DXF. Hay dos binarios:

- `redes-app`: el visor de escritorio (Rune, Windows 10/11 x64, DX12).
- `redes`: la CLI, con salida JSON `redes.envelope/1`, pensada para agentes.

Todo funciona con la app compilada y la CLI, sin el repo (D23). No calcula, no verifica normativa
y no edita el diseño (§14). Arquitectura: [docs/01](01-arquitectura.md). Uso paso a paso:
[docs/04](04-guia.md).

## 2. Entrada

### 2.1 Entregas de la red

| Función | Estado | Cómo se usa | Límites | Referencia |
|---|---|---|---|---|
| Plan JSON `redes.plan/1`: nodos, tramos con vértices y cotas, terreno, zonas, catálogos nombrados, `datos` con fuente, `extremo_libre` | hecho | `redes importar plan --archivo plan.json [--crs X] [--transformacion EPSG:N] [--dry-run]` | contrato estricto: campo desconocido → `E_FMT_CAMPO` con sugerencia, otra versión → `E_FMT_VERSION`; nada se rellena (lo ausente es `—`); un código repetido se descarta con aviso (D11) | D5, D11, F12-03, F12-15, [skill plan](../skills/redes-ingesta/references/plan.md) |
| DXF exportado por Redes (capa `REDES_INFO`), ida y vuelta sin pérdida: familia, subtipo, código, atributos, datos, cotas (también la del eje), extremos de tramo por código, `sin_dato` del tramo, zonas (`REDES\|1\|Z`) y CRS (`REDES\|1\|CRS\|`); lo que no entra da `W_OBJETO_DESCARTADO` por objeto | hecho | `redes importar dxf --archivo x.dxf [--crs X]` | un DXF de otra aplicación → `E_FMT_NOT_REDES`: lo adapta un agente con la skill | D1, F8-01, F20-00f, F21-10, D35 (RD-B1, RD-I1) |
| Referencia de Z de cada tramo (`referencia_z`: eje, solera o clave) con su fuente: el tubo se dibuja desde ella con el DI declarado, el del catálogo o el DN, sin convertirla; sin diámetro o sin referencia, línea a la cota declarada con el motivo en la leyenda, el inspector y `objeto lista`; viaja en el DXF (`REDES\|1\|L` campos 12 y 13, rótulo `Z=eje`), el GeoJSON, el perfil y `proyecto diff` | hecho (capturas por aprobar) | plan: `"referencia_z": "eje"` en el arco (o la `cota_eje` de sus nodos) | las reglas que leen soleras dan «no evaluable» en un tramo de eje o de clave: no se deriva la solera | D27, RD-I2 |
| SWMM `.inp`, EPANET `.inp`, DXF de Civil 3D, GeoJSON/SIG, tablas Excel/CSV | hecho (por skill) | la skill [`redes-ingesta`](../skills/redes-ingesta/SKILL.md) escribe el plan → `importar plan` | sin adaptadores en el código (D5) | D5, [docs/03](03-skill-ingesta.md) |
| Reimportar una entrega nueva sin perder la revisión: empareja por código, conserva estados y observaciones, reinicia a pendiente el aprobado cuyo diseño cambió | hecho | `redes importar reimportar --archivo nuevo.json [--formato plan\|dxf] [--aceptar-bajas] [--tolerancia-pos 0.01] [--crs X] [--transformacion EPSG:N]` | dar de baja objetos con revisión exige `--aceptar-bajas` (`E_STATE_BAJAS_CON_REVISION`); no reaplica las anclas de `biblioteca aplicar` (F18-10); cada reimportación añade una fuente | D9, F13-06 |
| Importar o reimportar desde la app | ticket | hoy solo por CLI | — | F18-02 |

### 2.2 Catálogo del fabricante, zonas y trazado

| Función | Estado | Cómo se usa | Límites | Referencia |
|---|---|---|---|---|
| Catálogo `redes.catalogo/1` por red y material: `fabricante`, `linea`, `norma`, `material` (PVC, PEAD, hierro dúctil, hormigón, PRFV, acero, polipropileno), `trazado`, `unidad_dn` (mm o pulgadas), `fuente` (documento, edición, URL), `red` opcional; por tubo: DN, clase, diámetro exterior e interior, espesor, SDR, serie S, PN, longitud, juntas (elastomérica, cementada, termofusión, electrofusión, brida, mecánica, roscada) con su inserción, deflexión de junta y radio de curvatura mínimo (en m o en veces el DE); accesorios por tipo, ángulo y bocas con referencia | usuario (F20-00c/e), hecho (F20-00a/b) | `redes importar catalogo --archivo x.catalogo.json --red agua\|saneamiento [--zona Z] [--tramos A,B] [--dry-run]`; ejemplos reales en `demo/catalogos/` (PVC Plastigama, PEAD Pavco Wavin) | se valida sin inventar: falta un dato → `E_CATALOGO_FALTA` con campo y DN; lo que el fabricante no publica se declara `no_publicado`/`no_aplica`; espesor o diámetro interior obligatorio por fila; `E_CATALOGO_VALOR`, `E_CATALOGO_DUPLICADO`, `E_CATALOGO_RED` | D22, F20-00a, F20-00b, F20-13 |
| Asignación del catálogo **tramo → zona → red y material**, como la dice la entrega | usuario | `--tramos`, `--zona`, o `catalogo` del objeto y `catalogos` de la zona en el plan (todo o nada) | la app no elige catálogo; tramo de otra red o material, o zona no declarada → `E_CATALOGO_ASIGNACION` | F20-00e, F20-00f |
| Zonas del plan: grupo con nombre, por `codigos` o por `poligono` en planta | usuario (F20-00e), hecho (F20-00f) | `zonas` en `redes.plan/1`; viajan en el DXF propio | solo agrupan para asignar catálogo; la app no traza zonas; `E_ZONA` si están mal formadas; `validar` avisa `zona_catalogo_doble` y `zona_borde` | F20-00e, F20-00f |
| `trazado` flexible o rígido (obligatorio en el catálogo): el flexible (PEAD) se curva con su radio mínimo y no pide codo; el rígido (PVC) solo gira con un codo del catálogo o dentro de la deflexión de su junta | usuario | lo lee `validar` (`cambio_direccion`) y la vista 3D curva el tubo flexible | solo informa lo que el catálogo no cubre (D6); no rediseña el trazado | D22, F20-00d, F20-14 |
| Piezas de tubo, codo, tee y reducción con las medidas de la fila del catálogo (red, material, DN, clase; ángulo y bocas en el accesorio), cada valor con su fuente | usuario | `redes biblioteca hornear` (`especificacion` en la salida y en el manifiesto) | sin fila, la pieza genérica rotulada «sin especificación de fabricante»; lo `no_publicado` queda `—` o usa la forma de la receta, rotulado | D22, F20-00c |

## 3. Revisión en 3D (app)

| Función | Estado | Cómo se usa | Límites | Referencia |
|---|---|---|---|---|
| **Vista GPU por omisión** (pase 3D con profundidad, instancias, 3 LOD por radio en pantalla y recorte por tronco) en la tarjeta que haya; pide la de alto rendimiento | hecho (pendiente del consejo) | se abre así; `WGPU_ADAPTER_NAME` o `WGPU_POWER_PREF=low` eligen otra; `--gpu3d` y `REDES_GPU3D=1` ya no cambian nada | solo DX12 (Vulkan/GL descartados por el usuario, F21-11b) | F14-05, F21-11, D21, [docs/16](16-fase-4-5-gltf-y-3d.md) |
| Pintor por CPU | hecho | `--cpu` o `REDES_GPU3D=0`; dibuja Corte, Explosión y Rayos X mientras están activos y toma el relevo si a los 20 s no hay adaptador | dibuja un corte de 30 000 triángulos del terreno | F21-11 |
| **Detalle adaptativo** del terreno: empieza por la clase de tarjeta (sin tarjeta 200 000 triángulos, integrada 1 M, dedicada 2 M; menos con búferes pequeños) y sigue los fps con histéresis | hecho (pendiente del consejo) | panel **Rendimiento** (adaptador, clase, backend, límites) con **automático / bajo / medio / alto**; `REDES_DETALLE` | el detalle solo cambia lo que se dibuja: cota, perfil y `validar` leen el TIN completo (D21); el escalón manda también sobre la red y las piezas (F21-12) | F21-11, F21-12, D21 |
| **Detalle por distancia en toda la escena**: piezas, modelos horneados (captación, plantas, pozos, válvulas, accesorios), tubos y terreno con una sola regla por tamaño en pantalla, presupuesto del escalón, prioridad al pivote e histéresis | hecho (pendiente de aprobar capturas) | panel **Rendimiento** («Piezas: N completas, N simplificadas, N en caja…»); `REDES_DETALLE` | solo presentación: cantidades, despiece y salidas leen las mallas completas; niveles de los modelos derivados en Rust (horneados en Blender: F21-12b); el pintor sigue con su regla (F21-12c) | F21-12, D21 |
| **Aviso sin tarjeta gráfica** (WARP u otro adaptador por software): banda no bloqueante sobre el lienzo, arranca en detalle bajo | hecho (pendiente del consejo) | botón **Entendido** la cierra | — | F21-11 |
| Cámara orbital | hecho | botón izquierdo gira, derecho o central desplaza, rueda acerca | sin teclado (F18-05) | — |
| Cámaras fijas | hecho | barra: **Encuadrar**, **Planta**, **Isométrica**; panel «Cámaras»: Planta, Isométrica, Perfil (vista lateral rasante) | — | — |
| Capas | parcial | chips **Terreno**, **Alcantarillado**, **Agua potable**, **Edificios** | la capa `nodos` del núcleo no tiene chip (F18-01) | [docs/11](11-modos-inspeccion.md) |
| Leyenda por forma y color con conteos (red y estado de revisión) | hecho | panel izquierdo | — | — |
| Selección por clic con rejilla espacial | hecho | clic sin arrastrar | sin buscar por código ni filtrar (F18-01, F18-21) | F14-07 |
| Foco sobre el objeto (encuadra la caja del modelo si lo tiene) | hecho | **Foco**; **Salir** vuelve a la vista general | — | F6-07, [docs/11](11-modos-inspeccion.md) |
| Corte vertical con poché | parcial | **Corte**; Shift + rueda lo desplaza | un plano perpendicular al eje E local por el nodo elegido; no corta a lo largo de un tramo (F18-04) | F10-02 |
| Rayos X (lo enterrado translúcido) | hecho | **Rayos X** o `--rayos-x`; en la vista GPU, **Terreno → Obras visibles** (F21-09), apagar Terreno o `--sin-terreno` | — | F10-04 |
| Explosión de la pieza enfocada | hecho | **Explosión**; Shift + rueda la abre | — | [docs/11](11-modos-inspeccion.md) |
| Curva del tubo flexible en 3D | usuario | automática con `trazado: flexible` | el tubo elegido aún no se tiñe de verde (ticket de F20-14) | F20-14 |
| Modelos `.glb` de biblioteca en su nodo **en lugar de** la pieza paramétrica, apoyados en su ancla | hecho | automático; el pintor dibuja la malla entera hasta 20 000 triángulos y un proxy por encima (con aviso) | — | F6-01…05, F17-03 |
| Perfil longitudinal en panel | hecho | botón **Perfil** del inspector de un tramo; **Cerrar perfil** | — | F13-02 |
| Estados pendiente / aprobado / observado (observado ⇔ alguna observación abierta) | hecho | panel «Revisión» con conteos; **Aprobar** y **Observar** en el inspector | — | D7 |
| Observaciones con historial: añadir, cerrar, listar | hecho | inspector: **Añadir observación**, **Cerrar** | — | D7, F13-03 |
| Reabrir, aprobar el proyecto, acta, exportar | ticket | solo por CLI (§11) | — | F18-02 |
| Deshacer y rehacer 20 pasos (revisión y modelo asignado) | hecho | **Deshacer**, **Rehacer** | — | F14-08 |
| Guardar atómico (temporal + renombrar) | hecho | **Guardar** (`Guardar *` con cambios) | sigue en el hilo de UI (F15-09) | F15-09 |
| Etiquetas de código con carriles anti-solape (hasta 28) | hecho | automáticas | — | F10-03 |
| Exageración vertical | parcial | fija: ×2,0, ×2,6 con contexto urbano, ×1 en foco | sin control en la UI (F18-04) | F18-04 |
| Abrir proyecto | parcial | `redes-app --abrir x.redes` (o `-p`, `--project`, una ruta `.redes` suelta, `REDES_PROJECT`) | sin diálogo; sin nada abre el demo; si lo pedido falla abre un proyecto vacío **sin CRS** («—») y lo dice | D25 |
| Capturas y árbol sin ventana | hecho | `--snap out.png --scene <escena>`, `--tree arbol.json`, `--size`, `--scale` (Rune); 19 escenas: `iso`, `planta`, `perfil`, `detalle`, `terreno-cerca`, `ciudad`, `calle`, `catalogo`, `vitrina`, `pozos`, `pieza`, `foco`, `corte`, `explosion`, `ptap`, `ptar`, `unidad`, `unidad-corte` (objeto en `REDES_OBJETO` o `--objeto`), `validar` (`--objeto`, `--regla`, `--vista planta\|perfil`, `--distancia`, `--azimut`, `--elevacion`, `--rotulo arriba`) | no se puede elegir un tramo en la escena (F18-05) | [docs/00](00-investigacion-rune.md) |
| Banco de terreno grande | hecho | `redes-app --banco-terreno todo [--puntos …] [--frames 120] [--limite-s 120] [--limite-ram-gb 6] [--adaptador …] [--tambien nvidia]` | herramienta de medida, no de uso | F21-00, [docs/21](21-cifras-medidas.md) §4.14 |
| Solo lectura: no hay controles para editar el diseño | hecho | prueba `el_inspector_no_edita_parametros_del_diseno` | — | D12 |

## 4. Inspector

Panel derecho de la app; lo mismo sale por la CLI en `proyecto info`, `objeto lista`, `ficha` y
`cantidades`.

| Función | Estado | Qué muestra | Límites | Referencia |
|---|---|---|---|---|
| Cabecera del objeto | hecho | código, familia, subtipo, estado; **Aprobar**, **Observar** y sus observaciones | — | D7 |
| **Ficha** de referencia | consejo | archivo y estado de la ficha que cubre familia y subtipo, con botón **Ficha** que la abre con el programa del sistema; si no hay, «sin ficha» | la ficha orienta, no corrige nada | D20, F20-09 |
| Geometría del nodo | hecho | E, N, **latitud y longitud** en el datum del proyecto (7 decimales), cotas de terreno, tapa y solera, altura, diámetro interior (`—` sin él) | — | F21-10, F17-03 |
| Geometría del tramo | parcial | DN, **longitud 3D** (cotas que son dato) y **en planta**, con la nota «de cuadrícula (CRS del proyecto), sin factor de escala»; sin cotas, solo la de planta y por qué; cotas inicial y final, botón **Perfil** | sin atributos (F18-03) | D12, D30, F18-03 |
| Función del aforador | consejo | fila «función» (`aforo`/`mezcla`) de `comun.aforador`; `—` sin ella | nunca se deduce | D20 (F20-08 Q3) |
| **Despiece** de la pieza | usuario | una línea por componente con cantidad, material, DN y fuente; `—` en ámbar con su motivo; pieza propia sin despiece válido: «sin despiece: motivo» | — | D24, F20-10, F20-15 |
| Biblioteca de la pieza | consejo | si viene de la biblioteca compartida o de la del proyecto, con el inicio de su clave | — | F20-13 |
| **Catálogo del fabricante** | usuario | catálogo del tramo o del accesorio y el nivel que lo asignó (tramo, zona, red y material) o «sin catálogo: motivo» | solo si el proyecto tiene catálogos | F20-00e, F20-13 |
| Pieza horneada | usuario / consejo | valores de la pieza con su fuente; los genéricos o de forma de la receta en ámbar; «sin especificación de fabricante» | — | D20, D22, F20-00c, F20-02…08 |
| Pieza de respaldo (sin horneado) | consejo | en ámbar, líneas «dibujo: …» con lo que no es dato de la pieza: pared o diámetro de presentación, DN de los tramos conectados, desviación del codo tomada de sus tramos, accesorio centrado en el eje dibujado de sus tramos o a medio DN sobre su solera, o por qué es el símbolo «sin dato» (a la escala de sus tramos) | la pieza de respaldo solo dibuja lo declarado: nunca saca una medida del volumen ni la recorta | D36, D45, RD-I3, RD-I7, RD-I7b, RD-I7c, RD-M10 |
| Modelos de la biblioteca para la familia | hecho | chips para asignar un modelo (escribe `modelo` y datos con fuente `modelo:<id>`) | es la única escritura además de la revisión (D12) | F6-06 |
| Datos importados (no calculados) | hecho | cada `Dato` con valor, unidad y fuente; con volumen, la fila **peso**: volumen × `densidad` declarada con su fuente, o «— (sin densidad declarada con fuente)» | — | D4, D26 |
| Atributos | parcial | los del registro, `—` si faltan | solo los 10 primeros (F18-03) | F18-03 |
| Sin selección: proyecto | hecho | nombre, CRS (`—` si no hay), datum de la red y del terreno, puntos de terreno (y nodos de malla), estado, objetos, procedencia (`fuentes`) | — | F17-12, F21-10 |

## 5. Validar

| Función | Estado | Cómo se usa | Límites | Referencia |
|---|---|---|---|---|
| **20 reglas** sobre los datos importados. Geometría: `contrapendiente`, `pendiente`, `salto_pozo`, `salida_sobre_llegada` (solera, o clave con clave, de salida por encima de la de una llegada al mismo pozo; RD-I6), `recubrimiento` (en los vértices y cada 1 m de abscisa sobre el TIN de referencia; el hallazgo trae `abscisa`, RD-I4), `profundidad_pozo`, `separacion`, `dn_aguas_abajo`, `tramo_huerfano`, `nodo_aislado`, `longitud`. Catálogo y zonas: `cambio_direccion` (radio de curvatura, codo o deflexión de junta, también en curvas verticales y válvulas), `zona_catalogo_doble`, `zona_borde`. **Integridad** de la red: `extremo_suelto`, `puerto_libre`, `union_incompatible`, `duplicado`, `piezas_solapadas`, `cruce_sin_nodo` | usuario (F20-00d, F20-12), hecho (F13-01) | `redes validar [--solo pendiente,recubrimiento] [--reglas r.json] [--guardar]`; es un informe (`ok:true` con hallazgos); severidad `informativo` para lo que se cumple de un modo que conviene saber | no es hidráulica ni norma (D6) | D6, F13-01, F20-00d, F20-00f, F20-12, D38 (RD-I4, RD-I6) |
| Umbrales del usuario (`tolerancia_posicion_m`, recubrimientos, separaciones…); los de fábrica son referencia, no norma; falta un dato → `no_evaluable` con el motivo; **cada hallazgo dice de dónde sale su umbral** (`fuente_umbral`: «referencia de Redes, no norma», el archivo `--reglas`, «sin umbral ajustable» o el catálogo) | hecho | `--reglas`, `--guardar` (los deja en `Project::reglas_validacion`, con el archivo de cada clave en `fuentes`) | — | D6, D28, D39 (RD-I8) |
| Panel **Validación** con navegación a cada hallazgo | usuario | botón **Validar** en el panel izquierdo: incumplen, sin dato (agrupados por regla) e informativos, cada uno con «umbral: fuente»; cámara al tamaño del hallazgo y anillo magenta | — | F13-01, F20-12, RD-I8 |
| Tapa o rasante declaradas frente al TIN; objetos fuera del terreno | ticket | no hay regla | — | F18-07 |

## 6. Cantidades y despiece

| Función | Estado | Cómo se usa | Límites | Referencia |
|---|---|---|---|---|
| Cantidades con procedencia: objetos por familia, longitudes por DN y material (**3D de cuadrícula** cuando las cotas son dato, con la de planta al lado; si no, en planta y dicho por qué), volúmenes, áreas, pesos de una densidad declarada, discrepancias declarado/medido | hecho | `redes cantidades [--grupo familia\|longitud\|volumen\|area\|peso\|todo] [--csv c.csv] [--tolerancia 10]`; filas con `medida` y `cantidad_planta`, totales por medida; `sin_peso` con el motivo; CSV `grupo;clave;unidad;cantidad;medida;cantidad_planta;fuente` | no valora (D3); sin factor de escala ni de elevación (D30); el peso solo con `datos.densidad` declarada con fuente (D26): Redes no tiene tabla de densidades | D3, D26, D30, D39 (RD-M5, F15-11b) |
| **Despiece** de cada pieza horneada: componente, cantidad, unidad, material, DN, clase y fuente (lo que fija la receta: «receta según <documento>» o «fuente: receta», D40); lo que no consta, `—` con su motivo | usuario | `<clave>.despiece.json` junto a cada `.glb` (contrato `despiece` del `.receta.json`, `E_DESPIECE_INVALIDO` si la receta lo rompe); sección «Despiece» del inspector | — | D24, F20-10 |
| **Lista de materiales** del proyecto sumada por componente, descripción, material, DN y clase, sin precios; tubos de un tramo = ⌈longitud / longitud de tubo del catálogo⌉ (sin catálogo, `—`) | usuario | `redes cantidades --grupo despiece [--csv m.csv]`; volúmenes pequeños con tres cifras significativas en el CSV y 6 decimales en el sobre | sin precios (D3) | D24, F20-11 |
| Medir un `.glb` suelto (volumen, área, materiales, datos de Blender) | hecho | `redes biblioteca cantidades --glb x.glb [--densidad 2.4 --fuente-densidad "ficha X"]` (t/m³) | sin densidad declarada, `peso.peso_t` es `null` con el motivo (D26) | F7, F15-11b |

## 7. Biblioteca, recetas y fichas

| Función | Estado | Cómo se usa | Límites | Referencia |
|---|---|---|---|---|
| **29 recetas** de Blender en `tools/blender/` (`X.py` + `X.receta.json`): pozo, tubería, codo, tee, reducción, válvulas (compuerta, mariposa, retención, con caja si el diseño la declara), ventosa, purga, hidrante, bocatoma, desarenador, cámaras de carga y de quiebre, unidades de PTAP y PTAR, reja, Parshall, desinfección, casetas, tanque con sus accesorios, laguna, descarga; cada una con su piloto versionado en `tools/blender/piloto/` | usuario (F17, F20-08b), consejo (formas y citas de F20-02…08) | ver la fila siguiente | toda `forma` cita `fuente`, `sin_fuente` (ámbar) o `dibujo`, o la receta no carga; subtipos sin receta siguen con la pieza paramétrica de respaldo | D14, D15, D20, F17-03…08, F20-02…08b |
| Hornear sin ventana, en lote y con caché por clave | usuario | `redes biblioteca hornear --receta build_manhole [--recetas <carpeta>] [--parametros p.json] [--carpeta …] [--blender …] [--sin-blend]`; sin el repo busca las recetas junto a `redes.exe` (`REDES_RECETAS`); Blender por `--blender`, `REDES_BLENDER`, instalación o PATH | un dato que falta no se rellena: pieza de respaldo y `W_PARAMETRO_FALTANTE` (`E_PARAMETRO_FALTANTE` con `--parametros`); `E_RECETA_INVALIDA`, `E_BLENDER_NO_ENCONTRADO`, `E_HORNEADO_FALLIDO` | D15, D16, D23, F17-02, F17-10 |
| Medidas adaptables al sitio: si el diseño las trae, la receta las usa; si no, dibuja su forma y el inspector dice «forma de la receta» o «sin dato del diseño» | consejo | `atributo_opcional` y `origenes` en `redes.receta/1` | — | D20, F20-02 |
| **Biblioteca compartida** entre proyectos para piezas comerciales que no dependen del sitio (codos, tees, reducciones, válvulas en línea): se busca ahí antes de llamar a Blender y se copia a la caché del proyecto | consejo | `--compartida <carpeta>` o `REDES_BIBLIOTECA`; `--sin-compartida`; `hornear --catalogo x.catalogo.json [--red agua] [--material-valvulas M]` hornea el juego de un catálogo sin proyecto; `biblioteca lista --compartida` | sin carpeta por defecto; cerrojo `biblioteca.json.lock` (`E_IO_BLOQUEADO` tras 10 s), escritura atómica; manifiesto dañado → `W_BIBLIOTECA_COMPARTIDA` y se sigue con la del proyecto; `E_BIBLIOTECA_COMPARTIDA`, `E_CATALOGO_INVALIDO` | D17, F20-13 |
| Revisar e importar un `.glb` propio (normaliza base, centro y escala; licencia y autor) | hecho | `redes biblioteca revisar --glb x.glb [--familia F]`; `redes biblioteca importar --glb x.glb --familia F [--subtipo --dn --escala --carpeta --nombre --licencia --autor]` | — | F11-05, [docs/17](17-biblioteca-modelos.md) |
| **Pieza propia del usuario con despiece**: `importar` comprueba `<pieza>.despiece.json` contra los objetos del `.glb` (componentes con objeto `redes_parte`, objetos declarados, volumen con tolerancia máx(0,5 %; 1 cm³), malla cerrada, piezas exactas, unidades y fuente) | consejo | skill `redes-modelado`; avisos `W_DESPIECE_AUSENTE`, `_INVALIDO`, `_NO_DECLARADO`, `_SIN_OBJETO`, `_CANTIDAD`; `data.despiece.estado` | sin despiece válido se dibuja y sale en `sin_despiece` con su motivo; `aplicar` no la gira según sus tubos; sólidos solapados quedan fuera (límite de la skill) | D14, D24, F20-15 |
| Listar y aplicar un modelo a una familia (escribe `modelo` y el volumen y el área que mide el `.glb`, con fuente `modelo:<id>`, sin pisar otra fuente); anclas de conexión: la tubería nace en el puerto del modelo | hecho | `redes biblioteca lista [--carpeta]`, `redes biblioteca aplicar --modelo M --familia F [--subtipo --carpeta]` (devuelve `conexiones_ancladas`; `volumen_m3`/`area_m2` `null` si el `.glb` no los mide); en la app, «Modelos de la biblioteca» | no escribe peso (el modelo no trae densidad) ni 0 por una medida que falta; quita los datos `modelo:<otro>` del modelo anterior | F6-06, F6-08, F7-01, F15-11b |
| **Fichas** de referencia por familia y subtipo (D20) en `docs/familias/fichas/` con su `indice.json` y estado leído de la cabecera (borrador, aprobada por el consejo, aprobada por el usuario) | consejo | `redes ficha <familia> [subtipo] [--fichas <carpeta>]`; botón **Ficha** del inspector; el paquete las trae | familia o subtipo fuera del registro → `E_ARG_INVALID`; sin carpeta o índice → `E_IO_NOT_FOUND`; sin ficha → `ok:true` y `estado: sin ficha` | D20, F20-01, F20-09 |
| Registro de **46 familias / 312 subtipos** (15 de saneamiento, 19 de agua, 12 comunes) | hecho | `redes esquema` (`data.familias`) y `redes esquema --familia X` | catálogo de familias aún en código (F15-03) | [docs/20](20-familias-captacion-tratamiento.md) |

## 8. Terreno

| Función | Estado | Cómo se usa | Límites | Referencia |
|---|---|---|---|---|
| Topografía `redes.topografia/1`: puntos con número, descripción y clase, líneas de quiebre, contorno, huecos y MDT en rejilla (`malla`), con `crs` y `datum_vertical` | usuario | `redes importar topografia --archivo t.topografia.json [--crs X] [--transformacion EPSG:N]`; el levantamiento (PNEZD, DXF, LandXML, GeoTIFF) lo traduce un agente con la skill ([referencia](../skills/redes-ingesta/references/topografia.md)) | `E_TOPO_PUNTO`, `_COINCIDENTES`, `_REFERENCIA`, `_GEOMETRIA`, `_MALLA`, `_VACIA`; más de 50 M puntos → `E_TOPO_GRANDE`; 20 M se importan en 4,1 GB y se abren en 2,9 GB (desde 8 M el TIN se triangula por bloques, el mismo CDT; docs/21 §4.26); `--sin-terrazas` a 20 M aún pasa de 6 GB (F21-06e); malla sola triangulada celda a celda (diagonal NO–SE, sin triángulos sobre `sin_dato`), hasta 16 M nodos | D18, F17-11, F21-06, F21-06c, F21-06d |
| **Nube LAS clasificada como terreno**: LAS 1.2–1.4 (ASPRS, formatos de punto 0–10), entran las clases pedidas y nunca los retenidos, CRS y datum de la nube o de la orden, aligerado solo con `--paso` (el punto más cercano al centro de cada celda; el más bajo con `--paso-mas-bajo`, RD-T5), puntos de solape (*overlap*) contados y fuera solo con `--sin-solape` (RD-T6) | hecho (pendiente de aprobar capturas) | `redes importar topografia --archivo vuelo.las [--clases 2] [--paso m [--paso-mas-bajo]] [--sin-solape] [--crs X] [--datum-vertical egm2008]`; sobre `topografia.las` (por clase, conservados, retenidos, `solape`, `solape_excluidos`, límites, origen del CRS); `fuentes[].formato = las`, `aligerado` | la app no clasifica (`E_LAS_SIN_CLASES`); LAZ se descomprime fuera (`E_LAS_LAZ`, F21-06g); otra versión → `E_LAS_FORMATO`; sin quiebres ni contorno (casco convexo); dos nubes con `--agregar` chocan por número | D18, D21, F21-06d, D38 (RD-T5, RD-T6) |
| Terreno dentro del plan (`"terreno": [[E,N,Z], …]`) | hecho | en el plan | — | [skill plan](../skills/redes-ingesta/references/plan.md) |
| TIN restringido por los quiebres, recortado por contorno y huecos; solo entran los puntos de clase terreno | usuario | automático al importar (`spade`) | — | F17-11 |
| Cota y pendiente interpoladas en el TIN completo, solo dentro del casco (fuera: sin cota, nunca extrapola); índice que crece con el TIN | hecho | lo usan la vista, el perfil y `validar` | — | `Terrain::z_at`, F21-06 |
| Archivo de terreno aparte: `<nombre>.<hash>.redes-terreno` (`redes.terreno/1`, binario con hash BLAKE3) y caché de teselas `.redes-teselas` junto al `.redes` | hecho (pendiente del consejo) | automático; **al copiar un proyecto se copian también esos archivos** | — | F21-06 |
| **Teselas y niveles de detalle**: pirámide de teselas (~32 000 triángulos por hoja) que conserva quiebres, cimas y borde; la vista GPU dibuja solo las que elige la cámara con caché LRU en la GPU y subidas repartidas; el pintor dibuja un corte de 30 000 triángulos | hecho (pendiente del consejo) | automático; la pirámide se construye al importar o en segundo plano al abrir; detalle en el panel Rendimiento (§3) | 5 M puntos abren en ~2,8 s con 1,1 GB | F21-06, D21, [docs/16](16-fase-4-5-gltf-y-3d.md) |
| Terreno en el perfil longitudinal | hecho | `redes perfil … --paso 10` | — | F13-02 |
| Ejemplo sobre topografía real (MDT Copernicus GLO-30 junto a Guamote, EGM2008, con atribución) | hecho (capturas por aprobar) | `redes proyecto cadena`; el recorte en `demo/topografia/` | — | F17-09, D17 |
| **Curvas de nivel**: maestras e intermedias a un intervalo elegido, trazadas sobre el TIN completo por tesela (siguen quiebres, se cortan en contorno y huecos), simplificadas de lejos, solo maestras al alejarse, rótulos de cota en las maestras; también al DXF | hecho (capturas por aprobar) | panel **Terreno** → **Curvas de nivel**: no / sí, **Intervalo**, **Maestra cada**, **Rótulos de cota**; se guarda en `vista_terreno.curvas`; `--curvas <m>`, `--curvas-maestra <n>`, `--curvas-sin-rotulos`; `redes exportar dxf --curvas <m> [--curvas-maestra <n>]` (capas `CURVAS_MAESTRAS` y `CURVAS_INTERMEDIAS`) | solo presentación (D21); se trazan en memoria, no en el archivo de teselas; rótulos horizontales | F21-02, D21, [docs/16](16-fase-4-5-gltf-y-3d.md) |
| **Sombreado del terreno**: luz rasante tipo *hillshade* por píxel (azimut y altura, por omisión 315° y 45°) con luz ambiente; normales por vértice partidas en los quiebres (arista viva en quebradas, cunetas y taludes), octaédricas de 16 bits (sin el bandeado de 8 bits) | hecho (capturas por aprobar) | panel **Terreno**: **Sombreado**, **Luz, azimut**, **Luz, altura**; `--sombreado si\|no`, `--luz <az>,<alt>` | el pintor sombrea por triángulo (normal de la cara); solo presentación (D21) | F21-01, D21, [docs/16](16-fase-4-5-gltf-y-3d.md) |
| **Rampa hipsométrica** con leyenda (cota ↔ color): color único, hipsométrica (por omisión), verde-ocre, grises; ajustada a las cotas del terreno o a mínima y máxima del usuario; opacidad | hecho (capturas por aprobar) | panel **Terreno**: rampa, **Mínima**, **Máxima**, **Cotas del terreno**, **Opacidad**; se guarda en el `.redes` (`vista_terreno`); `--rampa`, `--rampa-cotas <mín>,<máx>`, `--rampa-opacidad` | colores apagados para no tapar la red; sin rampas propias del usuario | F21-01, D21 |
| **Obras visibles**: ventana en el terreno sobre la huella de cada obra (caja en planta de su pieza, horneada o paramétrica) y a lo largo de cada tubo (zanja del ancho de su diámetro exterior), con margen; alrededor de la selección o de todas; el suelo encima **translúcido** (por omisión) o **hueco**, con el borde siguiendo el contorno sin escalones | hecho (capturas por aprobar) | panel **Terreno** → **Obras visibles**: no / selección / todas, **Translúcido** / **Hueco**, **Margen**; `--obras-visibles`, `--obras-estilo translucido|hueco`, `--margen-obras`, `--scene obra --objeto <código>` | solo presentación: no excava ni calcula tierras, no cambia `z_at`, perfil ni `validar`; en modo hueco se ve el fondo; el pintor recorta cada triángulo contra las huellas; no se guarda en el `.redes`; sin terreno translúcido (F21-09b) | F21-09, F21-09b/c/d, D21, [docs/16](16-fase-4-5-gltf-y-3d.md) |
| **Calidad del levantamiento** al importar: bloque `calidad` del sobre con avisos `W_TOPO_*` (cuenta, umbral y las 10 primeras ubicaciones con E, N, cota y números de punto): duplicados exactos, casi coincidentes con distinta cota, triángulos largos (zonas escasas), espigas arriba y abajo, quiebres fuera de la superficie, densidad por celda (mín., mediana y máx. en puntos/ha) y celdas sin puntos, triángulos planos (terrazas, F21-08) | hecho (capturas por aprobar) | `redes importar topografia` y `reimportar` (si la entrega trae terreno); umbrales `--lado-max` (50 m), `--espiga` (2 m), `--tolerancia-planta` (5 cm), `--celda-densidad` (100 m), convenciones de revisión y no norma; la skill dice cómo leerlos y preguntar ([referencia](../skills/redes-ingesta/references/topografia.md)) | solo avisa: `ok` sigue en `true`; nunca corrige, rellena ni reclasifica (D4); dos quiebres que se cruzan siguen siendo `E_TOPO_GEOMETRIA` | F21-04, D21 |
| **Capa «Densidad»**: marca con un rayado magenta (GPU) o un tinte (pintor) los triángulos del TIN completo más largos que el umbral del usuario, con leyenda; el inspector da los puntos por hectárea junto al objeto | hecho (capturas por aprobar) | panel **Terreno** → **Densidad del levantamiento**: no / sí, **Lado máximo**; se guarda en `vista_terreno.densidad`; `--densidad <m>` | solo presentación: no rellena ni suaviza; `z_at`, perfil y `validar` no cambian; máscara en planta de ≤ 4096 celdas por lado; la densidad bajo el cursor necesita desproyectar el cursor (F21-04b) | F21-04, D21, [docs/16](16-fase-4-5-gltf-y-3d.md) |
| **Ortofoto sobre el terreno**: PNG/JPEG + world file o GeoTIFF en el CRS declarado, colocada al norte en el CRS del proyecto (remuestreada si hace falta, con su error), en teselas con niveles junto al `.redes`; la vista la dibuja con detalle por distancia (lo grueso suple hasta que llega lo fino), sola o con el sombreado encima, con opacidad; el pintor con un color por triángulo; leyenda con fuente, m/px y CRS | hecho (capturas por aprobar) | `redes importar ortofoto --archivo <img> [--world] --crs`; panel **Terreno** → **Ortofoto**: no / sí, **Opacidad**, **Sola / Con sombreado**; se guarda en `vista_terreno.ortofoto`; `--ortofoto`, `--ortofoto-opacidad`, `--ortofoto-sombreado`; demo `proyecto cadena --ortofoto-sintetica <m/px>` | solo presentación: cotas, perfil, `validar`, cantidades y salidas no cambian; no va al DXF; hasta 600 M píxeles; ECW/JP2 vía GDAL; textura por píxel en el pintor: F21-03c; el `GDAL_NODATA` de un GeoTIFF queda transparente (píxeles con todas las bandas de color en ese valor; sobre `sin_dato`, `px_sin_dato`, RD-T7) | F21-03, D21, D25, D38, [docs/16](16-fase-4-5-gltf-y-3d.md) |
| **Varias superficies** con nombre (existente, proyectada…), cada una con su archivo; una es la de referencia (cotas, `validar`, rasante del perfil, sombreado, curvas, densidad y ortofoto); añadir puntos a una superficie sin reemplazarla; las otras se ven translúcidas en su color y como líneas del perfil con leyenda | hecho (capturas por aprobar) | `redes importar topografia --superficie <nombre> [--agregar]`, `redes superficie listar\|referencia\|quitar`; panel **Terreno → Superficies** (visible/oculta, referencia); `--superficies-ocultas` en capturas | no compara superficies: sin diferencias, volúmenes, corte ni relleno (D4); las visibles comparten el presupuesto de GPU de una | F21-07, D21 |
| **Vista suavizada**: de cerca, los triángulos largos de un levantamiento escaso se dibujan curvos (PN solo en altura) pasando por los puntos levantados, con quiebres rectos y vivos y sin grietas entre teselas, dentro del presupuesto de la GPU; rotulada en la leyenda | hecho (capturas por aprobar) | panel **Terreno** → **Vista suavizada**: no / sí; se guarda en `vista_terreno.suavizado`; `--suavizado` | solo presentación (D4): cotas, perfil, `validar`, cantidades, salidas, curvas y Densidad leen el TIN levantado; desvío ≤ mín(5 % del lado; 2 m); solo en la vista GPU (el pintor lo dice, F21-05b); otras superficies sin suavizar | F21-05, D21, [docs/16](16-fase-4-5-gltf-y-3d.md) |
| **Curvas de nivel como entrada**: un DXF de curvas (Civil 3D, AutoCAD) entra como `redes.topografia/1` que escribe el agente (puntos `quiebre` a la cota de cada curva, densificados, una línea de quiebre por curva); las **terrazas falsas** (triángulos planos en los codos) se avisan con `W_TOPO_TERRAZAS` y se pueden voltear a petición | hecho (capturas por aprobar) | skill `redes-ingesta` ([referencia](../skills/redes-ingesta/references/curvas.md)) y `redes importar topografia [--sin-terrazas]` | la app no lee curvas (D5); `--sin-terrazas` no mueve puntos ni quiebres pero cambia la interpolación entre curvas y queda en `fuentes`; lo plano dentro de la curva más alta o más baja sigue plano sin una cota puntual del origen; terrazas solo en el sobre, no en la vista (F21-08b) | F21-08, D21, [docs/16](16-fase-4-5-gltf-y-3d.md) |

## 9. Coordenadas

| Función | Estado | Cómo se usa | Límites | Referencia |
|---|---|---|---|---|
| **CRS del proyecto obligatorio**: proyectado y en metros; nunca se supone | usuario (02/12) | `redes proyecto nuevo --nombre X --crs EPSG:32717 --salida x.redes`; sin `--crs` (o vacío) → `E_CRS` y no se escribe nada; un CRS en grados → `E_CRS` | sin EPSG:32717 por omisión en ningún sitio; las demos declaran el suyo | D25 |
| CRS admitidos: tabla EPSG embebida (WGS 84 y UTM; SIRGAS 2000 y UTM 11N–25S; SIRGAS 1995 y UTM 17S; MAGNA-SIRGAS y sus orígenes; MAGNA-SIRGAS 2018, Origen-Nacional y sus orígenes; PSAD56 y UTM 17N–21N, 17S–22S), cadena PROJ (`tmerc`, `utm`, `longlat`) o WKT 1 | hecho (pendiente del consejo) | `redes esquema` → `crs.admitidos` y `crs.transformaciones` | otro código → `E_CRS` con la lista; PROJ/WKT sin `towgs84` y datum desconocido → `E_CRS` | D25, F21-10 |
| **Reproyección** una vez al importar al CRS del proyecto, con transformación de datum publicada; cada `fuentes[]` lleva `crs` y `reproyeccion` (códigos, autoridad, exactitud) | hecho (pendiente del consejo) | `--crs` y `--transformacion` en `importar plan\|topografia\|dxf` y `reimportar`; el archivo puede declarar su `crs` | `crs` del archivo y `--crs` distintos → `E_CRS`; la `malla` de una topografía debe venir en el CRS del proyecto; las cotas no cambian | D25, F21-10 |
| **Época de las coordenadas** declarada (`epoca` del plan y de la topografía, año decimal; `--epoca` en `importar plan\|dxf\|topografia\|ortofoto`) y guardada en `fuentes[].epoca` | hecho (RD-T10; D38 pendiente de ratificar) | una entrega con otra época que otra del proyecto entra con `W_EPOCA_DISTINTA` (una por época distinta, con los archivos); sin época no se compara | Redes no traslada coordenadas entre épocas (no hay modelo de velocidades); archivo y `--epoca` distintos o fuera de 1900–2200 → `E_CRS` | D25, D38 |
| PSAD56 exige la transformación (EPSG:3990 o 3971 IGM Ecuador, 1206 DMA, 1208 Perú, 1205 Colombia, 1201 media) | hecho (pendiente del consejo) | `transformacion` en el archivo o `--transformacion` | sin ella, `E_CRS` con las opciones | D25 |
| SIRGAS y MAGNA → WGS 84 por las transformaciones nulas de EPSG (1 m; SIRGAS 1995, 2 m) | hecho (pendiente del consejo) | automático | **SIRGAS-ECU** no tiene código EPSG: la skill pregunta antes de usar 31977 (decisión del usuario) | D25 |
| **TMQ** (Transversa de Mercator de Quito) | usuario (02/12) | solo como definición PROJ o WKT **completa que da el usuario** | parámetros sin verificar contra EMAAP-Q o IGM (F21-10b) | D25, F21-10b |
| Coordenadas en grados | hecho (pendiente del consejo) | entran si la entrega las declara geográficas; un proyecto vacío adopta el CRS proyectado de la primera entrega | grados bajo un CRS proyectado → `E_CRS` | D25 |
| Exportar en otro CRS | hecho (pendiente del consejo) | `exportar dxf --crs X` (solo proyectado) y `exportar geojson --crs X` (también EPSG:4326) | — | D25 |
| **Latitud y longitud en el inspector**, en el datum del proyecto | hecho (pendiente del consejo) | inspector de un nodo | nada si el CRS no se puede leer | F21-10 |
| Datum vertical declarado (`datum_vertical`: egm2008, egm96, elipsoidal, nivelacion_igm, no_declarado) en plan y topografía | usuario | se guarda y se muestra; `redes esquema` → `datums_verticales`; mezclar datums con la red o el terreno → `E_DATUM`; una superficie con otro datum que otra del proyecto (o sin declarar frente a una declarada) entra con `W_DATUM_SUPERFICIES`, uno por cada otra superficie | Redes no convierte cotas entre datums | F17-12, D29 (RD-T1, RD-T2) |
| Coordenadas fuera del área de uso de la zona UTM declarada (franja y hemisferio de EPSG, con una zona vecina de margen, D37) | hecho (03/12, pendiente de ratificar) | `importar plan\|topografia\|ortofoto` | `E_CRS_FUERA_DE_AREA` sin tocar el proyecto; los geográficos, los orígenes MAGNA-SIRGAS, PROJ y WKT no tienen área en Redes | RD-T4, D37 |
| Cotas imposibles de la topografía o de la nube LAS | hecho (03/12) | `importar topografia` | \|z\| > 100 000 m en un punto que entra al TIN o un nodo de malla → `E_TOPO_COTA`; el `sin_dato` de la malla se compara con tolerancia relativa de 1e-6 | RD-T3 |
| Puntos de control publicados por IGM/IGAC en las pruebas | ticket | hoy se compara con PROJ 9.8.1 y los ejemplos de EPSG GN 7-2 y del Ordnance Survey | — | F21-10 |

## 10. Salida

| Función | Estado | Cómo se usa | Límites | Referencia |
|---|---|---|---|---|
| DXF: capa por familia con color, metros, bloques con atributos a su cota declarada, polilíneas 3D (2D si la Z del tramo es solo de dibujo), capa `OBSERVACIONES` y capa `REDES_INFO` (apagada) para la vuelta, con zonas y CRS | parcial | `redes exportar dxf --salida x.dxf [--solo-aprobados] [--crs X] [--transformacion EPSG:N]` | sin abrir aún en AutoCAD/BricsCAD (F18-09); sin terreno, curvas ni DXF por red (F18-08) | D1, F8-01, F8-02, F12-08, F21-10 |
| GeoJSON con atributos y datos como propiedades | hecho | `redes exportar geojson --salida x.geojson [--crs X]` | sin `--solo-aprobados` ni terreno (F18-08) | F8-05, F21-10 |
| glTF binario `.glb` (piezas iguales comparten malla) | hecho | `redes exportar gltf --salida x.glb [--sin-terreno]` | > 4 GB → `E_IO_TOO_LARGE` | F14-05, [docs/16](16-fase-4-5-gltf-y-3d.md) |
| Perfil longitudinal SVG y JSON: rasante, solera, clave, pozos, DN y pendiente | hecho | `redes perfil --desde P1 --hasta P9 [--salida p.svg] [--exageracion 10] [--paso 10]` o `--tramos T1,T2` | `E_TOPO_NO_CONSECUTIVO`, `E_TOPO_SIN_RUTA` | F13-02 |
| Vista SVG sin GPU para agentes | hecho | `redes vista --salida v.svg [--azimut -55 --elevacion 32 --distancia 0 --ancho 1200 --alto 760]` | sin capas, corte ni foco | — |
| Acta de revisión CSV (Excel, BOM y «;») o HTML imprimible | hecho | `redes acta [--salida acta.html] [--formato csv\|html]` | sin autor salvo `REDES_JOURNAL_USUARIO=1` (D2); sin botón en la app (F18-02) | F13-04, D2 |
| Comparar dos entregas por código (diseño y revisión) | hecho | `redes proyecto diff --a a.redes --b b.redes [--solo diseno\|revision] [--tolerancia-pos m] [--salida d.csv]` | CRS distintos → `E_STATE_CRS_DISTINTO` | F13-05 |
| Cantidades y lista de materiales en CSV | usuario | §6 | — | F7, F20-11 |
| Escena de Blender del proyecto, IFC 4.3, planta y perfiles en DXF | ticket | — | — | F19-01…05 |

## 11. CLI para agentes

| Función | Estado | Cómo se usa | Referencia |
|---|---|---|---|
| Sobre único `redes.envelope/1` con sus claves siempre presentes; `ok:false` ⇔ salida ≠ 0 | hecho | toda la CLI; pruebas de contrato con el binario real | `envelope.rs`, F9-01 |
| Introspección: **42 órdenes** (con el alias `capacidades`), **98 códigos** (78 `E_*` y 20 avisos `W_*`) con su código de salida, el mismo con que sale el sobre (D41), familias, formatos de entrada y salida, CRS admitidos y transformaciones | hecho | `redes esquema [--familia X]` | — |
| Opciones globales | hecho | `-p/--project` (o `REDES_PROJECT`, o el primer `*.redes` de la carpeta y sus padres), `--pretty`, `--dry-run` (valida y reporta sin escribir), `--quiet`, `--version` | — |
| **Errores tipados**: el núcleo devuelve `RedesError` con su `ErrorCode`; el código de salida del sobre y el catálogo de `redes esquema` salen de la misma tabla; `E_IO_NOT_FOUND`, `E_IO_PERMISSION` o `E_IO_FALLO` según lo que diga el sistema | hecho (pendiente de ratificar D41) | toda la CLI; `redes esquema` → `codigos_error` | F15-06, RD-T4c, D41 |
| Fachada `redes_core::api`; `--pretty` automático en terminal | ticket | — | F15-13, F15-14, F16-12 |

Las 42 órdenes (opciones obligatorias en **negrita**):

| Orden | Para qué | Opciones |
|---|---|---|
| `esquema`, `capacidades` | introspección | `--familia` |
| `ficha <familia> [subtipo]` | ficha de referencia y su estado (sin proyecto) | `--fichas` |
| `proyecto nuevo` | proyecto vacío | **`--nombre`**, **`--crs`** (obligatorio por D25; sin él `E_CRS`), `--salida` |
| `proyecto demo\|ciudad\|plantilla\|cadena\|catalogo\|catalogo-total` | proyectos de demostración (§13) | `--salida`; `cadena` además `--ortofoto-sintetica`, `--superficie-proyectada-sintetica` |
| `proyecto info` | resumen, fuentes con CRS y reproyección | — |
| `proyecto diff` | comparar entregas | **`--a`**, **`--b`**, `--tolerancia-pos`, `--solo`, `--salida` |
| `proyecto aprobar` | cerrar la revisión | sin pendientes (`E_STATE_PENDING`) ni observados (`E_STATE_OBSERVED`) |
| `importar plan` | plan `redes.plan/1` | **`--archivo`**, `--crs`, `--transformacion`, `--epoca` |
| `importar dxf` | DXF de Redes | **`--archivo`**, `--crs`, `--transformacion`, `--epoca` |
| `importar topografia` | `redes.topografia/1` o nube LAS | **`--archivo`**, `--crs`, `--transformacion`, `--epoca`, `--superficie`, `--agregar`, `--lado-max`, `--espiga`, `--tolerancia-planta`, `--celda-densidad`, `--sin-terrazas`; solo LAS: `--clases`, `--paso`, `--paso-mas-bajo`, `--sin-solape`, `--datum-vertical` |
| `importar ortofoto` | ortofoto (PNG/JPEG + world file, GeoTIFF) | **`--archivo`**, `--world`, `--crs`, `--transformacion`, `--epoca` |
| `importar catalogo` | `redes.catalogo/1` | **`--archivo`**, **`--red`**, `--zona`, `--tramos` |
| `importar reimportar` | entrega nueva sin perder la revisión | **`--archivo`**, `--formato`, `--aceptar-bajas`, `--tolerancia-pos`, `--crs`, `--transformacion`, `--lado-max`, `--espiga`, `--tolerancia-planta`, `--celda-densidad` |
| `objeto lista` | objetos y su estado | `--familia`, `--estado` |
| `objeto aprobar` | aprobar | **`--codigo`**, `--cerrar-todas "texto"` (con observaciones abiertas, `E_STATE_OBS_ABIERTAS` si no) |
| `objeto observar` | añadir observación | **`--codigo`**, `--texto`, `--ubicacion E,N,Z` |
| `objeto cerrar-observacion` | cerrar una observación | **`--codigo`**, **`--id`**, `--texto` |
| `objeto observaciones` | historial | **`--codigo`** |
| `objeto reabrir` | volver a pendiente | **`--codigo`** |
| `exportar dxf` | DXF | **`--salida`**, `--solo-aprobados`, `--crs`, `--transformacion`, `--curvas`, `--curvas-maestra` |
| `exportar geojson` | GeoJSON | **`--salida`**, `--crs`, `--transformacion` |
| `exportar gltf` | `.glb` | **`--salida`**, `--sin-terreno` |
| `biblioteca revisar` | revisar un `.glb` | **`--glb`**, `--familia` |
| `biblioteca importar` | importar un `.glb` (y su despiece) | **`--glb`**, **`--familia`**, `--subtipo`, `--dn`, `--escala`, `--carpeta`, `--nombre`, `--licencia`, `--autor` |
| `biblioteca cantidades` | medir un `.glb` | **`--glb`**, `--densidad` con `--fuente-densidad` |
| `biblioteca hornear` | hornear con Blender | `--receta`, `--catalogo`, `--red`, `--material-valvulas`, `--compartida`, `--sin-compartida`, `--recetas`, `--parametros`, `--carpeta`, `--blender`, `--sin-blend` |
| `biblioteca lista` | piezas del proyecto o de la compartida | `--carpeta`, `--compartida` |
| `biblioteca aplicar` | asignar un modelo a una familia | **`--modelo`**, **`--familia`**, `--subtipo`, `--carpeta` |
| `cantidades` | cantidades y lista de materiales | `--grupo`, `--csv`, `--tolerancia` |
| `perfil` | perfil longitudinal | `--desde`, `--hasta`, `--tramos`, `--salida`, `--exageracion`, `--paso` |
| `acta` | acta de revisión | `--salida`, `--formato` |
| `vista` | vista SVG | `--salida`, `--azimut`, `--elevacion`, `--distancia`, `--ancho`, `--alto` |
| `validar` | validación geométrica | `--solo`, `--reglas`, `--guardar` |
| `superficie listar` | superficies del terreno y cuál es la de referencia | — |
| `superficie referencia` | elegir la superficie de referencia | **`--nombre`** |
| `superficie quitar` | quitar una superficie | **`--nombre`** |

Variables de entorno: `REDES_PROJECT` (proyecto de la CLI y de la app), `REDES_GPU3D` (`0` =
`--cpu`), `REDES_DETALLE` (automatico/bajo/medio/alto), `REDES_JOURNAL_USUARIO` (`1` anota el
usuario del sistema, D2), `REDES_BLENDER` (Blender para hornear), `REDES_RECETAS` (carpeta de
recetas), `REDES_BIBLIOTECA` (biblioteca compartida), `REDES_OBJETO` (objeto de las escenas
`unidad` de `--snap`). De Rune/wgpu: `WGPU_ADAPTER_NAME`, `WGPU_POWER_PREF`.

## 12. Skills

Guiadas y sin guiones (D5): un agente las sigue, escribe un archivo del contrato y la CLI lo valida.

| Skill | Qué hace | Referencias | Estado | Referencia |
|---|---|---|---|---|
| [`redes-ingesta`](../skills/redes-ingesta/SKILL.md) | traduce una entrega (SWMM, EPANET, DXF de Civil 3D, SIG, tablas) a `redes.plan/1` y un levantamiento a `redes.topografia/1`; elige subtipo con la ficha; reconoce el CRS y **pregunta** lo que no conste (TMQ, SIRGAS-ECU) | `plan.md`, `swmm.md`, `epanet.md`, `dxf-civil3d.md`, `geojson-sig.md`, `tablas.md`, `topografia.md`, `crs.md`, `fichas-familia.md` | hecho | D5, D18, D25, [docs/03](03-skill-ingesta.md) |
| [`redes-catalogo`](../skills/redes-catalogo/SKILL.md) | lee fichas técnicas del fabricante (PDF, tablas, web) y escribe `redes.catalogo/1`; qué preguntar (DN/DE, S/SDR/PN, pulgadas) | `contrato.md`, `fichas.md`, `ejemplo-pvc.md`, `ejemplo-pead.md` (la CLI valida sus bloques JSON en una prueba) | hecho | D22, F20-00b |
| [`redes-modelado`](../skills/redes-modelado/SKILL.md) | modela en Blender una pieza propia: un objeto con `redes_parte` y material por componente, anclas, metros y Z arriba, medidas con fuente y `<pieza>.despiece.json` | `modelado.md`, `despiece.md`, `ejemplo-valvula.md` | consejo | D14, D24, F20-15 |

## 13. Proyecto, paquete y rendimiento

| Función | Estado | Cómo se usa | Límites | Referencia |
|---|---|---|---|---|
| Archivo `*.redes` JSON `redes.project/8` con cada superficie del terreno en su `.redes-terreno`; solo se abre la versión vigente | hecho | `redes proyecto nuevo --crs X`, `proyecto info` | otra versión → `E_PROJ_SCHEMA` con pista para regenerar; sin migraciones antes de v1 | D10, F15-01, F21-06, F21-10 |
| Proyectos de demostración, cada uno con su CRS declarado (EPSG:32717) | hecho | `redes proyecto demo\|ciudad\|plantilla\|cadena\|catalogo\|catalogo-total --salida …`; `demo/` trae la cadena, la ciudad, la plantilla y el catálogo de piezas | datos de demostración | F11-04, F17-08 |
| Cadena completa dibujada solo con piezas de Blender, con despiece; biblioteca horneada en el paquete | usuario (F17-08, F20-08b) | `redes proyecto cadena` (90 objetos); el paquete abre sin Blender | — | F17-08, F17-10, F20-08b |
| Paquete portable (zip con binarios, demos, recetas, pilotos, fichas, skills y lanzadores) | hecho | `powershell -File scripts/empaquetar.ps1` | instalador MSI/winget firmado: F16-06 | F11-03, F17-10 |
| Journal con revisión, comando y fecha UTC; sin identidad salvo `REDES_JOURNAL_USUARIO=1` | hecho | automático | — | D2 |
| Índices por id, código y nodo → tramos; red de 20k tramos fluida con banco y umbrales en el CI | hecho | `cargo test --release -p redes-core --test banco -- --include-ignored` | — | F14-01…10 |
| Guardar fuera del hilo de UI | ticket | — | — | F15-09 |

## 14. Lo que NO hace, por decisión

| No hace | Por qué | Decisión |
|---|---|---|
| Cálculo hidráulico, hidrológico, de caudales, presiones ni movimiento de tierras | dos motores dan dos verdades; el número lo firma quien lo calculó en su aplicación. Todo número entra como `Dato` con fuente | D4, [docs/01](01-arquitectura.md) §1 |
| Verificar normativa o «cumplimiento» | `validar` marca discrepancias con umbrales del usuario; las fichas orientan, no corrigen | D6, D20 |
| Editar o diseñar la red (DN, cotas, trazado, parámetros, zonas, catálogo de cada tramo) | se corrige en la aplicación de origen y se reimporta; la app solo escribe revisión y el modelo 3D asignado | D12, D9, D22 |
| Inventar, suponer o rellenar datos | lo ausente es `—`; lo que no cuadra es discrepancia, no corrección; una receta sin dato da la pieza de respaldo | D4, D16, F12-03 |
| Suponer el CRS o el datum | sin `--crs` no hay proyecto; PSAD56 sin transformación publicada no entra; las cotas no se convierten entre datums | D25, F17-12 |
| Leer o escribir DWG | DXF basta; DWG exige licencia ODA | D1 |
| Adaptadores por programa (SWMM, EPANET, Civil 3D, SIG, Excel) en el código | los adapta un agente con la skill | D5 |
| Valorar cantidades o presupuestar | emite cantidades y lista de materiales sin precios | D3 |
| Identificar o firmar al revisor | el journal guarda revisión, comando y fecha | D2 |
| Abrir `.redes` de versiones anteriores | nada en producción; se regenera reimportando | D10 |
| Ejecutar Blender desde la app o producir piezas con un MCP | hornear es de la CLI, con scripts versionados | D15, D16 |
| Servidor MCP | versión de pago; no se construye ahora | D23 |
| Edición colaborativa en tiempo real | un archivo, un revisor | [docs/01](01-arquitectura.md) |

Decisiones abiertas: A1 (vertedero), A2 (pozo profundo), A3 (repo público), A4 (piezas que admiten
giro) en [docs/22](22-decisiones.md).

## 15. Lo que falta

| Área | Falta | Ticket |
|---|---|---|
| Revisión en 3D | buscar por código, filtrar por estado y familia, chip `nodos`, búsqueda con Ctrl K | F18-01, F18-21 |
| Revisión en 3D | botones de acta, reimportar, exportar, reabrir y aprobar el proyecto | F18-02 |
| Revisión en 3D | corte orientable y control de exageración vertical; teclado y `--snap` con selección | F18-04, F18-05 |
| Revisión en 3D | rediseño de la pantalla (tema, árbol de la red, barra, inspector flotante, perfil fijo, brillo de selección) | F18-13…F18-20 |
| Revisión en 3D | Niveles horneados por receta en Blender; el pintor con la regla de `scene_lod`; fundido entre niveles | F21-12b, F21-12c, F21-12d |
| Inspector | todos los atributos, atributos y longitud 3D del tramo | F18-03 |
| Validar | tapa o rasante frente al TIN, objetos fuera del terreno | F18-07 |
| Salida | `--solo-aprobados` en GeoJSON, DXF por red, terreno y curvas en DXF/GeoJSON; DXF abierto en un CAD real | F18-08, F18-09 |
| Entrada | reimportar conserva las anclas de biblioteca | F18-10 |
| Biblioteca | codos y tees en la cadena demo, limpieza de la compartida, qué catálogo manda | F20-13b, F20-13c, F20-13d |
| Biblioteca | recetas de PTAR que faltan (séptico, FAFA, Imhoff, filtro percolador) | F20-07b |
| Terreno | LAZ nativo (hoy se descomprime fuera); `--sin-terrazas` a 20 M en 6 GB; pirámide sin pico al importar | F21-06g, F21-06e, F21-06f |
| Terreno | terrazas en la vista y `--sin-terrazas` al reimportar; vista suavizada en el pintor; textura de la ortofoto en el pintor; varias superficies: visibilidad guardada, curvas y sombreado en otra superficie | F21-08b, F21-08c, F21-05b, F21-03c, F21-07b, F21-07c |
| Coordenadas | verificar TMQ contra EMAAP-Q o IGM | F21-10b |
| CLI | ayuda coherente (`proyecto aprobar --help` no dice que también exige 0 observados) | F18-11 |
| Arquitectura | agregado `Project`, catálogo de familias como datos, errores tipados, fachada `api`, sin `panic` | F15 |
| Release | fixtures reales, cobertura, CI de publicación, instalador, CHANGELOG, licencias | F16 |
| Salidas BIM | escena de Blender, IFC 4.3, planta y perfiles en DXF | F19 |

## 16. Contradicciones encontradas al verificar

- (F18-05) El aviso del foco dice «Flechas para girar», pero la app no atiende el teclado.
- (F18-11) `redes proyecto aprobar --help` dice que exige «que no queden objetos pendientes»;
  también exige que no queden observados (`E_STATE_OBSERVED`).
- (corregido el 02/12) El esquema describía `W_DESPIECE_CANTIDAD` con un piso de 0,0001 m³; el
  código usa 1 cm³ desde el consejo de F20-15.
- (corregido el 02/12) `CLAUDE.md` contaba `REDES_INFO` entre las variables de entorno: es la capa
  del DXF. Faltaban `REDES_BIBLIOTECA`, `REDES_RECETAS` y `REDES_OBJETO`.

## 17. Cifras clave

De [docs/21](21-cifras-medidas.md), que manda sobre cualquier cifra:

| Medida | Valor |
|---|---:|
| Familias / subtipos | 46 / 312 |
| Recetas de Blender | 29 |
| Órdenes de la CLI / códigos | 38 / 53 |
| Cadena completa (`redes proyecto cadena`) | 90 objetos |
| 20k tramos, release: ingesta / escena / abrir / reimportar | 182 ms / 7,0 ms / 115 ms / 349 ms |
| Terreno de 5 M puntos con la red: fps en la AMD integrada / NVIDIA / WARP | 333 / 594 / 9 |
| Horneado: 100 pozos en un proceso / todo en caché | 7,2 s / 86 ms sin Blender |
| Mutaciones en `scripts/mutar.ps1` | 239 |
