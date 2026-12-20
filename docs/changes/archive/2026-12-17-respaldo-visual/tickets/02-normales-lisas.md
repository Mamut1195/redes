# 02: Normales lisas en el tubo cercano y las piezas redondas de respaldo

**Qué construir:** en el nivel cercano, la pared del tubo de respaldo y las superficies redondas de
las piezas de respaldo (tanque, cuerpo de válvula y de accesorio, fuste de pozo, hidrante) se ven
lisas: cada vértice lleva la normal radial a su eje, así que el sombreado no muestra facetas. Tapas,
bridas, discos y losas conservan la normal de su cara (arista viva). La vista lisa es solo de la
GPU; el pintor sigue sombreando por cara (18/12, Jonnathan). Es dibujo: cantidades y despiece no leen normales.

**Bloqueado por:** 01

**Modo:** AFK

**Tamaño:** M

**Cubre:** CA-02, CA-03

**Dimensiones:** UX, PRU, ARQ, REN

**Zona sensible:** escena GPU → adversario corto al terminar (sonda: normales de cada pieza de
respaldo de la cadena, huellas, banco).

**Toca:** núcleo `parts` (normales por vértice opcionales en el triángulo de pieza; las superficies de
revolución las rellenan en el nivel completo), `glb` (triángulo con normal por vértice), `scene3d`
(piezas y celdas usan la normal por vértice cuando la hay), `view` (el pintor la usa); pruebas.

## Criterios de aceptación
- [ ] CA-02: en la escena del CA-01, la normal de cada vértice de la pared de un tubo de respaldo es
      radial a su eje (± 1°), y lo mismo en la pared de TQ-002, el cuerpo de VL-110 y el fuste de un
      pozo de respaldo; las tapas, las caras de las bridas y las losas tienen la normal de su cara;
      la normal de cada vértice mira al mismo lado que su cara (H2 del adversario).
- [ ] CA-03 (UX): capturas `--snap --scene validar --objeto VL-110 --sin-terreno --distancia 2.5` en
      GPU y con `--cpu` sobre la cadena sin hornear, con su `.commit`: tubos redondos con su junta y
      la válvula sin facetas, el mismo tubo en las dos (la CPU por cara), más una captura GPU a
      `--distancia 12` donde se vea la junta; aprobadas por Jonnathan el 18/12 las dos primeras.
- [ ] PRU: las huellas del 01 no cambian (el `.glb` tampoco: o la exportación no escribe normales
      nuevas, o el cambio de bytes se justifica aquí con su CA y se actualiza la huella).
- [ ] REN: el banco sigue dentro de los topes del 01 (las normales viajan ya en el vértice; no suben
      los bytes por objeto más allá de lo medido).
- [ ] ARQ: `Mesh` conserva su API; ningún módulo nuevo; guardias en verde.

## Pruebas (TDD)
Primero CA-02 sobre el tubo cercano (falla: hoy normal por cara), luego las piezas redondas, luego
las capturas.

## Mutaciones (`scripts/mutar.ps1 -Solo`)
- La pared vuelve a la normal de la cara.
- La tapa recibe normal radial (arista viva perdida).
- La escena ignora la normal por vértice.
- La normal de la pared no se voltea hacia su cara (`round_tri`, H2).
Cero sobrevivientes.

## Captura
Sí: CA-03 GPU y `--cpu` en `out/respaldo-visual/` con su `.commit`.

## Documentos
docs/04 (vista de cerca de una red sin hornear) en el 08.
