# Filtro percolador (`saneamiento.filtro_percolador` · todos los subtipos)

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| `saneamiento.filtro_percolador` | `tasa_baja`, `tasa_intermedia`, `tasa_alta`, `super_alta`, `rugoso`, `dos_etapas` | `tools/blender/build_plant_trickling_filter.receta.json` (planta redonda; la rectangular, sin receta) | borrador (09/12, F20-07b paso 4), pendiente del consejo; la familia la decidió el consejo del 01/12 y la ratificó el usuario el 09/12 (D87 e); subtipos y atributos en D90, ratificada por el usuario el 09/12; pozos de ventilación (`numero_pozos_ventilacion`) y sombreado suave de lo redondo en F20-07d (09/12), D92 ratificada por el usuario el 09/12 |

> Orientación, no verificación (D20, D4). Los rangos son lo que se construye según las fuentes; nunca
> son valores por defecto ni reglas, y la app no corrige el diseño con ellos. La app no calcula
> cargas hidráulicas ni orgánicas, recirculación ni ventilación (D4). Método: [LEEME](LEEME.md).
> Fuentes leídas el 09/12/2026; referencias [R#] en §9. Antes vivía como ticket P1 en
> [`saneamiento.reactor`](saneamiento.reactor.md).
>
> **Fuentes:** regionales de Colombia (RAS 2000 Título E, **derogado**) y Perú (RNE OS.090). La guía
> OPS/CEPIS/05.163 que se leyó para el séptico y el Imhoff no trata el filtro percolador. **Faltan**
> Ecuador (CPE INEN 5), México (MAPAS) y **cualquier fabricante** de brazos distribuidores, bloques
> de drenaje o medio plástico.
>
> **RAS 2000 Título E (consejo, 01/12, ratificado por el usuario el 09/12, D20):** se cita rotulado
> «derogado», junto a la Resolución 0330 de 2017 y el Título E de 2021 (no leídos para esta ficha);
> sus cifras de geometría son **referencia histórica**.

## 1. Qué es

Un tanque con un lecho de material grueso (piedra o medio plástico) sobre el que se reparte el agua
residual sedimentada con brazos distribuidores, fijos o móviles; la película bacteriana adherida al
medio la depura mientras percola al fondo, y lo que se desprende pasa a un sedimentador secundario
[R1 E.4.6.3, p. E.68]; [R2 3.66, p. 9]. Sinónimos: «lecho bacteriano de contacto», «biofiltro»
[R2 p. 9]. El recipiente es cilíndrico o rectangular [R1 E.4.6.3.2, p. E.68].

## 2. Cuándo se usa y cuándo no

- **Se usa:** tras cribas, desarenadores y sedimentación primaria [R2 5.5.4.2, p. 51]; la OS.090
  prefiere lechos de piedra y distribución por boquillas o por brazos giratorios autopropulsados,
  con el efluente primario tratado en tanques Imhoff [R2 5.5.4.1, p. 51]. El RAS lo admite cuando no
  se necesita una eficiencia muy alta en la remoción de DBO [R1 E.4.6.3.1, p. E.68].
- **Subtipos:** las seis clases de la tabla E.4.20 del RAS [R1 p. E.70]: `tasa_baja`,
  `tasa_intermedia`, `tasa_alta`, `super_alta`, `rugoso` y `dos_etapas`; la OS.090 da baja y alta
  carga [R2 5.5.4.3, p. 51], que son `tasa_baja` y `tasa_alta`. La clase no cambia lo que se dibuja.
  La planta, cilíndrica o rectangular [R1 E.4.6.3.2, p. E.68], no es un subtipo: la dice lo declarado
  (`diametro_interior` o `largo` × `ancho`).
- **No es este:** el filtro anaerobio de flujo ascendente tras un séptico es
  `saneamiento.sedimentador` · `septico_con_filtro`; el UASB es `saneamiento.reactor` · `uasb`; el
  filtro de una potabilizadora es `agua.filtro`.
- **Cómo lo distingue el agente de ingesta:** «filtro percolador», «biofiltro», «lecho bacteriano»,
  brazos giratorios en planta → esta familia. La clase sale de la memoria («baja carga», «alta
  tasa», «filtro de desbaste»…); si la entrega no la dice, pregunta: no la deduzcas de la profundidad,
  porque los rangos se solapan.

## 3. Partes y materiales reales

| Parte (componente del despiece, D24) | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Losa y muro (`losa_fondo`, `muros`) | sin material en las fuentes leídas | — | — |
| Falso fondo y drenes (`falso_fondo`) | bloques con ranuras en la parte superior, «diseñados por compañías especializadas» | falso fondo con orificios | [R1 E.4.6.3.11, pp. E.72–73]; [R2 5.5.4.10, p. 52] |
| Medio (`medio_a_mano`, `medio_filtrante`) | piedra triturada o medio plástico; piedra pequeña de 25–75 mm o grande de 10–12 cm (OS.090); piedra colocada a mano de 7,62–12,7 cm (RAS) | plástico empaquetado o desordenado, madera (tabla E.4.19) | [R2 5.5.4.7, p. 52]; [R1 E.4.6.3.3–E.4.6.3.3.1, pp. E.68–69] |
| Distribuidor (`distribuidor`) | sin material en las fuentes leídas | brazos giratorios o boquillas fijas en triángulos equiláteros | [R2 5.5.4.1, 5.5.4.6, pp. 51–52]; [R1 E.4.6.3.10, p. E.72] |

## 4. Rangos habituales

| Medida | Según la fuente | Fuente |
|---|---|---|
| Diámetro y profundidad | el RAS dice diámetros «hasta de 60 m» y profundidades entre 1,50 y 12 m | [R1 E.4.6.3.2, p. E.68] |
| Profundidad del lecho | la OS.090 dice 1,50–3,00 m (baja carga) y 1,00–2,00 m (alta) en piedra, hasta 12 m en medio plástico; el RAS, piedra de 90 a 180 cm sobre los desagües | [R2 5.5.4.3, p. 51]; [R1 E.4.6.3.4, p. E.69] |
| Profundidad por clase (RAS, tabla E.4.20) | tasa baja e intermedia 1,8–2,4 m (roca, escoria); alta 0,9–1,8 m (roca); súper alta 3,0–12,2 m (plástico); rugoso 4,6–12,2 m (plástico, madera roja); dos etapas 1,8–2,4 m (roca, plástico) | [R1 tabla E.4.20, p. E.70] |
| Espacio bajo los brazos | el RAS dice 15 cm **como mínimo** entre los brazos y el medio | [R1 E.4.6.3.4, p. E.69] |
| Fondo | la OS.090 dice pendiente entre 1 y 2 %; el RAS, desagües con pendiente mínima del 1 % | [R2 5.5.4.9, p. 52]; [R1 E.4.6.3.11, p. E.73] |
| Aberturas del drenaje | la OS.090 dice orificios del falso fondo ≥ 15 % del área del filtro; el RAS, entradas de los desagües ≥ 15 % del área superficial | [R2 5.5.4.10, p. 52]; [R1 E.4.6.3.11, p. E.73] |
| Canales | la OS.090 y el RAS dicen que trabajen llenos a lo sumo al 50 % | [R2 5.5.4.10, p. 52]; [R1 E.4.6.3.9, p. E.71] |
| Ventilación | la OS.090 dice pozos en los extremos del canal central y, en filtros grandes, en la periferia, con 1 m² abierto por cada 250 m² de lecho; el RAS, pozos en la periferia | [R2 5.5.4.10, p. 52]; [R1 E.4.6.3.9.1, p. E.71] |

**El diseñador lo declara; la app no lo usa:** carga hidráulica, carga orgánica, recirculación,
dosificación por sifones [R2 5.5.4.3–5.5.4.4, pp. 51–52]; [R1 E.4.6.3.6–E.4.6.3.8, pp. E.70–71].

## 5. Cómo se construye

El medio entregado en obra se guarda sobre superficies duras y limpias y **se coloca a mano hasta
30 cm sobre los desagües**; el resto puede ir con correas; ningún equipo pesado circula sobre el
filtro [R1 E.4.6.3.3.2, p. E.69]. El sistema de desagües cubre todo el piso y debe poderse lavar con
agua [R1 E.4.6.3.11, p. E.73]. En baja carga sin recirculación, el drenaje debe permitir inundar el
lecho para controlar insectos [R2 5.5.4.10, p. 52].

## 6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Diámetro interior (redondo) o largo y ancho (rectangular) | `diametro_interior`, `largo`, `ancho` | sí (la receta solo dibuja el redondo) | sin pieza horneada; respaldo con la planta declarada o el símbolo «sin dato» |
| Altura del fondo a la coronación del muro | `altura_util` | sí | sin pieza horneada |
| Profundidad del lecho sobre los drenes | `profundidad_lecho` | sí | sin pieza horneada |
| Espesor y material del muro | `espesor_pared`, `material` | sí | sin pieza horneada |
| Altura del falso fondo | `altura_falso_fondo` | no | 0,30 m en ámbar, sin fuente |
| Número de brazos | `numero_brazos` | no | 2 en ámbar, sin fuente |
| Número de pozos de ventilación | `numero_pozos_ventilacion` | no | no se dibuja ninguno y el despiece dice `—` con el motivo (D92) |
| Clase de carga | el subtipo | sí (es el subtipo) | se pregunta al importar |
| Distribución y medio | `tipo_distribucion`, `tipo_medio` | no | `—` (la receta no los lee) |

## 7. Medidas de la receta: clase y origen

**`build_plant_trickling_filter`** (los seis subtipos, planta redonda):

| Parámetro de la receta | `desde` hoy | Clase | Valor de la receta | ¿Cae en lo que se construye? | Fuente |
|---|---|---|---|---|---|
| `subtype`, `inner_diameter_m`, `height_m`, `bed_depth_m`, `wall_thickness_m`, `body_material`, `connections` | subtipo, atributo, conexiones | dato del diseño | — | — | — |
| `underdrain_height_m` | atributo opcional `altura_falso_fondo` | adaptable al sitio | sin el dato, 0,30 m **sin fuente** (ámbar) | sin fuente | — |
| `arm_count` | atributo opcional `numero_brazos` | adaptable al sitio | sin el dato, 2 **sin fuente** (ámbar) | sin fuente | — |
| `vent_well_count` | atributo opcional `numero_pozos_ventilacion` | dato del diseño | sin el dato, ninguno (`—` en el despiece) | — | — |
| posición de los pozos | (regla de la receta) | forma de catálogo | los dos primeros en los extremos del canal central, a lo largo de X **con fuente**; los demás repartidos en las mitades norte y sur de la periferia, **sin fuente** | sí | [R2 5.5.4.10, p. 52] (en filtros grandes, «en la periferia», sin decir dónde) |
| `vent_well_size_m`, `vent_well_wall_m` | forma | adaptable al sitio | pozo hueco de 0,60 m de lado por dentro y paredes de 0,15 m, de la cara inferior de la losa a la coronación, contra la cara exterior del muro, **sin fuente** (ámbar) | la OS.090 pide 1 m² abierto por cada 250 m² de lecho en filtros grandes; la receta no lo comprueba (D4) | [R2 5.5.4.10, p. 52] |
| `hand_placed_depth_m` | forma | forma de catálogo | 0,30 m **con fuente** | sí | [R1 E.4.6.3.3.2, p. E.69] |
| `arm_clearance_m` | forma | adaptable al sitio | 0,30 m **sin fuente** (ámbar) | sí: el RAS pide 15 cm como mínimo, y un mínimo no es un valor citado (D87) | [R1 E.4.6.3.4, p. E.69] |
| `block_width_m`, `slot_width_m`, `channel_width_m` | forma | forma de catálogo | bloques de 0,25 m, ranuras de 0,05 m, canal central de 0,50 m, **sin fuente** (ámbar) | las aberturas del piloto suman ≈ 26 % del área (≥ 15 %), pero la receta no lo comprueba | [R1 E.4.6.3.11]; [R2 5.5.4.10] |
| `floor_thickness_m`, `column_dn_mm`, `column_rise_m`, `arm_dn_mm`, `arm_tip_gap_m` | forma | adaptable al sitio o del fabricante | **sin fuente** (ámbar) | sin fuente | — |
| `underdrain_material`, `media_material`, `distributor_material`, `vent_well_material` | `sin_dato` | forma de catálogo | `—` | ninguna fuente leída da el material de un producto | — |
| `segments` | `dibujo` | resolución de la malla | 48, sombreados suaves alrededor del eje y con aristas vivas en los bordes (`plant_units.RoundShell`, F20-07d) | — | — |

**Despiece** (D24): `losa_fondo`, `muros`, `falso_fondo`, `medio_a_mano`, `medio_filtrante`
(volumen), `distribuidor` (piezas) y, si el diseño dice cuántos, `pozos_ventilacion` (volumen; sin el
dato, una fila `—` con el motivo), con material `—` salvo la losa y el muro.

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia | Fuente | Propuesta |
|---|---|---|---|
| P1 | El fondo se dibuja plano; las fuentes piden pendiente hacia los drenes | [R2 5.5.4.9]; [R1 E.4.6.3.11] | atributo opcional `pendiente_fondo` |
| P2 | **Hecho 09/12 (F20-07d, D92 ratificada por el usuario el 09/12):** con `numero_pozos_ventilacion` se dibujan los pozos, los dos primeros en los extremos del canal central; la salida del canal sigue sin dibujarse (el tubo de salida del diseño llega al muro) | [R2 5.5.4.10, p. 52]; [R1 E.4.6.3.9.1] | — |
| P3 | La alimentación a la columna (sifón, cámara de dosificación) no se dibuja: el tubo de entrada del diseño llega al muro. Releída la OS.090 el 09/12: 5.5.4.4 (p. 52) da la dosificación por sifones y sus intervalos, ninguna geometría; no hay forma que dibujar ni en ámbar | [R2 5.5.4.4, p. 52]; [R1 E.4.6.3.10] | otra ronda, con el diseño de la dosificación |
| P4 | Receta del filtro rectangular con boquillas fijas | [R1 E.4.6.3.2]; [R2 5.5.4.6] | receta propia |
| P5 | Material del medio, del falso fondo y del distribuidor | — | dato del producto; `tipo_medio` dice piedra o plástico pero no la gradación ni el producto |

## 9. Fuentes citadas

| Ref. | Documento | Entidad, país | Edición o fecha | Partes leídas | URL |
|---|---|---|---|---|---|
| R1 | RAS 2000, Título E «Tratamiento de aguas residuales» | Ministerio de Desarrollo Económico, Colombia (hoy MinVivienda) | 2000 (derogado por la Resolución 0330 de 2017 y el Título E de 2021) | E.4.6.3 completo, tablas E.4.18–E.4.21 (pp. E.68–E.73) | https://minvivienda.gov.co/sites/default/files/documentos/010710_ras_titulo_e_.pdf |
| R2 | Norma OS.090 «Plantas de tratamiento de aguas residuales» (RNE) | Ministerio de Vivienda, Perú; copia de la Gerencia Regional de Salud de Arequipa | sin fecha en la copia (**sin verificar** 2006 o 2009) | 3.66 (p. 9); 5.5.4.1–5.5.4.11 (pp. 51–52); 5.5.4.4 y 5.5.4.10 releídas el 09/12 (F20-07d) | https://www.saludarequipa.gob.pe/desa/archivos/Normas_Legales/saneamiento/OS.090.pdf |

**Fuentes pendientes:** MAPAS (filtros percoladores: no localizado); CPE INEN 5; fabricantes de
brazos distribuidores, bloques de drenaje y medio plástico.
