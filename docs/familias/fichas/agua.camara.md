# Cámaras de la conducción (`agua.camara` · todos los subtipos)

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| `agua.camara` | `quiebre` (cámara rompe presión, CRP) | `tools/blender/build_intake_break_chamber.receta.json` | aprobada por el usuario el 09/12, tras el consejo del 01/12 (F20-05) |
| `agua.camara` | `carga` (cámara o tanque de carga) | `tools/blender/build_intake_load_chamber.receta.json` | ídem |
| `agua.camara` | `reunion` (cámara de reunión de caudales) | sin receta (ticket P6) | ídem |
| `agua.camara` | `reparto` (cámara distribuidora de caudales) | sin receta | ídem (solo §1–§4) |
| `agua.camara` | `valvulas` (cámara de válvulas de aire o de purga) | sin receta; ver también [agua.arqueta](agua.arqueta.md) | ídem (solo §1–§4) |
| `agua.camara` | `medicion`, `alivio`, `inspeccion` | sin receta | sin fuente leída en esta ronda |

> Orientación, no verificación (D20, D4). Los rangos son lo que se construye según las fuentes; nunca
> son valores por defecto ni reglas, y la app no corrige el diseño con ellos. Método: [LEEME](LEEME.md).
> Fuentes leídas el 01/12/2026; referencias [R#] en §9.
>
> **Fuentes:** regionales de Perú (RM 192-2018-VIVIENDA, guías OPS/CEPIS de Lima) y Colombia (RAS
> Título B, Resolución 0330 de 2017). **Faltan** Ecuador (CPE INEN 5 Parte 9-1/9-2), México (MAPAS) y
> **cualquier fabricante** de tapas sanitarias, válvulas flotadoras o escalones para cámaras: la única
> medida de producto es la de un proyecto peruano publicado en una web técnica [R8, proyecto], que no es norma: donde se
> cita, [R8, proyecto] es un proyecto, no una norma (consejo del 01/12).

## 1. Qué es

Cajas pequeñas de hormigón en la línea de conducción, con tapa sanitaria, donde el agua tiene
superficie libre. En planos peruanos se rotulan CRP-6 (conducción) y CRP-7 (distribución, con
válvula flotadora); en Colombia, «cámara de quiebre».

| Subtipo | Qué es, según la fuente | Fuente |
|---|---|---|
| `quiebre` | la guía OPS dice: «estructura que permite disipar la energía y reducir la presión relativa a cero (presión atmosférica), con la finalidad de evitar daños a la tubería»; otra guía OPS: «depósito con superficie libre de agua y volumen relativamente pequeño» que establece «un nuevo nivel estático aguas abajo» | [R2 §2, p. 4]; [R3 §2, p. 3]; [R1 p. 7] |
| `carga` | RAS: cuando un conducto por bombeo pasa a gravedad, «debe preverse un tanque para el quiebre de la presión; este tanque debe tener un vertedero y un conducto para el agua vertida». Ninguna fuente leída define «cámara de carga» con ese nombre | [R4 p. 149]; [R5 art. 56] |
| `reunion` | la RM 192 dice que se instala «para reunir los caudales de dos (02) captaciones»: cámara húmeda con canastilla y rebose, y cámara seca de válvulas | [R1 §2.9.1, pp. 79–80] |
| `reparto` | la RM 192 la usa para repartir el caudal entre reservorios; la guía OPS dice que sirve a varios reservorios o usos y reduce el número de CRP | [R1 pp. 80–81]; [R3 §4.4.7, p. 12] |
| `valvulas` | cámaras de las válvulas de aire y de purga de la línea | [R1 §2.9.5–2.9.6, pp. 86–87]; [R4 §7.7.3.11, p. 294] |

## 2. Cuándo se usa y cuándo no

- **`quiebre`:** la guía OPS y la RM 192 dicen: «se sugiere la instalación de cámaras rompe-presión
  cada 50 m de desnivel» [R2 §6.5c, p. 8]; [R1 §2.9.3, p. 82]. El RAS lo deja como opción: «se permite
  la eliminación de las cámaras de quiebre» si la tubería resiste la presión [R4 §6.7.5.1, p. 201]. La
  ficha pone las dos y no elige.
- **CRP-7 (distribución):** la guía OPS dice que «debe preverse de un flotador o regulador de nivel de
  aguas para el cierre automático» [R3 §4.4.5, p. 12]. En el registro sigue siendo `quiebre`; la
  válvula flotadora no se dibuja (ticket P4).
- **Tubo rompe carga:** la RM 192 da una variante sin cámara, «tubo rompe carga» [R1 pp. 83–84]; no
  está en el registro (ticket P7).
- **`reunion`:** la RM 192 la limita a un desnivel de 50 m hasta la captación más alta; si es mayor,
  pide una CRP [R1 §2.9.1, p. 80].
- **Cómo lo distingue el agente de ingesta:** el plano o la tabla de estructuras dice «CRP», «rompe
  presión» o «quiebre» (`quiebre`), «cámara de carga» o «tanque de quiebre» con vertedero (`carga`),
  «reunión» o «unión de captaciones» (`reunion`), «distribuidora» o «repartidora» (`reparto`). Si
  solo dice «cámara», el agente **pregunta** qué hace; no lo deduce de la cota.

## 3. Partes y materiales reales

| Parte (componente del despiece, D24) | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Losa de fondo, muros, losa superior (`losa_fondo`, `muros`, `losa_superior`) | concreto armado f'c = 210 kg/cm² (cámaras de válvulas, RM 192); f'c = 280 kg/cm² en un proyecto peruano; mampostería o concreto reforzado (RAS, cajas de válvulas) | — | [R1 pp. 86–87]; [R8, proyecto]; [R4 p. 294] |
| Tapa sanitaria (`tapa`) | Perú: tapa metálica «e=1/8” de 0.60 x 0.60» (proyecto) y «tapa sanitaria metálica» (RM 192); Colombia: concreto reforzado de al menos 70 mm o metálica con aprobación, «tapas metálicas en hierro gris» | cierre «estanco y removible» | [R8, proyecto]; [R1 pp. 79–83]; [R4 pp. 294, 408] |
| Canastilla de salida | sin material declarado en lo leído | diámetro 2D, longitud de 3D a 6D | [R1 §2.9.3, p. 83] |
| Rebose y limpia | PVC de 2" en un proyecto; terminan en un dado de concreto de 0,30 × 0,20 × 0,20 m (cámara de reunión) | — | [R8, proyecto]; [R1 p. 80] |
| Muro vertedero (`vertedero`, solo `carga`) | sin fuente que lo detalle | — | [R4 p. 149] (solo dice que hay vertedero) |
| Válvula flotadora (CRP-7) | sin material leído | — | [R3 §4.4.5, p. 12] |
| Escalones (`escalones`) | ninguna fuente de cámara de conducción los menciona; el RAS pide «escaleras de aluminio o acero inoxidable» en tanques | — | [R4 pp. 407–408] |
| Lámina de agua (`agua`) | no es material: se dibuja para revisar el nivel | — | — |

## 4. Rangos habituales

| Medida | Según la fuente | Depende de | Fuente |
|---|---|---|---|
| Sección interior mínima, CRP-6 | la RM 192 dice 0,60 × 0,60 m | — | [R1 §2.9.3, p. 82] |
| Altura total CRP | la RM 192 dice Ht = A + H + BL, con A = 0,10 m (altura mínima de salida) y BL = 0,40 m (borde libre); H lo calcula el diseñador | carga de velocidad | [R1 §2.9.3, pp. 82–83] |
| Pendiente de la tubería de ingreso | 1 % en la figura 5 de la guía OPS | — | [R2 fig. 5] |
| Cámara de reunión, cámara húmeda | 0,80 × 0,80 × 0,90 m, tapa de 0,8 × 0,8 m | — | [R1 §2.9.1, p. 79] |
| Cámara de reunión, cámara seca | 0,80 × 0,80 × 0,80 m, tapa de 0,6 × 0,6 m | — | [R1 §2.9.1, p. 79] |
| Cámara de reunión, mínimos | sección 0,60 × 0,60 m, salida 0,10 m, borde libre 0,40 m | — | [R1 p. 80] |
| Cámara distribuidora | sección mínima 0,55 × 0,65 m por cámara húmeda; tapa 0,6 × 0,6 m | — | [R1 pp. 80–81] |
| Cámara de válvulas de aire y purga | interior 0,60 × 0,60 × 0,70 m | — | [R1 §2.9.5–2.9.6, pp. 86–87] |
| Caja de válvulas (Colombia) | fondo de concreto de 0,15 m como mínimo; más de 0,2 m entre fondo y válvula | — | [R4 §7.7.3.11, p. 294] |
| Boca de acceso | Perú: tapas de 0,6 × 0,6 m; Colombia (tanques): tapa hermética de al menos 0,6 m que sobresale al menos 0,05 m de la cubierta | — | [R1 pp. 79–81]; [R8, proyecto]; [R4 §9.7.4, p. 407] |
| Espesor de la tapa | Perú (proyecto): plancha de 1/8" (≈ 3,2 mm); Colombia: concreto ≥ 70 mm o metálica. La ficha no elige | material de la tapa | [R8, proyecto]; [R4 p. 294] |
| Tubo rompe carga | 2 tubos; estructura de 1,60 × 0,25 m y 1,2 m de alto, 0,70 m sobre el terreno | — | [R1 pp. 83–84] |

**El diseñador lo declara; la app no lo usa:** la carga H = 1,56·V²/2g, el rebose por Hazen-Williams
con C = 150 [R1 pp. 82–83] y el caudal del vertedero de la cámara de carga [R4 p. 149].

## 5. Cómo se construye

- La tubería de ingreso de la CRP llega por encima del nivel del agua; la salida lleva canastilla; el
  rebose y la limpia descargan fuera; el cierre es «estanco y removible» [R1 §2.9.3, pp. 82–83].
- En la cámara de reunión, rebose y purga terminan en un dado móvil de concreto [R1 p. 80].
- Las cámaras de válvulas llevan drenaje [R4 p. 294].
- Ninguna fuente leída describe pasos de obra, juntas ni pruebas de estas cámaras.

## 6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Largo y ancho interiores | `largo`, `ancho` | sí | no se hornea; pieza de respaldo |
| Cotas de fondo, tapa y agua | `cota_fondo`, `cota_tapa`, `cota_agua` | sí | ídem |
| Cresta y longitud del vertedero (`carga`) | `cota_cresta`, `longitud_vertedero` | sí (`carga`) | ídem |
| Espesores de muro y losa | `espesor_muro`, `espesor_losa` | sí | ídem |
| Material del cuerpo | `material` | sí | ídem |
| Paso libre de la boca de acceso | `diametro_tapa` (mm) | no | forma de la receta, 600 mm sin fuente (ámbar, §7) |
| Número de tapas | `numero_tapas` | no | la receta dibuja una |
| Material y espesor de la tapa | **no existe** | no | material `sin_dato`; espesor forma sin fuente (ticket P2) |
| Llegadas de la cámara de reunión | `numero_llegadas` | — | sin receta |
| Tipo de quiebre, altura de caída | `tipo_quiebre`, `altura_caida` | no | la receta dibuja la caída con los datos del tubo que llega |

## 7. Medidas de la receta: clase y origen

Las dos recetas comparten casi todos los parámetros; `carga` añade la cresta y el muro vertedero.

| Parámetro de la receta | `desde` hoy | Clase | Valor de la receta | ¿Cae en lo que se construye? | Fuente |
|---|---|---|---|---|---|
| `length_m`, `width_m` | `largo`, `ancho` | dato del diseño | — | — | — |
| `bottom_rise_m`, `top_rise_m`, `water_rise_m` | `cota_fondo`, `cota_tapa`, `cota_agua` menos solera | dato del diseño | — | — | — |
| `crest_rise_m`, `weir_length_m` (`carga`) | `cota_cresta` menos solera, `longitud_vertedero` | dato del diseño | — | — | — |
| `wall_thickness_m`, `slab_thickness_m` | `espesor_muro`, `espesor_losa` | dato del diseño | — | — | — |
| `body_material` | `material` | dato del diseño | — | — | — |
| `connections` | conexiones | dato del diseño | — | — | — |
| `opening_size_mm` | atributo opcional `diametro_tapa` (F20-05) | adaptable al sitio | sin el dato, 600 mm, **sin fuente** (ámbar, consejo del 01/12): las fuentes dan 0,6 m como **mínimo** y para tanques, no como la boca de esta cámara | tapas de 0,6 × 0,6 m (Perú) y boca de al menos 0,6 m (Colombia, tanques) | [R1 pp. 79–81]; [R8, proyecto]; [R4 p. 407] |
| `opening_margin_m` | forma | forma de catálogo | 0,10 m del muro de aguas arriba, **sin fuente** (ámbar) | sin fuente | — |
| `cover_thickness_m` | forma | forma de catálogo | 0,05 m, **sin fuente** (ámbar) | no: 1/8" de plancha (Perú, proyecto) o ≥ 70 mm de concreto (Colombia) | [R8, proyecto]; [R4 p. 294] |
| `cover_clearance_m` | forma | forma de catálogo | 0,005 m, **sin fuente** (ámbar) | sin fuente | — |
| `cover_material` | `sin_dato` (F20-05; antes forma «fundicion») | forma de catálogo | sin dato: la tapa sale con material `—` | las fuentes dan plancha de acero, hierro gris o concreto: es dato del producto | [R8, proyecto]; [R4 pp. 294, 408] |
| `weir_wall_thickness_m` (`carga`) | forma | forma de catálogo | 0,15 m, **sin fuente** (ámbar) | sin fuente; el único 0,15 m leído es el muro entre cámara húmeda y seca de una captación de manantial | [R6 §4.1d, p. 21] |
| `step_first_height_m`, `step_spacing_m`, `step_top_clearance_m`, `step_width_m`, `step_projection_m`, `step_embed_m`, `step_bar_m` | forma | forma de catálogo | los del pozo (0,40; 0,30; 0,25; 0,30; 0,15; 0,05; 0,025 m), **sin fuente** (ámbar), solo si el diseño declara `material_escalones` | sin fuente: ninguna fuente de cámara de conducción menciona escalones; con 0,10 + H + 0,40 m de alto la CRP rural no los necesita (inferencia, no dato) | — |
| `step_material` | atributo opcional `material_escalones` (consejo del 01/12, Q3); sin él, `sin_dato` | dato del diseño | sin el dato **no hay escalones**: ni se dibujan ni hay fila en el despiece | el RAS habla de escaleras de aluminio o acero inoxidable en tanques, no de cámaras | [R4 pp. 407–408] |
| `water_sheet_m` | forma | (dibujo) | 0,02 m: grosor de la lámina de agua que se dibuja para ver el nivel; no es obra | — | — |
| `origins` | orígenes (F20-05) | (rótulo) | qué medida es del diseño y cuál forma sin fuente | — | D20 |

**Despiece** (D24): `losa_fondo`, `muros`, `losa_superior` y `vertedero` (`carga`) en m³; `tapa` y
`escalones` en unidades solo si el diseño declara `material_escalones` (la tapa con material `—`, que el
inspector muestra «material —»); `agua` no se cuenta.

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia | Fuente | Propuesta |
|---|---|---|---|
| P1 | La CRP real lleva canastilla de salida, rebose y limpia; la receta no los dibuja | [R1 §2.9.3, pp. 82–83] | componentes `canastilla` y `rebose` con su DN como dato del diseño (atributo nuevo) |
| P2 | Material y espesor de la tapa varían por país (plancha de 1/8", hierro gris, concreto de 70 mm) | [R8, proyecto]; [R4 p. 294] | atributos opcionales `material_tapa` y `espesor_tapa` en `agua.camara` |
| P3 | Los escalones no tienen fuente en cámaras de conducción | — | **hecho (consejo del 01/12, Q3):** se dibujan y cuentan solo con `material_escalones` declarado |
| P4 | La CRP-7 de distribución lleva válvula flotadora | [R3 §4.4.5, p. 12] | componente `valvula_flotadora` si el diseño la declara |
| P5 | La RM 192 separa cámara húmeda y cámara seca de válvulas (reunión, captación) | [R1 pp. 79–80] | subdivisión con muro interior como dato del diseño |
| P6 | `reunion` y `reparto` no tienen receta | [R1 pp. 79–81] | receta de cámara húmeda + seca reutilizando la de quiebre |
| P7 | El tubo rompe carga no está en el registro | [R1 pp. 83–84] | subtipo nuevo de `agua.camara` (lo decide el usuario) |
| P8 | La cámara rompe presión (`quiebre`) con válvula flotadora no la dibuja (consejo del 01/12) | [R3 §4.4.5, p. 12] | componente `valvula_flotadora` con su DN si el diseño la declara; material dato del producto |
| P9 | Rebose y limpia (desagüe) de la cámara rompe presión (consejo del 01/12) | [R1 §2.9.3, pp. 82–83]; [R8, proyecto] | componentes `rebose` y `limpia` con su DN como dato del diseño; sin dato, no se dibujan |

## 9. Fuentes citadas

| Ref. | Documento | Entidad, país | Edición o fecha | Partes leídas | URL |
|---|---|---|---|---|---|
| R1 | Norma Técnica de Diseño: Opciones Tecnológicas para Sistemas de Saneamiento en el Ámbito Rural (RM 192-2018-VIVIENDA) | MVCS, Perú | 2018 (copia no oficial en SlideShare) | pp. 7, 79–87 | https://es.slideshare.net/mixuri1/rm-1922018vivienda-final |
| R2 | Guía de diseño para líneas de conducción e impulsión de sistemas de abastecimiento de agua rural (OPS/CEPIS/04.105) | OPS/CEPIS-UNATSABAR, Lima | 2004 | pp. 1–10 | https://sswm.info/sites/default/files/reference_attachments/TIXE%202004.%20Dise%C3%B1o%20l%C3%ADneas%20de%20conducci%C3%B3n%20e%20impulsi%C3%B3n.pdf |
| R3 | Guía para el diseño de redes de distribución en sistemas rurales (OPS/CEPIS/05.145) | OPS/CEPIS, Lima | 2005 | pp. 1–3, 11–12 | https://sswm.info/sites/default/files/reference_attachments/OPS%202005b.%20Dise%C3%B1o%20de%20redes%20de%20distribuci%C3%B3n.pdf |
| R4 | RAS Título B, Sistemas de acueducto (2.ª ed.) | MinVivienda, Colombia | archivo de 2014 | p. 149, p. 201, pp. 293–294, pp. 407–408 | https://www.minvivienda.gov.co/sites/default/files/documentos/titulob-030714.pdf |
| R5 | Resolución 0330 de 2017, art. 56 (modificado por la Res. 799 de 2021) | MinVivienda, Colombia | 2017 | art. 56 | https://normas.cra.gov.co/Gestor/Docs/resolucion_minviviendact_0330_2017.htm |
| R6 | Guía para el diseño y construcción de captación de manantiales (OPS/CEPIS/04.107), R. Agüero | OPS/CEPIS, Lima | 2004 | pp. 20–22 | https://sswm.info/sites/default/files/reference_attachments/AGUERO%202004.%20Gu%C3%ADa%20dise%C3%B1o%20y%20construcci%C3%B3n%20de%20captaci%C3%B3n%20de%20manantiales.pdf |
| R8 | «Cámaras rompe presión para conducciones» (memoria de un proyecto no identificado; **proyecto, no norma**) | CivilGeeks, Perú | 05/03/2018 | artículo completo; es un proyecto, no una norma | https://civilgeeks.com/2018/03/05/camaras-rompe-presion-conducciones/ |

**Fuentes pendientes:**

- **RM 192-2018 §2.16.1** (CRP-7 para redes, p. 130) y sus ilustraciones: la copia leída termina en la
  p. 100; gob.pe respondió 418; FAOLEX solo trae la resolución.
- **Agüero, «Agua potable para poblaciones rurales»** (SER, 1997): 403 en los dos sitios probados.
- **CPE INEN 5 Parte 9-1 y 9-2** (Ecuador), **OS.010** (Perú), **MAPAS** (México), guías **SANBASUR**:
  sin copia abierta.
- **Fabricante** de tapas sanitarias, válvulas flotadoras o escalones para cámaras: no buscado con
  éxito en esta ronda.
