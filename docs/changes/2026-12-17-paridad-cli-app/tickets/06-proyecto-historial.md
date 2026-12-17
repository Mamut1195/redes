# 06: `proyecto historial`: el journal en el sobre

**Qué construir:** `redes proyecto historial [--codigo X] [--limite N]` lista las entradas del journal,
la más nueva primero: `revision`, `cuando`, `usuario` (`null` si el journal no lo anotó, D2), `op` y
el `comando` completo tal como lo guarda el journal, con `total` y `truncado`. Con `--codigo` da las
mismas entradas que la sección «Historial» del inspector para ese objeto, también de un objeto que ya
no está en el proyecto. El `comando` se pega en un lote `redes.comandos/1` y `aplicar --comandos` lo
acepta. Es de solo lectura: corre sin cerrojo y no guarda.

**Bloqueado por:** 02

**Modo:** AFK

**Tamaño:** M

**Cubre:** CA-12, CA-13, CA-14, CA-26, CA-27

**Dimensiones:** DAT, SEG, ARQ, PRU

**Toca:** CLI: suborden `historial` de `proyecto` en un módulo propio, su `command_id`, y la lista de
órdenes que escriben archivos (nota del progress: hoy toda suborden de `proyecto` salvo `info` y
`aprobar` cuenta como escritora; `historial` entra como de solo lectura). El golden. Prueba nueva con
el binario real; comparación con el inspector en la app.

## Criterios de aceptación
- [ ] CA-12: sobre una copia de la cadena donde se aprobó, observó, cerró una observación y se fijó un
      elemento, cada entrada trae `revision`, `cuando`, `usuario` (`null` si no se anotó), `op` y
      `comando`, la más nueva primero, con `total`; `--limite 2` → dos y `truncado:true`; `--limite 0`
      o negativo → `E_ARG_INVALID`, código 2.
- [ ] CA-13: `--codigo VL-111` da las mismas entradas y orden que el «Historial» del inspector (con el
      tope del inspector, Dudas 2 del plan); un objeto sin cambios → lista vacía y `ok:true`; un código
      borrado del proyecto pero citado en el journal lista sus entradas.
- [ ] CA-14: el `comando` de la entrada `asignar_elemento`, pegado en un lote y aplicado sobre otra
      copia sin fijar, deja VL-111 con la misma referencia y huella que `biblioteca fijar`.
- [ ] CA-26 (parte): el golden gana `proyecto historial` y sus opciones; `ok:false` ⇔ salida ≠ 0.
- [ ] CA-27 (parte): `.redes` idéntico (revisión y journal); en carpeta de solo lectura `ok:true` con
      `W_SIN_CERROJO`.
- [ ] SEG: el usuario solo sale si el journal lo trae (D2, D43); rutas citadas en un comando se
      emiten como texto, nunca se abren.
- [ ] DAT: ninguna orden de lectura cambia revisión ni journal.

## Pruebas (TDD)
Primero CA-12 y CA-13 en rojo con el binario real; luego CA-14 (ida y vuelta por el lote); luego la
comparación con el inspector en la app.

## Mutaciones (`scripts/mutar.ps1 -Solo`)
- El orden deja de ser el más nuevo primero.
- `truncado` es siempre `false`.
- `--limite 0` se acepta.
- `historial` vuelve a contar como orden que escribe (falla con el `.redes` en solo lectura).
Cero sobrevivientes.

## Captura
No.

## Documentos
docs/04 (`proyecto historial`; la guía que pide copiar entradas del journal a un lote nombra la orden).
