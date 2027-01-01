# Contributors

Thank you to everyone helping improve **OmenDeck Linux** through honest, read-only-first hardware testing and feedback.

## Hardware Validation

- **[@Theclasspro1](https://github.com/Theclasspro1)** — *Early Hardware Validation Contributor*
  - Provided the first external redacted diagnostic report from an HP OMEN `8C78` system, including positive read-only fan RPM observations (`2500` / `2500` RPM in a single snapshot with `/dev/ohman-wmi` present — fan control remains unverified and disabled by safety policy).
  - Supplied hardware telemetry feedback that helped identify and fix `coretemp` CPU package sensor selection (`Package id 0` instead of an individual core sensor), plus data-quality improvements for uncertain `acpitz` readings, estimated battery health, and pending CPU sampling.

*(No personal information beyond publicly shared GitHub handles is listed here. See [CONTRIBUTING.md](CONTRIBUTING.md) if you would like to contribute.)*
