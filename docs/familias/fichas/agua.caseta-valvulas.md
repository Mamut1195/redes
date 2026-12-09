# Casetas y cajas de válvulas de tanques y estaciones de bombeo (tema)

| Clave del registro | Qué cubre | Receta | Estado |
|---|---|---|---|
| `agua.arqueta` · `valvula` | caja o caseta de las válvulas de entrada, salida, desagüe y by-pass de un tanque, y del múltiple de impulsión de un bombeo | sin receta | borrador, aprobado por el usuario el 09/12, tras el consejo del 01/12 (F20-08) |
| `agua.tanque` | la caseta forma parte del reservorio en la guía de OPS/CEPIS; en el plan es su propio nodo unido al tanque, no un componente (consejo del 01/12, Q1) | sin receta | ídem |
| `saneamiento.bombeo` · `estacion_impulsion` | estación con cámara de válvulas | sin receta | ídem |

Las cajas de válvulas de la red (cubre válvulas y cámaras de la conducción) están en
[agua.arqueta](agua.arqueta.md); esta ficha solo añade las del tanque y del bombeo.

> **Consejo del 01/12 sobre F20-08 (Q1, ratificado por el usuario el 09/12):** la caseta o cámara de válvulas
> de un tanque es **su propio nodo** del plan, `agua.arqueta` · `valvula` o `agua.camara`, unido al
> tanque por sus tramos; no es un componente del tanque, que solo la referencia en su ficha.
>
> Orientación, no verificación (D20, D4). Método: [LEEME](LEEME.md). Referencias [R#] en §9 (las de
> [agua.tanque](agua.tanque.md) y [agua.bombeo](agua.bombeo.md)).
>
> **Fuentes:** OS.030 (copia de terceros, sin verificar), RAS 2010 Título B (edición anterior; Res.
> 0330/2017 no leída), OPS/CEPIS (apoyados 2004, bombeo 2005) y MAPAS (tanques, 2007). **Faltan**
> Ecuador, la OS.040 y fuentes de producto (válvulas, tapas).

## 1. Qué es

Recinto que aloja las válvulas y medidores del tanque o del bombeo para operarlos y mantenerlos. La
OS.030 dice que las válvulas y dispositivos de medición deben estar «alojadas en casetas que
permitan realizar las labores de operación y mantenimiento» [R1 §3.5]. La guía de reservorios
apoyados divide el reservorio en el depósito y la «caseta de válvulas», con las válvulas de ingreso,
salida, limpia y by-pass [R3 cap. III, pp. 27–33]. MAPAS aloja la fontanería de entrada y salida en
«trincheras» [R5 I.5.2, p. 21].

## 2. Cuándo se usa y cuándo no

- **Tanque:** válvula de interrupción en entrada, salida y desagüe [R1 §5.2]. El RAS pide válvula
  reductora o de flujo anular en entradas de alta presión, mariposas con cheque en salida y desagüe,
  ventosa aguas abajo de la válvula de salida y válvula de muestreo [R2 B.9.6.6, p. 404]. El rebose
  no lleva válvula [R4 §4.6.5].
- **Bombeo:** retención y compuerta a la salida de cada bomba [R2b §3.10.2, p. 38]; ver
  [agua.bombeo](agua.bombeo.md).
- **Cómo lo distingue el agente de ingesta:** «caseta de válvulas», «cámara de válvulas», «caja de
  válvulas del reservorio», «trinchera». Se declara como su propio nodo, `agua.arqueta` · `valvula`
  o `agua.camara`, unido al tanque (consejo del 01/12, Q1); si la entrega la dibuja dentro del
  tanque, la declara igual como nodo aparte y, si duda de cuál, **pregunta**.

## 3. Partes y materiales reales

| Parte | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Muros | el RAS dice «mampostería de ladrillo, de concreto reforzado» | rectangulares, cuadradas o cilíndricas | [R2 B.9.7.9, pp. 408–409] |
| Losa de fondo | espesor mínimo de 0,15 m, con drenaje | — | [R2 B.9.7.9] |
| Tapa | concreto reforzado de no menos de 70 mm, o hierro gris | — | [R2 B.9.7.9] |
| Válvulas | compuerta de vástago ascendente bridada (MAPAS, fig. 1.10); mariposa con cheque (RAS) | — | [R5 I.5.2]; [R2 B.9.6.6] |

## 4. Rangos habituales

| Medida | Según la fuente | Fuente |
|---|---|---|
| Cuerpo de la válvula al piso | no menos de 0,2 m (salvo ventosas) | [R2 B.9.7.9, pp. 408–409] |
| Losa de fondo | ≥ 0,15 m | [R2 B.9.7.9] |
| Tapa de concreto | ≥ 70 mm | [R2 B.9.7.9] |

**El diseñador lo declara; la app no lo usa:** diámetros de válvulas y pérdidas de carga.

## 5. Cómo se construye

Drenaje del piso al alcantarillado [R2 B.9.7.9]. No se leyó ninguna otra fuente de obra.

## 6. Qué datos debe traer el diseño

Los de `agua.arqueta` · `valvula` ([agua.arqueta](agua.arqueta.md) §6): `largo`, `ancho`,
`profundidad`, `numero_valvulas`; las válvulas son objetos `agua.valvula` con su DN.

## 7. Medidas de la receta: clase y origen

Sin receta (`agua.arqueta` no se hornea); la cadena demo no tiene caseta de válvulas en TQ-002.

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia | Fuente | Propuesta |
|---|---|---|---|
| P1 | La caseta del reservorio no tiene subtipo propio | [R3]; [R1 §3.5] | resuelto por el consejo (01/12, Q1): nodo propio `agua.arqueta` · `valvula` o `agua.camara`, nunca componente del tanque; queda abierto si hace falta un subtipo `caseta_tanque` |
| P2 | Sin receta de caja de válvulas | [R2 B.9.7.9] | receta de caja con losa de 0,15 m y tapa de 70 mm citadas, y las válvulas del diseño dentro |

## 9. Fuentes citadas

Las de [agua.tanque](agua.tanque.md) §9 (R1 OS.030, R2 RAS Título B, R3 OPS/CEPIS apoyados, R4
OPS/CEPIS elevados, R5 MAPAS tanques) y [R2b] = [agua.bombeo](agua.bombeo.md) R2 (OPS/CEPIS/05.161).

**Fuentes pendientes:** OS.040; CPE INEN 5; catálogos de válvulas y tapas para casetas.
