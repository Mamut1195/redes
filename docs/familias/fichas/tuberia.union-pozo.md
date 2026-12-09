# Unión tubo–pozo (`saneamiento.tuberia` ↔ `saneamiento.pozo` · conexión)

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| la conexión entre `saneamiento.tuberia` y `saneamiento.pozo` (no es una familia del registro; es el punto P4 de la ficha del pozo) | todos los subtipos de pozo (`inspeccion`, caídas, `inspeccion_rectangular`) y de cámara | `build_manhole.receta.json` (F20-03): componente `junta_conexion` del despiece, contado y no dibujado, solo si el diseño declara `junta_conexion` en el pozo | aprobada por el usuario el 09/12, tras el consejo del 30/11 (F20-03) |

> Orientación, no verificación (D20, D4). Los rangos son lo que se construye según las fuentes; nunca
> son valores por defecto ni reglas, y la app no corrige el diseño con ellos. Las medidas de la junta
> salen del catálogo del fabricante (D22). Método: [LEEME](LEEME.md). Fuentes leídas el 30/11/2026;
> referencias [R#] en §9; [P-R#] son las fuentes de la ficha del pozo
> [saneamiento.pozo.inspeccion](saneamiento.pozo.inspeccion.md), leídas en F20-01/F20-02.

## 1. Qué es

El paso del tubo por la pared del pozo o cámara: tiene que ser estanco y dejar que el tubo se mueva
respecto de la estructura (asentamientos, flexión del tubo plástico). En obra se ve como un anillo de
caucho, una manga o un collar de mortero alrededor del tubo en la cara interior del pozo.

| Solución | Qué es | Dónde se describe |
|---|---|---|
| Hidrosello en el valle del tubo corrugado, embebido en el muro, con mortero y emboquillado | el anillo de caucho del propio tubo, colocado en el último valle completo, queda a la mitad del muro; luego mortero | Pavco Wavin, Colombia [R5 p. 39]; Wavin, México [R7 p. 38] |
| «Unión para cámara» (manguito) en el centro del muro | unión del mismo material con su superficie exterior preparada con soldadura y arena, sellada con mortero con aditivo impermeabilizante; el tubo se ensambla dentro | Pavco Wavin (Novaloc), Colombia [R5 p. 40] |
| Manga de empotramiento | pieza que se empotra en el muro y recibe el tubo | Wavin, México (esquema del sistema Novafort) [R7 p. 9]; manga de poliuretano [P-R3 p. 54] |
| Junta de caucho en la perforación del pozo prefabricado | junta EPDM (EN 681-1) en la perforación de fábrica o taladrada | España, pozo prefabricado [P-R4]; Trelleborg 910 [R21] |
| Clip elastomérico | junta que se coloca en un taladro hecho en obra en el pozo plástico | Uralita SANECOR, España [R22 pp. 2–3] |
| Campana–espigo con hidrosello en cámara plástica | la cámara trae la campana; el tubo entra por empuje | Pavco Wavin NOVACAM [R5 p. 41]; Wavin México [R7 p. 38] |
| Pieza de conexión de PRFV | piezas de conexión estancas fabricadas para el tubo que se use | Flowtite [R17 p. 22] |

Nombres: unión o conexión a pozo, junta de entronque, manguito o manga de empotramiento, pasamuros,
«boot» o conector tubo–pozo.

## 2. Cuándo se usa y cuándo no

- **Se usa:** en toda llegada y salida de tubo a pozo. La norma colombiana (RAS) dice que hace falta
  un sistema que absorba los movimientos diferenciales entre tubo y estructura, según el material y
  el fabricante [P-R1 art. 154.5]. Pavco dice que «el PVC no se adhiere al concreto» y que la
  conexión es hermética y conserva la flexibilidad del tubo [R5 p. 39]; Wavin México dice lo mismo
  [R7 p. 38].
- **Depende del pozo:** pozo rígido (hormigón, mampostería) → hidrosello o manguito + mortero [R5
  p. 39–40]; cámara plástica → campana de fábrica, «no requiere aditamentos» [R5 p. 41]; pozo
  prefabricado de hormigón → junta en la perforación de fábrica [P-R4]; pozo de PVC corrugado →
  clip en taladro de obra, acometida normal al eje con desviación de hasta 2° [R22 p. 3].
- **Caída con chorro > 5 m/s:** proteger cañuela y paredes con medios tubos pegados con soldadura y
  arena y mortero [R5 p. 40]; [R7 p. 38]. No es la junta, pero va en la misma pared.
- **Cómo lo distingue el agente de ingesta:** casi nunca viene en la entrega hidráulica. El tipo de
  conexión depende del material del pozo (`material`, `sistema_constructivo`) y del tubo; si el
  diseño no lo dice, el agente **pregunta** qué solución usa el proyecto; no la elige.

## 3. Partes y materiales reales

| Parte (componente del despiece, D24) | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Anillo / hidrosello en el tubo | caucho del tubo: 1/3 SBR + 2/3 caucho natural (Novafort, Colombia) | — | [R5 pp. 6, 39] |
| Junta en la perforación del pozo | caucho SBR, EPDM o NBR; dureza 40±5 o 55±5 IRHD; triple labio | junta EPDM EN 681-1 | [R21]; [P-R4] |
| Manguito / unión para cámara | PVC del sistema, exterior con soldadura y arena | manga de poliuretano | [R5 p. 40]; [P-R3 p. 54] |
| Mortero de sellado y emboquillado | mortero; con aditivo impermeabilizante (Novaloc) | — | [R5 pp. 39–40]; [R7 p. 38] |
| Clip elastomérico | elastómero (sin material declarado en lo leído) | — | [R22 pp. 2–3] |
| Junta de estanquidad del pozo plástico (cuerpo–cono, no la del tubo) | EPDM, UNE-EN 681-1, 55 Shore, vulcanizada | — | [R22 p. 6] |

## 4. Rangos habituales

| Medida | Según la fuente | Fuente |
|---|---|---|
| Posición del hidrosello | a la mitad del muro, en el último valle completo; la parte de mayor chaflán hacia el extremo | [R5 p. 39]; [R7 p. 38] |
| Collar de mortero (figura de conexión a cámara rígida) | cota «0.15» junto a «Mortero» en la figura 6.22 (sin unidad en el texto; parece metros) | [R7 p. 38, fig. 6.22] |
| Trelleborg 910: cotas A / B (mm) y separación de la unión | 16,0 / 38,0 – 10,5±1,3; 20,0 / 50,0 – 13,0±1,8; 23,0 / 51,0 – 15,0±1,9; 26,6 / 49,2 – 17,3±2,0; 32,0 / 49,5 – 20,8±2,4; profundidad de inserción 50 mm; para PVC EN 1401 DN 110: perfil de 21,5 mm y separación 14,0±1,8 mm (la página no define A y B) | [R21] |
| Desviación de la acometida al pozo plástico | normal al eje del pozo, hasta 2° | [R22 p. 3] |
| Taladro en pozo plástico | fresa de corte para acometidas de 160 y 200 mm | [R22 p. 3] |

Ningún catálogo regional leído publica **dimensiones** del manguito de empotramiento (longitud,
diámetro exterior) ni del collar.

## 5. Cómo se construye

1. Pozo rígido, tubo corrugado: anillo en el último valle completo, tubo dentro del pozo con el
   anillo a la mitad del muro, mortero y emboquillado [R5 p. 39].
2. Pozo rígido, tubo de perfil cerrado: unión para cámara en el centro del muro, exterior con
   soldadura y arena, mortero con aditivo impermeabilizante; ensamblar el tubo; compactar y encamar
   bien la zona del tubo que entra al pozo [R5 p. 40].
3. Cámara plástica: ensamble por empuje en la campana con hidrosello [R5 p. 41].
4. Pozo prefabricado de hormigón: base con perforaciones y juntas EPDM para los colectores [P-R4].
5. Pozo de PVC corrugado: marcado con plantilla, taladrado y corte; clip elastomérico [R22 p. 3].

## 6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Tubos que llegan al pozo, con DN y material | `conexiones` del pozo (tramos del plan) | sí, para saber dónde va cada junta | `sin_ancla` y `W_SIN_ANCLA` (ya existe) |
| Material y sistema constructivo del pozo | `material`, `sistema_constructivo` | no | `—`; no se supone la solución |
| Tipo de conexión tubo–pozo | **no existe** en el registro | no | ticket P2 |
| Junta de conexión elegida | **no existe** en `redes.catalogo/1` | no | ticket P1 |

## 7. Medidas de la receta: clase y origen

La receta del pozo (`build_manhole.receta.json`) cuenta la junta **solo si el diseño la declara**
con el atributo opcional `junta_conexion` del pozo (texto: el tipo de junta que usa el proyecto, p.
ej. `anillo_epdm`). Sin el dato no se cuenta nada: la junta nunca se supone. Con él, el despiece
cuenta `junta_conexion` en piezas, una por tubo con DN, con el tipo declarado como material.
Decisión del consejo (30/11, Q1): la junta **no se dibuja** (se quitó el collar de F20-03 y su
espesor `seal_thickness_m`, sin fuente) hasta que un catálogo dé su forma (P1); el despiece la cuenta
con `counted_without_shape` del guion común `redes_bake.py`.

| Parámetro de la receta | `desde` | Clase | Valor de la receta | ¿Cae en lo que se construye? | Fuente |
|---|---|---|---|---|---|
| `connection_seal` | atributo opcional `junta_conexion` | adaptable al sitio | sin dato: no se cuenta | sí: el tipo lo decide el proyecto | [R5 pp. 39–41]; [P-R4] |

Lo que la receta aún no distingue (propuestas de §8):

| Parámetro (propuesto) | `desde` | Clase | Valor de la receta | ¿Cae en lo que se construye? | Fuente |
|---|---|---|---|---|---|
| tipo de conexión | — | adaptable al sitio | no existe | — | [R5 pp. 39–41]; [P-R4] |
| junta en la pared (anillo o junta de perforación) | — | forma de catálogo | no se dibuja | no: todas las fuentes la tienen | [R5 p. 39]; [R21]; [P-R4] |
| manguito de empotramiento | — | forma de catálogo | no se dibuja | no, cuando el proyecto lo usa | [R5 p. 40]; [R7 p. 9] |
| collar de mortero | — | adaptable al sitio | no se dibuja | no | [R7 p. 38] |

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia | Fuente | Propuesta |
|---|---|---|---|
| P1 | No hay catálogo de juntas de pozo; el único producto leído con medidas es europeo (Trelleborg 910) y no define sus cotas | [R21] | sección `conexiones_pozo` en `redes.catalogo/1` (fabricante, DN o DE de tubo, espesor de pared admitido, longitud y Ø exterior de la junta o manguito), solo con lo que publique el fabricante |
| P2 | El tipo de conexión (hidrosello en muro, manguito, junta de perforación, campana de cámara, clip) lo decide el proyecto | [R5 pp. 39–41]; [R22]; [P-R4] | **hecho en F20-03** como atributo opcional del pozo `junta_conexion` (uno para todos sus tubos). Consejo 30/11 (Q2): se queda por pozo; **ticket propuesto:** declararla por tubo |
| P3 | Sin medidas, la junta no puede tener geometría con fuente | — | **decidido (consejo 30/11, Q1):** solo despiece, sin geometría, hasta que haya catálogo (P1) |
| P4 | Cierra el P4 de la ficha del pozo | [saneamiento.pozo.inspeccion](saneamiento.pozo.inspeccion.md) §8 | hecho: el P4 de la ficha del pozo enlaza aquí |

## 9. Fuentes citadas

| Ref. | Documento | Entidad, país | Edición o fecha | Partes leídas | URL |
|---|---|---|---|---|---|
| R5 | Manual técnico Tubosistemas para alcantarillado Novafort y Novaloc | Pavco Wavin, Colombia | marzo de 2020 (copia alojada por un distribuidor) | pp. 6, 39–41 (§10 «Conexiones a cámaras de inspección») | https://todovalvulas.com/wp-content/uploads/2024/02/Manual-Tecnico-Pvc-Alcantarillado-1.pdf |
| R7 | Manual técnico Novafort | Wavin, México | sin fecha impresa leída | p. 9 (esquema del sistema), p. 38 (§6.10.4, fig. 6.22) | https://mediahub.wavin.com/asset/cfed2b1c-df65-4dd9-8633-94563580a3e6/Ficha-tecnica-Novafort.pdf |
| R17 | Flowtite: características técnicas | Flowtite Technology / Amiantit | archivo «1901» | p. 22 («Pozos / Cámaras de válvulas») | https://www.flowtite.com/wp-content/uploads/1901_Flowtite_TechCharacteristics_ES.pdf |
| R21 | Página de producto Trelleborg 910 (junta tubo–pozo) | Trelleborg, Suecia | página web, consultada el 30/11/2026 | descripción, material, tabla de tamaños | https://www.trelleborg.com/es-es/waterinfrastructure/productos-y-soluciones/juntas-para-tuber%C3%ADas-y-pozos-de-visita-y-equipo-auxiliar/conectores/pipe-to-manhole/trelleborg-910 |
| R22 | Sistema de saneamiento integral SANECOR: pozo de registro | Uralita Sistemas de Tuberías, España | sin fecha | pp. 1–3, 6 | https://www.construmatica.com/archivos/28051/documentacion_tecnica/03_conducciones_para_saneamiento_y_drenaje/05_ust_pozo_registro.pdf |
| P-R1 | RAS, Resolución 0330 de 2017 | MinVivienda, Colombia | ver ficha del pozo | art. 154.5 | ver [ficha del pozo](saneamiento.pozo.inspeccion.md) §9 |
| P-R3 | MAPAS, Alcantarillado sanitario | CONAGUA, México | 2009 | pp. 50, 54 | ídem |
| P-R4 | IUS055 Pozo de registro prefabricado de hormigón armado | CYPE, España | web | descripción y normas (UNE-EN 681-1) | ídem |

**Fuentes pendientes:**

- **EN 681-1** (requisitos de los anillos): de pago; se cita a través de P-R4, R22 y R4 de
  [tuberia.juntas](tuberia.juntas.md).
- **Manga de empotramiento** de un fabricante regional con medidas: el manual de Wavin México la
  muestra en un esquema [R7 p. 9] pero no publica medidas; no se halló ficha de producto de Pavco,
  Plastigama, Amanco, Durman ni Rotoplas.
- **Folleto «Pozo de visita» de Wavin México** (contentstack): devolvió 412.
- **Ficha en PDF de Trelleborg 910** (2019 ES y 2024 EN): 404; se leyó la página web.
- **Normas regionales** sobre la conexión (NTE INEN, OS.070, EMAAP-Q): las leídas en la ficha del
  pozo no detallan la junta tubo–pozo; no se buscó más.
- **ASTM C923** (conectores elastoméricos resilientes entre estructuras de hormigón y tubos, EE.
  UU.): fuente pendiente por decisión del consejo (30/11); de pago, no leída.
