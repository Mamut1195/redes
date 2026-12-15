# 01: Guardar con revisión base y cerrojo de proyecto en el núcleo

**Qué construir:** el núcleo ofrece, por la fachada, retener un `.redes` contra otros escritores y
guardarlo con la revisión con la que se abrió: bajo el cerrojo lee la revisión en disco y, si no es
la abierta, rechaza con el código nuevo `E_PROJ_CAMBIO_EN_DISCO` sin escribir ningún archivo (ni el
`.redes`, ni terreno, ni ortofoto, ni copias de elementos). Un `.redes` que ya no existe se escribe;
uno cuya cabecera no se lee como proyecto se rechaza con su error de lectura. El cerrojo del
proyecto lo suelta el sistema si su dueño muere; espera mientras otro lo tiene y, si el mismo dueño
lo retiene más de 10 s, da `E_IO_BLOQUEADO` nombrando el archivo. En memoria se simula. `redes
esquema` publica el código nuevo y la descripción ampliada de `E_IO_BLOQUEADO`.

**Bloqueado por:** Ninguno

**Modo:** AFK

**Cubre:** CA-10, CA-14

**Dimensiones:** ARQ, SEG, DAT, REN, FIA, PRU

## Criterios de aceptación
- [ ] CA-10: sobre el almacenamiento en memoria, un proyecto abierto en N y otro guardado en N+1 en la
      misma ruta; guardar el primero con base N da `E_PROJ_CAMBIO_EN_DISCO` y el almacenamiento queda
      igual byte a byte (mismas rutas, mismos contenidos), también con superficie, ortofoto y
      elementos fijados en el proyecto rechazado.
- [ ] Con el `.redes` ausente el guardado retenido escribe; con una cabecera que no es de proyecto
      (texto suelto, otro esquema) rechaza con el error de lectura o de esquema y no escribe nada.
- [ ] CA-14: el golden de `redes esquema` trae `E_PROJ_CAMBIO_EN_DISCO` con salida 5 y la descripción
      de la spec, y la descripción de `E_IO_BLOQUEADO` nombra el cerrojo del `.redes`; el snapshot solo
      cambia en esas dos filas.
- [ ] ARQ: lo nuevo se reexporta elemento a elemento en la fachada; el cerrojo va por el puerto de
      almacenamiento; las guardias de arquitectura siguen en verde sin excepciones nuevas.
- [ ] SEG: el nombre de los archivos de cerrojo sale de la ruta del `.redes`; la ficha del dueño solo
      guarda el proceso (D2).
- [ ] FIA (prueba de abuso de la premisa del SO): un proceso hijo que toma el cerrojo y se mata no
      bloquea al siguiente, que lo toma al instante; dos hijos que compiten nunca lo tienen a la vez;
      una cadena de ocho retenciones cortas no vence; el mismo dueño más de 10 s vence con
      `E_IO_BLOQUEADO` y el archivo nombrado.
- [ ] REN: la revisión en disco se lee sin construir el proyecto (un `.redes` con la cabecera sana y
      el cuerpo cortado da su revisión); la comprobación no relee el terreno.
- [ ] PRU: `scripts/mutar.ps1 -Solo` sobre la comparación de revisión, el «ausente escribe» y el orden
      comprobar-antes-de-escribir: cero sobrevivientes.
