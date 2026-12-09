# Cámaras de alcantarillado (`saneamiento.camara` · todos sus subtipos)

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| `saneamiento.camara` | `inspeccion_rectangular` | sin receta | aprobada por el usuario el 09/12, tras el consejo del 30/11 |
| `saneamiento.camara` | `reunion` | sin receta | aprobada por el usuario el 09/12, tras el consejo del 30/11 |
| `saneamiento.camara` | `desarenadora` | sin receta | aprobada por el usuario el 09/12, tras el consejo del 30/11 |
| `saneamiento.camara` | `bombeo_seco` | sin receta | aprobada por el usuario el 09/12, tras el consejo del 30/11 |
| `saneamiento.camara` | `tanque_tormenta` | sin receta (respaldo paramétrico con la planta declarada) | borrador sin fuentes leídas (RD-I5, D36 ratificada por el usuario el 04/12) |

**Fuente de producto:** ninguna. No se halló catálogo abierto de cámaras rectangulares prefabricadas
ni de cámaras secas de bombeo (ver «Fuentes pendientes»).

> Orientación, no verificación (D20, D4). Los rangos son lo que se construye según las fuentes; nunca
> son valores por defecto ni reglas, y la app no corrige el diseño con ellos. Método: [LEEME](LEEME.md).
> Fuentes leídas el 30/11/2026; referencias [R#] en §9. Una ficha para los cuatro subtipos, con una
> fila por subtipo en §1 (LEEME): son estructuras de obra (casi siempre de concreto vaciado en sitio y
> de diseño particular), con pocas medidas de norma; cuando un subtipo tenga fuentes propias
> suficientes se separará.
>
> Decidido por el consejo (30/11), ratificado por el usuario el 09/12: `inspeccion_rectangular`
> vive solo en esta familia (se quitó de `saneamiento.pozo`, sin migración de proyectos viejos); el
> subtipo `compensacion` se quitó porque ninguna fuente leída lo define; `desarenadora` se queda aquí
> como estructura de la red, y `comun.desarenador` es el de las plantas de tratamiento, sin receta
> compartida.

## 1. Qué es

Estructura de concreto, por lo general rectangular, en la red de alcantarillado o al pie de ella, que
no es un pozo de inspección circular común: cámaras de conexión para tubos grandes o profundos, cámaras
donde se juntan colectores, cámaras que retienen arena y piedras antes de un tramo y el recinto seco
junto a un pozo de bombeo.

| Subtipo | Qué es según las fuentes | Fuente |
|---|---|---|
| `inspeccion_rectangular` | estructura de conexión de forma prismática; con diseño propio cuando los tubos pasan de 900 mm o la profundidad de 7,0 m | [R1 art. 154.3]; [R3 §4.2.18, p. 47]; [R2 §4.8, p. 7] |
| `reunion` | cámara donde confluyen varios colectores; en Colombia es una «estructura de conexión» más, para la confluencia de más de dos tuberías | [R1 art. 154.1–154.2] |
| `desarenadora` | cámara desripiadora o desarenadora al inicio de los tramos a proteger, que retiene arena, grava y detritos | [R3 §5.3.13, p. 98; §6.4.10, p. 157] |
| `bombeo_seco` | recinto seco donde van las bombas centrífugas, junto al pozo húmedo (de succión) | [R1 art. 161.7]; [R1 art. 160] para el pozo húmedo |

Nombres: cámara de inspección o de conexión (Colombia), pozo de registro prismático (Quito), cámara de
inspección de diseño especial (Perú), cámara desarenadora o desripiadora, cámara seca o pozo seco de
bombeo.

## 2. Cuándo se usa y cuándo no

- **Cámara rectangular de inspección:** según [R1 art. 154.3], para tuberías de más de 900 mm o
  profundidades de más de 7,0 m (rasante a batea más baja), con diseño hidráulico y estructural
  propio y escalera anticorrosiva; en Perú, para tubos de más de 1200 mm, «cámaras de inspección de
  diseño especial» [R2 §4.8, p. 7]; en Quito un pozo puede ser cilíndrico o prismático de 1,0 × 1,0 m
  interior mínimo [R3 §4.2.18, p. 47].
- **Cámara de reunión:** en la confluencia de más de dos tuberías [R1 art. 154.1]; [R1 art. 154.2]
  pide evitar entradas opuestas y deflexiones de más de 90°.
- **Desarenadora:** cuando los datos de sedimentos lo justifican, al inicio de los tramos a proteger;
  sus dimensiones salen de la granulometría y del tiempo de permanencia [R3 §5.3.13, p. 98]. Según
  [R3 §6.4.10, p. 157], se limpia periódicamente.
- **Cámara seca de bombeo:** cuando las bombas centrífugas van en pozo seco; la sumergencia se mide
  entre la lámina y la clave de la succión [R1 art. 161.7]. Según [R1 art. 161.1], la estación lleva
  al menos dos bombas.

**No es este subtipo:**

| Situación | Fuente | Clave del registro |
|---|---|---|
| Pozo circular de inspección (tubos hasta 900 mm, hasta 7 m) | [R1 art. 154.3, tabla 19] | `saneamiento.pozo` · `inspeccion` |
| Pozo húmedo de bombeo (con rejillas y bombas sumergidas) | [R1 art. 160] | `saneamiento.bombeo` |
| Desarenador de planta de tratamiento | — | `comun.desarenador` (recetas `build_plant_grit_chamber` y `build_intake_desander`, que no se usan para `desarenadora`) |
| Cámara de alivio (aliviadero) | [R1 art. 157]; [R3 §6.3.1] | `saneamiento.descarga` · `alivio_camara` |
| Cámara de descarga de una impulsión | [R1 art. 163] | sin subtipo propio (preguntar) |
| «Cámara de compensación» en la entrega | — | sin subtipo (se quitó por falta de fuente): el agente **pregunta** qué es; si es un tanque de tormenta o de retención de pluviales (el `STORAGE` sin bomba de SWMM), `tanque_tormenta` (RD-I5, D36; fuentes pendientes) |

**Pistas para el agente de ingesta:** nodo de concreto con largo y ancho (no diámetro), tubos de más
de 900 mm, nota «cámara», «estructura especial», «desarenador», «cámara seca». El agente usa el
subtipo que diga la entrega; si dice solo «cámara», **pregunta** su función. No pasa un pozo a cámara
por el diámetro de los tubos: eso lo decide quien diseña. Un desarenador dentro de la red de
alcantarillado es `saneamiento.camara` · `desarenadora`; uno de una planta es `comun.desarenador`.

## 3. Partes y materiales reales

| Parte (componente del despiece, D24) | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Losa de fondo, muros, losa superior | concreto; estructura impermeabilizada por dentro y por fuera | prefabricado (sin fuente leída para cámaras rectangulares) | [R1 art. 154.10] |
| Cañuela o canal en U | concreto | — | [R1 art. 154.6] |
| Andén seco junto al canal (colectores grandes) | concreto | — | [R3 §6.2.3, p. 141] |
| Tapa(s) de acceso | — | tapas herméticas si entra escorrentía | [R1 art. 157.3] (aliviaderos); [R4 §5.2.3.2] |
| Escalera de acceso | anticorrosiva, permanente o móvil | — | [R1 art. 154.3] |
| Compuerta entre mitades (pozo de bombeo) | — | — | [R1 art. 160.9] |
| Sello tubo–estructura | sistema que absorba movimientos diferenciales | según el material del tubo y el fabricante | [R1 art. 154.5] |

## 4. Rangos habituales

| Medida | Según la fuente | Fuente |
|---|---|---|
| Sección interior mínima de pozo prismático (Quito) | 1,0 × 1,0 m | [R3 §4.2.18, p. 47] |
| Estructura rectangular de alivio: distancia interior entre muros opuestos | ≥ 1,20 m; entre muros internos ≥ 0,30 m | [R1 art. 157.4] |
| Abertura de acceso (alivio) | ≥ 0,60 m de diámetro o de lado | [R1 art. 157.3] |
| Diámetro interior mínimo según el mayor tubo (si es circular) | 1,20 / 1,50 / 1,80 m para tubos de 200–500 / > 500–750 / > 750–900 mm | [R1 art. 154.3, tabla 19] |
| Umbral de diseño especial | tubos > 900 mm o profundidad > 7,0 m (Colombia); tubos > 1200 mm (Perú) | [R1 art. 154.3]; [R2 §4.8] |
| Pozo húmedo de bombeo | dividido al menos en dos partes iguales con compuerta | [R1 art. 160.9] |
| Cámara de descarga de una impulsión | dimensiones de la tabla 19 por el tubo de salida; batea de la impulsión 0,20 m bajo la de salida | [R1 art. 163.3–163.4] |
| Desarenadora | sin cifras: se dimensiona por granulometría y tiempo de permanencia | [R3 §5.3.13] |

## 5. Cómo se construye

Sin fuente leída con pasos de obra propios de cámaras rectangulares. Lo que dicen las normas:
impermeabilización interna y externa [R1 art. 154.10]; diseño estructural según el tipo de vía
[R1 art. 154.9]; unión tubo–estructura que absorba movimientos diferenciales [R1 art. 154.5]; cañuela
o sección en U en el fondo [R1 art. 154.6]. Según [R3 §6.4.10], las cámaras desarenadoras se limpian
con carros de succión, chorros, bombas o equipo pesado, así que llevan acceso para esos equipos.

## 6. Qué datos debe traer el diseño

**Valores por defecto.** La ficha nunca da un valor por defecto: ni 1,0 × 1,0 m, ni 1,20 m, ni
1,50 m. El registro trae hoy un valor de 1,50 m en `diametro_interior` (`default` del atributo en
`crates/redes-core/src/families.rs`); no sale de esta ficha ni de una fuente leída. Mientras exista,
se trata como forma de la receta o del registro y se muestra con ese origen, nunca como dato del
diseño; el ticket P3 propone quitarlo para que el diámetro sea solo dato del diseño.

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Función | `tipo_camara` (enum: desarenadora, reunion, carga, quiebre, valvulas, medicion) | sí (requerido) | `—`; ver P2: el enum no coincide con los subtipos |
| Largo y ancho interiores | `largo`, `ancho` | sí en las rectangulares | `—`; la ficha no da valor |
| Diámetro interior (si es circular) | `diametro_interior` | sí (requerido) | `—`; el 1,50 m del registro no es dato del diseño (ver arriba y P3) |
| Cota de solera y de tapa | `cota_solera`, `cota_tapa` | sí | sin profundidad no se dibuja |
| Espesor de muros y de losa | `espesor_pared`, `espesor_losa` | sí | `—` |
| Tapas: número y diámetro | `numero_tapas`, `diametro_tapa` | sí `numero_tapas` (requerido) | `—` |
| Altura útil, volumen útil | `altura_util`, `volumen_util` | no | `—` |
| Número de aportes (reunión) | `numero_aportes` | no | `—` |
| Tirante y naves (desarenadora) | `tirante`, `numero_naves` | no | `—` |
| Número de bombas (cámara seca) | `numero_bombas` | no | `—` |
| Vertedero (si lo hay) | `longitud_vertedero`, `cota_cresta`, `tipo_vertedero` | no | `—` |
| Material | **no existe** en la familia | no | — (ticket P4) |

## 7. Medidas de la receta: clase y origen

No hay receta de Blender para ningún subtipo (`desarenadora` no usa las recetas de
`comun.desarenador`). Hoy se dibuja con la pieza de respaldo `crates/redes-core/src/parts.rs`, función
`camara` (llamada desde `single_piece` en `view.rs`), igual para los cuatro subtipos:

| Subtipo | Parámetros del respaldo que usa | Lo que la obra real tiene y no se dibuja |
|---|---|---|
| `inspeccion_rectangular` | los de la tabla de abajo (cilindro) | planta rectangular, cañuela, escalera |
| `reunion` | los de la tabla de abajo | cañuelas de cada aporte |
| `desarenadora` | los de la tabla de abajo | naves, vertedero, acceso para limpieza |
| `bombeo_seco` | los de la tabla de abajo | bombas, compuerta, pozo húmedo vecino |

| Parámetro del respaldo | Origen hoy | Clase | Valor | ¿Cae en lo que se construye? | Fuente |
|---|---|---|---|---|---|
| Forma | la planta declarada: `largo` × `ancho` (caja) o `diametro_interior` (cilindro), RD-M10 | dato del diseño | — | sí | [R1 art. 157.4]; [R3 §4.2.18] |
| Planta libre | la declarada, sin mínimo; sin planta, símbolo «sin dato» dicho en el inspector (RD-M10, D45 f) | dato del diseño | — | sí | — |
| Alto | cota de tapa − cota de solera, sin topes (RD-M10) | dato del diseño | — | sí | [R1] |
| Pared | `espesor_pared`, hacia fuera; sin él, 0,12 m de presentación dicha en ámbar | dato del diseño (`espesor_pared`) | — | sí si se declara | — |
| Losa de fondo | fija 0,12 m, sobresale 0,12 m | adaptable al sitio | 0,12 m | sin fuente; no usa `espesor_losa` | — |
| Aro de hierro en la boca | fijo | forma de catálogo | un aro | no usa `numero_tapas` ni `diametro_tapa` | — |
| Canal, andén, vertedero, compuerta, bombas | no se dibujan | dato del diseño | — | — | [R1 arts. 154.6, 160.9]; [R3 §6.2.3] |

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia con la obra real | Fuente | Propuesta |
|---|---|---|---|
| P1 | `inspeccion_rectangular` estaba en `saneamiento.pozo` y en `saneamiento.camara` | — | cerrado: decidido por el consejo (30/11), ratificado por el usuario el 09/12. Solo en `saneamiento.camara`; sin migración |
| P2 | El enum `tipo_camara` (desarenadora, reunion, carga, quiebre, valvulas, medicion) no coincide con los subtipos (faltan inspeccion_rectangular y bombeo_seco; carga, quiebre, valvulas, medicion son de agua potable) | — | revisar el enum o quitar el atributo (el subtipo ya dice la función) |
| P3 | `diametro_interior` es requerido y trae 1,50 m en el registro, aunque la mayoría son rectangulares | [R1 art. 157.4]; [R3 §4.2.18] | requerido solo si es circular; sin valor en el registro (D6) |
| P4 | No hay atributo de material ni de sistema constructivo | [R1 art. 154.10] | atributos `material` y `sistema_constructivo` como en `saneamiento.pozo` |
| P5 | El respaldo dibuja un cilindro de 0,12 m de pared recortado a 4 m | [R1 art. 154.3] | receta rectangular paramétrica (`largo`, `ancho`, `espesor_pared`, `espesor_losa`, cotas) con tapas por `numero_tapas`; canal en U; andén si lo da la entrega |
| P6 | `desarenadora` y `comun.desarenador` | — | cerrado: decidido por el consejo (30/11), ratificado por el usuario el 09/12. `desarenadora` se queda como estructura de la red; `comun.desarenador`, para plantas; no comparten receta. La de `desarenadora` entra en P5 |
| P7 | `bombeo_seco` no dibuja bombas ni el pozo húmedo vecino | [R1 arts. 160–161] | componente bombas por `numero_bombas`; enlace con `saneamiento.bombeo` |
| P8 | `compensacion` sin definición en las fuentes leídas | — | cerrado: decidido por el consejo (30/11), ratificado por el usuario el 09/12. Subtipo quitado |

## 9. Fuentes citadas

| Ref. | Documento | Entidad, país | Edición o fecha | Partes leídas | URL |
|---|---|---|---|---|---|
| R1 | Resolución 0330 de 2017, Reglamento Técnico del Sector de Agua Potable y Saneamiento Básico (RAS) | Ministerio de Vivienda, Ciudad y Territorio, Colombia | 08/06/2017, texto compilado (art. 154 corregido por la Res. 908 de 2021) | arts. 154 (tabla 19), 157, 160, 161, 163 | https://normas.cra.gov.co/gestor/docs/resolucion_minviviendact_0330_2017.htm |
| R2 | Norma OS.070 Redes de aguas residuales, Reglamento Nacional de Edificaciones | Ministerio de Vivienda, Perú (copia difundida por ICG) | versión 2009 (D.S. 010-2009-VIVIENDA según el nombre del archivo) | §4.8 (pp. 6–7) | https://cdn-web.construccion.org/normas/rne2012/rne2006/files/titulo2/03_OS/RNE2009_OS_070.pdf |
| R3 | Normas de diseño de sistemas de alcantarillado para la EMAAP-Q | EMAAP-Q, Quito, Ecuador | 2009, primera edición | §4.2.18 (pp. 46–47), §5.3.13 (p. 98), §6.2.3 (p. 141), §6.4.10 (p. 157) | https://www.aguaquito.gob.ec/Alojamientos/PROYECTO%20LA%20MERCED/ANEXO%202%20NORMAS_ALCANTARILLADO_EMAAP.pdf |
| R4 | CPE INEN 5 Parte 9-1:1992 | INEN, Ecuador | primera edición, 1992 (copia de Public.Resource.Org) | octava parte, §5.2.3.2 (p. impresa 191) | https://dn790000.ca.archive.org/0/items/ec.cpe.5.9.1.1992/ec.cpe.5.9.1.1992.pdf |

**Fuentes pendientes:**

- **Fuente de producto:** no se halló catálogo abierto de cámaras rectangulares prefabricadas ni de
  cámaras secas de bombeo (EN 1917 o ASTM C913). La ficha no tiene fuente de producto.
- MAPAS (CONAGUA, México), estructuras especiales y cárcamos: no se leyó para esta ficha.
- OS.070 no da medidas de cámaras de diseño especial; la norma de estaciones de bombeo peruana (OS.080)
  no se buscó.
