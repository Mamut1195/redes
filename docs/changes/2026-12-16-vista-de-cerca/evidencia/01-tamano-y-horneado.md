# Ticket 01 · Tamaño de la cadena horneada versionada y tiempo de hornearla

Medido el 16/12/2026 en la máquina de Jonnathan, con `scripts/hornear-cadena.ps1 -Redes
target/debug/redes.exe` (binario debug con el cambio de `asignar_piezas_horneadas`) y Blender 5.1
(`C:\Program Files\Blender Foundation\Blender 5.1`), sin caché previa (no había `out/paquete/cache`).

## Tamaño de lo que se versiona
Órdenes: `Get-ChildItem demo/biblioteca/horneado -File | Measure-Object Length -Sum` y
`(Get-Item <archivo>).Length`.

| Archivo o carpeta | Archivos | Bytes |
|---|---:|---:|
| `demo/biblioteca/horneado/*.glb` | 58 | 3 620 368 |
| `demo/biblioteca/horneado/*.despiece.json` | 58 | 86 695 |
| `demo/biblioteca.json` (manifiesto) | 1 | 591 233 |
| `demo/cadena-completa.redes` (antes 133 331) | 1 | 149 070 |
| **Total nuevo o cambiado** | 118 | **4 447 366 (4,24 MiB)** |

Por debajo del tope de 10 MB de la puerta 2 (Dudas 3). Sin `.blend`. El terreno
(`cadena-completa.6abf945644c4ea8f.redes-terreno`) no cambia.

## Tiempo de horneado
Lo imprime el guion (`Stopwatch` alrededor del bucle de recetas; log en
`out/vista-de-cerca/hornear-cadena.log`):

| Corrida | Piezas horneadas con Blender | Tiempo del bucle |
|---|---:|---:|
| Primera, desde cero (36 recetas, 58 piezas distintas) | 58 | 84,2 s |
| Segunda, tercera y cuarta, desde la caché versionada (sin Blender) | 0 | 10,2 / 11,7 / 10,7 s |

La cuarta corrida dijo «La cadena horneada es la misma que la versionada: demo/ no cambia.» y dejó
`demo/cadena-completa.redes` con el mismo hash. Con un Blender inexistente
(`-Blender Z:\no-hay\blender.exe`) y sin la caché, el guion se detuvo en `build_manhole` con
«15 piezas sin hornear y no se encontró Blender: demo/ no cambia» (salida 1) y la cadena de `demo/`
quedó con el mismo hash.

## Resultado del horneado
Todos los objetos que alguna receta dibuja tienen pieza: 26/26 pozos, 49/49 tramos, 14/14
válvulas y el resto 1/1 o 2/2. Avisos: 12 en `build_manhole`, 1 en `build_plant_drying_bed` y 1 en
`build_plant_screen` (ninguno `W_PARAMETRO_FALTANTE`: ningún objeto quedó sin hornear). Cinco
recetas no dibujan nada en la cadena (`build_dismantling_joint`, `build_flange_adapter`,
`build_hydrant`, `build_reducer`, `build_road_culvert`) y, con el cambio del `op`, no anotan nada
en el journal: 31 entradas de horneado para 36 recetas.
