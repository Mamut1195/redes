# 09: Formas del respaldo: codo curvo y junta en anillo

**Qué construir:** el codo de respaldo deja de ser dos barras tapadas cruzadas en la esquina y pasa
a ser una curva (sector de toro) del ángulo declarado (D45) entre sus dos bocas, con el radio de eje
`radio_curvatura` del diseño o, sin él, una proporción de dibujo del DN rotulada como tal. La junta
del tubo de respaldo deja de ser una caja alineada con los ejes del mundo y pasa a ser un anillo
corto coaxial con el tubo. Es dibujo: cantidades, despiece y validación no cambian. Lo ven la GPU, el
pintor, la selección (D153) y la exportación glTF; `redes exportar blender` no.

**Bloqueado por:** 03, 04

**Modo:** AFK

**Tamaño:** M

**Cubre:** CA-21, CA-22, CA-23

**Dimensiones:** UX, ARQ, PRU, REN, FIA

**Zona sensible:** escena GPU y `pipe_layout` → adversario corto al terminar (sonda: codo de 45°,
90° y 135° con y sin `radio_curvatura`, `radio_curvatura` 0, negativo, enorme o no finito, codo en
espejo y girado; anillos en tubos con pendiente, verticales y de DN chico; paridad GPU/pintor;
banco).

**Toca:** núcleo `parts` (rama `"codo"` de `accesorio`, la función de la boca que comparten pieza y
recorte, `tuberia_de_material`), `piece_inputs` o `ConnectedPipes` si hace falta pasar el radio,
`pipe_layout` solo por la boca compartida, `validar::element::drawing_notes` o
`fallback_drawing_notes` (nota del radio de dibujo), pruebas; `scripts/mutar.ps1`.

## Criterios de aceptación
- [ ] CA-21: el codo AX-001 de la cadena sin hornear es un sector de toro de 90° con radio de eje
      0,16 m (su `radio_curvatura`), pared lisa (normales por esquina, mirando al lado de su cara) y
      caras de boca con arista viva; TB-201 y TB-202 terminan en sus bocas, a no más de su radio
      exterior de la malla y sin vértices de tubo dentro del cuerpo; un codo sin `radio_curvatura`
      dibuja la proporción y la nota de dibujo lo dice; un `radio_curvatura` no finito o ≤ 0 cae a la
      proporción sin pánico.
- [ ] CA-22: en el nivel cercano (GPU) y en el completo del pintor, cada junta es un anillo cuyo eje
      coincide con el del tubo (± 1°) en tubos horizontales, con pendiente y verticales; ninguna
      junta tiene sus caras alineadas con los ejes del mundo salvo que el tubo lo esté; la separación
      por material y la paridad GPU/pintor del CA-01 se conservan.
- [ ] CA-23 (UX): capturas GPU `--snap --scene validar --objeto AX-001 --sin-terreno --distancia 3` y
      `--objeto VL-110 --sin-terreno --distancia 12` sobre la cadena sin hornear, con su `.commit`,
      para que Jonnathan las apruebe.
- [ ] PRU: la huella del `.glb` cambia solo por CA-21 y CA-22 (se justifica en la evidencia y se
      resiembra en depuración y release); las demás huellas (CA-05) no cambian.
- [ ] REN: el banco de 20 000 tramos sigue dentro de los topes (armar < 1 000 ms, < 4 000 B por
      objeto) y el de 8 000 accesorios del 03 no empeora más allá de su tope.
- [ ] ARQ: ningún módulo nuevo; guardias en verde; una sola función da la boca a la pieza y al recorte.

## Pruebas (TDD)
Primero CA-22 sobre un tubo con pendiente (falla: hoy caja alineada con el mundo), luego CA-21 sobre
AX-001 (falla: hoy dos barras), luego los casos de FIA del radio, luego las capturas.

## Segunda pasada (18/12, adversario y decisiones de Jonnathan)
- Sin tope de 3 DN: el radio declarado se dibuja tal cual (ADV-09-04).
- Radio menor que el radio exterior dibujado: 1 DN con nota «radio declarado imposible»; el dato no
  se toca (ADV-09-05).
- El tubo que no va por ninguna pata (más de 4°) llega a su vértice declarado y el hueco se ve
  (ADV-09-01, FIA); prueba de eso, sin acomodar el tubo ni el codo.
- `redes exportar blender` dibuja el mismo codo: spec y evidencia corregidas y huella nueva de la
  escena Blender sin hornear (ADV-09-03).
- El ayudante `every_pipe_touches_its_fitting` mide bien junto a la curva (ADV-09-02).

## Mutaciones (`scripts/mutar.ps1 -Solo`)
- La junta vuelve a la caja alineada con el mundo.
- El anillo no se orienta con el tubo.
- El codo ignora `radio_curvatura` (siempre la proporción).
- La boca del codo deja de salir de la función compartida con el recorte.
- La pared del codo con normal de cara (facetada).
Cero sobrevivientes.

## Captura
Sí: CA-23 en `out/respaldo-visual/` con su `.commit`; reemplazan a `02-vl110-junta-12m-gpu.png` y
`03-ax001-iso.png`.

## Documentos
GLOSSARY «Pieza de respaldo» (codo curvo, junta en anillo); docs/04 en el 08.
