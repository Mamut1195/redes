# Aforador (`comun.aforador`, canaleta Parshall)

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| `comun.aforador` | `parshall`, función **aforo** o **mezcla** | `tools/blender/build_parshall_flume.receta.json` | borrador, aprobado por el consejo como borrador (01/12); ficha mínima escrita para dejar la función de mezcla (Q1 del consejo sobre F20-06) |
| `comun.aforador` | demás subtipos | según el registro | sin ficha |

> **Consejo del 01/12 sobre F20-08 (Q3, ratificado por el usuario el 09/12):** la función de la canaleta es el
> atributo opcional de diseño `funcion` (`aforo` o `mezcla`). Sin él el inspector muestra
> «función —»; la función nunca se deduce de la posición de la unidad en la cadena ni crea un valor
> por defecto en la receta, que no la lee.

> **Consejo del 01/12 sobre F20-06 (ratificado por el usuario el 09/12):** RAS 2010 Título C, edición anterior;
> Res. 0330/2017 no leída. Ninguna cifra de esta ficha se presenta como norma colombiana vigente.
> Estado: borrador, aprobado por el consejo como borrador (01/12); no pasa a definitiva hasta citar
> OPS/CEPIS y al menos Perú (OS.020) o Ecuador (INEN).

> Orientación, no verificación (D20, D4). La app no calcula el caudal de la canaleta ni elige su
> fila de la tabla: el diseño la declara. Método: [LEEME](LEEME.md). Referencias [R#] en §9 (las de
> [agua.mezcla](agua.mezcla.md)).
>
> **Fuentes:** solo las de la mezcla rápida (RAS Título C 2010 e INAA). **Falta** la tabla normalizada
> de dimensiones de la canaleta (ISO 9826 o un manual regional) y toda fuente de producto
> (canaletas prefabricadas).

## 1. Qué es

Canal con una sección convergente, una garganta y una divergente que mide el caudal por el nivel
aguas arriba. En la planta de potabilización la misma canaleta es también el **mezclador rápido**:
el RAS la admite para generar el resalto «siempre y cuando no trabaje ahogado» [R1 C.C.2 1 a,
p. 219], e INAA la prefiere porque además mide el caudal de entrada [R2 §9.2.4.2 B, p. 35].

| Función | Qué hace | Fuente |
|---|---|---|
| aforo | mide el caudal de llegada con las reglas de nivel | [R1 C.C.2 operación f, p. 221] |
| **mezcla** | el resalto en la garganta dispersa el coagulante | [R1 C.C.2 1 a, p. 219]; [R2 §9.2.4.2 B, p. 35] |

## 2. Cuándo se usa y cuándo no

- **Una sola familia** (consejo del 01/12, Q1): la Parshall que mezcla sigue siendo `comun.aforador` ·
  `parshall`; no hay familia ni objeto `agua.mezcla` duplicado. La ficha de la mezcla la cubre en
  [agua.mezcla](agua.mezcla.md) §2.
- **Cómo lo distingue el agente de ingesta:** «Parshall», «canaleta de aforo», «medidor de caudal»;
  si además se dosifica el coagulante en su garganta, la función es mezcla y la declara con `funcion: mezcla`; si la entrega no lo dice, no la declara (el inspector muestra «función —») o pregunta.

## 3. Partes y materiales reales

| Parte (componente del despiece, D24) | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Losa y muros (`losa_fondo`, `muros`) | sin material en las fuentes leídas (el diseño lo declara) | — | — |
| Reglas de nivel (`limnimetro`) | dos reglas fijas niveladas en los puntos de medición | pozo de medición | [R1 C.C.2 operación f, p. 221] |
| Canal de llegada (`canal_llegada`) | sin fuente leída | — | — |

## 4. Rangos habituales

| Medida | Según la fuente | Fuente |
|---|---|---|
| Tabla de dimensiones (W, F, D, C, B, G, E, N, K) | **sin dato**: no se leyó la tabla normalizada en ninguna fuente | — |
| Relación Ha/W como mezclador | el RAS dice 0,4 a 0,8 | [R1 C.C.2 1 a, p. 220] |

**El diseñador lo declara; la app no lo usa:** fila de la tabla, caudal, número de Froude, gradiente
y tiempo de mezcla ([agua.mezcla](agua.mezcla.md) §4).

## 5. Cómo se construye

Sin fuente de obra leída para la canaleta. Como mezclador, el resalto debe producirse en la garganta
sin que trabaje ahogada [R1 C.C.2 1 a, p. 219].

## 6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Fila de la tabla | `ancho_garganta`, `longitud_garganta`, `ancho_entrada`, `ancho_salida`, `longitud_convergente`, `longitud_divergente`, `altura_muro`, `depresion_garganta`, `desnivel_salida` | sí | sin pieza; la app no la deduce de la garganta |
| Espesor de muros y material | `espesor_pared`, `material` | sí | sin pieza |
| Función (aforo o mezcla) | `funcion` (`aforo` o `mezcla`, opcional; consejo del 01/12 sobre F20-08, Q3) | no | el inspector muestra «función —»; la app nunca la deduce de la posición de la unidad en la cadena y ninguna receta la lee |

## 7. Medidas de la receta: clase y origen

| Parámetro de la receta | `desde` hoy | Clase | Valor de la receta | ¿Cae en lo que se construye? | Fuente |
|---|---|---|---|---|---|
| `throat_width_m` … `outlet_drop_m`, `wall_thickness_m`, `body_material`, `connections` | atributo, conexiones | dato del diseño | — | — | — |
| `floor_thickness_m` | forma | adaptable al sitio | 0,25 m | sin fuente (ámbar) | — |

**Despiece** (D24): `losa_fondo`, `muros` (volumen); `canal_llegada` y `limnimetro` como `—` con su
motivo.

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia | Fuente | Propuesta |
|---|---|---|---|
| P1 | El inspector y el despiece no dicen si la canaleta mide o mezcla | consejo del 01/12 (Q1) | **hecho** (consejo del 01/12 sobre F20-08, Q3): atributo opcional `funcion` en el registro y fila «función» en el inspector (`—` si el diseño no la declara); el despiece no cambia |
| P2 | La tabla normalizada no tiene fuente leída | — | leer ISO 9826 o un manual regional y citarla en la ficha (la receta sigue leyendo la fila del diseño) |

## 9. Fuentes citadas

Las de [agua.mezcla](agua.mezcla.md) §9: [R1] RAS 2010 Título C (Colombia, edición anterior), ficha
C.C.2; [R2] INAA (Nicaragua), §9.2.4.2.

**Fuentes pendientes:** tabla normalizada de la canaleta Parshall; Perú (OS.020); Ecuador (INEN);
OPS/CEPIS; catálogos de canaletas prefabricadas.
