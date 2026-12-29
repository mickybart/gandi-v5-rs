# AGENTS.md

## Version Bumping Rules

This workspace contains multiple crates with interdependent version requirements.

### gandi-v5-livedns-api

Any change to `gandi-v5-livedns-api` must bump the **patch version** of all other crates in the workspace that depend on it.

### gandi-external-dns-provider

Any change to `gandi-external-dns-provider` must bump **only its own patch version**. No other crates need to be bumped.

### Updates and Upgrades

Any dependency update or upgrade (e.g., bumping a crate version in `Cargo.toml`) must bump the **patch version of all crates** in the workspace.
