# Torneo Retaim v7 — deck Linnea (v7 vs v7)

Salvato il 2026-12-26 su richiesta utente. Dati riproducibili per future domande/decisioni.

## Setup
- Pool: repo `piovium/retaim-invokation` (v8.9-koth-live binary), pool `decks/*.toml`.
- Candidati: **29 deck unici con Linnea** (share ID personaggio `638`) estratti da `community.toml` (9), `meta.toml` (2), `live_meta.toml` (18), decodificando gli share code.
- Motore: `~/retaim-v7/retaim-ai arena` nativo Metal FP16.
- Modello: **v7 vs v7**, stesso checkpoint `~/retaim-v7/pt_bw_d384_l6_v7_final.ema.safetensors` su entrambi i lati.
- Policy: raw 0-sim (`policy(0-sim)`), stessa modalità del bridge locale (`--search-sims 0`).
- Riferimento (Side B): deck 20 Retaim `[v7.3] 3. 邪龙OTK7.1`, share code `J6HiimEbIKGyun8gJzLyAw4gCUJwBMogDGKgBtkhDeKSHh0jJIJSR0UkD3JAavQmGKAA` (Linnea + Jahoda + Hydro Tulpa).
- Formato: coppie paired-mirror con seat scambiati, seed 42, 1000 partite per candidato (fase 1), poi 5000 partite per i primi 5 e 5000 partite per ogni coppia del round-robin top 3. 0 errori/pareggi.

## Fase 1 — tutti i 29 deck Linnea vs deck20 (1000 partite ciascuno)
| Rank | Score vs deck20 | Idx | Pool | Deck | Share code |
|---:|---:|---:|---|---|---|
| 1 | 53.20% | 3 | community | 莉邪-4 (Linnea-Lyney-Illuga) | `KJHi6xoPJ6PTRoAlKFHy9TQQFEMyBJQhGjMyBaAhDUOhB8shDmORa9onDqOxc+olD0EB` |
| 2 | 52.40% | 27 | live_meta | LiveMeta-168 (1612-1614-2206 / Illuga-Linnea-Hydro Tulpa) | `J/LiRQsgJjHSuh0nGPCi9DIJI3CC2WogD2JABMokG3GiigMgJkKgR8ojJCJQBtknJyAA` |
| 3 | 51.60% | 4 | meta | Mavuika-Illuga-Linnea (Evil Dragon OTK v7.3) | `J0Di9G0YHaHhiuEbJ6Hyun8gCTJxA7kgDEKgBMogDWKQBtkjIYLSR0QkJHJSakUmD6AA` |
| 4 | 50.60% | 25 | live_meta | LiveMeta-139 (1315-1612-1614) | `J6Di9G0nHfLiRR0NIJAyl2okJ1HxiuEPGEGgusogFDLCBkcMIKBi2UQbI6KCRwQgJkAA` |
| 5 | 50.10% | 6 | community | [v7.3] 3. 邪龙OTK7.1 (deck20 riferimento) | `J6HiimEbIKGyun8gJzLyAw4gCUJwBMogDGKgBtkhDeKSHh0jJIJSR0UkD3JAavQmGKAA` |
| 6 | 49.70% | 28 | community | 莉邪-5 (Linnea-Illuga-Mavuika) | `J0Hiim0YHaHhuuEbJ6LyA38gCTJxBLkgDEKgBsogDWKQONkkIXLSR0UmJKJQavQkD0AA` |
| 7 | 49.20% | 20 | live_meta | LiveMeta-128 (1310-1608-1614) | `J0Dh2RkhGODC8lIODqGSjzgJJnGik2oMIKIwA+kkGXAw6tkhGeJSf38gDECg9PQkJHAA` |
| 8 | 48.10% | 14 | live_meta | LiveMeta-096 (1211-1516-1614) | `JlISOH4NFpDC2R0YJKJwavQnEPIyKgYJEHIyRwYbIKJCAwMIJAFQivQMG6KifwQMJKAA` |
| 9 | 47.00% | 7 | community | [v7.3] 1. 林莉叶 | `J0Di9G0YEaGSin8bJ6HwupcgDDKgA8ogDUKQBNkgJWIiBkQhJOJSHkUjJIJiR0YkD3AA` |
| 10 | 46.20% | 22 | live_meta | LiveMeta-136 (1314-1612-1614) | `J6HhyMYjJoLSgh0kE1JgRZ0mGKCh9IoPJ0LwRvUYDkKgRI4kCWHQNo4kJHJygmocDoAA` |
| 11 | 44.40% | 24 | live_meta | LiveMeta-138 (1315-1516-1614) | `J0LhBN4YJqESuh0nJPFQisogCTJyHkcgI0KBf+ENIZLiBmogJGBS9EcmDKKhA7oND5AA` |
| 12 | 44.30% | 26 | live_meta | LiveMeta-163 (1514-1516-1614) | `J+Di9GEhH+KyAx0UJcLgMn0gEEJiBkcYJKJSRzIkGFCi9AYQIzKBXgYgJ0LyA38HIdAA` |
| 13 | 44.00% | 23 | live_meta | LiveMeta-137 (1314-1614-2206) | `J/DhysYNIBCy9B0YGKKhMkwUJqKiMgQmFKCh0bogDGGhTMgnIPJCAzQbD6JCAzQgJ2AA` |
| 14 | 42.70% | 17 | live_meta | LiveMeta-101 (1214-1516-1614) | `J6LiA2EgGzLCBB0jDYGRiroMJ6Dy9H8bGOGiumogJmGiuUckJHJSOEUiE6Ay9AYgDEAA` |
| 15 | 42.60% | 1 | community | 莉邪-2 (Linnea-Jahoda-Mualani) | `KKLju2IcHKPDBIAhKDPxBZghDUOhB8shDmORH9oiIuPTOUYlJXNRSPUnEKNCa4scGeEB` |
| 16 | 40.10% | 13 | live_meta | LiveMeta-050 (1115-1614-2206) | `JaRWzoIUJDW2mYEkJ2YlB9gTK2X12NAQHaRW9goUHDZGCIMfE6ZENvYgE8ZmCAcTH0QE` |
| 17 | 37.40% | 10 | live_meta | LiveMeta-043 (1115-1310-1614) | `IkJSBxoKKHHihDsoIfJiB0saITMyM00NDqOSB7skIiHjywUaDlKSlJcVKMHxyoQUITEB` |
| 18 | 36.00% | 11 | live_meta | LiveMeta-048 (1115-1614-2206) | `ITJSKn4QIDGyTH0ZIFEwitkMHaCx9IogIzEilQQbJ6Lwf/QbCaJwBsogG0KQBtkjECAA` |
| 19 | 33.50% | 2 | community | 莉邪-1 (Linnea-Columbina-HydroTulpa) | `J2HiBmwYIKGyin8bJ6LwA30gBzLQBMogDEKiBh0gJGJSOEUkD3JAR/QlEOIxXgMNEJAA` |
| 20 | 33.00% | 8 | community | [v7.3] 4. 早莉雅 | `J9Di52EOFHICRX8kJ1Dx9H4PF0HhipEYIaKyAxsgDELgBs4gIWLCExwhDTKQHtkhIeAA` |
| 21 | 32.70% | 15 | live_meta | LiveMeta-097 (1211-1612-1614) | `J3HhM2wgJkLSOB0PGECgl+kQJIJxfwggJEJRf4okD1JBRzMKE0KyBgYKD0IhBzsdIMAA` |
| 22 | 31.70% | 16 | live_meta | LiveMeta-100 (1214-1516-1614) | `J2LiRWEgG2HCvh0jB4LSBGogJmKifwMkDHGgBvQYJaLgHn0PJ0DyygMhIOJCRUcYEKAA` |
| 23 | 31.40% | 9 | community | [v7.3] 5. 莉希雅 | `KFPjRmIQHkFj9YAZKKLz3BwhImOyB7oiHDOTFB0iIuPDHyokJoMhSOolD3KRE+sVJbEB` |
| 24 | 25.90% | 5 | meta | Columbina-Illuga-Linnea (Lunar-Crystallize Linnea) | `J7Lie2wlJiDS6W4OJ5Ai6nIOJ6LyRX8kIlJiRkAkFmIyajEmI6IygjMoJCHy1E8dJ0AA` |
| 25 | 25.00% | 0 | community | 莉邪-3 (Linnea-Columbina-Mualani) | `KGLjTW0ZHKLCi78hKDPzBYAhCEPRB34hJGMjHzMiIuPTOUYlJXNRSPUmEONCawcnEaEB` |
| 26 | 22.10% | 12 | live_meta | LiveMeta-049 (1115-1614-2206) | `J3LiAxUPICGyO30bG6Ch9JUVGXIxAwMJE3GyMwYjDCGhlZMPDyBCyjINE5Ay2QYQFTAA` |
| 27 | 17.10% | 21 | live_meta | LiveMeta-129 (1310-1614-2206) | `J6LhBhkZIFCy8n0bIKFgk5cjICIxMroPICExkzMQGTFRVzMNE5CxyjsVD3BB9AMNDJAA` |
| 28 | 7.20% | 19 | live_meta | LiveMeta-123 (1307-1612-1614) | `AWBy6m0dJ5LiRXUQCDLgHukkDnGQ3OoYEKAy9EcPEkDi1l4YI6KCHkUQHWLBRNkJDXAA` |
| 29 | 6.00% | 18 | live_meta | LiveMeta-113 (1217-1609-1614) | `KFLigaUiJ+PDOh4NJyOjfIAlDXEy9CwQJJOSUAQZD1Kji0cRIjHj9DIPJaNRb+okJREB` |

## Fase 2 — conferma 5000 partite dei primi 5 vs deck20
| Rank | Deck | Score (5000) | Wilson 95% | McNemar |
|---:|---|---:|---|---|
| 1 | 莉邪-4 (Linnea-Lyney-Illuga) | **54.64%** (2732W-2268L) | [53.26; 56.02] | p < 0.0001 |
| 2 | LiveMeta-168 (Illuga-Linnea-Hydro Tulpa) | **53.14%** (2657W-2343L) | [51.75; 54.52] | p < 0.0001 |
| 3 | Mavuika-Illuga-Linnea (Evil Dragon OTK v7.3) | 49.98% (2499W-2501L) | [48.59; 51.37] | p = 1.00 |
| 4 | LiveMeta-139 (Mavuika-Illuga-Linnea) | 50.46% (2523W-2477L) | [49.07; 51.84] | p = 0.5385 |
| 5 | [v7.3] 3. 邪龙OTK7.1 = deck20 riferimento | 50.06% (2503W-2497L) | [48.67; 51.45] | p = 0.9011 |

## Fase 3 — round-robin top 3 (5000 partite per coppia)
- **LiveMeta-168 vs 莉邪-4**: LiveMeta-168 vince **60.30%** (3015-1985; p < 0.0001).
- **莉邪-4 vs Mavuika-Illuga-Linnea v7.3**: 莉邪-4 vince **51.54%** (2577-2423; p = 0.0304).
- **LiveMeta-168 vs Mavuika-Illuga-Linnea v7.3**: LiveMeta-168 vince **54.12%** (2706-2294; p < 0.0001).

Classifica H2H: **LiveMeta-168 2-0** > 莉邪-4 1-1 > Mavuika-Illuga-Linnea 0-2.

Nota: ranking non transitivo. Contro deck20 vince 莉邪-4 (54.64%), ma in H2H LiveMeta-168 batte 莉邪-4 60-40.

## Perché LiveMeta-168 (Illuga) è diverso dal test “Jahoda → Illuga”
- Test precedente: sostituito solo Jahoda con Illuga nelle stesse 30 carte del deck20 + policy adattata; Illuga 47.1% vs Jahoda 52.9% (6000 partite policy-vs-policy).
- LiveMeta-168 usa lista diversa: **−1 Flow Convergence, −2 The Narzissenkreuz Adventure; +1 Elk With Fanged Antlers, +2 Tideseal Stone** (personaggi Linnea, Hydro Tulpa, Illuga). Toglie le Narz che con Illuga perdono il draw da doppio Bow e aggiunge Tideseal Stone (tax alle carte avversarie) + Elk (talent Illuga/Nightingale/Aedon).
- Quindi: con la lista giusta e v7, Illuga+Hydro Tulpa è migliore di Jahoda+Hydro Tulpa; come semplice sostituzione nel deck20 no.

## Scelta utente
L'utente preferisce divertirsi con **Linnea + Jahoda + Hydro Tulpa**; la policy salvata resta quella del deck20 (`policies/linnea_jahoda_hydro_tulpa_otk.policy`).
