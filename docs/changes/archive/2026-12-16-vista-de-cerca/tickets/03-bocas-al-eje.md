# 03: Elemento en línea con las bocas en el eje de sus tubos

**Qué construir:** un elemento fijado cuyas conexiones se emparejan con tubos pone su origen a la
altura que deja esas bocas en el eje dibujado de sus tubos (el promedio si son varias). El `apoyo`
solo decide cuando ninguna conexión se empareja; sin apoyo ni tubos, la solera del nodo (D149). La
colocación dice cómo quedó (en el eje de qué tramos, sobre su apoyo o en la solera) y, si hay apoyo y
tubos, la diferencia entre las dos alturas, sin corregir nada. La misma colocación la usan la vista,
el pintor, el encuadre de revisión y la escena de Blender (la comparten por `model_placement`).
Con VL-111 fijada a la válvula bridada oficial, TB-111 y TB-112 entran por sus bridas.

**Bloqueado por:** Ninguno (se recomienda tras el 02 para capturar sobre la vitrina horneada)

**Modo:** AFK

**Tamaño:** M

**Cubre:** CA-01, CA-02, CA-05

**Dimensiones:** ING, ARQ, FIA, PRU, UX

**Toca:** núcleo `library_placement` (altura del origen, `ElementPlacement` con cómo quedó colocado y
la diferencia con el apoyo) y sus pruebas; prueba de `model_placement`; prueba de la escena;
reexport en `api` si la app o la CLI leen los campos nuevos. Prueba existente que cambia (listada en
la spec): `the_support_goes_to_the_invert_and_names_its_anchor` pasa a un elemento sin tubos
emparejados.

## Criterios de aceptación
- [ ] CA-01: nodo con elemento fijado, dos conexiones emparejadas, `apoyo` y solera 0,6 m bajo el eje
      dibujado: altura del origen + z de cada boca = eje de su tubo ± 1 mm; anclas `<conexión>__<tramo>`
      y `solera` con sus nombres; el proyecto serializado no cambia.
- [ ] CA-02: con `apoyo` y sin tubos emparejados, origen = solera − z del apoyo; sin apoyo ni tubos,
      origen = solera.
- [ ] CA-05: con VL-111 fijada (copia de la cadena demo, `redes biblioteca fijar` con el binario
      real), una prueba de la escena comprueba que el extremo dibujado de TB-111 y TB-112 coincide
      con su boca ± 1 mm en altura, y `model_placement` (el que comparten las exportaciones) da la
      misma altura ± 1 mm; captura `--snap --scene validar --objeto VL-111 --sin-terreno --distancia
      2.5` con los tubos en las bridas, para que Jonnathan la apruebe.
- [ ] ING: la altura sale solo de las cotas dibujadas de los tubos y de la z de las bocas del
      elemento fijado; la diferencia con el apoyo es la resta de dos alturas existentes; ni el demo ni
      el `apoyo` de la válvula oficial se tocan.
- [ ] FIA: bocas que no coinciden con ejes distintos → promedio, sin fallar ni NaN; un tubo sin cota
      dibujada no entra en el promedio.
- [ ] ARQ: `model_placement` no cambia de firma; ningún módulo nuevo; guardias en verde.

## Pruebas (TDD)
Primero CA-01 en `library_placement` (falla: hoy el apoyo manda, 0,50 m abajo en el caso de la
cadena), luego CA-02 (mueve la prueba existente), luego la de escena de CA-05.

## Mutaciones (`scripts/mutar.ps1 -Solo`)
- El apoyo vuelve a mandar aunque haya tubos emparejados.
- Las bocas no restan su z (origen en el eje en vez de las bocas).
- Un solo tubo en vez del promedio.
Las entradas de `mutar.ps1` sobre la altura del elemento se reapuntan al código nuevo (listado en la
spec); el archivo conserva su BOM UTF-8. Cero sobrevivientes.

## Captura
Sí: CA-05 en `out/vista-de-cerca/` con su `.commit`.

## Documentos
docs/28 (biblioteca jerárquica, §8.2 colocación): las bocas al eje y el apoyo solo sin tubos (D149).
