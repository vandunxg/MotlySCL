# Linux release implementation plan

**Goal:** Publish a versioned Linux x86_64 binary and provide a verified
user-local curl installer for `vandunxg/MotlySCL` v1.8.0.

**Architecture:** A tag-triggered GitHub Actions job builds on Ubuntu 22.04,
publishes the binary and SHA-256 file, and the installer downloads that pinned
release, checks its digest and installs into `~/.local/bin`. The user pushes.

## Tasks

- [ ] Test successful installation, checksum failure and unsupported
      architecture with isolated directories and fake downloads.
- [ ] Implement `install.sh` without sudo or changing user configuration.
- [ ] Add the Linux release workflow and CI system dependencies; update both
      READMEs and the Cargo package version to 1.8.0.
- [ ] Run installer tests, Rust tests and release build; inspect the staged
      changes and commit locally without pushing.
