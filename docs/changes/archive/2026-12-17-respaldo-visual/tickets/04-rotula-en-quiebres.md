# 04: Rótula en los quiebres de un tramo de respaldo

**Qué construir:** en cada vértice interno de un tramo dibujado como tubo de respaldo donde el tubo
gira más de 0,5° (el umbral «sigue recto» de `cambio_direccion`, una sola constante del núcleo), una
rótula esférica del diámetro exterior dibujado tapa el inglete, en el nivel cercano de la GPU y en
el pintor (el nivel simple quedó fuera el 18/12 por ADV-04-01). Lejos no hay rótula; un vértice que no gira tampoco; un tramo con segmento
horneado tampoco. `redes exportar blender` no la dibuja.

**Bloqueado por:** 01, 03

**Modo:** AFK

**Tamaño:** S

**Cubre:** CA-07, CA-08

**Dimensiones:** UX, REN, PRU, DAT

**Zona sensible:** escena GPU → adversario corto al terminar (sonda: vértice a 0,5° y a 0,51°, tramo
horneado, nivel lejano, banco).

**Toca:** núcleo: función que da los vértices de rótula de un tramo (sobre el eje dibujado), la
geometría estática (`gltf`, niveles 1 y 2), el pintor (`view`); el umbral de `routing` pasa a ser una
constante compartida en vez de copiarse; pruebas.

## Criterios de aceptación
- [ ] CA-07: en el quiebre de TB-003 de la cadena sin hornear hay una rótula del diámetro exterior
      dibujado centrada en el vértice, en el nivel cercano de la GPU y en el pintor; un vértice donde
      gira 0,5° o menos no la lleva; los niveles simple y lejano no la llevan; un tramo con segmento
      horneado no la lleva.
- [ ] CA-08 (UX, parte del quiebre): captura `--snap --scene validar --sin-terreno` del quiebre de
      TB-003 a 3 m sobre la cadena sin hornear, con su `.commit`: sin inglete; para que Jonnathan la
      apruebe.
- [ ] REN: el banco sigue dentro de los topes del 01, también con una red de 20 000 tramos de 10
      vértices quebrados cada uno (ADV-04-01), con un tope de memoria de GPU en el banco.
- [ ] DAT: de las huellas solo cambia el `.glb` (rótulas de CA-07); la exportación a Blender no cambia
      por la rótula.

## Pruebas (TDD)
Primero CA-07 en la geometría estática (falla: hoy no hay rótula), luego el umbral exacto y el tramo
horneado, luego el pintor y la captura.

## Mutaciones (`scripts/mutar.ps1 -Solo`)
- La rótula va también en vértices rectos (umbral quitado).
- La rótula va también en el nivel lejano.
- La rótula va también en el nivel simple (ADV-04-01).
- La rótula usa el DN en vez del diámetro exterior.
Cero sobrevivientes.

## Captura
Sí: quiebre de TB-003 a 3 m en `out/respaldo-visual/` con su `.commit`.

## Documentos
docs/02 en el 08.
