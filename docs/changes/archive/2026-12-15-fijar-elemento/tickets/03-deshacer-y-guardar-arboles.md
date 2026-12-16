# 03: Deshacer y guardar con los árboles fijados

**Qué construir:** deshacer un `asignar_elemento` devuelve el proyecto entero: el nodo a su
referencia anterior, el árbol que se quitó vuelve, el que se puso sale y la entrada del journal
desaparece; rehacer lo vuelve a poner. La sesión con historial (la de la app) gana la variante con
capas. Al guardar, las copias de un árbol que ya no está en el proyecto salen de la carpeta de copias,
salvo las que cita el rescate de al lado (D148) o otro árbol que comparte carpeta; con un rescate
ilegible no se borra ninguna. Las propiedades de proyecto cubren el `op` nuevo. Zona sensible
(`undo`, `project_io`).

**Bloqueado por:** 02

**Modo:** AFK

**Tamaño:** M

**Cubre:** CA-02, CA-12, CA-13, CA-17

**Dimensiones:** DAT, FIA, ARQ, PRU

**Toca:** `undo` (`Change`), `session` (`Sesion` con capas), `project_io` (copias huérfanas y lo que
cita el rescate), `api`; pruebas `tests/undo.rs` (su comando «el que manda la app» pasa a
`asignar_elemento`, listado en la spec) y `tests/propiedades_proyecto.rs` (casos del `op` nuevo,
listado).

## Criterios de aceptación
- [ ] CA-02 (núcleo): en una sesión con historial, aplicar el `op`, deshacer y guardar da el mismo
      `.redes` byte a byte que antes de aplicarlo (con `MemoryStorage`); rehacer vuelve a `@1.1` con
      su árbol y su entrada.
- [ ] CA-12: tras pasar VL-111 y VL-112 y guardar, la carpeta de copias de `@1.0` ya no está; una
      carpeta que cita el rescate o otro árbol se queda; con rescate ilegible no se borra nada.
- [ ] CA-13 (núcleo): el proyecto guardado tras el `op`, copiado a otra carpeta de `MemoryStorage` y
      abierto sin capas, tiene el árbol de `@1.1` con sus copias sanas y las mismas cantidades.
- [ ] CA-17: `guardar-abrir-identidad` y `comando-fallido-intacto` corren con casos del `op` por
      código, por familia y rechazados, y se cumplen.
- [ ] DAT: el paso de deshacer guarda solo los árboles que cambiaron (no el proyecto entero); su
      memoria estimada lo cuenta.
- [ ] FIA: un fallo al borrar una copia huérfana no deja el `.redes` a medias (se borra después de
      escribirlo) y no se traga el error (regla `error-tragado`).
- [ ] ARQ: borrar va por `Storage`; guardias en verde.

## Pruebas (TDD)
Primero la prueba de deshacer que compara el proyecto entero serializado (hoy falla: el paso no
guarda `elementos`) y la de la copia huérfana tras guardar; después el cambio.

## Mutaciones (`scripts/mutar.ps1 -Solo`)
- No escribir los árboles en el lado «antes» del paso.
- Borrar copias aunque las cite el rescate.
- Borrar copias con rescate ilegible.
- Borrar antes de escribir el `.redes`.
Cero sobrevivientes.

## Documentos
Ninguno propio; el 08 recoge el comportamiento en docs/02.
