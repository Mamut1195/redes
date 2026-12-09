# Pozo de caída (`saneamiento.pozo` · `caida_exterior`, `caida_interior`, `caida_escalonada`)

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| `saneamiento.pozo` | `caida_exterior` | sin receta | aprobada por el usuario el 09/12, tras el consejo del 30/11 |
| `saneamiento.pozo` | `caida_interior` | sin receta | aprobada por el usuario el 09/12, tras el consejo del 30/11 |
| `saneamiento.pozo` | `caida_escalonada` | sin receta | aprobada por el usuario el 09/12, tras el consejo del 30/11 |

**Fuente de producto:** la única es [R5], un producto de EE. UU. (RELINER, medidas en pulgadas); no
hay fuente de producto regional (ver «Fuentes pendientes»).

> Orientación, no verificación (D20, D4). Los rangos son lo que se construye según las fuentes; nunca
> son valores por defecto ni reglas, y la app no corrige el diseño con ellos. Método: [LEEME](LEEME.md).
> Fuentes leídas el 30/11/2026; referencias [R#] en §9. Una sola ficha para los tres subtipos: comparten
> el pozo de inspección ([saneamiento.pozo.inspeccion.md](saneamiento.pozo.inspeccion.md)) y solo cambian
> en cómo baja el agua del tubo de llegada a la solera. [R4] se cita por página.

## 1. Qué es

Pozo (cámara, buzón) al que llega un colector bastante más alto que el de salida; un dispositivo lleva
el agua hasta el fondo para que no caiga libre sobre la solera ni sobre el operario [R1 art. 155.1];
[R2 §4.8, anexo 2]; [R3 §5.2.3.10]. Hay tres maneras de hacerlo:

| Subtipo | Cómo baja el agua | Fuente |
|---|---|---|
| `caida_exterior` | un ramal adosado por fuera del fuste: tee o codo en la llegada, tubo vertical (Dv) embebido en concreto y codo al pie que entra al pozo a nivel de la solera | [R4 p. 120, esquema del pozo Tipo II] |
| `caida_interior` | un tubo vertical dentro del pozo: tee en la llegada, tapón arriba para limpieza, tubo bajante sujeto a la pared con abrazaderas y codo de 90° sobre un dado de concreto | [R2 anexo 2, p. 12]; [R3 §5.2.3.10]; [R5] |
| `caida_escalonada` | una cámara rectangular con gradas (peldaños de concreto) que rompen el salto | [R4 pp. 121–122, pozo Tipo III] |

Nombres: cámara de caída (Colombia), pozo de salto o pozo de caída (Ecuador), buzón con dispositivo de
caída (Perú), pozo de resalto (España; en el registro `resalto` es otro subtipo).

## 2. Cuándo se usa y cuándo no

**Desde qué desnivel hace falta una caída.** Las fuentes no coinciden, y la ficha no elige. Los
valores de esta tabla son **solo de referencia**: no son el umbral de `validar` ni una regla de la app
(D4, D6).

| País | Umbral según la fuente | Medido como | Fuente |
|---|---|---|---|
| Colombia | > 0,75 m | diferencia entre cotas batea de llegada y de salida | [R1 art. 155.1] |
| Perú | > 1 m | altura de descarga o caída respecto al fondo de la cámara | [R2 §4.8, p. 7] |
| Ecuador (código nacional) | > 0,6 m de descarga libre | altura de descarga libre; por encima, tubería vertical dentro de un pozo agrandado | [R3 §5.2.3.10] |
| Quito (EMAAP-Q) | ≥ 0,80 m | invertido de llegada sobre el invertido de salida («salto previo» con un ramal) | [R4 p. 47] |

**Umbral de `redes validar`** (decidido por el consejo (30/11), ratificado por el usuario el 09/12):
`validar` usa un solo umbral, `salto_max_sin_caida_m`, el que declara el proyecto o el usuario; no
lleva umbrales por región, porque eso sería verificar normativa (D4, D6). El aviso es un aviso, no una
corrección.

**Límites de cada tipo (Quito):**

| Tipo EMAAP-Q | Caída máxima | Ø hidráulico de entrada | Subtipo del registro | Fuente |
|---|---|---|---|---|
| Tipo I (entrada curva en relleno de concreto) | 0,50 / 0,60 / 0,75 m para pozos de Ø 1,20 / 1,50 / 1,80 m | < 0,90 m | ninguno exacto: es un pozo de inspección con la entrada curva (ticket P5) | [R4 pp. 119–120] |
| Tipo II (tubo vertical exterior) | 3,00 m | < 0,90 m | `caida_exterior` | [R4 pp. 120–121] |
| Tipo III (gradas) | 3,00 m | 1,00 a 1,50 m | `caida_escalonada` | [R4 pp. 121–122] |

**Límites superiores según las fuentes:** [R1 art. 155.1] pide estructuras de disipación de energía
para desniveles mayores de 7,0 m; [R4 p. 109], estudio hidráulico particular para obras con h > 5 m o
Q > 10 m³/s. [R1 art. 155.2] pide una transición que reduzca la energía para tubos de entrada de más
de 900 mm. En Ecuador, según [R3 §5.2.3.10], el tubo de salto no pasa de 300 mm y para caudales
mayores van «estructuras especiales de salto (azudes)».

**No es este subtipo:**

| Situación | Fuente | Clave del registro |
|---|---|---|
| Desnivel por debajo del umbral que declara el proyecto | [R1 art. 155.1]; [R2 §4.8] | `saneamiento.pozo` · `inspeccion` |
| Velocidad de entrada > 5 m/s, disipación con dado o pantalla | [R1 art. 154.8]; [R4 pp. 123–124, «disipador de pantalla»] | `saneamiento.pozo` · `disipador` |
| Pozo de bandejas, caída vórtice (≥ 4 m de diámetro el caracol de entrada) | [R4 pp. 110–112, 125–126] | no hay subtipo: el agente **pregunta** (ticket P6) |
| Caída en una caja domiciliaria | [R2 §4.7, p. 5] | `saneamiento.caja` · `caida` |

**Pistas para el agente de ingesta:** nodo con desnivel entre la batea de llegada y la de salida mayor
que el umbral que declara el proyecto, o con nota «pozo de salto», «buzón con caída», «drop manhole».
La entrega dice casi siempre si la caída es exterior, interior o escalonada; si no lo dice, el agente
**pregunta** y no elige por el desnivel ni por el diámetro. Si la entrega es de Quito y dice «Tipo I»,
el agente pregunta si se modela como `inspeccion` (no hay tubo de caída) o como caída.

## 3. Partes y materiales reales

| Parte (componente del despiece, D24) | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Pozo (solera, fuste, cono, tapa) | el del pozo de inspección | — | ver [saneamiento.pozo.inspeccion.md](saneamiento.pozo.inspeccion.md) |
| Tee de llegada (exterior o interior) | PVC U.F. 200 × 250 mm en el detalle peruano | codo en la llegada (Quito, Tipo II) | [R2 anexo 2]; [R4 p. 120] |
| Tapón de limpieza sobre la tee | PVC U.F. C-10 Ø 250 mm | — | [R2 anexo 2] |
| Tubo de caída (bajante) | PVC U.F. C-10 Ø 250 mm (interior, Perú) | concreto embebido en el exterior; fibra de vidrio con cuenco de caída (producto) | [R2 anexo 2]; [R4 p. 120]; [R5] |
| Abrazaderas o soportes del bajante | dos abrazaderas de aluminio fijadas al cuerpo del buzón con tirafones | soportes de acero inoxidable ajustables con pernos de expansión | [R2 anexo 2]; [R5] |
| Codo al pie | PVC 250 mm × 90° | codo embebido en concreto (exterior) | [R2 anexo 2]; [R4 p. 120] |
| Dado de concreto al pie | concreto, «para evitar que la tubería y el codo se desprendan por el golpe de agua» | — | [R2 anexo 2] |
| Envoltura del bajante exterior | concreto (relleno) alrededor del tubo vertical | — | [R4 p. 120, esquema Tipo II] |
| Cuenco de caída (dentro del pozo) | fibra de vidrio con gel coat, herrajes de acero inoxidable | — | [R5] |
| Gradas (escalonada) | concreto | — | [R4 p. 122, esquema] |
| Losa de trabajo y losa de fondo (escalonada) | concreto reforzado | — | [R4 p. 122, esquema] |
| Chimenea de acceso con escalera (exterior y escalonada) | concreto reforzado; escalera | — | [R4 pp. 120, 122, esquemas] |

## 4. Rangos habituales

**Diámetro del tubo de caída según el tubo de llegada:**

| Tubo de llegada | Tubo de caída | Fuente |
|---|---|---|
| D hasta 300 mm | 170 mm (Ø interno real mínimo) | Colombia [R1 art. 155.2, tabla 20] |
| > 300 hasta 450 mm | 280 mm | [R1 tabla 20] |
| > 450 hasta 900 mm | 360 mm | [R1 tabla 20] |
| 0,50 / 0,60 m | 0,50 m (Tipo II) | Quito [R4 p. 121] |
| 0,75 / 0,90 m | 0,75 m (Tipo II) | [R4 p. 121] |
| 200 mm | 250 mm (detalle tipo) | Perú [R2 anexo 2] |
| cualquiera | ≤ 300 mm | Ecuador [R3 §5.2.3.10] |

En la tabla 20 de [R1] los signos de comparación son imágenes en la copia leída; se leen como «hasta».

**Cámara del pozo de caída Tipo II (exterior), Quito** [R4 p. 121, tabla]: con caída máxima de 1,0 m
y entrada de 0,50 / 0,60 / 0,75 / 0,90 m, la cámara mide 0,75 / 0,80 / 0,95 / 1,10 m de ancho, 1,30 /
1,30 / 1,60 / 2,00 m de largo y su fondo baja 0,35 / 0,35 / 0,40 / 0,45 m (h). Con 3,0 m de caída:
mismos anchos, largos 1,60 / 1,70 / 2,10 / 2,60 m y h 0,50 / 0,55 / 0,60 / 0,70 m. Los escalones
intermedios (1,5; 2,0; 2,5 m) están en la misma tabla.

**Pozo escalonado Tipo III, Quito** [R4 pp. 122–123, tabla]:

| Entrada | Caída máx. | Ancho cámara | Largo total de gradas | h fondo | Largo cámara |
|---|---|---|---|---|---|
| 1,00 m | 1,0 m | 1,50 m | 1,70 m | 0,70 m | 3,40 m |
| 1,50 m | 1,0 m | 2,25 m | 1,80 m | 1,00 m | 3,60 m |
| 1,00 m | 3,0 m | 1,50 m | 2,70 m | 1,25 m | 5,40 m |
| 1,50 m | 3,0 m | 2,25 m | 3,00 m | 1,30 m | 6,00 m |

(filas completas para 1,25 m y para 1,5 a 2,5 m de caída en la misma tabla). Según [R4 p. 123], el
chorro cae sobre la primera grada; si no, se pone una cámara de aquietamiento aguas arriba con
vertedero Creager.

**Otras medidas:**

| Medida | Según la fuente | Fuente |
|---|---|---|
| Pozo de un buzón con dispositivo interior (detalle) | Ø interior 1,20 m, pared 0,20 m; colector de salida Ø 700 mm | [R2 anexo 2] |
| Chimenea de acceso (Tipo II y III) | «Mínimo 1,80» m de alto; Ø 1,20 m en el Tipo III | [R4 pp. 120, 122, esquemas] |
| Losa de trabajo (Tipo III) | a 1,00 m sobre el fondo de la llegada; 2,50 m de largo | [R4 p. 122, esquema] |
| Cuenco de caída interior (producto, EE. UU.) | ancho del cuenco 12 a 48 in según serie; bajante de 4 a 24 in; pozo mínimo de 4 ft (series A, B, 24") a 6 ft (48/24) | [R5] |
| Separación entre bandejas (pozo de bandejas) | ≤ 2,50 m | [R4 p. 126] |

## 5. Cómo se construye

**Caída interior (Perú)** [R2 anexo 2]: buzón normal; en la llegada, tee de PVC con tapón arriba;
bajante de PVC sujeto con dos abrazaderas al cuerpo del buzón; codo de 90° al pie, apoyado en un dado
de concreto que resiste el golpe del agua. En el producto de fibra de vidrio, el cuenco se ancla a la
pared con pernos de expansión de acero inoxidable y el bajante se sujeta con soportes ajustables
[R5]. En Ecuador, según [R3 §5.2.3.10], la caída interior va en un pozo de diámetro agrandado.

**Caída exterior (Quito, Tipo II)** [R4 p. 120, esquema]: ramal de llegada con codo, tubo vertical
fuera del fuste, todo envuelto en concreto, codo al pie que entra al pozo; la boca del pozo y la
chimenea de acceso quedan por encima.

**Escalonada (Quito, Tipo III)** [R4 p. 122, esquema]: cámara rectangular de concreto reforzado sobre
zapata y losa de fondo; gradas de concreto; losa de trabajo con entrada de inspección al fondo;
chimenea con escalera.

Juntas y pruebas: las del pozo de inspección (ver su ficha). Sin fuente propia para pruebas de la
caída.

## 6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Todo lo del pozo de inspección (Ø, cotas de tapa y solera, pared, material, conexiones) | ver [saneamiento.pozo.inspeccion.md](saneamiento.pozo.inspeccion.md) §6 | sí | igual que allí |
| Altura de caída | `altura_caida` | sí para el tubo de caída | `—` y aviso; no se calcula de las cotas sin decirlo |
| Diámetro del tubo de caída | `diametro_caida` (mm) | sí (`caida_exterior`, `caida_interior`) | `—`; nunca la tabla 20 como valor |
| Ángulo de la llegada (exterior) | `angulo_caida` (°) | no | `—` |
| Largo de la pantalla o deflector (interior) | `longitud_pantalla` | no | `—` |
| Número y alto de gradas (escalonada) | `numero_escalones`, `altura_escalon` | sí (`caida_escalonada`) | `—` |
| Cota de la llegada alta | `cota_entrada` | sí para colocar la tee o el codo | se toma de la batea del tramo del plan si viene; si no, `—` |
| Ancho, largo y fondo de la cámara escalonada | `largo_interior`, `ancho_interior` | sí (`caida_escalonada`) | `—` |
| Material del bajante | **no existe** | no | — (ticket P4) |
| Tipo I de Quito (entrada curva) | **no existe** | — | **pregunta** (ticket P5) |

## 7. Medidas de la receta: clase y origen

No hay receta de Blender para estos subtipos: la receta `build_manhole` es solo para `inspeccion`.
Hoy se dibujan con la pieza paramétrica de respaldo (`crates/redes-core/src/parts.rs`, `pozo_partes`
con `tipo = 1` para todo subtipo que empieza por `caida`), que usa:

| Parámetro del respaldo | Origen hoy | Clase | Valor | ¿Cae en lo que se construye? | Fuente |
|---|---|---|---|---|---|
| Pozo completo (solera, fuste, cono, marco, tapa, escalera) | `diametro_interior`, cotas | dato del diseño | el del pozo de inspección | ver la ficha del pozo | — |
| Radio del tubo de caída | fijo: máx(0,10 m; 0,10 × Ø del pozo) | dato del diseño (`diametro_caida`) | Ø 0,24 m en un pozo de 1,20 m | no usa `diametro_caida`; 170–360 mm [R1], 250 mm [R2], 0,50–0,75 m [R4] | [R1 tabla 20]; [R2]; [R4 p. 121] |
| Alto del tubo de caída | fijo: mín(0,55 × profundidad; 2,5 m) | dato del diseño (`altura_caida`) | — | no usa `altura_caida` ni `cota_entrada` | — |
| Posición del tubo | dentro del fuste, a 0,55 r del eje, los tres subtipos | adaptable al sitio | interior | no: el exterior va fuera del fuste y el escalonado no tiene tubo | [R4 pp. 120, 122] |
| Material del tubo | fijo: PVC | adaptable al sitio | PVC | sí para el interior peruano; concreto en el exterior de Quito | [R2]; [R4 p. 120] |
| Tee, tapón, abrazaderas, codo, dado | no se dibujan | forma de catálogo | — | — | [R2 anexo 2] |
| Gradas, losa de trabajo, cámara rectangular | no se dibujan | dato del diseño | — | — | [R4 p. 122] |

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia con la obra real | Fuente | Propuesta |
|---|---|---|---|
| P1 | Los tres subtipos se dibujan igual (tubo interior de PVC) | [R2 anexo 2]; [R4 pp. 120–122] | receta propia por subtipo, o una receta `build_drop_manhole` con `subtipo` que dibuje exterior (ramal + bajante embebido), interior (tee + bajante + abrazaderas + codo + dado) y escalonada (cámara con gradas) |
| P2 | El tubo de caída no usa `diametro_caida`, `altura_caida` ni `cota_entrada` | [R1 tabla 20]; [R4 p. 121] | leerlos como **dato del diseño** (`atributo`); si faltan, `sin_dato`, no el valor fijo |
| P3 | Faltan tee de llegada, tapón de limpieza, abrazaderas, codo y dado al pie | [R2 anexo 2]; [R5] | componentes del despiece (D24) con forma de catálogo |
| P4 | No hay atributo para el material del bajante (PVC, concreto, fibra de vidrio) | [R2]; [R4 p. 120]; [R5] | atributo `material_caida` |
| P5 | El «Tipo I» de Quito (entrada curva sobre relleno de concreto, ≤ 0,75 m) no tiene subtipo | [R4 pp. 119–120] | ticket: subtipo de `saneamiento.pozo` para la entrada curva, con su fuente; hasta que exista, la ingesta lo modela como `inspeccion` con la nota de la entrega y lo pregunta (§2) |
| P6 | Caída vórtice y pozo de bandejas no tienen subtipo | [R4 pp. 110–112, 125–126] | ticket: dos subtipos de `saneamiento.pozo` (vórtice y bandejas), porque la fuente los trata como pozos de caída; hasta que existan, la ingesta pregunta (§2) |
| P7 | Umbral de caída por región en `validar` | [R1]; [R2]; [R3]; [R4 p. 47] | cerrado: decidido por el consejo (30/11), ratificado por el usuario el 09/12. Un solo umbral, el que declara el proyecto o el usuario; sin umbrales regionales (D4, D6) |

## 9. Fuentes citadas

| Ref. | Documento | Entidad, país | Edición o fecha | Partes leídas | URL |
|---|---|---|---|---|---|
| R1 | Resolución 0330 de 2017, Reglamento Técnico del Sector de Agua Potable y Saneamiento Básico (RAS) | Ministerio de Vivienda, Ciudad y Territorio, Colombia | 08/06/2017, texto compilado (art. 154 corregido por la Res. 908 de 2021) | arts. 154 y 155 (tabla 20) | https://normas.cra.gov.co/gestor/docs/resolucion_minviviendact_0330_2017.htm |
| R2 | Norma OS.070 Redes de aguas residuales, Reglamento Nacional de Edificaciones | Ministerio de Vivienda, Perú (copia difundida por ICG) | versión 2009 (D.S. 010-2009-VIVIENDA según el nombre del archivo; la copia no lleva fecha impresa) | §4.7 (p. 5), §4.8 (pp. 6–7), anexo 2 «Dispositivo de caída dentro del buzón» (p. 12) | https://cdn-web.construccion.org/normas/rne2012/rne2006/files/titulo2/03_OS/RNE2009_OS_070.pdf |
| R3 | CPE INEN 5 Parte 9-1:1992, Código Ecuatoriano de la Construcción: normas para estudio y diseño de sistemas de agua potable y disposición de aguas residuales para poblaciones mayores a 1000 habitantes | INEN, Ecuador | primera edición, 1992 (copia de Public.Resource.Org) | octava parte, §5.2.3 (pp. impresas 191–192) | https://dn790000.ca.archive.org/0/items/ec.cpe.5.9.1.1992/ec.cpe.5.9.1.1992.pdf |
| R4 | Normas de diseño de sistemas de alcantarillado para la EMAAP-Q | Empresa Metropolitana de Alcantarillado y Agua Potable de Quito, Ecuador | 2009, primera edición | pp. 46–47 y 109–134, con sus tablas y esquemas | https://www.aguaquito.gob.ec/Alojamientos/PROYECTO%20LA%20MERCED/ANEXO%202%20NORMAS_ALCANTARILLADO_EMAAP.pdf |
| R5 | RELINER Inside Drop Bowl (página de producto) | RELINER / Duran Inc., EE. UU. | página sin fecha, consultada 30/11/2026 | descripción, tabla de series, montaje, materiales | https://www.reliner.com/inside-drop-bowl |

**Fuentes pendientes:**

- Manual de un fabricante latinoamericano de pozos de caída (kits de caída de PVC o PEAD): no se halló
  uno abierto. R5 es un producto de EE. UU. (medidas en pulgadas).
- Fichas de las series de RELINER (PDF enlazados desde R5): no se abrieron; R5 se citó solo por su
  página.
- MAPAS (CONAGUA, México), libro de alcantarillado sanitario, sección de pozos con caída: no se releyó
  para esta ficha.
- En [R2] el anexo 2 es un dibujo escaneado: las cotas 0,20 / 1,20 / 0,20 y los rótulos se leyeron en
  la figura.
