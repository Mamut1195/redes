# 01: El núcleo escribe, lee y borra el rescate y ningún guardado borra lo que cita

**Qué construir:** el núcleo sabe escribir un archivo de rescate `redes.rescate/1` junto a un
`.redes` (revisión base y proyecto completo en el formato vigente, con los archivos de terreno y
ortofoto que falten escritos con su nombre de siempre), leerlo con la misma validación que un
`.redes` y borrarlo, todo por el puerto de almacenamiento y ofrecido por la fachada. Desde este
ticket, guardar el `.redes` (app o CLI) conserva los archivos de terreno y ortofoto que cita un
rescate vivo. Primero se extraen, sin cambiar comportamiento, el paso «guardar archivos de terreno y
ortofoto y serializar con sus citas» y el paso «validar y completar un proyecto leído», para que el
guardado, la apertura y el rescate los compartan.

**Bloqueado por:** Ninguno (recomendado: C4 ya integrado, ver Riesgos del plan)

**Modo:** AFK

**Cubre:** CA-08, CA-14

**Dimensiones:** ARQ, SEG, DAT, PRU

## Criterios de aceptación
- [ ] En almacenamiento en memoria: escribir el rescate de un proyecto con una observación y leerlo
  devuelve la misma revisión base y el mismo proyecto (ida y vuelta), y el `.redes` no cambió byte a
  byte ni se borró ningún archivo.
- [ ] Un proyecto con una ortofoto importada y sin guardar: su rescate deja la ortofoto junto al
  `.redes` con su nombre de siempre y, al leer el rescate, el proyecto trae la ortofoto (CA-08,
  parte del núcleo).
- [ ] Con un rescate vivo que cita un terreno, guardar el `.redes` con otra superficie (en memoria y
  con el binario `redes` real cambiando la superficie) deja en disco los archivos que el rescate cita;
  sin rescate, la poda sigue igual que hoy (CA-08).
- [ ] El contenido del rescate no trae usuario, máquina ni ruta más allá de lo que trae el `.redes`
  (el usuario solo si el journal lo anotó con la variable de D2) (CA-14).
- [ ] SEG: un rescate con JSON cortado, con otro esquema o con un proyecto de otra versión o no finito
  da un error con un código existente (`E_FMT_PARSE`, `E_PROJ_SCHEMA`…), nunca un pánico ni un
  proyecto a medias; el nombre del rescate sale solo de la ruta del `.redes`.
- [ ] ARQ: la app y la CLI solo ven el rescate por la fachada; sin `std::fs` nuevo fuera de los
  puertos; las guardias de capas, fachada y puertos en verde; mutación de la etiqueta
  `rescate-nucleo` sin sobrevivientes (la protección de lo citado y la validación del esquema).
