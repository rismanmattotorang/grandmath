# Changes to Zed

GrandMath links Zed unchanged, except for the crates here (`GM-SHELL-5`). They are copies of Zed's crates at the pinned commit and stay under GPL-3.0-or-later, see [LICENSE-GPL](LICENSE-GPL).

| Crate | Change | Why | Can go when |
|---|---|---|---|
| `paths` | `APP_NAME` is `"GrandMath"` | It names the data, settings, log and cache folders. `set_custom_data_dir` moves only data and settings, so on macOS the logs and caches of an installed Zed would be shared and its `telemetry.log` overwritten. Zed's comment asks forks to change this constant. | Zed lets a linking app set the name |

When the pin moves, copy the crate again and repeat the change.
