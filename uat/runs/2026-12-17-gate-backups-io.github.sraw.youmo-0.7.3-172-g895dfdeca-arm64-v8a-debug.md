# Gate 3: backups

New build: `io.github.sraw.youmo-0.7.3-172-g895dfdeca-arm64-v8a-debug.apk` (io.github.sraw.youmo.debug 0.7.3-172-g895dfdeca)
Items: `runs/gates/20261217-053413-backups/`

Round the platforms: the new build upgraded from the v0.3.2 fixture, 繁体 and 性能档位 changed and changed back from its keyboard and settings (so it wrote those files), 备份全部; iOS's and HarmonyOS's turns by `youmo-backup again`, compared by `youmo-backup dump`. Old → new: each fixture's backup.zip restored into a clean new build; v0.3.0's refused (its learning no longer read), nothing of it restored. Debug build: the fixtures' zips retargeted to its id.

| scenario | result | detail |
|---|---|---|
| android → ios | PASS |  |
| android → ios → ohos | PASS |  |
| android → ohos | PASS |  |
| android → ohos → ios | PASS |  |
| android → windows | PASS |  |
| android → ios → ohos → android | PASS | backup: youmo_2026-12-17T13-36-25Z.youmobackup |
| android → ohos → ios → android | PASS | backup: youmo_2026-12-17T13-36-47Z.youmobackup |
| android → windows → android | PASS | backup: youmo_2026-12-17T13-37-09Z.youmobackup |
| a new iPhone's → android | PASS | backup: youmo_2026-12-17T13-37-32Z.youmobackup |
| after them all, typed | PASS | check: 13/13 ok |
| android → ios → ohos → android, a clean install | PASS | backup: youmo_2026-12-17T13-38-40Z.youmobackup |
| v0.3.0 backup → new (refused) | PASS | import-refused: refused gate-1797514729.zip |
| v0.3.1 backup → new | PASS | check: 13/13 ok |
| v0.3.2 backup → new | PASS | check: 13/13 ok |
| v0.4.0 backup → new | PASS | check: 13/13 ok |

Gate: **PASS**
