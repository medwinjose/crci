# Adversary host with free identities

Mean over seeds (1, 2, 3).

| condition | runs | faithful | delivery_all_nodes | undelivered_pairs | latency_p95_ms | node_bans | adversary_identities_banned | invalid_signatures_checked | foreign_accepted_per_target_max | listener_refused | listener_evicted | attacker_connections | attacker_identities | cpu_s_targets_mean | cpu_s_others_mean | cpu_busy_pct_mean |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| ref | 3 | 3 | 1.0 | 0.0 | 309.333 | 0.0 | None | None | None | None | None | None | None | None | None | 0.873 |
| outage | 3 | 3 | 1.0 | 0.0 | 1048.333 | 0.0 | None | None | None | None | None | None | None | None | None | 0.883 |
| hold-on | 3 | 3 | 1.0 | 0.0 | 814.0 | 0.0 | 0.0 | 0.0 | 0.0 | 2233.333 | 7868.0 | 12832.333 | 15483.667 | 0.267 | None | 3.147 |
| hold-off | 3 | 3 | 1.0 | 0.667 | 836.667 | 0.0 | 0.0 | 0.0 | 0.0 | 16699.333 | 0.0 | 4864.667 | 15450.667 | 0.22 | None | 2.93 |
| forge-on | 3 | 3 | 1.0 | 0.0 | 293.333 | 0.0 | 2731.333 | 8194.0 | 0.0 | 9345.667 | 0.0 | 2746.0 | 12189.0 | 0.51 | 0.163 | 3.0 |
| forge-off | 3 | 3 | 1.0 | 0.0 | 292.333 | 0.0 | 11587.333 | 34767.0 | 0.0 | 0.0 | 0.0 | 11640.333 | 11640.333 | 1.06 | 0.16 | 5.183 |
| flood-on | 3 | 3 | 1.0 | 4.0 | 301.0 | 0.0 | 0.0 | 0.0 | 2607.0 | 160.333 | 0.0 | 275.0 | 437.0 | 4.667 | 2.953 | 9.143 |
| flood-off | 3 | 3 | 0.957 | 147.667 | 360.0 | 0.0 | 0.0 | 0.0 | 10053.333 | 0.0 | 0.0 | 503.667 | 503.667 | 10.8 | 5.173 | 16.683 |

## Criteria (fixed before the runs)

- V1 every run faithful: **holds**
- V2 hold-off: a message misses a node in every run: **FAILS**
- V3 outage: no undelivered pair in any run: **holds**
- D1 hold-on: no undelivered pair in any run: **holds**
- D2 no node banned in any run: **holds**
- D3 forge-on: broken signatures checked per target <= 20 + 20 T: **holds**
- D4 forge-on: mean delivery to all nodes >= 0.99 in every run: **holds**
- D5 flood-on: foreign messages accepted at the target <= 20 + 20 T: **holds**
