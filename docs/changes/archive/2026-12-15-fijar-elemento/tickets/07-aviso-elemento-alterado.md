# 07: `W_ELEMENTO_ALTERADO` al abrir en la CLI

**Qué construir:** cuando una orden de la CLI abre un proyecto con elementos fijados y tiene capas
(las que usa la orden, con `--sin-oficial` si lo lleva), compara la huella de cada elemento de cada
árbol fijado con la que la capa de su referencia trae en el índice, sin abrir manifiestos. Si difiere,
el sobre trae `W_ELEMENTO_ALTERADO` con la referencia, los nodos que lo usan y las dos huellas; el
proyecto sigue con su copia, se dibuja y se cuenta igual, y nada se reescribe. Una capa ilegible o una
referencia que la capa ya no tiene no dan el aviso. Publicar una versión nueva no cambia nada: el
proyecto sigue en la suya, sin aviso falso. `redes esquema` publica el aviso. La app no lo comprueba
(D-1 (a)).

**Bloqueado por:** 06

**Modo:** AFK

**Tamaño:** M

**Cubre:** CA-03, CA-10, CA-15

**Dimensiones:** FIA, REN, SEG, ARQ, PRU

**Toca:** `library_pin` (comprobación y código del aviso en su tabla de avisos), `api`, la CLI (`run`
tras abrir, antes de despachar), golden de `redes esquema` (solo el aviso), prueba de la feature con
el binario real.

## Criterios de aceptación
- [ ] CA-10: proyecto con `@1.0` de huella X y capa con los bytes de `@1.0` alterados y reindexados:
      `redes cantidades`, `validar` y `proyecto info` traen `W_ELEMENTO_ALTERADO` con la referencia,
      VL-111, X y la huella nueva; las cantidades son las mismas y ningún archivo del proyecto cambia
      (huellas de los archivos antes y después).
- [ ] CA-03: publicar `@1.1` sin fijar: el proyecto sigue en `@1.0`, `cantidades` da la misma lista
      byte a byte, `proyecto diff` contra la copia anterior no ve cambios y no sale ningún aviso.
- [ ] CA-15 (parte): `redes esquema` publica `W_ELEMENTO_ALTERADO`; el golden cambia solo en esa fila.
- [ ] FIA: capa ilegible o sin el elemento → sin aviso y la orden corre; el proyecto sin elementos
      fijados no carga ninguna capa.
- [ ] REN: la comprobación no abre manifiestos (contado en las fuentes de prueba del núcleo); su
      costo con la capa oficial y con un proyecto de muchos árboles, en release, va al 08 para
      docs/21.
- [ ] SEG: el mensaje no lleva la raíz de la capa.
- [ ] ARQ: la CLI solo llama a la fachada; el núcleo no lee el entorno.

## Pruebas (TDD)
Primero la prueba del núcleo con `FuentesMemoria` (índice con otra huella → aviso; sin índice legible
→ sin aviso), después CA-10 y CA-03 con el binario real.

## Mutaciones (`scripts/mutar.ps1 -Solo`)
- Comparar solo el elemento raíz del árbol.
- Dar el aviso cuando la capa no tiene la referencia.
- Comprobar sin capas.
Cero sobrevivientes.

## Documentos
docs/04 (guía): el aviso y qué hacer (el proyecto sigue con su copia; `biblioteca validar --capa`).
