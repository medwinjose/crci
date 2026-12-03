| config | runs | forged_frames_per_s_per_link | evict_median_ms | evict_max_ms | verifications_per_neighbour | frames_dropped_banned | honest_false_evictions | deliv_pre | deliv_post | cpu_mean_pct | cpu_max_pct | mem_used_mib_max | rss_mib_per_node | logs_mib | cpu_s_byzantine | cpu_s_neighbour_mean | cpu_s_neighbour_max | cpu_s_other_mean |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| fresh-1000 | 3 | 0.0 | None | None | 0.0 | 0.0 | 0.0 | 1.0 | None | 6.79 | 19.53 | 725.33 | 7.46 | 40.14 | 9.27 | 2.03 | 2.32 | 0.47 |
| reference | 3 | 0.0 | None | None | 0.0 | 0.0 | 0.0 | 1.0 | None | 0.88 | 4.03 | 688.0 | 6.98 | 4.09 | 0.16 | 0.13 | 0.16 | 0.11 |
| valid-x1 | 3 | 0.0 | None | None | 0.0 | 0.0 | 0.0 | 1.0 | None | 4.43 | 13.83 | 703.67 | 7.27 | 25.2 | 2.06 | 1.21 | 1.42 | 0.48 |
| forged-x1 | 3 | 40.0 | 135.67 | 135.67 | 3.0 | 39.0 | 0.0 | 1.0 | 1.0 | 2.6 | 13.07 | 701.0 | 7.18 | 10.63 | 2.3 | 0.51 | 0.59 | 0.22 |
| forged-x8 | 3 | 320.0 | 59.67 | 68.67 | 1.57 | 97.67 | 0.0 | 1.0 | 1.0 | 2.71 | 13.03 | 705.0 | 7.24 | 10.84 | 2.35 | 0.51 | 0.59 | 0.22 |
| forged-x64 | 3 | 2560.0 | 65.33 | 67.33 | 1.3 | 155.67 | 0.0 | 1.0 | 1.0 | 2.83 | 13.73 | 703.33 | 7.24 | 10.66 | 2.61 | 0.53 | 0.61 | 0.22 |

| criterion | holds |
|---|---|
| every run faithful | yes |
| B banned by all its neighbours in every flood run | yes |
| eviction median <= 1 s and max <= 5 s in every flood run | yes |
| <= 3 signature verifications per neighbour in every flood run | yes |
| 0 honest false evictions in every run | yes |
| mean honest delivery after the ban (whole run for the references) >= 0.99 | yes |
| host memory within 10 % of the reference run of the same seed | yes |
| total log size within 2x of the load-matched reference of the same seed | yes |
| readmission run: all 10 neighbours readmit B and accept its messages again (readmitted 10, accepted after 95) | yes |
| neighbour CPU seconds at 2 560 forged frames/s per link <= 1.5x the load-matched reference | yes |
| no frame is paced in the reference runs | yes |
| in every flood run only B's neighbours ever pace a connection | yes |
| fresh flood (1 000 messages/s): neighbour CPU seconds <= 2.5x the load-matched reference | yes |
| fresh flood: total log size <= 3x the load-matched reference | yes |
| fresh flood: honest delivery >= 0.99 | yes |
