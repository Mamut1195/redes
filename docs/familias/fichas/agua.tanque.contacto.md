# Tanque de contacto de cloro (`agua.tanque` · `contacto`)

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| `agua.tanque` | `contacto` | `tools/blender/build_plant_contact_tank.receta.json` | borrador, aprobado por el consejo como borrador (01/12) |

> **Consejo del 01/12 sobre F20-06 (ratificado por el usuario el 09/12):** RAS 2010 Título C, edición anterior;
> Res. 0330/2017 no leída. Ninguna cifra de esta ficha se presenta como norma colombiana vigente.
> Estado: borrador, aprobado por el consejo como borrador (01/12); no pasa a definitiva hasta citar
> OPS/CEPIS y al menos Perú (OS.020) o Ecuador (INEN).

> Orientación, no verificación (D20, D4). Los rangos son lo que se construye según las fuentes; nunca
> son valores por defecto ni reglas, y la app no corrige el diseño con ellos. La app no calcula el
> tiempo de contacto ni el volumen (D4). Método: [LEEME](LEEME.md). Fuentes leídas el 01/12/2026;
> referencias [R#] en §9 (las mismas de [agua.desinfeccion](agua.desinfeccion.md)).
>
> **Fuentes:** regionales de Colombia (RAS Título C) y Nicaragua (INAA), que piden el tanque pero
> **no dan su geometría** (bafles, pasos, espesores). **Faltan Perú** (RNE OS.020), **Ecuador** (CPE
> INEN 5 Parte 9-1), **México** (MAPAS) y el manual OPS/CEPIS de diseño. Sin fuente de producto.

## 1. Qué es

Tanque, normalmente con bafles que alargan el recorrido del agua, donde el cloro dosificado actúa el
tiempo necesario antes de que el agua llegue al primer usuario. El RAS dice que «El tanque debe
proporcionar el tiempo necesario que garantice la desinfección del agua» [R1 C.3.7, p. 89]; INAA, que
«debe diseñarse tanques de contacto que garanticen el tiempo mínimo» [R2 §10.8, p. 49].

## 2. Cuándo se usa y cuándo no

- **Obligatorio u opcional:** el RAS lo exige en los niveles de complejidad media alta y alta y lo
  deja opcional en los demás [R1 C.3.7, p. 89]. INAA lo pide «en caso de ser necesario» para cumplir el
  tiempo de contacto [R2 §10.8, p. 49].
- **No es este subtipo:** el tanque de almacenamiento (otros subtipos de `agua.tanque`): el agua del
  lavado de filtros puede tomarse «del final del tanque de contacto con cloro o del tanque de
  distribución» [R1 C.Fi.1, p. 255], así que son dos estructuras distintas, aunque en plantas pequeñas
  el tanque de almacenamiento puede dar el contacto (el plan lo dice).
- **Cómo lo distingue el agente de ingesta:** «tanque de contacto», «cámara de contacto de cloro»,
  «laberinto de cloración». Si el plano solo muestra un tanque, pregunta si es de contacto.

## 3. Partes y materiales reales

| Parte (componente del despiece, D24) | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Losa y muros (`losa_fondo`, `muros`) | sin material en las fuentes leídas | — | — |
| Bafles (`bafles`) | sin material en las fuentes leídas | — | — |

## 4. Rangos habituales

Ninguna fuente leída da la geometría del tanque de contacto (número o espesor de bafles, paso en sus
extremos, relación largo / ancho del recorrido).

**El diseñador lo declara; la app no lo usa:** tiempo de contacto (INAA: 30 min recomendados,
10 min como mínimo en situaciones adversas) y residual de 0,2–0,5 mg/L [R2 §10.8, p. 49]; valores
C·t del RAS [R1 C.3.7.3, p. 94].

## 5. Cómo se construye

Sin fuente leída en esta ronda.

## 6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Largo, ancho y altura útil interiores | `largo`, `ancho`, `altura_util` | sí | sin pieza |
| Número de bafles | `numero_bafles` | sí | sin pieza |
| Espesor de muros y material | `espesor_pared`, `material` | sí | sin pieza |
| Tiempo de contacto | `tiempo_contacto` (si el registro lo trae) | no | `—`; la app no lo calcula |

## 7. Medidas de la receta: clase y origen

**`build_plant_contact_tank`**:

| Parámetro de la receta | `desde` hoy | Clase | Valor de la receta | ¿Cae en lo que se construye? | Fuente |
|---|---|---|---|---|---|
| `length_m`, `width_m`, `height_m`, `baffle_count`, `wall_thickness_m`, `body_material`, `connections` | atributo, conexiones | dato del diseño | — | — | — |
| `baffle_thickness_m` | forma | adaptable al sitio | 0,15 m | sin fuente | — |
| `baffle_gap_m` | forma | adaptable al sitio | 0,60 m | sin fuente | — |
| `floor_thickness_m` | forma | adaptable al sitio | 0,25 m | sin fuente | — |

**Despiece** (D24): `losa_fondo`, `muros`, `bafles` (volumen; los bafles, del material del cuerpo).

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia | Fuente | Propuesta |
|---|---|---|---|
| P1 | Ninguna medida de los bafles tiene fuente | — | buscar el manual OPS/CEPIS (desinfección) y la OS.020; hasta entonces, ámbar |
| P2 | El paso en el extremo de cada bafle es dato del diseño | — | atributo opcional, como `paso_pantalla` del floculador |

## 9. Fuentes citadas

| Ref. | Documento | Entidad, país | Edición o fecha | Partes leídas | URL |
|---|---|---|---|---|---|
| R1 | Reglamento Técnico del Sector de Agua Potable y Saneamiento Básico, Título C «Sistemas de potabilización» | Ministerio de Vivienda, Ciudad y Territorio, Colombia | 2010 (PDF de diciembre de 2013) | C.3.7 (pp. 89–94), C.Fi.1 (p. 255) | https://www.minvivienda.gov.co/sites/default/files/documentos/titulo-c-dic-4-2013.pdf |
| R2 | Normas técnicas para el diseño de abastecimiento y potabilización del agua | INAA, Nicaragua | sin fecha en la copia leída | §10.8 (página 49 del PDF, OCR) | https://faolex.fao.org/docs/pdf/nic23129.pdf |

**Fuentes pendientes:** las de [agua.floculador](agua.floculador.md) §9.
