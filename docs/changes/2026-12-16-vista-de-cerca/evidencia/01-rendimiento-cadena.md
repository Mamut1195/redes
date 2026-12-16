# Ticket 01 · Cadena demo: abrir y primer cuadro en la GPU, antes y después de hornearla

Máquina de Jonnathan (Windows 11, AMD Radeon integrada y NVIDIA RTX 3060 Laptop), binarios release.
Cada fila: 3 corridas seguidas; se da la mediana. `total` es el proceso entero medido con
`Stopwatch` de PowerShell; `primer cuadro` es la línea que Rune imprime en `--snap`
(«first frame N ms», incluye armar la escena y subirla).

## Antes (cadena versionada sin hornear, commit 251bd9a3, `redes-app.exe` release de las 10:29)
Órdenes:
- `target/release/redes-app.exe --abrir demo/cadena-completa.redes --gpu3d --snap out/vista-de-cerca/antes-iso.png --scene iso`
- `target/release/redes-app.exe --abrir demo/cadena-completa.redes --gpu3d --snap out/vista-de-cerca/antes-vl110.png --scene validar --objeto VL-110 --distancia 2.5`
- `target/release/redes.exe -p demo/cadena-completa.redes proyecto info` (`meta.duration_ms`)

| Medida | Corridas | Mediana |
|---|---|---:|
| `--scene iso`: proceso entero | 3 693 / 3 074 / 3 072 ms | 3 074 ms |
| `--scene iso`: primer cuadro (Rune) | 2 178 / 2 150 / 2 147 ms | 2 150 ms |
| `--scene iso`: instancias | 1 911 | — |
| VL-110 a 2,5 m: proceso entero | 3 136 / 3 334 / 3 083 ms | 3 136 ms |
| VL-110 a 2,5 m: primer cuadro (Rune) | 2 180 / 2 186 / 2 167 ms | 2 180 ms |
| VL-110 a 2,5 m: instancias | 2 096 | — |
| `proyecto info` (abrir en la CLI) | 10 / 2 / 2 ms | 2 ms |

## Antes y después con el mismo binario (release del commit 39743f39)
Para comparar sin el ruido de dos binarios, se repitió «antes» con el release del commit del
horneado sobre la cadena sin hornear extraída tal cual (`git show 251bd9a3:demo/cadena-completa.redes`
a `out/vista-de-cerca/sin-hornear/`, mismo hash de blob `e9f09acb`, con su terreno), y «después»
sobre `demo/cadena-completa.redes` horneada. Mismas órdenes que arriba (capturas en
`out/vista-de-cerca/gpu-{antes,despues}-{iso,vl110}.png`).

| Medida | Antes (corridas → mediana) | Después (corridas → mediana) |
|---|---|---|
| `--scene iso`: proceso entero | 3 718 / 3 644 / 3 801 → 3 718 ms | 3 818 / 3 714 / 3 614 → 3 714 ms |
| `--scene iso`: primer cuadro (Rune) | 2 397 / 2 427 / 2 749 → 2 427 ms | 2 473 / 2 471 / 2 474 → 2 473 ms |
| `--scene iso`: instancias | 1 911 | 1 926 |
| VL-110 a 2,5 m: proceso entero | 3 692 / 3 432 / 3 385 → 3 432 ms | 3 858 / 3 508 / 3 536 → 3 536 ms |
| VL-110 a 2,5 m: primer cuadro (Rune) | 2 385 / 2 389 / 2 370 → 2 385 ms | 2 400 / 2 367 / 2 410 → 2 400 ms |
| VL-110 a 2,5 m: instancias | 2 096 | 2 075 |
| `proyecto info` (`meta.duration_ms`) | 5 / 3 / 3 → 3 ms | 3 / 4 / 3 → 3 ms |

Lectura: hornear la cadena no cambia de forma medible abrirla ni el primer cuadro en la GPU (las
diferencias, de 15 a 105 ms en las medianas, están dentro de la dispersión entre corridas, que
llega a 350 ms). Estas cifras van al ticket 09 para docs/21.
