# Contributors

Thank you to everyone helping improve **OmenDeck Linux** through honest, read-only-first hardware testing and feedback.

## Hardware Validation

- **[@Theclasspro1](https://github.com/Theclasspro1)** — *Early Hardware Validation Contributor*
  - Provided the first external redacted diagnostic reports from an HP OMEN `8C78` (`BIOS F.20`) system, including positive read-only fan RPM observations (`2500` / `2500` RPM with `/dev/ohman-wmi` present — fan control remains disabled by safety policy), fan telemetry discrepancy observations, and CLI performance-profile switching validation.
  - Supplied hardware telemetry feedback that helped identify and fix `coretemp` CPU package sensor selection (`Package id 0` instead of an individual core sensor), plus data-quality improvements for uncertain `acpitz` readings, estimated battery health, pending CPU sampling, and investigation of Linux `hp-wmi` and OHMAN behavior.
  - Welcomed as a collaborator for ongoing Linux telemetry, hardware compatibility, and diagnostics development (future code contributions welcome via pull requests).

*(No personal information beyond publicly shared GitHub handles is listed here. See [CONTRIBUTING.md](CONTRIBUTING.md) if you would like to contribute.)*
