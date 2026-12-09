# Unidad de desinfección (`agua.desinfeccion`, todos los subtipos)

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| `agua.desinfeccion` | `hipoclorito_sodio` | `tools/blender/build_disinfection.receta.json` | borrador, aprobado por el consejo como borrador (01/12) |
| `agua.desinfeccion` | `hipoclorito_calcio`, `cloro_gas` | sin receta (P3) | ídem |
| `agua.desinfeccion` | `electrocloracion`, `uv`, `ozono` | sin receta | ídem; sin fuente de producto |

> **Consejo del 01/12 sobre F20-06 (ratificado por el usuario el 09/12):** RAS 2010 Título C, edición anterior;
> Res. 0330/2017 no leída. Ninguna cifra de esta ficha se presenta como norma colombiana vigente.
> Estado: borrador, aprobado por el consejo como borrador (01/12); no pasa a definitiva hasta citar
> OPS/CEPIS y al menos Perú (OS.020) o Ecuador (INEN).

> Orientación, no verificación (D20, D4). Los rangos son lo que se construye según las fuentes; nunca
> son valores por defecto ni reglas, y la app no corrige el diseño con ellos. La app no calcula dosis,
> tiempos de contacto ni capacidades (D4). El tanque de contacto es otra ficha:
> [agua.tanque.contacto](agua.tanque.contacto.md). Método: [LEEME](LEEME.md). Fuentes leídas el
> 01/12/2026; referencias [R#] en §9 (las mismas de [agua.floculador](agua.floculador.md)).
>
> **Fuentes:** regionales de Colombia (RAS Título C) y Nicaragua (INAA). **Faltan Perú** (RNE OS.020),
> **Ecuador** (CPE INEN 5 Parte 9-1), **México** (MAPAS) y **cualquier fuente de producto** (bombas
> dosificadoras, tanques de solución, cloradores, generadores, lámparas UV): la bomba de la receta es
> una forma genérica.

## 1. Qué es

Equipo que dosifica el desinfectante (o irradia el agua) antes del tanque de contacto. El RAS dice que
es «obligatorio en todos los niveles de complejidad del sistema, desinfectar el agua» y que el proceso
primordial es la cloración, con el dióxido de cloro, los hipocloritos y la cloraminación; ozono y
ultravioleta son complementarios [R1 C.3.7, p. 89].

| Subtipo | Qué es | Fuente |
|---|---|---|
| `hipoclorito_sodio` | solución de hipoclorito de sodio (2,5 a 15 % de cloro activo; lo común, 10 %) dosificada con bomba | [R1 C.D.1, pp. 270–275] |
| `hipoclorito_calcio` | hipoclorito de calcio sólido disuelto en solución | [R1 C.3.7, p. 89] |
| `cloro_gas` | cloro líquido en cilindros de 68 kg, 907 kg o 1000 kg, con clorador | [R1 C.D.1, pp. 270–275]; [R2 §10.3, p. 48] |
| `electrocloracion` | generador de hipoclorito de sodio en sitio por electrólisis de salmuera | [R1 C.D.1, pp. 270–275] |
| `uv` | reactor ultravioleta; sin residual | [R1 C.3.7.1 a 3, p. 90] |
| `ozono` | generador de ozono; pide cloración secundaria | [R1 C.3.7.1 a 2, p. 90] |

## 2. Cuándo se usa y cuándo no

- **Plantas pequeñas:** el RAS no recomienda cloro gaseoso en el nivel de complejidad bajo y recomienda
  compuestos sólidos o líquidos (cal clorada, hipoclorito de calcio o de sodio) [R1 C.3.7, p. 89].
- **Cloro gas:** INAA recomienda cilindros de 68 kg para estaciones de hasta 25 kg/día y contenedores de
  1 t para capacidades mayores, con inventario para 15 días (normalmente un mes) [R2 §10.3, p. 48].
- **Tanque de contacto:** el RAS lo exige en complejidad media alta y alta y lo deja opcional en las
  demás [R1 C.3.7, p. 89]; ver [agua.tanque.contacto](agua.tanque.contacto.md).
- **Cómo lo distingue el agente de ingesta:** «hipoclorador», «dosificador de hipoclorito», «caseta de
  cloración» (la caseta es `comun.caseta` · `cloracion`), «clorador de gas», «UV». Si no dice el
  producto, pregunta.

## 3. Partes y materiales reales

| Parte (componente del despiece, D24) | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Losa de apoyo (`losa`) | sin material en las fuentes leídas | — | — |
| Tanque de solución (`tanque`) | sin material en las fuentes leídas | — | — |
| Bombas dosificadoras (`bombas`) | sin ficha de fabricante leída | hipocloradores de carga constante (INAA) | [R2 §10.6, p. 49] |
| Caseta o sala de cloración (`comun.caseta`) | paredes de hormigón, bloques o ladrillo; techo de asbesto-cemento; materiales incombustibles | ventilación forzada desde 50 kg/día de cloro, con renovación del aire en 4–5 min; almacenamiento de cloro en un local aparte | [R2 §10.4, p. 48] |
| Línea de dosificación (`linea_dosificacion`) | sin material en las fuentes leídas | — | — |

## 4. Rangos habituales

| Medida | Según la fuente | Fuente |
|---|---|---|
| Cilindros de cloro | 68 kg, 907 kg y 1000 kg; extracción ≈ 16 kg/día de un cilindro de 68 kg a 20 °C y 180 kg/día de uno de una tonelada | [R1 C.D.1, pp. 270–275] |
| Equipo de protección | carretilla o izaje de 2 t, máscaras anticloro, amoníaco para detectar fugas, extintor | [R2 §10.5, p. 49] |

**El diseñador lo declara; la app no lo usa:** dosis, concentración de la solución, caudal de
dosificación, tiempo de contacto (INAA recomienda 30 min hasta el primer consumidor, 10 min como
mínimo en situaciones adversas) y residual de 0,2–0,5 mg/L en los puntos más alejados [R2 §10.8,
p. 49]; valores C·t del RAS [R1 C.3.7.3, p. 94].

## 5. Cómo se construye

- Sala de cloración lo más cerca posible del punto de aplicación, con acceso para camiones o
  carretillas, preferiblemente en un edificio independiente, sin sol directo sobre los cilindros
  [R2 §10.4, p. 48].
- Aplicación en el punto de mayor turbulencia; en estaciones de bombeo, después de la válvula de
  retención, con bomba reforzadora [R2 §10.7, p. 49].

## 6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Losa: largo, ancho, espesor, material | `largo`, `ancho`, `espesor_losa`, `material` | sí | sin pieza |
| Tanque de solución: diámetro, altura, material | `diametro_tanque`, `altura_tanque`, `material_tanque` | sí | sin pieza (la app no lo dimensiona por su capacidad) |
| Número de bombas | `numero_bombas` | sí | sin pieza |
| Dosis, caudal de dosificación, tiempo de contacto | `dosis_diseno`, `caudal_dosificacion`, `tiempo_contacto` | no | `—`; la app no los calcula |

## 7. Medidas de la receta: clase y origen

**`build_disinfection`** (hipoclorito de sodio):

| Parámetro de la receta | `desde` hoy | Clase | Valor de la receta | ¿Cae en lo que se construye? | Fuente |
|---|---|---|---|---|---|
| `length_m`, `width_m`, `slab_thickness_m`, `slab_material`, `tank_diameter_m`, `tank_height_m`, `tank_material`, `pump_count`, `connections` | atributo, conexiones | dato del diseño | — | — | — |
| `pump_length_m`, `pump_width_m`, `pump_height_m` | forma | forma de catálogo | 0,40 / 0,30 / 0,35 m | sin fuente (bomba genérica) | — |
| `pump_material` | `sin_dato` (F20-06; antes PVC) | forma de catálogo | `—` | sin fuente | — |
| `clearance_m` | forma | adaptable al sitio | 0,20 m | sin fuente | — |
| `segments` | forma | resolución de la malla | 32 | — | — |

**Despiece** (D24): `losa` (volumen), `tanque`, `bombas` (piezas; el material de las bombas `—`),
`linea_dosificacion` `—` con su motivo.

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia | Fuente | Propuesta |
|---|---|---|---|
| P1 | La bomba dosificadora es genérica | — | forma de catálogo cuando la skill `redes-catalogo` lea la ficha de un fabricante (D22) |
| P2 | La sala de cloración y el almacén separado no son parte de la unidad | [R2 §10.4] | enlazar la unidad con su `comun.caseta` · `cloracion` |
| P3 | Cloro gas e hipoclorito de calcio sin receta | [R1 C.D.1]; [R2 §10.3] | recetas con cilindros (68 kg, 907 kg) y clorador, o tanque de disolución |

## 9. Fuentes citadas

| Ref. | Documento | Entidad, país | Edición o fecha | Partes leídas | URL |
|---|---|---|---|---|---|
| R1 | Reglamento Técnico del Sector de Agua Potable y Saneamiento Básico, Título C «Sistemas de potabilización» | Ministerio de Vivienda, Ciudad y Territorio, Colombia | 2010 (PDF de diciembre de 2013) | C.3.7 (pp. 89–94) y ficha C.D.1 (pp. 270–275) | https://www.minvivienda.gov.co/sites/default/files/documentos/titulo-c-dic-4-2013.pdf |
| R2 | Normas técnicas para el diseño de abastecimiento y potabilización del agua | INAA, Nicaragua | sin fecha en la copia leída | cap. 10, §10.3–10.8 (páginas 48–49 del PDF, OCR) | https://faolex.fao.org/docs/pdf/nic23129.pdf |

**Fuentes pendientes:** las de [agua.floculador](agua.floculador.md) §9 y fichas de bombas
dosificadoras, tanques de solución, cloradores y generadores de hipoclorito.
