# Torneo Retaim v9 — deck Linnea (v9 vs v9)

Salvato il 2026-12-29. Risultati riproducibili della ricerca deck Linnea con Retaim v9.

## Setup

- Pool: repo `piovium/retaim-invokation` tag `v9.0.0`, `decks/*.toml`.
- Candidati: **29 deck unici con Linnea** (share ID personaggio `638`) — stessi 29 share code del pool v7; 18 da `live_meta.toml`, 9 da `community.toml`, 2 da `meta.toml`; uno di questi è ripetuto in `focus_linnea.toml` e i deck compaiono anche nei pool universal/curriculum.
- Motore: `~/retaim-v9/retaim-ai arena` nativo Metal FP16.
- Modello: **v9 vs v9**, stesso checkpoint `~/retaim-v9/pt_bw_v9_deep_l8_final.ema.safetensors` su entrambi i lati (v9.0 GTS-Core, schema 2448 dim).
- Policy: raw 0-sim, `--search-sims 0` / arena senza search.
- Riferimento (Side B): deck20 `[v7.3] 3. 邪龙OTK7.1` (`J6HiimEbIKGyun8gJzLyAw4gCUJwBMogDGKgBtkhDeKSHh0jJIJSR0UkD3JAavQmGKAA`, Linnea / Jahoda / Hydro Tulpa).
- Formato: paired-mirror con seat scambiati, seed 42, **1000 partite per candidato**, 0 errori/pareggi. Fase di conferma 5000/H2H non ancora eseguita per v9.

## Classifica — tutti i 29 deck Linnea vs deck20 (1000 partite)

| Rank | Score vs deck20 | Wilson 95% | Record | Seat 0 / Seat 1 | Round medi | Personaggi | Deck | Share code |
|---:|---:|---|---:|---:|---:|---|---|---|
| 1 | 57.8% | [54.7; 60.8] | 578W-422L | 57.4% / 58.2% | 2.39 | Jahoda / Linnea / Furina | LiveMeta-096 (1211-1516-1614) | `JlISOH4NFpDC2R0YJKJwavQnEPIyKgYJEHIyRwYbIKJCAwMIJAFQivQMG6KifwQMJKAA` |
| 2 | 57.2% | [54.1; 60.2] | 572W-428L | 61.0% / 53.4% | 2.54 | Linnea / Lyney / Illuga | 莉邪-4 (Linnea-Lyney-Illuga) | `KJHi6xoPJ6PTRoAlKFHy9TQQFEMyBJQhGjMyBaAhDUOhB8shDmORa9onDqOxc+olD0EB` |
| 3 | 56.2% | [53.1; 59.2] | 562W-438L | 55.0% / 57.4% | 2.35 | Linnea / Hydro Tulpa / Illuga | LiveMeta-168 (1612-1614-2206) | `J/LiRQsgJjHSuh0nGPCi9DIJI3CC2WogD2JABMokG3GiigMgJkKgR8ojJCJQBtknJyAA` |
| 4 | 53.1% | [50.0; 56.2] | 531W-469L | 54.0% / 52.2% | 2.45 | Linnea / Illuga / Lyney | [v7.3] 1. 林莉叶 | `J0Di9G0YEaGSin8bJ6HwupcgDDKgA8ogDUKQBNkgJWIiBkQhJOJSHkUjJIJiR0YkD3AA` |
| 5 | 52.2% | [49.1; 55.3] | 522W-478L | 53.4% / 51.0% | 2.36 | Linnea / Illuga / Mavuika | LiveMeta-139 (1315-1612-1614) | `J6Di9G0nHfLiRR0NIJAyl2okJ1HxiuEPGEGgusogFDLCBkcMIKBi2UQbI6KCRwQgJkAA` |
| 6 | 52.0% | [48.9; 55.1] | 520W-480L | 50.6% / 53.4% | 2.41 | Linnea / Illuga / Mavuika | Mavuika-Illuga-Linnea (Evil Dragon OTK v7.3) | `J0Di9G0YHaHhiuEbJ6Hyun8gCTJxA7kgDEKgBMogDWKQBtkjIYLSR0QkJHJSakUmD6AA` |
| 7 | 51.5% | [48.4; 54.6] | 515W-485L | 54.6% / 48.4% | 2.40 | Linnea / Jahoda / Mualani | LiveMeta-101 (1214-1516-1614) | `J6LiA2EgGzLCBB0jDYGRiroMJ6Dy9H8bGOGiumogJmGiuUckJHJSOEUiE6Ay9AYgDEAA` |
| 8 | 50.8% | [47.7; 53.9] | 508W-492L | 51.6% / 50.0% | 2.40 | Linnea / Illuga / Mavuika | 莉邪-5 (Linnea-Illuga-Mavuika / Evil Dragon OTK 7.0) | `J0Hiim0YHaHhuuEbJ6LyA38gCTJxBLkgDEKgBsogDWKQONkkIXLSR0UmJKJQavQkD0AA` |
| 9 | 49.6% | [46.5; 52.7] | 496W-504L | 47.4% / 51.8% | 2.27 | Linnea / Jahoda / Hydro Tulpa | [v7.3] 3. 邪龙OTK7.1 | `J6HiimEbIKGyun8gJzLyAw4gCUJwBMogDGKgBtkhDeKSHh0jJIJSR0UkD3JAavQmGKAA` |
| 10 | 48.5% | [45.4; 51.6] | 485W-515L | 50.6% / 46.4% | 2.40 | Linnea / Mavuika / Jahoda | LiveMeta-138 (1315-1516-1614) | `J0LhBN4YJqESuh0nJPFQisogCTJyHkcgI0KBf+ENIZLiBmogJGBS9EcmDKKhA7oND5AA` |
| 11 | 47.6% | [44.5; 50.7] | 476W-524L | 47.6% / 47.6% | 2.75 | Linnea / Jahoda / Yumemizuki Mizuki | LiveMeta-163 (1514-1516-1614) | `J+Di9GEhH+KyAx0UJcLgMn0gEEJiBkcYJKJSRzIkGFCi9AYQIzKBXgYgJ0LyA38HIdAA` |
| 12 | 45.9% | [42.8; 49.0] | 459W-541L | 42.0% / 49.8% | 2.66 | Linnea / Lyney / Navia | LiveMeta-128 (1310-1608-1614) | `J0Dh2RkhGODC8lIODqGSjzgJJnGik2oMIKIwA+kkGXAw6tkhGeJSf38gDECg9PQkJHAA` |
| 13 | 44.8% | [41.7; 47.9] | 448W-552L | 48.6% / 41.0% | 2.69 | Escoffier / Linnea / Hydro Tulpa | LiveMeta-050 (1115-1614-2206) | `JaRWzoIUJDW2mYEkJ2YlB9gTK2X12NAQHaRW9goUHDZGCIMfE6ZENvYgE8ZmCAcTH0QE` |
| 14 | 44.7% | [41.6; 47.8] | 447W-553L | 46.0% / 43.4% | 2.41 | Linnea / Jahoda / Mualani | 莉邪-2 (Linnea-Jahoda-Mualani) | `KKLju2IcHKPDBIAhKDPxBZghDUOhB8shDmORH9oiIuPTOUYlJXNRSPUnEKNCa4scGeEB` |
| 15 | 42.7% | [39.7; 45.8] | 427W-573L | 43.0% / 42.4% | 2.48 | Linnea / Arlecchino / Hydro Tulpa | LiveMeta-137 (1314-1614-2206) | `J/DhysYNIBCy9B0YGKKhMkwUJqKiMgQmFKCh0bogDGGhTMgnIPJCAzQbD6JCAzQgJ2AA` |
| 16 | 42.0% | [39.0; 45.1] | 420W-580L | 48.8% / 35.2% | 3.06 | Escoffier / Lyney / Linnea | LiveMeta-043 (1115-1310-1614) | `IkJSBxoKKHHihDsoIfJiB0saITMyM00NDqOSB7skIiHjywUaDlKSlJcVKMHxyoQUITEB` |
| 17 | 37.6% | [34.6; 40.6] | 376W-624L | 38.2% / 37.0% | 2.31 | Linnea / Columbina / Hydro Tulpa | 莉邪-1 (Linnea-Columbina-HydroTulpa) | `J2HiBmwYIKGyin8bJ6LwA30gBzLQBMogDEKiBh0gJGJSOEUkD3JAR/QlEOIxXgMNEJAA` |
| 18 | 36.7% | [33.8; 39.7] | 367W-633L | 37.8% / 35.6% | 2.76 | Linnea / Furina / Illuga | LiveMeta-097 (1211-1612-1614) | `J3HhM2wgJkLSOB0PGECgl+kQJIJxfwggJEJRf4okD1JBRzMKE0KyBgYKD0IhBzsdIMAA` |
| 19 | 36.6% | [33.7; 39.6] | 366W-634L | 39.4% / 33.8% | 2.61 | Escoffier / Linnea / Hydro Tulpa | LiveMeta-048 (1115-1614-2206) | `ITJSKn4QIDGyTH0ZIFEwitkMHaCx9IogIzEilQQbJ6Lwf/QbCaJwBsogG0KQBtkjECAA` |
| 20 | 34.7% | [31.8; 37.7] | 347W-653L | 36.8% / 32.6% | 2.56 | Linnea / Jahoda / Mualani | LiveMeta-100 (1214-1516-1614) | `J2LiRWEgG2HCvh0jB4LSBGogJmKifwMkDHGgBvQYJaLgHn0PJ0DyygMhIOJCRUcYEKAA` |
| 21 | 33.6% | [30.7; 36.6] | 336W-664L | 35.4% / 31.8% | 3.08 | Linnea / Arlecchino / Illuga | LiveMeta-136 (1314-1612-1614) | `J6HhyMYjJoLSgh0kE1JgRZ0mGKCh9IoPJ0LwRvUYDkKgRI4kCWHQNo4kJHJygmocDoAA` |
| 22 | 31.9% | [29.1; 34.9] | 319W-681L | 33.8% / 30.0% | 2.71 | Linnea / Columbina / Illuga | Columbina-Illuga-Linnea (Lunar-Crystallize Linnea) | `J7Lie2wlJiDS6W4OJ5Ai6nIOJ6LyRX8kIlJiRkAkFmIyajEmI6IygjMoJCHy1E8dJ0AA` |
| 23 | 29.3% | [26.6; 32.2] | 293W-707L | 35.4% / 23.2% | 2.78 | Linnea / Escoffier / Hydro Tulpa | LiveMeta-049 (1115-1614-2206) | `J3LiAxUPICGyO30bG6Ch9JUVGXIxAwMJE3GyMwYjDCGhlZMPDyBCyjINE5Ay2QYQFTAA` |
| 24 | 28.6% | [25.9; 31.5] | 286W-714L | 25.0% / 32.2% | 2.83 | Linnea / Jahoda / Sayu | [v7.3] 4. 早莉雅 | `J9Di52EOFHICRX8kJ1Dx9H4PF0HhipEYIaKyAxsgDELgBs4gIWLCExwhDTKQHtkhIeAA` |
| 25 | 26.8% | [24.1; 29.6] | 268W-732L | 28.0% / 25.6% | 2.76 | Linnea / Columbina / Mualani | 莉邪-3 (Linnea-Columbina-Mualani) | `KGLjTW0ZHKLCi78hKDPzBYAhCEPRB34hJGMjHzMiIuPTOUYlJXNRSPUmEONCawcnEaEB` |
| 26 | 23.6% | [21.1; 26.3] | 236W-764L | 25.8% / 21.4% | 2.59 | Linnea / Lyney / Hydro Tulpa | LiveMeta-129 (1310-1614-2206) | `J6LhBhkZIFCy8n0bIKFgk5cjICIxMroPICExkzMQGTFRVzMNE5CxyjsVD3BB9AMNDJAA` |
| 27 | 19.4% | [17.1; 22.0] | 194W-806L | 17.0% / 21.8% | 3.01 | Linnea / Jahoda / Xilonen | [v7.3] 5. 莉希雅 | `KFPjRmIQHkFj9YAZKKLz3BwhImOyB7oiHDOTFB0iIuPDHyokJoMhSOolD3KRE+sVJbEB` |
| 28 | 10.0% | [8.3; 12.0] | 100W-900L | 11.2% / 8.8% | 3.02 | Hu Tao / Illuga / Linnea | LiveMeta-123 (1307-1612-1614) | `AWBy6m0dJ5LiRXUQCDLgHukkDnGQ3OoYEKAy9EcPEkDi1l4YI6KCHkUQHWLBRNkJDXAA` |
| 29 | 6.5% | [5.1; 8.2] | 65W-935L | 5.8% / 7.2% | 2.72 | Linnea / Chiori / Columbina | LiveMeta-113 (1217-1609-1614) | `KFLigaUiJ+PDOh4NJyOjfIAlDXEy9CwQJJOSUAQZD1Kji0cRIjHj9DIPJaNRb+okJREB` |

## Top 10 e confronto con v7 (1000 partite)

| Deck v9 | v9 score vs deck20 | v7 score vs deck20 (1000) | Delta v9-v7 |
|---|---:|---:|---:|
| LiveMeta-096 (1211-1516-1614) | 57.8% | 48.1% | +9.7 pt |
| 莉邪-4 (Linnea-Lyney-Illuga) | 57.2% | 53.2% | +4.0 pt |
| LiveMeta-168 (1612-1614-2206) | 56.2% | 52.4% | +3.8 pt |
| [v7.3] 1. 林莉叶 | 53.1% | 47.0% | +6.1 pt |
| LiveMeta-139 (1315-1612-1614) | 52.2% | 50.6% | +1.6 pt |
| Mavuika-Illuga-Linnea (Evil Dragon OTK v7.3) | 52.0% | 51.6% | +0.4 pt |
| LiveMeta-101 (1214-1516-1614) | 51.5% | — | — |
| 莉邪-5 (Linnea-Illuga-Mavuika / Evil Dragon OTK 7.0) | 50.8% | — | — |
| [v7.3] 3. 邪龙OTK7.1 | 49.6% | 50.1% | -0.5 pt |
| LiveMeta-138 (1315-1516-1614) | 48.5% | — | — |

Nota: i primi 3 (LiveMeta-096 57.8%, 莉邪-4 57.2%, LiveMeta-168 56.2%) sono entro l'intervallo di confidenza reciproco; serve conferma 5000/H2H per il vincitore.

## Variante LiveMeta-096 modificata (test locale)

- Originale: 1× Skyward Harp. Variante utente: **−1 Skyward Harp, +1 Witch's Homework** (quindi 2× Witch's Homework).
- Share code variante: `JlISOH4NFpDC2R0YJKJwavQnEPIyKgYJEHIyRwYbIKJCAwMmJKFQivQMG6KifwQMJKAA`.
- Test v9 vs deck20, 1000 partite, seed 42: **55.60%** (556W-444L, Wilson [52.50; 58.65], Elo +39.1, McNemar p=0.0004). Originale nella stessa fase: **57.8%** (578W-422L). Delta −2.2 pt, dentro il rumore tra run (stesso seed ma percorsi partita diversi).

## Note sul pool v9

- I 29 share code sono gli stessi del torneo v7 (nessun nuovo codice Linnea nel repo tag v9.0.0), ma il pilota v9 cambia sensibilmente i risultati: LiveMeta-096 (Jahoda/Linnea/Furina) passa da 48.1% a 57.8%, 莉邪-4 da 53.2% a 57.2%, LiveMeta-168 da 52.4% a 56.2%.
- Deck20 di riferimento: 49.6% nel test v9 contro se stesso (coerente col 50%).

## Deck extra testato su richiesta (2026-12-29)

- Share code: `J0Dh/GwQJjHSCH8QJ4HwO5cYCqFAiqQgE0IRBDMgIWLQBukgDnKSB0UjJIJQR/QkD3AA`
- Personaggi: **Linnea / Furina / Illuga** (30 carte).
- Test v9 vs v9 vs deck20, 1000 partite, seed 42, paired-mirror, 0 errori: **42.80%** (428W-572L, Wilson [39.77; 45.89], Elo −50.4, McNemar p < 0.0001; seat 0 43.6%, seat 1 42.0%, round medi 2.77).
- Risultato sotto il 50% e sotto il deck20 di riferimento (49.6%): non entra nella top 10 del torneo v9.
