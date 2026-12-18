# 03: Accesorio de respaldo con bocas y el tubo recortado en ellas

**Qué construir:** el codo, la tee, la cruz, la reducción y la unión de respaldo tienen una boca por
pata, y el tubo de respaldo termina en la boca de su pata en vez de correr hasta el centro. El cuerpo
de cada pata es algo más grueso que el diámetro exterior dibujado del tubo que llega (proporción de
dibujo, no `Dato`), así que ningún tubo asoma por el cuerpo. La orientación de las patas, el ángulo
declarado del codo (D45) y el DN tomado de los tubos no cambian. Válvulas, llaves e hidrantes siguen
recibiendo el tubo en su centro (RD-M10b); un accesorio horneado sigue con su ancla de boca. Lo ven la
GPU, el pintor, la selección (D153) y la exportación glTF.

**Bloqueado por:** 01

**Modo:** AFK

**Tamaño:** M

**Cubre:** CA-06, CA-08, CA-09

**Dimensiones:** UX, ARQ, FIA, PRU, DAT

**Zona sensible:** `pipe_layout` → adversario corto al terminar (sonda: codo con ángulo declarado
distinto, nodos muy cercanos, accesorio sin DN ni tubos, accesorio horneado, válvula).

**Toca:** núcleo `parts` (cuerpo de accesorio con bocas y largo de pata compartido), la caché de
piezas y el pintor (`view`, único llamador del accesorio) para pasarle los radios de sus tubos,
`piece_inputs` si hace falta el radio por pata, `pipe_layout` (recorte de respaldo en la boca de la
pata) y sus pruebas. Pruebas existentes que cambian (listadas en la spec), solo si el cuerpo cambia
esas medidas: `a_fitting_without_dn_takes_the_dn_its_pipes_agree_on` y
`a_tee_turns_its_run_and_branch_toward_its_pipes`.

## Criterios de aceptación
- [ ] CA-06: en la cadena sin hornear, el eje dibujado de cada tubo que llega a AX-002 y a AX-001
      termina en la boca de su pata (distancia en planta al nodo = largo de la pata ± 1 mm, a la
      altura del eje); el radio del cuerpo en cada pata es mayor que el radio exterior dibujado de su
      tubo; ningún vértice de la malla de un tubo cae dentro del cuerpo; la orientación de las patas y
      el ángulo dibujado del codo son los de hoy.
- [ ] CA-09: un tubo que llega a una válvula, una llave o un hidrante de respaldo termina en su
      centro; uno que llega a un accesorio con pieza horneada, en su ancla de boca.
- [ ] CA-08 (UX, parte del accesorio): capturas `--snap --scene validar --sin-terreno` de AX-002 a 3 m
      (iso y planta) y de AX-001 a 3 m sobre la cadena sin hornear, con su `.commit`: sin tubo dentro
      del cuerpo ni asomando; para que Jonnathan las apruebe.
- [ ] FIA: accesorio sin DN ni tubos → símbolo «sin dato» de hoy; codo cuyo ángulo declarado difiere
      del de sus tubos (D45) → el tubo que no va por ninguna pata (más de 4°) llega al centro y el que
      sí se recorta en su boca (18/12, H1); primer tramo sin largo en planta → sin recorte (H2); nodos
      muy cercanos → tope de recorte de hoy.
- [ ] DAT: de las huellas del 01 solo cambia el `.glb` (recortes de CA-06); la huella nueva se
      actualiza en el mismo commit y lo dice.
- [ ] ARQ: el largo de la pata sale de una sola función que usan el dibujo y el recorte; familias por
      `Family`; guardias en verde.

## Pruebas (TDD)
Primero CA-06 en el recorte (falla: hoy el recorte es 0 en un accesorio), luego el cuerpo frente al
radio del tubo, luego CA-09 y los casos de FIA, luego las capturas.

## Mutaciones (`scripts/mutar.ps1 -Solo`)
- El recorte de un accesorio de respaldo vuelve a 0 (centro).
- El cuerpo usa el DN sin mirar el diámetro exterior del tubo.
- Las válvulas también se recortan en una boca.
Las entradas de `mutar.ps1` del recorte en accesorios se reapuntan al código nuevo (listado en la
spec); cero sobrevivientes.

## Captura
Sí: AX-002 iso y planta, AX-001, en `out/respaldo-visual/` con su `.commit`.

## Documentos
GLOSSARY «Pieza de respaldo» si cambia su descripción (bocas); docs/02 en el 08.
