# 07: Reja de respaldo dentro de su canal

**Qué construir:** el respaldo de `comun.reja` dibuja su tramo de canal (losa y dos muros, ancho
interior `ancho`, muros de `espesor_pared`) del largo de D-2 (a): el `channel_length_m` de la receta
horneable (3,0 m, «forma de la receta, sin fuente»), leído de una sola fuente sin abrir disco en el
núcleo. Dentro del canal, el marco y las barras van atravesados al flujo e inclinados `inclinacion`
sobre la horizontal con el sentido de la receta. Sus colectores se cortan en los extremos del canal
(la mitad de su largo), no a 0,75 m como un pozo. Lo que el diseño no declara se dibuja con la
proporción de hoy, ningún atributo se rellena, y las notas del inspector y de `objeto ver` dicen qué
medida es proporción de dibujo y el origen del largo del canal.

**Bloqueado por:** 01

**Modo:** AFK

**Tamaño:** M

**Cubre:** CA-15, CA-16, CA-17, CA-18

**Dimensiones:** UX, ING, FIA, SEG, ARQ, PRU, DAT

**Zona sensible:** `pipe_layout` → adversario corto al terminar (sonda: reja sin tramos, sin
`inclinacion`/`ancho`/`espesor_pared`, valores no finitos o fuera de rango, reja horneada).

**Toca:** núcleo `parts_cadena` (canal y reja inclinada), `pipe_layout` (recorte de la reja de
respaldo), `piece_inputs` (notas de dibujo de la reja), la constante del largo del canal tomada de la
receta en compilación y la prueba que compara las dos copias de la receta (plan, Dudas 4); pruebas
del núcleo y de la CLI (`objeto ver`). Ninguna receta cambia.

## Criterios de aceptación
- [ ] CA-15: en la cadena sin hornear, RJ-002 de respaldo tiene un canal de ancho interior 1,6 m y del
      largo de D-2, alineado con CL-307 y CL-308 en planta (± 1°); el plano de las barras es
      perpendicular al eje del canal en planta (± 1°) e inclinado 75° ± 0,5° con el sentido de la
      receta; el marco cabe dentro del canal.
- [ ] CA-16: el eje dibujado de CL-307 y de CL-308 termina en su extremo del canal (distancia en planta
      al nodo = la mitad del largo ± 1 mm), no a 0,75 m.
- [ ] CA-17: una reja sin `inclinacion`, sin `espesor_pared` o sin `ancho` se dibuja con la proporción
      de hoy, ningún atributo del nodo se rellena, y las notas del inspector y de `redes objeto ver`
      (binario real) dicen qué medida es proporción de dibujo y no dato; el largo del canal sale en
      las notas con el origen de D-2.
- [ ] CA-18 (UX): capturas `--snap --scene validar --objeto RJ-002 --sin-terreno --distancia 8` en iso y
      en planta sobre la cadena sin hornear, con su `.commit`: los colectores entran al canal y la
      reja va atravesada en él; para que Jonnathan las apruebe.
- [ ] SEG/FIA: valores no finitos o fuera de rango → proporción, sin pánico; reja sin tramos → canal
      sin recortar nada.
- [ ] ING/ARQ: el largo del canal está escrito en un solo sitio (la receta); `parts` no abre disco
      (`io_ports` en verde); ninguna receta cambia (la guardia de la cadena horneada sigue verde sin
      Blender); de las huellas cambian el `.glb` y la escena de Blender (`BLENDER_SCENE`), las dos
      por el canal de toda reja de respaldo (RJ-002 y RJ-001, la de la bocatoma), el recorte de
      CA-16 en CL-307 y CL-308 y las cámaras de obra de RJ-001 y RJ-002 (decisión de Jonnathan del
      19/12, ADV-T1-01).
- [ ] ING (ADV-T1-06): las notas de RJ-002 dicen que CL-307 entra aguas abajo de la reja, igual en el
      inspector y en `objeto ver`; un colector que entra aguas arriba no da nota; el dibujo no cambia.

## Pruebas (TDD)
Primero CA-16 en el recorte (falla: hoy 0,75 m), luego CA-15 sobre la malla del respaldo, luego CA-17
(sin atributos y valores raros), luego la CLI con `objeto ver` y las capturas.

## Mutaciones (`scripts/mutar.ps1 -Solo`)
- El recorte de la reja vuelve a 0,75 m (radio de pozo).
- Las barras paralelas al eje del canal (no atravesadas).
- La inclinación con el sentido contrario a la receta.
- Las notas no dicen qué medida es proporción.
Las entradas de `mutar.ps1` de la reja se reapuntan al código nuevo (listado en la spec); cero
sobrevivientes.

## Captura
Sí: RJ-002 iso y planta en `out/respaldo-visual/` con su `.commit`, y RJ-001 en su canal, iso y
planta (ADV-T1-01).

## Documentos
Ficha `docs/familias/fichas/comun.reja.md` (el respaldo dibuja el canal con el largo de la receta) en
el mismo commit; docs/22 (D-2 (a)) en el 08.
