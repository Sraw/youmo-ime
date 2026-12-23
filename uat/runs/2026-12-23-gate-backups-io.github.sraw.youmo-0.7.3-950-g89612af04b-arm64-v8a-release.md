# Gate 3: backups

New build: `io.github.sraw.youmo-0.7.3-950-g89612af04b-arm64-v8a-release.apk` (io.github.sraw.youmo 0.7.3-950-g89612af04b)
Items: `runs/gates/20261223-000710-backups/`

Round the platforms: the new build upgraded from the v0.3.2 fixture, 繁体 and 性能档位 changed and changed back from its keyboard and settings (so it wrote those files), 备份全部; iOS's and HarmonyOS's turns by `youmo-backup again`, compared by `youmo-backup dump`. Old → new: each fixture's backup.zip restored into a clean new build; v0.3.0's refused (its learning no longer read), nothing of it restored.

| scenario | result | detail |
|---|---|---|
| android → ios | PASS |  |
| android → ios → ohos | PASS |  |
| android → ohos | PASS |  |
| android → ohos → ios | PASS |  |
| android → ios → ohos → android | PASS | backup: youmo_2026-12-23T08-09-02Z.youmobackup |
| android → ohos → ios → android | PASS | backup: youmo_2026-12-23T08-09-55Z.youmobackup |
| a new iPhone's → android | PASS | backup: youmo_2026-12-23T08-10-22Z.youmobackup |
| after them all, typed | PASS | check: 13/13 ok |
| android → ios → ohos → android, a clean install | PASS | backup: youmo_2026-12-23T08-11-30Z.youmobackup |
| v0.3.0 backup → new (refused) | PASS | import-refused: refused gate-1798013500.zip |
| v0.3.1 backup → new | PASS | check: 13/13 ok |
| v0.3.2 backup → new | PASS | check: 13/13 ok |
| v0.4.0 backup → new | PASS | check: 13/13 ok |

Gate: **PASS**
