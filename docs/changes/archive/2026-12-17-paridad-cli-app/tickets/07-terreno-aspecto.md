# 07: `terreno aspecto`: leer y cambiar el aspecto del terreno

**Qué construir:** `redes terreno aspecto` sin opciones devuelve el aspecto vigente completo (cada
ajuste con el nombre de `vista_terreno` y su valor, también los por omisión; las cotas de la rampa
como número o `auto`) y lo que dice la leyenda de la capa Densidad (umbral y triángulos que lo
superan), sin tocar el proyecto. Con opciones (`--curvas si`, `--rampa grises`, `--luz-azimut 315`…)
arma el aspecto completo cambiando solo lo pedido y, si difiere del vigente, aplica un único
`aspecto_terreno` por el canal y la CLI guarda en su `save`; si nada cambia, `cambiado:false` y no
guarda. Lo inválido se rechaza en el borde con los rangos con que el núcleo sanea un `vista_terreno`
(Dudas 3 del plan). No es un `op` nuevo.

**Bloqueado por:** Ninguno (en serie se recomienda tras el 06)

**Modo:** AFK

**Tamaño:** M

**Cubre:** CA-15, CA-16, CA-17, CA-26, CA-27

**Dimensiones:** DAT, SEG, ARQ, UX, PRU

**Toca:** CLI: grupo nuevo `terreno` con la suborden `aspecto` en un módulo propio; `command_id`;
la lista de órdenes que escriben archivos la nombra (no escribe archivos propios: guarda por el
`save` de `run`). Núcleo: una validación estricta del aspecto que comparte la tabla de rangos con el
saneo, en `api`. El golden. Prueba de la CLI con el binario real; prueba de la app junto a la de
aspecto de `cli_equals_app`.

## Criterios de aceptación
- [ ] CA-15: sin opciones, `data.aspecto` trae sombreado, luz, rampa, cotas mín./máx. o `auto`,
      opacidad, ortofoto, curvas, densidad y suavizado con los nombres del `.redes` y su valor, igual a
      los chips de la pestaña Terreno; umbral de Densidad y triángulos que lo superan iguales a su
      leyenda; `.redes` idéntico byte a byte.
- [ ] CA-16: con las curvas apagadas, `--curvas si` aplica un solo `aspecto_terreno` cuyo objeto solo
      difiere en `curvas.visibles`; revisión + 1, una entrada nueva en el journal; el proyecto es el
      mismo que deja pulsar el chip de curvas en la app y guardar (salvo la fecha de la entrada).
- [ ] CA-17: valores iguales → `ok:true`, `cambiado:false`, sin cambio de revisión ni journal;
      `--dry-run` devuelve el aspecto resultante sin guardar; NaN, opacidad 1,5, intervalo 0 o rampa
      desconocida → `E_ARG_INVALID`, código 2, `.redes` idéntico.
- [ ] CA-26 (parte): el golden gana `terreno aspecto` y sus opciones (nombres de la spec) con ayuda.
- [ ] CA-27 (parte): sin opciones en carpeta de solo lectura → `ok:true` con `W_SIN_CERROJO`.
- [ ] ARQ: el cambio pasa por `api::aplicar` y el único `save` (`canal.rs` en verde, sin
      `api::guardar` nuevo).
- [ ] UX: cada rechazo dice el rango admitido en su pista.

## Pruebas (TDD)
Primero CA-15 y CA-17 en rojo con el binario real; luego CA-16 (CLI) y su igualdad con la app.

## Mutaciones (`scripts/mutar.ps1 -Solo`)
- Se cambian dos ajustes en vez de uno.
- Se guarda aunque nada cambie.
- La opacidad fuera de rango se recorta en vez de rechazarse.
- `auto` se emite como 0.
Cero sobrevivientes.

## Captura
No (la app no cambia).

## Documentos
docs/04 (`terreno aspecto`, sus opciones y rangos; el lote con `vista_terreno` entero deja de ser el
único camino).
