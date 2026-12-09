# Estación de bombeo de aguas residuales (`saneamiento.bombeo`, todos los subtipos)

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| `saneamiento.bombeo` | `camara_humeda` | sin receta (P1 de [agua.bombeo](agua.bombeo.md)) | borrador, aprobado por el usuario el 09/12, tras el consejo del 01/12 (F20-08) |
| `saneamiento.bombeo` | `camara_humeda_y_seca` | sin receta | ídem |
| `saneamiento.bombeo` | `paquete_compacto` | sin receta | ídem; sin fuente de producto |
| `saneamiento.bombeo` | `pozo_eyeccion`, `estacion_impulsion` | sin receta | ídem; sin fuente leída |

> Orientación, no verificación (D20, D4). La app no dimensiona el pozo, las bombas ni los arranques
> (D4). Método: [LEEME](LEEME.md). Fuentes leídas el 01/12/2026.
>
> **Fuentes:** solo la guía de diseño de Xylem/Flygt para estaciones de aguas residuales [R1], que es
> una **fuente de fabricante** y cuyas dimensiones están en gráficas que no se pudieron leer. **Faltan
> todas las normas regionales** de bombeo de aguas residuales (RAS Título D, OS.070/OS.080 de Perú,
> CPE INEN 5, MAPAS). Lo común con el agua potable (reserva, válvulas, sala) está en
> [agua.bombeo](agua.bombeo.md), con fuentes de agua potable que **no** valen como norma de
> alcantarillado.

## 1. Qué es

Pozo húmedo que recibe el colector y bombas que impulsan el agua residual a otro colector o a la
planta. Los subtipos son los del registro; las fuentes leídas solo describen el pozo húmedo con
bombas sumergibles [R1].

## 2. Cuándo se usa y cuándo no

- **Reserva:** Flygt dice que «al menos una de las bombas es de reserva» [R1 p. 14].
- **Pozo doble:** Flygt recomienda dividir el pozo si hay más de cuatro bombas [R1 p. 10].
- **No es esta familia:** el bombeo de agua potable (`agua.bombeo`).
- **Cómo lo distingue el agente de ingesta:** «estación de bombeo de aguas residuales», «cárcamo»,
  «EBAR». Si no se sabe si el pozo es húmedo o tiene sala seca, **pregunta**.

## 3. Partes y materiales reales

| Parte | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Pozo húmedo | sin material en la fuente leída | chaflanes en vez de esquinas de 90° | [R1 p. 10] |
| Entrada | tramo recto de 5 diámetros antes del pozo | — | [R1 p. 9] |

## 4. Rangos habituales

| Medida | Según la fuente | Fuente |
|---|---|---|
| Dimensiones del pozo | de una gráfica válida hasta 4 bombas (±10 %); **sin dato**: la gráfica no se pudo leer | [R1 p. 12] |

**El diseñador lo declara; la app no lo usa:** volumen útil (V = T·Q/4 con T = 3600 / arranques por
hora), caudales y alturas [R1].

## 5. Cómo se construye

Sin fuente de obra leída.

## 6. Qué datos debe traer el diseño

Los del registro: `diametro` o `largo` y `ancho`, `profundidad`, `numero_bombas`, `tipo_bomba`,
`potencia_unitaria`, `caudal_bombeo`, `altura_manometrica`. Sin receta, no se dibuja nada.

## 7. Medidas de la receta: clase y origen

Sin receta, y la cadena demo no tiene ningún `saneamiento.bombeo` (F20-08).

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia | Fuente | Propuesta |
|---|---|---|---|
| P1 | Sin receta de pozo húmedo | [R1] | la misma receta que el pozo húmedo de agua potable con chaflanes y entrada recta, cuando haya norma regional leída |
| P2 | Sin norma regional | — | leer RAS Título D, OS.070/OS.080, CPE INEN 5 y MAPAS |

## 9. Fuentes citadas

| Ref. | Documento | Entidad, país | Edición o fecha | Partes leídas | URL |
|---|---|---|---|---|---|
| R1 | «Recomendaciones de diseño para estaciones de bombeo de aguas residuales que empleen bombas Flygt de grandes capacidades» | Xylem/Flygt (fabricante) | sin fecha en la copia | pp. 9–14 (texto; las gráficas no se leyeron) | https://prod.xylem.com/siteassets/brand/flygt/brochures/rec-diseno-para-bombas-de-grandes-lar-es-web.pdf |

**Fuentes pendientes:** todas las normas regionales de bombeo de aguas residuales.
