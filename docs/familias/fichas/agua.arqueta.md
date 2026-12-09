# Cajas y cámaras de válvulas (`agua.arqueta` y `caja_valvula` de `agua.valvula`)

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| `agua.valvula` (atributo `caja_valvula`, F20-04) | cubre válvulas sobre una compuerta o mariposa enterrada | `tools/blender/build_valve.receta.json` (componentes `caja_valvula` y `tubo_guia`) | aprobada por el usuario el 09/12, tras el consejo del 01/12 |
| `agua.arqueta` | `valvula`, `purga`, `aire`, `hidrante` | sin receta | ídem |
| `agua.arqueta` | `medidor`, `derivacion`, `muestreo` | sin receta; fuera de F20-04 (acometidas y medición) | sin ficha |

> Orientación, no verificación (D20, D4). Los rangos son lo que se construye según las fuentes; nunca
> son valores por defecto ni reglas, y la app no corrige el diseño con ellos. La caja y la cámara
> soportan cargas de tránsito que la app no calcula (D4). Método: [LEEME](LEEME.md). Fuentes leídas el
> 01/12/2026; referencias [R#] en §9 (las de [agua.valvula](agua.valvula.md)).
>
> **Fuentes:** regionales, EMCALI (Colombia) y AyA (Costa Rica); **faltan Ecuador y Perú** y
> **cualquier fabricante de cubre válvulas o tapas** (la única medida de producto es el mínimo que
> exige AyA). **Ecuador y Perú aún no están cubiertos** (consejo, 01/12): la ficha se aprueba como
> borrador y v1 no dirá que cubre la región hasta reunirlos ([agua.valvula](agua.valvula.md) P8).

## 1. Qué es

Dos soluciones distintas alojan una válvula enterrada:

- **Caja o cubre válvulas:** un barril de hierro con tapa al ras de la rasante, sobre un tubo guía que
  baja hasta la válvula; se maniobra desde arriba con una llave sobre el dado de operación [R4 anexo 4
  pp. 108–109]; [R2 §6.2.1]. En el registro es el atributo `caja_valvula` de la propia válvula.
- **Cámara:** recinto de mampostería u hormigón con tapa, al que se baja (escalones) para operar o
  cambiar la válvula, la ventosa, la purga o la reductora [R1 §6.4.5.1]; [R4 anexo 4 pp. 105–107]. En el
  registro es un objeto aparte: `agua.arqueta` · `valvula`, `purga`, `aire` o `hidrante`.

## 2. Cuándo se usa y cuándo no

- **Cubre válvulas:** AyA lo pide en las válvulas de corte de la red y en la compuerta de cada
  hidrante [R4 anexo 4 pp. 106, 108]. EMCALI pide tapas «chorote» con seguridad, compatibles con un
  tubo guía de PVC de 6" u 8", ancladas al andén [R2 §6.2.1].
- **Cámara (EMCALI):** «todas las válvulas y/o bocas de acceso deberán estar alojadas en cámaras»
  [R1 §6.4.5.1]; los tipos dependen del diámetro, del sitio y de la profundidad (§4). **AyA:** cámaras
  de bloques con losa y tapa metálica de 90 cm para purgas, válvulas especiales y válvulas de captación
  y tanques; cajas de hormigón armado para ventosas [R4 anexo 4 pp. 105–107]. Las dos regiones
  difieren en qué válvula va en caja y cuál en cámara: la ficha no elige.
- **Ventosa:** en cámara de inspección accesible, con drenaje y asegurada [R1 p. 40].
- **Purga:** su descarga va a una cámara de bombeo adosada a la de la válvula cuando no hay drenaje
  por gravedad [R1 §6.4.2].
- **No es esta familia:** el pozo de alcantarillado (`saneamiento.pozo`), la cámara de captación o
  rompe presión (`agua.camara`).
- **Caja y cámara a la vez (consejo, 01/12):** si el diseño declara un `agua.arqueta` y la válvula
  que aloja trae además `caja_valvula`, son dos productos distintos y cada uno se cuenta una sola vez:
  el cubre válvulas y su tubo guía en el despiece de la válvula (`caja_valvula`, `tubo_guia`), y la
  cámara (muros, losa, tapa de 90 cm o prefabricada) en el de `agua.arqueta`, que nunca cuenta un
  cubre válvulas. Hoy `agua.arqueta` no tiene receta ni despiece, así que no hay doble cuenta posible;
  la receta de cámara (P3) no podrá añadir un componente de cubre válvulas. Una válvula dentro de una
  cámara normalmente no lleva cubre válvulas: que `validar` informe la doble declaración (D6) espera
  al enlace cámara–válvula (P4).
- **Cómo lo distingue el agente de ingesta:** si el plano dibuja un recinto con medidas, es
  `agua.arqueta`; si solo trae la válvula con su caja (nota «cubre válvulas», «caja de válvula», tapa
  de 20–30 cm), es `caja_valvula`. Si no lo dice, el agente **pregunta**.

## 3. Partes y materiales reales

| Parte (componente del despiece, D24) | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Barril del cubre válvulas (`caja_valvula`) | hierro fundido ASTM A48 o dúctil ASTM A536 | recto o cónico | [R4 anexo 4 pp. 108–109] |
| Tapa del cubre válvulas (`caja_valvula`) | ídem, con bisagra o picaporte contra robo | tapa «chorote» (EMCALI) | [R4 anexo 4 p. 109]; [R2 §6.2.1] |
| Tubo guía (`tubo_guia`) | PVC de 6" u 8" | — | [R2 §6.2.1] |
| Muros de la cámara | ladrillo tizón (tipos 1, 2B, 3, 4) o en soga (tipo 2A) (EMCALI); bloques de concreto (AyA); hormigón armado para ventosas (AyA) | — | [R1 §6.4.5.1]; [R4 anexo 4 pp. 105–107] |
| Solado | concreto simple de 120 kg/cm², con pendiente al pozo de achique | refuerzo si lo ordena la interventoría | [R1 p. 45] |
| Tapa o losa superior | prefabricada (tipos 1, 2A, 2B); losa de diseño especial (tipos 3, 4) (EMCALI); tapa metálica de 90 cm (AyA) | — | [R1 p. 45]; [R4 anexo 4 p. 106] |
| Escalones | varilla de hierro Ø ¾" | — | [R1 p. 46] |
| Apoyo de la válvula | sobre un apoyo, fijada con varillas embebidas; si es bridada, en el niple | — | [R1 p. 45] |

## 4. Rangos habituales

**Cubre válvulas (AyA, dimensiones mínimas) [R4 anexo 4 p. 109]**

| Medida | Recto | Cónico |
|---|---|---|
| Espesor de pared | 5 mm | 5 mm |
| Diámetro interior arriba / abajo | 190 / 190 mm | 125 / 190 mm |
| Diámetro exterior arriba / abajo | 200 / 200 mm | 145 / 200 mm |
| Altura del barril | 300 mm | 300 mm |
| Anillo de soporte en la base | 30 mm alrededor | ídem |
| Asiento de la tapa | ≤ 40 mm de alto, saliente ≤ 10 mm | ídem |
| Tapa | Ø ≥ 135 mm, espesor ≥ 20 mm | ídem |

**Cámaras de válvulas (EMCALI) [R1 §6.4.5.1, pp. 44–45]**

| Tipo | Para | Forma y medidas | Muros |
|---|---|---|---|
| 1 | válvulas hasta 350 mm en vías vehiculares | circular, Ø interior 1,1 m | ladrillo tizón |
| 2A | válvulas hasta 350 mm en zonas verdes o andenes, profundidad ≤ 1,5 m | rectangular 1,0 × 0,8 m | ladrillo en soga |
| 2B | como 2A con profundidad > 1,5 m | rectangular | ladrillo tizón |
| 3 | compuertas de 400 mm con campana; de 350–400 mm bridadas en CCP y acero | rectangular (anexo 13) | ladrillo tizón |
| 4 | mariposas bridadas de más de 400 mm | rectangular (anexo 14) | ladrillo tizón |

Otras cifras: holgura de 3 cm entre la tubería y el muro [R1 p. 45]; AyA, tapa metálica de 90 cm
[R4 anexo 4 p. 106]; carga viva de diseño de tapas en andén 1000 kg/m² (o 1000 kg por tapa de menos
de 1 m²) y de cámaras en zonas verdes 500 kg/m² [R17 p. 10] — **se citan, no se usan**: la app no
calcula estructuras (D4).

## 5. Cómo se construye

- **Cubre válvulas:** al ras del andén o la rasante, anclado a él, sobre el tubo guía apoyado en la
  válvula [R2 §6.2.1].
- **Cámara:** solado con pendiente al pozo de achique; muros de ladrillo; tapa prefabricada o losa;
  escalones de ¾"; la válvula sobre su apoyo con 3 cm libres hasta el muro [R1 pp. 45–46]. Drenajes
  para que no se anegue [R4 anexo 4 pp. 106–107].

## 6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Caja de la válvula | `caja_valvula` de `agua.valvula` (su material) | no | sin caja ni tubo guía |
| Profundidad de la caja | `cota_tapa` − `cota` de la válvula | sí, para la caja | sin caja; el inspector dice «sin dato del diseño» |
| Medidas de la cámara | `largo`, `ancho`, `profundidad` (`agua.arqueta`) | sí, cuando haya receta | sin pieza |
| Número de válvulas | `numero_valvulas` | no | `—` |

## 7. Medidas de la receta: clase y origen

`agua.arqueta` no tiene receta. La caja de la válvula está en `build_valve` (tabla completa en
[agua.valvula](agua.valvula.md) §7):

| Parámetro de la receta | `desde` hoy | Clase | Valor | ¿Cae en lo que se construye? | Fuente |
|---|---|---|---|---|---|
| `valve_box` | atributo opcional `caja_valvula` | dato del diseño | sin dato → sin caja | sí | [R4 anexo 4 p. 108] |
| `box_depth_m` | `tapa_menos_solera_si` `caja_valvula` | dato del diseño | solo si hay caja; el inspector dice «tapa − solera (dato del diseño)» | — | — |
| `box_barrel_height_m` | forma con `fuente` | forma de catálogo | 0,30 m | sí (mínimo); sin ámbar | [R4 anexo 4 p. 109] |
| `box_barrel_od_m`, `box_barrel_id_m` | forma | forma de catálogo | 0,20 / 0,19 m (recto) | sí (mínimos) | [R4 anexo 4 p. 109] |
| `box_lid_thickness_m` | forma | forma de catálogo | 0,02 m | sí (mínimo) | [R4 anexo 4 p. 109] |
| `box_lid_clearance_m` | forma | forma de catálogo | 2,5 mm | sin fuente | — |
| `guide_pipe_od_m`, `guide_pipe_material` | forma con `fuente` | forma de catálogo | 6" (152,4 mm), PVC | sí (nominal); el exterior real sale del catálogo del tubo | [R2 §6.2.1] |
| `guide_pipe_wall_m` | forma | forma de catálogo | 5 mm | sin fuente | — |

La receta dibuja el barril recto (el cónico de AyA tendría tapa de 135 mm sobre una boca de 125 mm, y
el texto no dice cómo asienta); el anillo de soporte y el asiento de la tapa no se dibujan (P2).

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia | Fuente | Propuesta |
|---|---|---|---|
| P1 | La válvula enterrada lleva caja | [R4 anexo 4 pp. 106–109]; [R2 §6.2.1] | **hecho en F20-04**: `caja_valvula` dibuja cubre válvulas y tubo guía y los cuenta |
| P2 | Anillo de soporte de 30 mm y asiento de tapa | [R4 anexo 4 p. 109] | dibujarlos con el catálogo del fabricante de la caja |
| P3 | Las cámaras tipo 1, 2A, 2B (EMCALI) tienen forma y medidas publicadas | [R1 §6.4.5.1] | receta `build_valve_chamber` para `agua.arqueta` · `valvula`/`purga`/`aire` con `largo`, `ancho` o diámetro y `profundidad` como dato del diseño; tapa, solado, achique y escalones |
| P4 | La cámara de la ventosa o de la purga va con su válvula | [R1 pp. 40–41] | enlazar la cámara con la válvula que aloja (D11) para que `validar` diga si falta |

## 9. Fuentes citadas

| Ref. | Documento | Entidad, país | Edición o fecha | Partes leídas | URL |
|---|---|---|---|---|---|
| R1 | NDI-SE-DA-013 Criterios de diseño para redes de acueducto | EMCALI, Colombia | V5.0, 26/12/2023 | pp. 40–46 | https://www.emcali.com.co/documents/107516/125178/NDI-SE-DA-013.pdf |
| R2 | NCO-SE-DA-006 Instalación y/o reposición de hidrantes y sistemas para válvulas | EMCALI, Colombia | V2.0, 03/03/2021 | pp. 11–13 | https://www.emcali.com.co/documents/107516/125042/NCO-SE-DA-006.pdf |
| R4 | Norma técnica para diseño y construcción de sistemas de abastecimiento de agua potable, de saneamiento y pluvial | AyA, Costa Rica | La Gaceta 22/09/2017 y 24/02/2021 | anexo 4 pp. 105–109 (impresas) | https://faolex.fao.org/docs/pdf/cos208343.pdf |
| R17 | NDC-SE-AA-019 Criterios de diseño estructural | EMCALI, Colombia | V1.0, 29/09/2011 | pp. 7–10 | https://www.emcali.com.co/documents/107516/125102/NDC-SE-AA-019.pdf |

**Fuentes pendientes:** **EMCALI NCO-SE-DA-008 «Cajas para válvulas y accesorios» es la fuente clave que
falta** (no encontrada; daría las cajas de EMCALI con medidas) y los
anexos 9–14 de NDI-SE-DA-013 (planos sin texto legible); normas de Ecuador y Perú; fichas de
fabricantes de cubre válvulas y tapas (EN 124, clases de carga).
