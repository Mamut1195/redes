# 02: El `op` `asignar_elemento` por el canal (expandir)

**Qué construir:** la lista cerrada de `Comando` gana `asignar_elemento` (D136) con los campos de la
spec (`elemento`, `codigos`, `familia`, `subtipo`, `huella`) y su fila en la tabla que publica `redes
esquema`. Se aplica por el canal con las capas que da quien llama: comprueba objetivos (códigos o
familia y subtipo, nunca los dos ni ninguno; todos los códigos existen), fija con el ticket 01, y
solo entonces cambia el proyecto de una vez: árbol nuevo en el proyecto, referencia pedida y
completa en cada nodo, parámetros y fuente conservados, árboles que ya no usa ningún nodo fuera, y
una sola entrada del journal con la referencia completa (con la capa que ganó), la huella y los
códigos canónicos si se pidió por código. Si la petición trae huella y no coincide con la del
manifiesto leído, se rechaza. Si ningún nodo cambia, no hay entrada ni sube la revisión. Esa entrada,
copiada a otro proyecto con la misma capa, fija lo mismo. `asignar_modelo` sigue (expandir): en esta
rama la lista tiene 18 `op` hasta el ticket 06.

**Bloqueado por:** 01

**Modo:** AFK

**Tamaño:** L

**Cubre:** CA-01, CA-05, CA-06, CA-07, CA-08, CA-11, CA-12

**Dimensiones:** ARQ, SEG, DAT, FIA, ING, PRU

**Toca:** `base` (`Comando`, `COMMAND_SPECS`, lista de variantes de sus pruebas), `session` (rama
nueva en el canal, `Efecto` con referencia y huella), `library_pin`, `api`, golden de `redes esquema`
(solo la fila del `op` nuevo).

## Criterios de aceptación
- [ ] CA-01 (núcleo): sobre un proyecto en memoria con VL-111 en `@1.0` (parámetros y fuente) y capas
      con `@1.0` y `@1.1`, aplicar el `op` por código deja VL-111 en `@1.1` con los mismos
      parámetros y fuente, el árbol de `@1.1` con capa, versión y huella de cada nivel y sus copias
      pendientes, la revisión +1 y una sola entrada nueva con referencia completa, huella y VL-111.
- [ ] CA-05 (núcleo): la entrada del journal, aplicada a otro proyecto con la misma capa, deja la
      misma referencia y huella; con los bytes del manifiesto cambiados, rechazo con las dos huellas
      en el mensaje y el proyecto idéntico.
- [ ] CA-06 (núcleo): por familia, tres válvulas cambian, el árbol se arma una vez y la entrada no
      lleva lista de códigos.
- [ ] CA-07 y CA-08 (núcleo): cada petición inválida de la spec deja el proyecto idéntico
      (serialización igual, journal y revisión iguales); con varios códigos y uno inexistente,
      ninguno cambia.
- [ ] CA-11: la referencia que el nodo ya tiene → `Efecto` con cero nodos, sin entrada ni revisión.
- [ ] CA-12 (en memoria): pasar VL-111 deja el árbol de `@1.0` (VL-112 lo usa); pasar luego VL-112
      lo quita del proyecto en el mismo paso.
- [ ] Sin capas, solo una referencia con capa ya fijada en el proyecto se acepta.
- [ ] ARQ: la tabla y la lista de variantes van en el mismo orden (prueba existente); el golden de
      `redes esquema` cambia solo en la fila nueva.
- [ ] DAT: todo nodo con referencia tiene su árbol y ningún árbol queda sin nodo tras el paso
      (afirmado en las pruebas).
- [ ] ING: el `op` no escribe ningún dato numérico del nodo (sus `datos` quedan iguales).

## Pruebas (TDD)
En `session/tests.rs` (y las de `library_pin`), con `FuentesMemoria`: primero CA-11, CA-12 y los
rechazos (fallan sin el `op`), después CA-01, CA-05, CA-06. Golden con `cargo insta` revisando el
diff.

## Mutaciones (`scripts/mutar.ps1 -Solo`)
- Quitar el rechazo por huella distinta.
- Hacer `commit` aunque no cambie ningún nodo.
- No quitar los árboles huérfanos.
- Escribir en el journal la referencia pedida en vez de la completa.
Cero sobrevivientes.

## Documentos
docs/22: anotar en D136 que el `op` entró (forma del `op` de la spec). El resto, en el 08.
