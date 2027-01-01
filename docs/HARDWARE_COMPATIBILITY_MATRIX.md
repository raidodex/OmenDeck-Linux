# Hardware Compatibility Matrix

This matrix records **verified evidence only**. Sharing a product family (HP OMEN or HP Victus) does **not** make another board ID compatible. Read-only telemetry support never implies hardware-control support.

## Evidence Classifications

| Classification | Meaning |
| --- | --- |
| **Not tested** | No physical snapshot or synthetic fixture matching this board/configuration has been reviewed. |
| **Synthetic fixture tested** | Exercised solely against offline mock `/sys` and `/proc` trees in automated CI tests. **Not** physical hardware proof. |
| **Physically observed** | Observed in at least one real redacted diagnostic snapshot (single machine / single boot unless stated otherwise). |
| **Repeated physical validation** | Confirmed across multiple boots/load states on the same board and BIOS version, or across multiple independent units. |
| **Independently verified** | Reproduced without conflicting third-party EC override modules loaded (such as `/dev/ohman-wmi`) with documented evidence. |
| **Disabled by safety** | Intentionally locked off in `v0.1.x` regardless of sensor detection (`fan_control_write`, custom curves, `platform_profile_write`, raw EC access). |

## Physical Hardware Compatibility Table

| Manufacturer | Product Family | Board ID | CPU Platform | GPU Config | Linux Distro | Kernel | Hardware Discovery | CPU Telemetry | GPU Telemetry | Battery Telemetry | Fan RPM Telemetry | Platform-Profile Detection | Hardware-Control Verification | Testing Evidence | Known Limitations |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| HP | OMEN by HP Gaming Laptop 16-wf1xxx | `8C78` (BIOS `F.20`) | Intel Core i7-14650HX (24 logical CPUs) | NVIDIA GeForce RTX 4060 Laptop GPU (driver `620.85.02`) | Ubuntu `24.04.5 LTS` | `7.0.0-56-generic` (`x86_64`) | **Physically observed** (1 unit, 1 snapshot) | **Physically observed** (1 unit, 1 snapshot; `Package id 0` fix verified in synthetic tests) | **Physically observed** via `nvidia-smi` (1 unit, 1 snapshot) | **Physically observed** (`BAT1`, est. health `~82.65%`, sysfs `cycle_count=0`) | **Physically observed** (`2500` / `2500` RPM read-only; matched side-by-side OHMAN readout — **`/dev/ohman-wmi` present**) | **Physically observed** (class interface `hp-wmi`, `low-power` / `balanced` / `performance`, read-only) | **Disabled by safety** (fan control, custom curves, profile writes, raw EC) | 1 physical system: 1 diagnostic snapshot + 1 contemporaneous OHMAN side-by-side screenshot (`v0.1.0-beta.1`, see [evidence](validation-evidence/8c78-omendeck-ohman-comparison-2027-01-01.png)). Not independently verified. | `/dev/ohman-wmi` was active (OmenDeck Linux never accesses it; `hp_wmi`-only readback not isolated); matching displayed `2500`/`2500` RPM is not independent physical fan verification; `pwm1_enable=2` remains unresolved (correlated once with OHMAN `Auto`); unlabeled `acpitz` `10.0 C` marked uncertain; earlier owner report recorded raw `0` RPM (unresolved); `v0.1.1-beta.1` GUI check pending. |
| HP | Other OMEN 15 / 16 / 17 models | Any non-`8C78` board | Not tested | Not tested | Not tested | Not tested | **Not tested** | **Not tested** | **Not tested** | **Not tested** | **Not tested** | **Not tested** | **Disabled by safety** | None | Do **not** infer compatibility from sharing the OMEN family name. Submit a report via [HARDWARE_REPORT_TEMPLATE.md](HARDWARE_REPORT_TEMPLATE.md). |
| HP | Victus 15 / 16 models | Any board ID | Not tested | Not tested | Not tested | Not tested | **Not tested** | **Not tested** | **Not tested** | **Not tested** | **Not tested** | **Not tested** | **Disabled by safety** | None | Do **not** infer compatibility from sharing HP `hp_wmi`. Standard read-only Linux interfaces may work, but board quirks are unverified. |

## Synthetic Fixture Coverage (Non-Physical — Not Hardware Support Claims)

These offline scenarios validate discovery logic, safety boundaries, and graceful degradation without claiming physical compatibility for any laptop model:

| Scenario / Fixture | Board Class | Evidence Classification | What Is Exercised |
| --- | --- | --- | --- |
| `8c78-physical-positive-rpm-bios-f20.json` + `fixture_12` | `Omen8c78RpmObserved` | **Synthetic fixture tested** (derived from 1 redacted snapshot) | Positive `2500` / `2500` RPM, `Package id 0` (`48.0 C`) vs `Core 8` (`42.0 C`), uncertain `acpitz` `10.0 C`, `cycle_count=0` vs missing `None`, CPU 2nd-poll delta, `/dev/ohman-wmi` caveat, disabled writes |
| `8c78-ubuntu-24.04.5-kernel-7.0.0-56.json` + `fixture_01` | `Omen8c78UnresolvedFan` | **Synthetic fixture tested** | Raw `0` RPM stays `UnverifiedZero` (never plotted as stopped), legacy ACPI fallback, partial `nvidia-smi` (`P0` never implies load) |
| Reindexed `hwmon` (`hwmon0` / `hwmon14` / `hwmon42`) | `HpUnverified` | **Synthetic fixture tested** | Zero hardcoded `hwmon` indexes across non-`8C78` HP boards |
| Missing sensors / missing `hwmon` / missing `platform-profile` | `GenericUnknown` / `HpUnverified` | **Synthetic fixture tested** | Clean `Unavailable` states with zero fabricated defaults |
| Multiple batteries (`BAT0` + `BAT1`, `energy_*` + `charge_*`) | `HpUnverified` | **Synthetic fixture tested** | Dynamic power-supply enumeration, mixed energy/charge units, missing `cycle_count` → `None` |
| GPU variants (full `nvidia-smi`, partial `[N/A]`, absent / iGPU-only) | `HpUnverified` / `GenericUnknown` | **Synthetic fixture tested** | Strict parsing, timeout handling, zero synthetic utilization from P-state |
| Positive fan RPM on non-`8C78` HP board | `HpUnverified` | **Synthetic fixture tested** | Stays `HpUnverified` (does not misclassify as `8C78`); fan writes stay `DisabledBySafety` |
| Uncertain `acpitz` readings (`10.0 C` unlabeled vs labeled / `>= 20 C`) | `HpUnverified` | **Synthetic fixture tested** | Flags only unlabeled `acpitz < 20 C`; raw reading preserved |
| Permission-denied sysfs (`chmod 000` on POSIX) | `HpUnverified` / `GenericUnknown` | **Synthetic fixture tested** | Clean `PermissionDenied` state across `power_supply`, `hwmon`, and `platform-profile` |
| Incomplete DMI identity (missing board, vendor, BIOS, product) | `GenericUnknown` | **Synthetic fixture tested** | Safe degradation without panics or fake board classification |

## Related Documentation

- Validation procedure for new machines: [HARDWARE_VALIDATION_PROTOCOL.md](HARDWARE_VALIDATION_PROTOCOL.md)
- Redacted report format: [HARDWARE_REPORT_TEMPLATE.md](HARDWARE_REPORT_TEMPLATE.md)
- Detailed `8C78` evidence record: [HARDWARE_VALIDATION_8C78.md](HARDWARE_VALIDATION_8C78.md) and [HARDWARE_SUPPORT.md](HARDWARE_SUPPORT.md)
- Safety invariants: [SAFETY_MODEL.md](SAFETY_MODEL.md)
