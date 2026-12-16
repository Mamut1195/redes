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

## Después (cadena horneada)
Pendiente: se mide con las mismas órdenes al terminar el horneado.
