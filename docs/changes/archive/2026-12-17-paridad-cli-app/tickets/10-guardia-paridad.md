# 10: Guardia PARIDAD

**Qué construir:** una tabla de paridad en la app (solo pruebas) que da a cada acción pulsable y a
cada valor con clave del inspector su camino en la CLI: un `op`, una orden de `redes esquema` con la
clave de la fila de la ficha o el puntero JSON del dato, «presentación» con su motivo, o «decidido»
con la decisión que lo deja fuera (deshacer y rehacer, docs/25 §2.2). Cuatro pruebas la hacen
cumplir: toda acción y todo dato tienen fila; todo camino existe; todo dato coincide, texto a texto,
con lo que da su orden sobre el mismo proyecto; todo `op` tiene orden propia. Ninguna fila queda
«pendiente». La guardia entra al mapa de determinismo con su violación sembrada.

**Bloqueado por:** 05, 06, 07, 08, 09

**Modo:** AFK

**Tamaño:** L

**Cubre:** CA-22, CA-23, CA-24, CA-25

**Dimensiones:** ARQ, PRU, UX

**Toca:** app: módulo de pruebas de paridad (tabla y cuatro pruebas), apoyado en lo que ya enumera la
app (`ribbon::actions()`, sus desplegables, `--tree`) y en el ayudante que ya corre el binario
`redes` en `cli_equals_app`. docs/fabrica/determinismo.md (fila nueva y violación sembrada).

## Criterios de aceptación
- [ ] CA-22: cada clave pulsable de la cinta (cada desplegable abierto) y del `--tree` de los estados
      de referencia (sin selección; VL-111; TB-112; un accesorio con catálogo; un aforador; cada pestaña
      abierta; la capa Densidad encendida) tiene fila, incluidas `cinta-halo` y `btn-acercar`; una
      prueba de la guardia con un botón de clave nueva sin fila la ve fallar.
- [ ] CA-23: cada `op` citado está en `COMMAND_SPECS`; cada orden, en los `comandos` de `redes esquema`
      (binario real, una corrida); cada «decidido» cita una D# de docs/22 o un apartado de docs/25 que
      existe; cada «presentación» trae motivo; cada `op` tiene orden propia (ninguno «solo lote»).
- [ ] CA-24: en esos estados, cada valor con clave del inspector tiene fila con orden y clave o
      puntero, y el texto de la orden sobre el mismo `.redes` es igual carácter a carácter al del
      inspector; ninguna fila marcada pendiente.
- [ ] CA-25: las capturas del 01 iguales píxel a píxel con el binario de este ticket.
- [ ] ARQ: determinismo.md gana la fila «un botón o un dato de la app sin camino en la CLI» (nivel
      prueba, check, activo) y su violación sembrada (clave, prueba que falló, línea del fallo),
      retirada del árbol.
- [ ] PRU: la guardia corre en `check` y su tiempo queda anotado (una sola corrida de `redes esquema`).

## Pruebas (TDD)
Primero la prueba de la guardia sobre sí misma (botón sin fila → falla); luego la tabla con las 102
filas de la auditoría más lo de Vista de cerca, cada fallo resuelto con su fila o con su orden.

## Mutaciones (`scripts/mutar.ps1 -Solo`)
- La guardia salta una clave del `--tree`.
- «Presentación» sin motivo pasa.
- La comparación de textos ignora espacios o mayúsculas.
Cero sobrevivientes.

## Captura
Sí: las del 01, rehechas, con su `.commit`.

## Documentos
docs/fabrica/determinismo.md (mapa y violaciones sembradas).
