| attack | intensity | mode | runs | mdr | goodput_per_s | banned_by | strikes_counted | honest_rate_drops | cpu_s_neighbour_mean | host_cpu_mean | host_cpu_max | frames_per_message | faithful runs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flood | 40 | full | 3 | 1.0 | 48.0 | 0.0 | 0.0 | 0.0 | 1.187 | 4.637 | 13.4 | 61.337 | 3/3 |
| flood | 40 | static-bucket | 3 | 0.873 | 42.0 | 0.0 | 0.0 | 6622.333 | 2.58 | 14.893 | 21.633 | 244.52 | 3/3 |
| flood | 40 | vanilla | 3 | 1.0 | 46.4 | 0.0 | 0.0 | 0.0 | 3.06 | 18.96 | 26.367 | 328.787 | 3/3 |
| flood | 100 | full | 3 | 1.0 | 48.0 | 0.0 | 0.0 | 0.0 | 1.653 | 7.027 | 16.367 | 30.89 | 3/3 |
| flood | 100 | static-bucket | 3 | 0.793 | 37.417 | 0.0 | 0.0 | 10381.333 | 3.4 | 17.57 | 24.2 | 120.047 | 3/3 |
| flood | 100 | vanilla | 3 | 0.973 | 46.81 | 0.0 | 0.0 | 0.0 | 8.543 | 50.48 | 67.2 | 328.43 | 0/3 |
| flood | 200 | full | 3 | 1.0 | 48.0 | 0.0 | 0.0 | 1.667 | 2.227 | 6.84 | 17.1 | 20.5 | 3/3 |
| flood | 200 | static-bucket | 3 | 0.747 | 35.81 | 0.0 | 0.0 | 25508.0 | 4.667 | 22.32 | 30.733 | 78.043 | 3/3 |
| flood | 200 | vanilla | 3 | 0.65 | 31.13 | 0.0 | 0.0 | 0.0 | 13.91 | 82.28 | 100.0 | 323.08 | 0/3 |
| none | 0 | full | 3 | 1.0 | 48.0 | 0.0 | 0.0 | 0.0 | 0.133 | 0.89 | 4.033 | 347.277 | 3/3 |
| none | 0 | static-bucket | 3 | 1.0 | 48.0 | 0.0 | 0.0 | 0.0 | 0.127 | 0.907 | 4.0 | 347.29 | 3/3 |
| none | 0 | vanilla | 3 | 1.0 | 48.0 | 0.0 | 0.0 | 0.0 | 0.13 | 0.907 | 3.667 | 347.293 | 3/3 |
| replay | 2 | full | 3 | 1.0 | 47.6 | 10.0 | 30.0 | 0.0 | 0.513 | 2.643 | 13.533 | 25.36 | 3/3 |
| replay | 2 | static-bucket | 3 | 0.87 | 41.277 | 0.0 | 8121.667 | 6974.333 | 2.713 | 15.057 | 21.933 | 263.137 | 3/3 |
| replay | 2 | vanilla | 3 | 1.0 | 47.6 | 0.0 | 16416.333 | 0.0 | 3.217 | 19.53 | 28.667 | 336.787 | 3/3 |
| replay | 8 | full | 3 | 1.0 | 47.2 | 10.0 | 30.0 | 0.0 | 0.52 | 2.623 | 14.167 | 25.687 | 3/3 |
| replay | 8 | static-bucket | 3 | 0.927 | 44.083 | 0.0 | 53197.333 | 3426.667 | 3.187 | 14.407 | 22.033 | 268.327 | 3/3 |
| replay | 8 | vanilla | 3 | 1.0 | 47.2 | 0.0 | 82022.667 | 0.0 | 3.42 | 15.367 | 26.4 | 296.26 | 3/3 |
| replay | 32 | full | 3 | 1.0 | 48.0 | 10.0 | 30.0 | 0.667 | 0.513 | 2.713 | 13.967 | 25.687 | 3/3 |
| replay | 32 | static-bucket | 3 | 1.0 | 48.0 | 0.0 | 38447.667 | 1316.333 | 2.307 | 8.317 | 22.3 | 157.453 | 3/3 |
| replay | 32 | vanilla | 3 | 1.0 | 47.6 | 0.0 | 40704.333 | 0.0 | 2.387 | 8.943 | 24.9 | 167.063 | 3/3 |

| criterion | holds |
|---|---|
| full: B banned by every neighbour in every replay run | yes |
| static-bucket and vanilla: B banned by no neighbour in any run | yes |
| full: MDR >= 0.99 at every intensity | yes |
| 0 honest false evictions in every run | yes |
| every run faithful (the testbed's fidelity criteria; a failing run is reported, not dropped) | NO |
