# 08: Red y prefijo en `objeto lista`, capas y malla en `proyecto info`, `perfil --colector`

**Qué construir:** tres huecos menores de la auditoría. `objeto lista` añade a cada ítem su `red`
(`agua|saneamiento|comun`, D-1 (a)) y los filtros `--red` y `--codigo-prefijo` (sin distinguir
mayúsculas, como la búsqueda de la app), combinables con `--familia` y `--estado`, sin cambiar sus
campos ni su orden. `proyecto info` añade `capas` (objetos por capa, como la barra lateral) y
`terreno.nodos_malla` (`null` sin malla). `perfil --colector <código>` dibuja el colector que
contiene ese tramo, o el del primer tramo de ese nodo, como la tira de perfil de la app.

**Bloqueado por:** 02

**Modo:** AFK

**Tamaño:** M

**Cubre:** CA-18, CA-19, CA-20, CA-26, CA-27

**Dimensiones:** ARQ, SEG, UX, PRU

**Toca:** CLI: `objeto lista`, `proyecto info`, `perfil` (opción nueva, excluyente con `--tramos` y
`--desde`). `contrato.rs` y el golden. Pruebas del binario real y comparación con el árbol, la barra
lateral y la tira de perfil en la app.

## Criterios de aceptación
- [ ] Primer paso: `contrato.rs` fija hoy nombres, tipos y orden de los campos de `objeto lista` y
      `proyecto info` (pasa en `main`), antes de añadir nada.
- [ ] CA-18: cada ítem trae `red` y conserva campos y orden; `--red agua` y `--codigo-prefijo vl`
      filtran y se combinan con `--familia` y `--estado`; los códigos por red son los del árbol de la
      app; `total` cuenta lo filtrado; `--red otra` → `E_ARG_INVALID`, código 2.
- [ ] CA-19: `capas` igual a la barra lateral; `terreno.nodos_malla` igual a «de ellos, nodos de
      malla» (`null` sin malla); los campos de antes conservan nombre y tipo.
- [ ] CA-20: `perfil --colector` con un tramo y con un pozo da el sobre de `perfil --tramos` con los
      tramos de la tira de perfil de la app; inexistente → `E_STATE_NOT_FOUND`, código 4; con
      `--tramos` o `--desde` → `ok:false`, código 2, con la pista de elegir uno.
- [ ] CA-26 (parte): el golden gana solo las opciones nuevas; `contrato.rs` en verde.
- [ ] CA-27 (parte): las tres órdenes (perfil sin `--salida`) dejan el `.redes` idéntico.
- [ ] ARQ: la red sale de la categoría del registro, sin literales de familia.

## Pruebas (TDD)
Primero `contrato.rs` (verde en `main`), luego CA-18, CA-19 y CA-20 en rojo con el binario real, y la
comparación con la app.

## Mutaciones (`scripts/mutar.ps1 -Solo`)
- El prefijo distingue mayúsculas.
- `total` cuenta sin filtrar.
- `red` se añade en otra posición o reemplaza un campo.
- `nodos_malla` da 0 en vez de `null` sin malla.
Cero sobrevivientes.

## Captura
No.

## Documentos
docs/04 (`objeto lista --red --codigo-prefijo`, `proyecto info` → `capas` y `nodos_malla`, `perfil
--colector`).
