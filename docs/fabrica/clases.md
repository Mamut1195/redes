# Clases de hallazgo: Redes

Vocabulario cerrado del registro `docs/fabrica/hallazgos.jsonl`. Una clase nueva se añade aquí
antes de usarla; el script rechaza las desconocidas. Formato de cada clase: `grupo/nombre`.

## Clases
- `arq/import-prohibido`: un módulo importa lo que una regla de arquitectura prohíbe.
- `arq/cambio-fuera-del-canal`: un cambio del proyecto que no entra por `api::aplicar`/`aplicar_con`.
- `arq/contrato-roto`: cambia el sobre, un código `E_*`, `COMMAND_SPECS`, un esquema o un golden sin que la spec lo pida.
- `arq/logica-fuera-de-lugar`: lógica de dominio en la UI, el controlador o el adaptador.
- `seg/entrada-sin-validar`: entrada externa que no se valida en el borde.
- `seg/ruta-fuera-de-carpeta`: una entrega o biblioteca lee o escribe fuera de su carpeta.
- `seg/entrada-provoca-panico`: una entrada mala da pánico en vez de `RedesError`.
- `dat/proyecto-danado`: el `.redes`, el terreno, la ortofoto o el journal pueden quedar a medias, con NaN o cambiados por un `Comando` fallido.
- `dat/esquema-sin-version`: cambia un esquema `redes.*` sin subir su versión ni regenerar las demos.
- `ren/sin-medicion`: afirmación de rendimiento sin números.
- `ren/banco-empeora`: el banco del CI o una cifra de docs/21 empeora.
- `fia/error-tragado`: error capturado y descartado, o sin contexto.
- `pru/criterio-sin-test`: criterio de aceptación sin test.
- `pru/test-no-falla-sin-cambio`: el test pasa aunque se quite el cambio.
- `ing/unidad-sin-convertir`: magnitud usada sin pasar al sistema interno.
- `ing/dato-sin-fuente`: un número mostrado, exportado o contado sin `Dato` con fuente, o un valor rellenado.
- `ing/discrepancia-corregida`: lo que no cuadra se corrige en vez de marcarse.
- `ing/limite-duro-cruzado`: calcula, verifica normativa o edita el diseño (D4, D12).
- `ing/utm-en-f32`: geometría construida en `f32` con coordenadas absolutas.
- `ing/formula-sin-fuente`: fórmula o límite sin norma y cláusula, o libro y página.
- `ing/fuera-de-tolerancia`: resultado que no coincide con el caso de validación.
- `ux/estado-faltante`: falta el estado de carga, vacío o error.
- `ux/captura-faltante`: un cambio de UI sin su captura `--snap`.
- `spec/alcance-de-mas`: algo implementado que la spec no pide.
- `forma/estilo`: formato, nombres o preferencias que no cambian el comportamiento.

## Formato del registro
Un objeto JSON por línea. Solo se añade al final: una línea escrita no se edita ni se borra.
Hay tres tipos de línea.

### Hallazgo
Se escribe una vez. Campos, todos obligatorios:

| Campo | Valores |
|---|---|
| id | `<cambio>-r<ronda>-<DIM>-<NN>`, único. `<cambio>` es la carpeta del cambio o de la auditoría; `<DIM>` es la dimensión, o `FOR` si es de forma. Ej.: `2027-01-10-apu-r1-ARQ-01`, `2027-02-01-seguridad-r0-SEG-03` |
| fecha | `AAAA-MM-DD` |
| cambio | carpeta del cambio o de la auditoría |
| ronda | entero; 0 si no viene de una revisión |
| origen | revision · auditoria · bug · correccion · ci |
| tipo | comportamiento · estructura · forma (forma nunca es bloqueante) |
| dim | ARQ SEG DAT REN FIA PRU ING UX; vacío solo si tipo es forma |
| clase | una de la lista de arriba |
| sev | bloqueante · observacion · preexistente |
| detecto | herramienta · revisor-llm · humano |
| debio | estación que debió atraparlo: spec · plan · construir · check · revisar |
| estado | el estado al escribirlo: abierto, o descartado si el triage lo descarta. Cambia después con una línea de cierre |
| donde | `archivo:línea` o módulo |
| regla | vacío, o el nombre de la fila del mapa de determinismo que ya debía impedirlo |

```
{"id":"2027-01-10-ejemplo-r1-ARQ-01","fecha":"2027-01-14","cambio":"2027-01-10-ejemplo","ronda":1,"origen":"revision","tipo":"estructura","dim":"ARQ","clase":"arq/import-prohibido","sev":"bloqueante","detecto":"revisor-llm","debio":"check","estado":"abierto","donde":"src/dominio/x.py:41","regla":""}
```

### Cierre
Cambia el estado de un hallazgo ya escrito. El último cierre manda.
`cierra` (id del hallazgo), `estado` (cerrado · descartado) y `fecha` son obligatorios. `regla` es
opcional: la escribe `retro` cuando una regla nueva ya impide esa clase, y entonces el hallazgo deja
de contar como repetido. Cerrado sin regla sigue contando: se arregló el caso, no la causa.

```
{"cierra":"2027-01-10-ejemplo-r1-ARQ-01","estado":"cerrado","fecha":"2027-01-15"}
```

### Ronda
`revisar` escribe una al cerrar cada ronda, haya o no hallazgos nuevos. Sin ella, un cambio con tres
rondas y ningún hallazgo nuevo parecería de una. `ronda_cerrada` (entero desde 1), `cambio`,
`veredicto` (APROBADO · CAMBIOS REQUERIDOS · ESCALAR) y `fecha`, todos obligatorios.

```
{"ronda_cerrada":2,"cambio":"2027-01-10-ejemplo","veredicto":"APROBADO","fecha":"2027-01-15"}
```

## Script
`fabrica/scripts/hallazgos.py` (junto a la skill `fabrica`; solo biblioteca estándar de Python):
- `validar docs/fabrica/hallazgos.jsonl docs/fabrica/clases.md` → sale 1 si hay líneas inválidas;
- `metricas docs/fabrica/hallazgos.jsonl` → rondas por cambio (de las líneas de ronda), hallazgos
  nuevos en ronda 2 o 3, porcentaje descartado, hallazgos de forma hechos por un LLM;
- `repetidas docs/fabrica/hallazgos.jsonl` → sale 2 si una clase lleva dos o más hallazgos no
  descartados y sin regla.
