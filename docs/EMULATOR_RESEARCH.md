# EmuOps Emulator Research Directory

**Snapshot:** 2026-12-24  
**Purpose:** A source-linked research index for emulator engineering, preservation, project continuity and lessons applicable to EmuOps.

## Scope and honesty rules

This is a curated seed catalogue, not a claim to list every emulator ever created. The machine-readable source of truth is [emulators.json](../data/emulators.json).

- Status describes the project named in the record, not every fork or binary carrying a similar name.
- `discontinued` means the original project stopped; it does not mean all community forks stopped.
- `community_fork` is not an official successor endorsement.
- A URL is a research pointer, not a guarantee that a project is active, safe to download, or canonical.
- Unknown release dates, platforms, license details and compatibility are left for verification rather than guessed.
- Never bundle copyrighted firmware, BIOS files, encryption keys or commercial ROMs. Use homebrew, public-domain test programs and legally obtained user content.
- Record the checked date and evidence URL whenever a status changes.

## Coverage represented in the seed

| Era / platform family | Representative projects |
|---|---|
| Arcade / multi-system | MAME, RetroArch/Libretro |
| Second generation | Stella |
| Third generation | Nestopia UE |
| Fourth generation | Snes9x, SameBoy |
| Fifth generation | DuckStation, Mednafen |
| Sixth generation | PCSX2, Dolphin, melonDS |
| Seventh generation | RPCS3, Xenia, PPSSPP |
| Eighth generation | Citra/Azahar, Yuzu, Ryujinx, Eden, Skyline |
| Legacy computers | VICE, openMSX, DOSBox Staging |
| Handhelds | SameBoy, mGBA, melonDS, PPSSPP |

## Research workflow

1. Find the canonical project website and source repository.
2. Confirm the repository owner, license, latest release, recent commits and archived status.
3. Separate original upstream from forks; record parent/upstream and divergence where available.
4. Read architecture docs before inferring design from filenames.
5. Run only trusted source builds in an isolated environment; never execute unknown ROMs, plugins or build scripts on a sensitive host.
6. Use homebrew or public-domain test suites; record exact test version, emulator commit, configuration and host environment.
7. Store observations as evidence: source URL, commit/release, date checked, reproduction steps and confidence.
8. Convert findings into EmuOps proposals; do not copy code or license obligations blindly.

## Per-project research template

- Project / system / generation:
- Canonical website / repository:
- Original project or fork:
- Upstream and fork relationship:
- Current status + date checked:
- License and redistribution constraints:
- Supported host platforms:
- Core architecture and language:
- CPU / GPU / audio / input / timing approach:
- Save-state and determinism model:
- Debugger, trace and telemetry facilities:
- Compatibility test strategy:
- Build and release reproducibility:
- Security boundaries for ROMs, plugins and archives:
- Strengths observed (with evidence):
- Weaknesses / open questions (with reproduction evidence):
- Transferable EmuOps lesson:
- What NOT to copy:
- Confidence: high / medium / low.

## Priority deep dives

1. **CHIP-8 references and test ROMs:** establish instruction semantics, timer behavior, quirks and deterministic fixtures before expanding systems.
2. **SameBoy / mGBA / melonDS:** study accuracy-focused testing, hardware quirks and debugging.
3. **DuckStation / Dolphin / PCSX2:** study mature core/frontend separation, renderer abstraction and performance profiling.
4. **RPCS3 / Xenia:** study complexity management, JIT boundaries, scheduling and compatibility evidence.
5. **MAME:** study device modelling, preservation metadata and broad regression practices.
6. **Yuzu / Ryujinx and forks:** study architecture and project governance, but separately document discontinuation, fork provenance, legal constraints and supply-chain risk.

## Update policy

Review active projects quarterly and before citing a project as active. A catalogue status change requires a dated source. Never infer “active” from a working download link alone.
