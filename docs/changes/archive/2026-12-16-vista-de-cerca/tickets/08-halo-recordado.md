# 08: El halo se recuerda entre sesiones

**Qué construir:** la app recuerda si el halo está encendido o apagado entre sesiones, en un archivo
de preferencias de la app en la carpeta del usuario de Redes (junto a la capa de usuario de D142),
que una variable `REDES_*` puede mover para las pruebas (D-2 (a)). Es la primera preferencia de la
app: forma cerrada, tamaño acotado, lo que no se entiende se ignora y nunca guarda rutas ni datos del
proyecto. El núcleo lee y escribe el archivo por su puerto de almacenamiento; la app arma la ruta con
el entorno ya leído. `--snap`, `--video` y `--script` no la leen ni la escriben. Si el archivo está
ilegible, la app arranca con halo y la barra de estado lo dice sin cortar nada.

**Bloqueado por:** 07

**Modo:** AFK

**Tamaño:** M

**Cubre:** CA-19, CA-18

**Dimensiones:** SEG, FIA, ARQ, DAT, UX, PRU

**Toca:** núcleo: módulo nuevo de capa baja de preferencias (lectura y escritura por `Storage`),
reexportado en `api`; app: leer la preferencia al arrancar (salvo `--snap`, `--video`, `--script`),
escribirla al pulsar **Halo**, aviso en la barra de estado; pruebas del núcleo y de la app.

## Criterios de aceptación
- [ ] CA-19: con la carpeta de preferencias en una carpeta temporal (variable `REDES_*`), apagar el
      halo, cerrar y volver a abrir arranca sin halo; archivo ausente, vacío o ilegible arranca con
      halo, y si estaba ilegible la barra de estado lo dice; apagar el halo no cambia el `.redes`, su
      revisión ni su journal.
- [ ] CA-18: dos capturas con la misma orden dan lo mismo sea cual sea la preferencia guardada; con
      `--snap`, `--video` o `--script` el archivo no se lee ni se escribe (su fecha y bytes no cambian).
- [ ] SEG: un archivo de más del tope (4 KiB) o con forma desconocida se ignora con aviso; el archivo
      escrito solo tiene `schema` y `halo`.
- [ ] FIA: un error al escribir la preferencia da aviso en la barra de estado con su causa (regla
      `error-tragado`: nada de `let _ =` ni `.ok()` descartado); la app sigue.
- [ ] ARQ: el núcleo no lee el entorno (`io-por-puertos`); ningún archivo nuevo de la app abre el
      disco (`fs-en-los-bordes`, la lista no sube); la app solo importa de `api`.
- [ ] UX: captura del aviso de preferencia ilegible en la barra de estado, con su `.commit`. Como
      `--snap` no lee la preferencia (CA-18), la forma de obtenerla es la Duda 6 del plan.

## Pruebas (TDD)
Primero el núcleo con `MemoryStorage` (ausente, vacío, ilegible, grande, desconocido, ida y vuelta);
luego la app: ciclo apagar–cerrar–abrir con la carpeta temporal, y la de que `--snap` no toca el
archivo.

## Mutaciones (`scripts/mutar.ps1 -Solo`)
- Sin tope de tamaño.
- Un archivo ilegible apaga el halo.
- `--snap` lee la preferencia.
Cero sobrevivientes.

## Captura
Sí: barra de estado con la preferencia ilegible, en `out/vista-de-cerca/` con su `.commit`.

## Documentos
docs/04 (guía): la preferencia del halo, dónde vive y la variable que la mueve.
