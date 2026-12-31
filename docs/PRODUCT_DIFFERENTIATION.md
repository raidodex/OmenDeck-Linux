# Product Differentiation

OmenDeck Linux is deliberately **not** a clone of OMEN Space, OHMAN, `victus-hub`, or `omenctl`. Each project serves a different trade-off on Linux.

| Aspect | OmenDeck Linux (v0.1) | `omenspace/omen-space` | `P4R1H/ohman` | `SwarritSrivastava/omenctl` |
| --- | --- | --- | --- | --- |
| Primary Goal | Lightweight, honest, read-only-first diagnostics & safe monitoring | Full-featured control suite (MUX, charge limit, RGB, UV) | Low-level WMI/EC control for unsupported boards | Quick Python fan/mode utility |
| License | **MIT** | GPL-3.0 | GPL-3.0 / GPL-2.0 module | GPL-3.0 |
| Custom Kernel Driver / DKMS | **None** | `hp-wmi` + `hp-omen-extra` DKMS | `ohman-wmi` DKMS | Blacklists `hp_wmi` |
| Always-on Root Daemon | **None** (optional on-demand Polkit helper) | `omen-space-daemon` (root D-Bus) | `ohman-helper` (root Unix socket) | Root writes |
| Raw EC / WMI Writes | **Disabled** in v0.1 | Via DKMS sysfs | Via `/dev/ohman-wmi` ioctl | Direct |
| Unverified `0 RPM` Handling | Explicitly flagged `UnverifiedZero` (never treated as stopped) | Depends on driver | Depends on board profile | Not differentiated |
| `8C78` Claim | Partial / unresolved honestly documented | Check upstream matrix | Listed without `✓`; owner reports >4.8k override | Not verified |
| Stack | Rust + GTK4 / Libadwaita | Rust + GTK4 / Libadwaita | C# / native helper + C module | Python CustomTkinter / curses |
| Secure Boot Impact | **Zero** (no unsigned module to MOK-sign) | Requires DKMS signing if Secure Boot on | Requires DKMS signing if Secure Boot on | Module blacklist caveats |

## Where OmenDeck Linux Fits Best

- Users who want **clean, honest telemetry and exportable redacted diagnostics** without modifying kernel modules or disabling Secure Boot.
- Owners of newly released boards (like `8C78`) who want to inspect what upstream `hp_wmi` actually exposes before risking out-of-tree EC writes.
- Developers and contributors evaluating Raido Dex tooling with a permissive MIT codebase and reproducible fixture-based tests.

When a user specifically needs EC-level fan overrides beyond firmware limits today (and accepts custom DKMS + root-helper trade-offs), linking transparently to upstream research (`P4R1H/ohman`, `omenspace/omen-space`) is more honest than pretending v0.1 replaces them.
