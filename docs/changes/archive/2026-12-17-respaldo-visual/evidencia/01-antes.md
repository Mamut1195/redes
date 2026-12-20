# Ticket 01 · medida «antes», sobre `main`

Fecha: 17/12/2026. Código: `main` en `5baf4f05` (worktree temporal en
`%LOCALAPPDATA%\fabrica\worktrees\redes\main-medida-01`, compilado con
`CARGO_TARGET_DIR=<repo>\target`, `CARGO_BUILD_JOBS=2`, perfil release; ya quitado). La rama
`cambio/respaldo-visual` solo difería de `main` en documentos, `scripts/` y la prueba guardia
`facade_reexports_used.rs`: el código de producción medido es el mismo.

## Huellas de las salidas (CA-05, CA-19)
Prueba nueva `crates/redes-core/tests/respaldo_visual.rs`, `ca05_output_fingerprints_of_the_unbaked_chain`,
sembrada sobre `main` con `INSTA_UPDATE=always`:

```
cargo test --release -p redes-core --test respaldo_visual
```

Cadena sin hornear (`api::demos::cadena()`, la de `redes proyecto cadena`). Blake3 de cada salida:

| Salida | Huella |
|---|---|
| cantidades (CSV de todas) | `0caf49cbe685c81918449a7b95aae5a8d10e744a3b6a8a3088dca4a096c48bb8` |
| despiece (CSV) | `741881940132c03a3d30d3633b051d21c12eff80345405c803386b20d14f8a86` |
| DXF R12 | `dece81022d328c45b290a22ac7a60640737eec82089f52fbb1bac4aa4fdfea33` |
| GeoJSON | `1aed292bb133fd8497ef75c838e47cbef0d7a947437bf68dee97d8d6dc0f94c7` |
| perfil de CL-303 (paso 10 m) | `a6125d9b3860c6744050ee744a587180936bbd97158e6c88d0acb2a2eece35b0` |
| perfil de TB-110 (paso 10 m) | `e967f695b33299e3fd469845de56b795af9e9df708ae418d3de7a9a64635b0d0` |
| `validar` (informe completo) | `43c2131d9ae36c0c45c5d22b9a49467a5fd06f2f83ff3d7824273e51d1cdff3a` |
| `proyecto info` (lo que lee del proyecto) | `4953a48df4ec23a868b83973c40baf48f639e75d35f63425fef3e4de94d905b6` |
| journal | `d53d18c23212ea7b6300594bb89bce60218f6eff2b9d628b8cc42d3e79bbd5ab` |
| `.glb` con terreno, release | `47ba725a0f2650bdee0833d1015ce42f2dab8ef4fbc07c6158053c7df991b42d` |
| `.glb` con terreno, depuración | `0e24e4950584f9d968fc9660072b4fae958e53297fd8afc5eb167af8c03df19d` |

El `.glb` da otra huella en depuración que en release (la misma en cada corrida de cada perfil,
comprobado dos veces en depuración sobre el código de `main`): sus mallas `f32` difieren en unos
ulp entre perfiles. Por eso la prueba guarda una huella por perfil (constantes `GLB_DEBUG` y
`GLB_RELEASE`) y las demás salidas en el snapshot `respaldo_visual__huellas_salidas.snap`, iguales en
los dos perfiles.

## Banco de 20 000 tramos (CA-04)
```
cargo test --release -p redes-core --test banco -- --nocapture --test-threads=1
```

| Medida | `main` |
|---|---|
| Armar la escena GPU de 20k tramos (`malla3d`, una corrida) | 196,9 ms (umbral 1 000 ms) |
| Escena GPU | 42,7 MB, 2 216,2 B por objeto (tope 4 000), sin aviso de presupuesto |
| Escena GPU de 5k tramos | 11,0 MB |
| Resto de fases (ms) | ingesta 253,7 · escena 8,7 · abrir 118,9 · reimportar 518,9 · aplicar 30,2 |

## Primer cuadro de `--snap --scene iso` con 20 000 tramos (CA-04)
Red en peine de `redes-app --banco-terreno generar` (`api::demos::bench_network_plan(20 000)`:
20 200 pozos, 20 099 tramos) importada en un proyecto nuevo, sin terreno:

```
redes-app --banco-terreno generar --puntos 1000 --salida <dir>
redes proyecto nuevo --nombre "Banco 20k" --crs EPSG:32717 --salida <dir>\red-20k.redes
redes -p <dir>\red-20k.redes importar plan --archivo <dir>\red-20k.json
$env:REDES_PROJECT="<dir>\red-20k.redes"; redes-app --snap <dir>\iso.png --scene iso   # ×5
```

Binarios release de `main` (copiados aparte antes de compilar la rama). «first frame» es lo que
imprime Rune; «proceso» es el reloj de pared de la orden entera.

| Corrida | first frame (ms) | gpu init (ms) | proceso (ms) |
|---|---|---|---|
| 1 | 2 471,25 | 835,0 | 4 690 |
| 2 | 2 404,97 | 278,9 | 3 887 |
| 3 | 2 367,70 | 287,9 | 3 820 |
| 4 | 2 374,13 | 469,9 | 4 008 |
| 5 | 2 483,66 | 289,2 | 3 934 |
| **Mediana** | **2 404,97** | 289,2 | 3 934 |

Máquina: la de Jonnathan (Windows 11, la GPU que elige la app por defecto); la captura muestra la
red entera en iso (22 730 instancias).
