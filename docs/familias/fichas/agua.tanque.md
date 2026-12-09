# Tanque o reservorio (`agua.tanque`: apoyados y elevado)

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| `agua.tanque` | `apoyado_cilindrico` | `tools/blender/build_tank.receta.json` | borrador, aprobado por el usuario el 09/12, tras el consejo del 01/12 (F20-08) |
| `agua.tanque` | `apoyado_rectangular` | sin receta (P1) | ídem |
| `agua.tanque` | `elevado` | sin receta (P2) | ídem |
| `agua.tanque` | `enterrado`, `semienterrado`, `cisterna`, `crudo` | sin receta | fuera de F20-08; las fuentes los nombran (§1) |
| `agua.tanque` | `contacto` | `build_plant_contact_tank` | otra ficha: [agua.tanque.contacto](agua.tanque.contacto.md) |

Los accesorios (escalera, tapa, ventilación, rebose, desagüe, indicador de nivel) están en
[agua.tanque.accesorios](agua.tanque.accesorios.md); las casetas de válvulas, en
[agua.caseta-valvulas](agua.caseta-valvulas.md).

> **Consejo del 01/12 sobre F20-08 (ratificado por el usuario el 09/12):** (Q1) la caseta o cámara de
> válvulas del tanque es **su propio nodo** del plan (`agua.arqueta` · `valvula` o `agua.camara`),
> unido al tanque por sus tramos; no es un componente del tanque y esta ficha solo la referencia;
> (Q2) el tanque no se hornea sin `cota_rebose`, que el registro pide: sin ella el objeto se queda
> con la pieza de respaldo y `redes biblioteca hornear` avisa `W_PARAMETRO_FALTANTE` nombrando
> `cota_rebose` (con parámetros a mano, `E_PARAMETRO_FALTANTE` con `overflow_rise_m`); **el
> elevado no tiene receta** (P2): se dibuja con la pieza de respaldo y no se hornea.

> Orientación, no verificación (D20, D4). Los rangos son lo que se construye según las fuentes; nunca
> son valores por defecto ni reglas, y la app no corrige el diseño con ellos. **La app no dimensiona
> el volumen del tanque** (D4): regulación, reserva e incendio son del diseño. Método:
> [LEEME](LEEME.md). Fuentes leídas el 01/12/2026; referencias [R#] en §9.
>
> **Fuentes:** Perú (RNE OS.030, leída en una **copia de terceros, sin verificar**), Colombia (RAS
> 2010 Título B, **edición anterior; Res. 0330/2017 no leída**), México (CONAGUA MAPAS, tanques de
> regulación, 2007), OPS/CEPIS (guías de reservorios apoyados, 2004, y elevados, 2005) y fichas de
> producto de Rotoplas México y Eternit Perú (tanques de polietileno). **Falta Ecuador** (CPE INEN 5
> Parte 9-1: no se encontró una copia) y fabricantes de tanques de acero o vidrio fusionado.

## 1. Qué es

Depósito que regula la diferencia entre lo que llega por la conducción y lo que consume la red, y
guarda una reserva. La OS.030 dice que el almacenamiento debe garantizar la regulación y la
reserva [R1 §4]. El RAS los clasifica en enterrados, semienterrados, superficiales y elevados; los
elevados son los «cuya base está por encima del nivel del suelo y se encuentran apoyados sobre una
estructura de soporte» [R2 B.9.3.1, pp. 386–387].

| Subtipo | Qué es | Fuente |
|---|---|---|
| `apoyado_cilindrico` | tanque sobre el terreno, de planta circular | [R3 §2.3, p. 8] |
| `apoyado_rectangular` | ídem, de planta rectangular o cuadrada | [R3 §2.3, p. 8] |
| `elevado` | depósito sobre torre, fuste, columnas o pilotes; esférico, cilíndrico o paralelepípedo | [R3 §2.3, p. 8]; [R4 §4.4–4.5.2, pp. 11–14] |

## 2. Cuándo se usa y cuándo no

- **Apoyado:** OPS/CEPIS dice que los apoyados «principalmente tienen forma rectangular y circular»,
  y los enterrados son las «cisternas» [R3 §2.3, p. 8]. Para el RAS la forma es libre: «no existe
  limitación alguna en cuanto a la elección de la forma del tanque» [R2 B.9.3.2, p. 387].
- **Elevado:** cuando la cota del terreno no da la presión; MAPAS dice que se construyen
  «generalmente con torres de 10, 15 y 20 m de altura» [R5 I.2.4, pp. 3–4]. OPS/CEPIS da fuste
  cilíndrico o troncocónico para gran capacidad y columnas arriostradas para medianos y pequeños
  [R4 §4.5.2, p. 14].
- **Cubierto siempre:** «Todos los tanques deben estar cubiertos» [R2 B.9.3.2, p. 387].
- **Compartimentos:** el RAS pide al menos dos compartimentos en complejidad media y superior, y
  by-pass en la baja [R2 B.9.3.6, p. 389]; la OS.030 admite «by pass» o «doble cámara» [R1 §3.6].
- **No es esta familia:** el tanque de contacto de cloro (`contacto`, otra ficha); el pozo de
  succión de un bombeo (`agua.bombeo` · `camara_succion`, ficha [agua.bombeo](agua.bombeo.md)); el
  tanque elevado domiciliario (`elevado_domiciliario`, sin ficha).
- **Cómo lo distingue el agente de ingesta:** «reservorio apoyado», «tanque superficial», «circular»
  o «rectangular» → `apoyado_*`; «tanque elevado», «torre», «fuste» → `elevado`. Si la entrega no dice
  la planta o si está sobre torre, **pregunta**.

## 3. Partes y materiales reales

| Parte (componente del despiece, D24) | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Losa de fondo, muro y cubierta (`losa_fondo`, `muro`, `cubierta`) | el RAS dice «concreto reforzado, fibra de vidrio o vidrio fusionado al acero. En algunos casos particulares… en acero» | metálicos con protección catódica (AWWA D104) | [R2 B.9.4.8, pp. 394–395; B.9.3.3 7, p. 388] |
| Ídem, apoyado pequeño | OPS/CEPIS: concreto armado (cuadrado o circular) o ferrocemento (circular, hasta 20 m³, pared de al menos 5 cm, altura hasta 3,20 m) | — | [R3 cap. III, §2.5 c, §3.2, p. 31] |
| Ídem, polietileno (producto) | tanques y cisternas de polietileno de catálogo | Rotoplas: cisternas de 1 200 a 10 000 L; Eternit: tanques de 350 a 2 500 L | [R6 p. 2]; [R7 p. 1] |
| Torre del elevado | fuste cilíndrico o troncocónico, o columnas arriostradas | tanque Intze | [R4 §4.5.2, pp. 14, 18] |
| Cubierta | el RAS dice «impermeable, continua y opaca», con pendiente no inferior al 2 % | capa reflectiva | [R2 B.9.7.3, p. 406] |
| Caseta de válvulas | parte del reservorio en la guía de OPS/CEPIS; en el plan es otro nodo (`agua.arqueta` · `valvula` o `agua.camara`) unido al tanque, no un componente de su despiece (consejo del 01/12, Q1) | ver [agua.caseta-valvulas](agua.caseta-valvulas.md) | [R3 cap. III, pp. 27–33] |

## 4. Rangos habituales

| Medida | Según la fuente | Depende de | Fuente |
|---|---|---|---|
| Relación diámetro (o lado) / altura | OPS/CEPIS dice entre 0,50 y 3,00 | economía de la estructura | [R3 §2.3, p. 8] |
| Borde libre | el RAS dice por lo menos 0,3 m; OPS/CEPIS (elevados), no menor de 0,20 m. La ficha no elige | — | [R2 B.9.4.13, p. 398]; [R4 §4.7.1] |
| Nivel mínimo | el RAS dice 1,0 m sobre el fondo | salida | [R2 B.9.4.13, p. 398] |
| Pendiente del fondo hacia el desagüe | el RAS dice entre 0,05 y 0,1 %; OPS/CEPIS, no menor de 1 %. La ficha no elige | — | [R2 B.9.6.5, p. 404]; [R4 §4.6.4, p. 23]; [R3 §3.2, p. 31] |
| Fondo y nivel freático | el RAS dice el fondo 0,5 m sobre el nivel freático máximo; Rotoplas, el freático a 1 m bajo la base de la cisterna | — | [R2 B.9.4.15, p. 398]; [R6 p. 3] |
| Elevado: fondo y tapa | OPS/CEPIS dice planos hasta 50 m³ y semiesféricos por encima | volumen | [R4 §4.4, pp. 11–12] |
| Torre del elevado | MAPAS: 10, 15 y 20 m | — | [R5 I.2.4, pp. 3–4] |
| Polietileno (Rotoplas) | cisternas de 1 200 / 2 800 / 5 000 / 10 000 L con Ø 140 / 186 / 238 / 238 cm | modelo | [R6 p. 2] |
| Polietileno (Eternit) | tanques de 350 / 600 / 1 100 / 2 500 L con Ø 0,716 / 0,969 / 1,082 / 1,52 m | modelo | [R7 p. 1] |

**El diseñador lo declara; la app no lo usa:** volumen de regulación (25 % según la OS.030; 15 % del
caudal medio en la guía de apoyados), reserva, volumen contra incendio (50 m³ en la OS.030), periodos
de diseño, coeficientes de variación y tiempo de vaciado [R1 §4]; [R2 B.9.4.1–B.9.4.7, B.9.4.14];
[R3]; [R4]; [R5]. La app no los calcula ni los comprueba (D4).

## 5. Cómo se construye

- Impermeabilización interior hasta 10 cm sobre el nivel del rebose [R3 §3.1 l, p. 30].
- Cisternas de polietileno: losa de base de al menos 5 cm a la intemperie y 0,20 m libres sobre la
  cisterna [R6 pp. 3, 9]; tanques de Eternit sobre base «totalmente plana hechas de concreto o
  metal», sin izarlos por las perforaciones de entrada o rebose [R7 p. 2].
- Drenaje bajo el fondo por sectores de hasta 500 m² en tanques grandes [R2 B.9.6.8, p. 405].

## 6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Diámetro interior | `diametro_interior` | sí (cilíndrico) | sin pieza |
| Cota de tapa y de solera (altura) | cotas del objeto | sí | sin pieza |
| Espesor de muro y de cubierta, material | `espesor_pared`, `espesor_losa`, `material` | sí | sin pieza |
| Cota de rebose | `cota_rebose` (obligatorio en el registro) | sí desde F20-08 | sin pieza; el horneado avisa `W_PARAMETRO_FALTANTE` con `cota_rebose` (consejo del 01/12, Q2) |
| Caseta o cámara de válvulas | otro nodo del plan (`agua.arqueta` · `valvula`, `agua.camara`) unido al tanque | no | la ficha del tanque no la dibuja ni la cuenta (Q1) |
| Largo y ancho (rectangular) | `largo`, `ancho` | sí, cuando haya receta (P1) | — |
| Torre (elevado) | `altura_fuste`, `diametro_fuste` | sí, cuando haya receta (P2) | — |
| Accesorios | ver [agua.tanque.accesorios](agua.tanque.accesorios.md) | no | `—` con su motivo |
| Volumen útil, niveles | `volumen_util`, `cota_nivel_max`, `cota_nivel_min` | no | `—`; la app no los calcula |

## 7. Medidas de la receta: clase y origen

**`build_tank`** (`apoyado_cilindrico`):

| Parámetro de la receta | `desde` hoy | Clase | Valor de la receta | ¿Cae en lo que se construye? | Fuente |
|---|---|---|---|---|---|
| `inner_diameter_m`, `height_m`, `wall_thickness_m`, `roof_thickness_m`, `body_material`, `connections` | atributo, tapa − solera, conexiones | dato del diseño | — | — | — |
| `overflow_rise_m` | cota de rebose − solera (F20-08) | dato del diseño | — | — | — |
| `floor_thickness_m` | forma | adaptable al sitio | 0,25 m | sin fuente (ámbar) | — |
| `segments` | `dibujo` | resolución de la malla | 64 | — | — |
| Accesorios | atributos opcionales | dato del diseño | — | ver [accesorios](agua.tanque.accesorios.md) §7 | — |

**Despiece** (D24): `losa_fondo`, `muro`, `cubierta` (volumen) y los accesorios (piezas o volumen,
`—` con motivo si el diseño no los declara).

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia | Fuente | Propuesta |
|---|---|---|---|
| P1 | `apoyado_rectangular` sin receta | [R3]; [R2 B.9.3.2] | receta rectangular con `largo`, `ancho` (y muros divisorios si hay dos compartimentos) |
| P2 | `elevado` **sin receta**: hoy se dibuja con la pieza de respaldo y no se hornea; no hay elevado en la cadena demo | [R4 §4.4–4.5]; [R5 §4.7] | receta de cuba sobre fuste o columnas (`altura_fuste`, `diametro_fuste`) con escalera marinera con jaula |
| P3 | Dos compartimentos o by-pass no se dibujan | [R2 B.9.3.6]; [R1 §3.6] | muro divisorio y by-pass cuando el diseño los declare |
| P4 | Pendiente de cubierta y de fondo planas en la receta | [R2 B.9.7.3, B.9.6.5] | pendiente como atributo opcional |
| P5 | Tanques de polietileno de catálogo | [R6]; [R7] | forma de catálogo (D22) en vez de receta de hormigón |

## 9. Fuentes citadas

| Ref. | Documento | Entidad, país | Edición o fecha | Partes leídas | URL |
|---|---|---|---|---|---|
| R1 | Norma OS.030 «Almacenamiento de agua para consumo humano» (RNE) | Ministerio de Vivienda, Perú | El Peruano, 23/05/2006, pp. 48–50; **copia de terceros (SlideShare), sin verificar** | texto completo (§3–§5) | https://www.slideshare.net/slideshow/os030/49526558 |
| R2 | RAS, Título B «Sistemas de acueducto» | MinVivienda, Colombia | 2.ª ed., 2010; **edición anterior, reemplazada por la Res. 0330/2017 (no leída)** | B.9 (pp. 386–409) | https://www.minvivienda.gov.co/sites/default/files/documentos/titulob-030714.pdf |
| R3 | OPS/CEPIS/04.108, R. Agüero, «Guía para el diseño y construcción de reservorios apoyados» | OPS/CEPIS, Lima | 2004; copia alojada por SSWM | §2.3, cap. III (pp. 8, 27–33) | https://sswm.info/sites/default/files/reference_attachments/AG%C3%9CERO%202004.%20Dise%C3%B1o%20y%20construccion%20reservorios%20apoyados.pdf |
| R4 | OPS/CEPIS/05.160 «Guías para el diseño de reservorios elevados de agua potable» | OPS/CEPIS, Lima | 2005; copia alojada por SSWM | §4.4–§4.7 (pp. 7, 11–25) | https://sswm.info/sites/default/files/reference_attachments/OPS%202005c%20Revervorios%20elevados.pdf |
| R5 | CONAGUA, MAPAS «Diseño, construcción y operación de tanques de regulación para abastecimiento de agua potable» | CONAGUA, México | diciembre de 2007; copia alojada por SSWM | I.2, I.5 y §4.7 (pp. 3–21, 241) | https://sswm.info/sites/default/files/reference_attachments/CONAGUA%202007.%20Diseno%2C%20construccion%20y%20operacion%20de%20tanques%20de%20regulacion.pdf |
| R6 | «Manual de instalación – Cisternas» | Rotoplas, México | 2.ª ed., octubre de 2018; copia en el CDN de un distribuidor | pp. 2–3, 9 | https://cdn.shopify.com/s/files/1/0432/5851/1512/files/cisterna-manual.pdf |
| R7 | «Ficha técnica tanque azul–negro» | Eternit, Perú | sin fecha | pp. 1–2 | https://media.eternit.com.pe/pi79036/original/306657991/ficha-tecnica-tanque-azul-negro |

**Fuentes pendientes:** CPE INEN 5 Parte 9-1 (Ecuador; no se encontró copia); copia oficial de la
OS.030 (construccion.org da 404); anexo técnico de la RM 192-2018-VIVIENDA (solo se halló la
resolución); Resolución 0330 de 2017; fichas de Amanco/Pavco Wavin (la descarga dio error) y de
tanques de acero (AWWA D100/D103).
