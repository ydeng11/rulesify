# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.8.0] - 2027-01-02

### Added
- **Workflow Commands**: `rulesify workflow add matt-pocock` installs the whole workflow and `rulesify workflow remove matt-pocock` removes it, with `--global` for the global level. `rulesify workflow list` shows what is available and installed
- **Whole-Group Toggle**: Press `a` in a skill selector group tab to select or deselect every skill listed in it
- **Tracked Agent-Mode Installs**: `rulesify skill add <id> --agent-mode` ends with a `rulesify skill track <id>` command for the agent to run. It checks that the skill is installed and records it, so `skill list`, `skill update` and `skill remove` include it

### Changed
- **Optional Workflow**: The Matt Pocock workflow is no longer preselected on a project's first run. Skills whose detect rules match the project still are
- **gsd Moved**: `gsd` now installs GSD Core (`@opengsd/gsd-core`), the maintained continuation of Get Shit Done, and installs for Pi, also when other tools are selected. `rulesify skill update` moves copies of the older `get-shit-done-cc` package to it. Installing or moving needs Node 24 or newer, which rulesify now checks
- **Superpowers Description**: The `superpowers` description no longer says its skills trigger automatically, which needs the official plugin. Installing it now shows how to get that plugin for each selected tool except Codex, where the plugin adds no startup prompt

### Fixed
- Selecting another AI tool in a project now installs the project's existing skills for it. `rulesify skill update` does the same for tools selected earlier
- Swapping one AI tool for another installs the skills for the new tool before removing the old tool's copies. If an install fails and would leave a skill with no copy, the old tool is kept. Skills that have left the registry are copied from the old tool
- Pi now gets its own copy of each skill unless Codex is selected. Pi does not read the skills of Claude Code, Cursor, or OpenCode, so it could not see them. `rulesify skill update` adds the missing copies
- Pressing Esc in the tool picker or skill selector now cancels without changes. It could delete the project's skill folders, including hand-written skills
- Deselecting an AI tool now removes only the skills rulesify installed for it, instead of its whole project skills folder
- Removing `gsd` now runs its own uninstaller, including for copies installed from the older `get-shit-done-cc` package. rulesify also keeps track of `gsd` after it is installed
- `rulesify skill add gsd --agent-mode` prints the exact command for each selected tool and the Node version it needs, instead of steps for copying a `SKILL.md` that does not exist
- `rulesify skill add <id> --agent-mode` now tells the agent to copy the whole skill folder, with its scripts and references, instead of only `SKILL.md`. The folder is named after the skill's id, as in a normal install
- Claude Code now finds the skills in `superpowers`, `taste-skill` and `youtube-agent-skill`, as `superpowers:brainstorming` and so on. It does not search inside a bundle's folder, so rulesify adds a plugin manifest there that lists them. `rulesify skill update` adds it to bundles installed earlier. Needs Claude Code 2.1.157 or newer
- `rulesify skill update` now updates `superpowers` and `taste-skill`. The registry recorded no version for them, so they never looked outdated
- `rulesify skill update` retries a failed update next time. It recorded the new version even when copying to a tool failed. It now also keeps the old copy until the new one is ready, goes on to the other skills after a failed download, and exits with an error that lists what failed
- An interrupted unpack of a downloaded skill no longer makes every later install of it fail or install incomplete files
- `linkedin-skills`, `youtube-agent-skill`, `ffmpeg-skill` and `video-shotcraft` now install. The first three failed, and `video-shotcraft` printed an install command without running it
- `--agent-mode` no longer asks for a separate Pi copy when Codex is selected, as in a normal install
- A skill that could not be removed stays in the config, so removal can be retried
- Confirming the skill selector no longer deletes installed skills that have left the registry
- Deselecting every installed skill in the selector now removes them instead of exiting without changes
- `.rulesify.toml` keeps the selected AI tools after the last skill is removed

## [0.7.0] - 2026-12-12

### Added
- **Curated Defaults**: On a project's first run, the skill selector preselects a curated set: Matt Pocock's workflow plus skills whose detect rules match the project (package.json dependencies, files, extensions, selected tool)
  - Each recommended skill shows why it is recommended
  - Skills are grouped into tabs defined in `curation.toml` instead of LLM domains
  - `curation.toml` holds the default set, exclusions, groups, and detect rules
- **Namespaced Skill IDs**: When two owners ship a skill with the same folder name, the later one is listed as `<owner>-<id>` (e.g. `openai-pdf`) instead of being dropped, and both install side by side
- **New Registry Skills**:
  - Ten ui-skills.com design skills, including impeccable, ui-ux-pro-max, interface-design, and improve-animations
  - Nine MengTo 3D modeling, rigging, and material skills
  - Social media and video editing skills: hyperframes, video-shotcraft, ffmpeg-skill, remotion-best-practices, youtube-agent-skill, linkedin-skills, postiz, and more
  - diagram-design, vercel-react-best-practices, xlsx, and agent-browser
  - 28 new upstream skills grouped into Coding tools, Deploy, Security, Mobile & desktop, and Notion, with detect rules for Playwright, OpenAI, Sentry, Vercel, Netlify, Render, Flutter, Swift, React Native, and shaders

### Changed
- **Scores Removed**: The skill selector no longer shows or sorts by a quality score; GitHub stars remain
- **Registry Cleanup**: Removed 32 deleted, deprecated, in-progress, and author-specific skills; skills deleted upstream now leave the registry
- Installed skill folders are named after the registry ID, matching uninstall and the on-disk scan
- Each skill records its last upstream commit date as `last_updated`

### Fixed
- **impeccable**: Fetched from its current `.claude/skills/impeccable` folder after upstream moved it
- **Registry Updates**: The weekly update keeps running when LLM classification fails, reusing cached classifications
- The three OpenAI sources no longer match each other's folders

### CI
- Verified registry-only updates are squash-merged automatically after the full test suite passes
- `registry.toml` is written in sorted order so weekly diffs only show real changes

## [0.6.0] - 2026-07-21

### Added
- **Per-Repo Exclude List**: Repository-wise exclude paths for the registry generator
  - Skills under `mattpocock/skills/skills/deprecated/` are now excluded from registry generation
  - `SourceRepo::excluded_paths()` returns path prefixes to skip per source repo
  - Excluded skills are never fetched, scored, or classified — reduces API calls too
  - Easy to extend: adding exclusions for any other source is a one-line change
- **Smarter Registry Update**: `rulesify skill update` now compares local `registry.toml` dates with remote before overwriting
- **New Registry Skills**: Added Chinese AI writing skills, guizang-social-card-skill, Hermes Tweet skill, taste-skill mega-skill, Uncodixfy skill
- **Manual Skills Preservation**: Weekly auto-regenerator now preserves manually-added skills in registry.toml

### Fixed
- **`--version` flag**: `rulesify --version` now prints the version and exits 0 (required for Homebrew packaging)
- **Missing Commit SHAs**: Added `/tree/` branch component to 6 skill source URLs in registry
- **Duplicate Registry Entries**: Removed duplicate entries and prefer local built-in registry
- **Improperly Escaped Workflow Scripts**: Use committed Python scripts to avoid YAML heredoc parse errors in CI

### Technical Improvements
- `SourceRepo::excluded_paths()` returns `&'static [&'static str]` instead of allocating per-call
- Combined identical `parse_skill_id` match arms for OpenAISkills and MattPocockSkills
- Named magic constants for score threshold (30.0) and max skills (50) in update-registry
- Simplified `create_synthetic_mega_skill` — removed unnecessary intermediate variable

## [0.5.7] - 2026-07-14

### Added
- **Pi Coverage Deduplication**: When Pi is alongside other agents (`codex`, `cursor`), skip physical Pi installation
  - Pi is covered by other agents — only mark it in the registry config
  - No duplicated files or wasted disk space
  - Transparent: `add` command reports "Pi is covered by other agents"

## [0.5.6] - 2026-06-30

### Fixed
- **Tool Deselection Cleanup**: Skill directories are now removed when tools are deselected from project config
  - Re-running `init` with fewer tools cleans up orphaned skill folders

### CI
- Simplified release workflow with up-to-date action versions

## [0.5.5] - 2026-06-15

### Fixed
- **Harden Skill Archive Installs**: More robust archive extraction and error handling during skill installation

## [0.5.4] - 2026-05-10

### Fixed
- **MattPocock Skill Pattern**: Updated pattern for nested repo structure (`skills/*/*/SKILL.md`)
- **Tool/Skill Detection**: Detect existing tools and skills from the filesystem, allow global skill removal even when no project config exists

## [0.5.3] - 2026-04-30

### Added
- **Automatic Skill Reconciliation**: Config files now automatically sync with disk state
  - Detects manually deleted skills on `init`, `list`, and config load operations
  - Silently removes stale entries from `.rulesify.toml` and global config
  - Verifies `SKILL.md` existence (not just folder) for both regular and mega-skills
  - Per-tool granularity: removes global skills per-tool, keeps project skills if any tool has them
  - Zero friction: automatic cleanup without user intervention
  - Accurate markers: `[g]` and `[i]` always reflect actual installation state

### Fixed
- **Global Skill Installation Block**: Fixed bug where global skill check blocked installation for ALL tools
  - Previously: If skill was global for claude-code, blocked installation for codex, cursor, etc.
  - Now: Only blocks for tools that already have the skill globally installed
  - Per-tool check allows installing to other selected tools without duplication

### Technical Improvements
- New `src/utils/reconcile.rs` module with skill verification logic
- Added `ProjectConfig::reconcile_and_load()` helper method
- Updated `GlobalConfig::load()` to auto-reconcile
- 12 comprehensive reconciliation tests covering all edge cases
- Total tests: 116 (all passing)

## [0.5.2] - 2026-04-28

### Fixed
- **Registry URL**: Corrected registry fetch URL from placeholder to actual repository
  - Changed from `user/rulesify` to `ydeng11/rulesify`
  - Remote registry now fetches correctly on `init`, `add`, and `update` commands

## [0.5.1] - 2026-04-28

### Fixed
- **Code Quality**: Fixed all 16 clippy warnings for cleaner, more idiomatic Rust code
  - Replaced `&PathBuf` with `&Path` in function signatures
  - Used `std::slice::from_ref` instead of `&[tool.clone()]`
  - Added `#[derive(Default)]` with `#[default]` attribute for enums
  - Combined collapsible `if` statements
  - Used `let Some(ref config) = ... else { ... }` pattern
  - Replaced index-based loops with `.iter().skip()` pattern
  - Used `.div_ceil()` instead of manual ceiling division
  - Used `.saturating_sub()` for safer arithmetic
  - Changed `len() > 0` to `!is_empty()` for clarity
  - Used `std::io::Error::other(e)` instead of `Error::new(ErrorKind::Other, e)`

### Documentation
- Updated REQUIREMENTS.md traceability table to reflect all 26 requirements as "Delivered"

## [0.5.0] - 2026-04-18

### Added
- **Direct Skill Installation**: Skills are now downloaded and installed automatically
  - `add` command fetches skill files from GitHub and writes to tool directories
  - Full folder copy (SKILL.md + all bundled resources)
  - Supports both project-level and global installation (`--global` flag)
  - Multi-tool installation: copies to all selected AI tool directories
  - `remove` command deletes skill folders with confirmation prompt
  - `update` command re-downloads skills when newer versions available

### Enhanced
- **Installation Flow**: No longer outputs instructions - executes file operations directly
  - GitHub API integration for fetching skill files
  - Automatic folder creation in tool-specific paths
  - Progress feedback during installation
  - Error handling for network failures and partial installs

### Technical Improvements
- New `src/installer/executor.rs` module with install/uninstall logic
- URL parsing for GitHub source URLs (owner/repo/branch/path extraction)
- Added `serial_test` dependency for sequential file operation tests
- 7 new executor tests (URL parsing, uninstall with tempfile)
- Total tests: 62 (all passing)

## [0.4.0] - 2026-04-15

### Added
- **LLM-Based Skill Classification**: Automatic domain and tag assignment for skills using LLM
  - 10 predefined domains: planning-and-workflows, development, design-and-media, documentation, data-and-research, testing-and-debugging, deployment-and-infrastructure, integrations-and-tools, collaboration-and-communication, security-and-privacy
  - Up to 3 relevant tags per skill
  - Batch classification (20 skills per request) via OpenRouter API
  - Structured JSON input/output format for reliable parsing
  - Cache embedded in registry.toml to avoid re-classification

### Enhanced
- **Registry Update Command**: Enhanced with LLM classification integration
  - Added `--force` flag to override cache and re-classify all skills
  - Added `-v/--verbose` flag for detailed debug logging
  - Environment variables: `OPENROUTER_API_KEY` (required), `OPENROUTER_MODEL` (optional, default: claude-3.5-haiku)
  - Automatic truncation detection and error handling
  - Rate limit handling with exponential backoff retry

### Technical Improvements
- New `src/llm/` module with OpenRouter client, classifier, and prompt builder
- New `src/models/domain.rs` with Domain enum and validation
- Removed hardcoded `domain()` method from SourceRepo
- Added 10 domain enum tests
- Total tests: 38 (all passing)

## [0.3.1] - 2025-12-16

### Fixed
- **URF parsing for `references`**: accept both string references (e.g. `- https://...`) and object references (e.g. `- path: https://...`).
- **URF parsing for `conditions`**: correctly deserialize condition entries via a tagged `type` field (e.g. `type: file_pattern`).

### Testing
- Added regression tests + fixture to prevent parsing regressions for real-world URF files.
- Reduced CI flakiness by serializing tests that change the process working directory.

## [0.3.0] - 2025-01-09

### Added
- **🚀 Shell Completion Support**: Interactive tab completion for enhanced CLI user experience
  - **Universal Shell Support**: Completion scripts for bash, zsh, fish, and PowerShell
  - **Intelligent Command Completion**: Context-aware suggestions for commands, subcommands, and options
  - **Automated Installation**: `install.sh` script automatically sets up completion for detected shell
  - **Manual Generation**: `rulesify completion <shell>` command for custom installation
  - **Comprehensive Testing**: Full test coverage for all shell types and error scenarios

### Enhanced
- **Installation Script**: Enhanced with automatic shell completion setup
  - Detects user's shell (bash, zsh, fish)
  - Installs completion scripts in appropriate system locations
  - Configures shell profiles for immediate availability
  - Provides fallback options for non-standard configurations
- **User Experience**: Significantly improved CLI usability with discoverable commands and options
- **Error Handling**: Proper validation and error messages for unsupported shells

### Technical Improvements
- Added `clap_complete` dependency for robust completion generation
- Implemented `completion.rs` command module with clean architecture
- Updated CLI help text to include completion examples
- Enhanced integration tests with comprehensive completion validation
- Zero breaking changes - fully backward compatible

### Documentation
- Updated README.md with completion installation instructions
- Added completion usage examples in CLI help text
- Documented shell-specific installation paths and procedures

## [0.2.0] - 2025-01-09

### Added
- **🚀 Multi-Rule Merging Support**: Enhanced deploy command with intelligent rule combination functionality
  - **Comma-Separated Rule Deployment**: Deploy multiple rules using `--rule "rule1,rule2,rule3"` syntax
  - **Priority-Based Merging**: Rules automatically sorted and merged by priority (10 → 1, highest first)
  - **Interactive User Experience**:
    - Merge preview showing rules in priority order with combined metadata
    - User-prompted merged rule ID with automatic sanitization
    - Conflict detection and overwrite confirmation
  - **Smart Metadata Combination**:
    - Name: Uses highest priority rule's name
    - Description: Concatenates all descriptions with separators (`\n\n---\n\n`)
    - Tags: Deduplicates across all rules while preserving priority order
    - Tool Overrides: Uses complete overrides from highest priority rule
  - **Universal Compatibility**: Works with all supported AI tools (cursor, cline, claude-code, goose)

### Enhanced
- **Deploy Command**: Extended to support both single and multiple rule deployment
  - Backward compatible: existing single-rule deployments work identically
  - Enhanced validation: all specified rules validated before proceeding
  - Improved error handling and user feedback
- **CLI Help**: Updated command descriptions to reflect new multi-rule capabilities
- **Documentation**: Comprehensive examples and usage scenarios for multi-rule workflows

### Added Functions
- `merge_rules()`: Core merging logic with priority-based rule combination
- `prompt_for_merged_rule_id()`: Interactive user input with validation and sanitization
- `show_merge_preview()`: User-friendly preview of merge operation showing priority order
- `deploy_merged_rule()`: Specialized deployment logic for merged rules

### Testing
- **6 New Unit Tests**: Complete coverage of merge logic (priority ordering, tag deduplication, content combination, description concatenation, edge cases)
- **2 New Integration Tests**: CLI behavior validation and error handling for multi-rule scenarios
- **Zero Breaking Changes**: All existing tests continue to pass (78+ total tests)

### Technical Improvements
- Enhanced rule parsing to handle comma-separated input with validation
- Improved user interaction patterns with clear previews and confirmations
- Better error messages and user guidance throughout the merge process
- Comprehensive test coverage ensuring reliability and preventing regressions

### Use Cases Enabled
- **Single-File AI Tools**: Perfect solution for claude-code (CLAUDE.md) and goose (.goosehints) that support only one rule file
- **Comprehensive Rule Sets**: Combine multiple specialized rules (e.g., typescript-style + react-patterns + testing-standards) into unified guidance
- **Team Workflows**: Merge individual contributor rules into team-wide standards
- **Tool Migration**: Easily consolidate rules when switching between AI tools

## [0.1.6] - 2025-01-09

### Added
- **Unified Rule ID Sanitization System**: New comprehensive rule ID management with consistent sanitization across all operations
  - Added `src/utils/rule_id.rs` module with unified sanitization logic
  - Rule IDs now consistently use lowercase, hyphens, and alphanumeric characters only
  - Enforced length limits (2-50 characters) with proper validation
  - Unified sanitization across rule creation, import, and sync operations

### Enhanced
- **Improved Sync Operations with HTML Comment Tracking**: Enhanced rule ID preservation during sync operations
  - Added HTML comment embedding (`<!-- rulesify-id: {rule_id} -->`) for better rule tracking
  - Sync operations now preserve original rule IDs more reliably using filename-based fallback hierarchy
  - Improved rule ID determination with priority-based fallback system (embedded ID → filename → rule name)
  - Better handling of edge cases where rule names differ from filenames

### Fixed
- **Claude Code Converter Naming**: Resolved naming inconsistencies in Claude Code rule handling
- **Sync Test Race Conditions**: Fixed intermittent test failures in CI/CD by improving test isolation
- **Rule ID Generation**: Consistent rule ID generation across all converters and commands

### Technical Improvements
- Added comprehensive test coverage for rule ID sanitization and validation
- Enhanced error handling for invalid rule IDs and file references
- Improved code organization with centralized rule ID management utilities
- Better documentation and inline comments for rule ID handling logic

## [0.1.5] - 2024-12-19

### Added
- **NEW**: Full support for all 4 Cursor rule application modes:
  - `always`: Apply to every chat and cmd-k session
  - `intelligent`: When Agent decides it's relevant (RECOMMENDED)
  - `specific_files`: When file matches specified patterns
  - `manual`: Only when @-mentioned by user
- New `apply_mode` field in `tool_overrides.cursor` with full backwards compatibility
- Comprehensive test suite for all application modes and round-trip conversion
- Template now includes documentation for all 4 application modes

### Fixed
- **CRITICAL**: Cursor "Apply Intelligently" mode now works correctly by placing rule description in the `description` field instead of `notes`
  - This ensures Cursor's AI can properly determine when rules are relevant
  - Rule name is now in `notes` field for reference
- Cursor frontmatter glob patterns are now properly quoted to prevent YAML parsing errors
- Globs now only output when `apply_mode` is "specific_files" (cleaner generated files)
- Improved logic for determining application mode during import/export

### Changed
- Updated all existing URF files to use new `apply_mode` structure (fully backwards compatible)
- CLI commands now show "Auto-apply (Cursor)" with mode-specific information
- Template defaults to `intelligent` mode (recommended best practice)

## [0.1.3] - 2024-12-19

### Added
- **Enhanced Build and Release Management**: Added comprehensive build and release management guidelines to Rust programming rule
  - Always use `cargo` to manage Rust projects for dependencies, builds, and toolchain management
  - Always use `rustfmt` (via `cargo fmt`) to format `.rs` files consistently
  - Always use `cargo check` to verify project compilation without generating executables
  - Always use `cargo build` to create executables in `target/debug/` for development and testing
  - Always use `cargo build --release` to build optimized executables for production release

### Fixed
- **GitHub Actions Test Failures**: Fixed race condition in sync tests that caused failures in CI/CD pipeline
  - Added `--test-threads=1` to GitHub Actions workflow to prevent race conditions
  - Fixed header comment extraction bug in `fallback_to_complete_update` function
  - All 78 tests now pass reliably in both local and CI environments

### Changed
- Updated Rust programming rule with expanded build management best practices
- Enhanced rule template with comprehensive documentation and usage examples
- Improved URF file structure with clearer comments and instructions

## [0.1.2] - 2024-12-19

### Fixed
- **Smart Sync with Comment Preservation**: Sync now preserves comments and formatting in URF files while updating only changed content
  - Resolves issue where sync was removing helpful comments from URF files
  - Example: Header comments like `# =============================================================================` are now preserved
  - Only modified fields (metadata, content, references, conditions) are updated
  - Maintains URF file readability and documentation

### Added
- **Selective Field Updating**: Sync now uses intelligent field-by-field updates for metadata changes
  - Updates only changed fields: name, description, tags, priority
  - Preserves original file structure and formatting
  - Falls back to complete update for structural changes while preserving header comments

### Changed
- Enhanced sync algorithm to be more precise and preserve manual formatting
- Improved user experience by maintaining URF file readability
- Updated version from 0.1.1 to 0.1.2

### Technical Details
- Implemented `update_urf_file_selectively()` function with regex-based field updating
- Added `fallback_to_complete_update()` for structural changes while preserving header comments
- Modified sync logic to detect and handle different types of changes appropriately
- All 78 tests continue to pass

## [0.1.1] - 2024-12-19

### Fixed
- **Sync Command**: Fixed critical issue where `rulesify sync` was creating new URF files with generated IDs instead of updating existing ones
  - Sync now preserves the original filename-based rule ID
  - Example: `rulesify sync --tool cursor --rule rust-programming` now correctly updates `rust-programming.urf.yaml` instead of creating `core-principles.urf.yaml`
  - Added warning message when no existing URF file is found, suggesting users use `rulesify import` instead

### Added
- **Version Flag**: Added `--version` flag to display the current version
- **Enhanced Install Script**: Improved `install.sh` with better update handling
  - Shows current vs latest version comparison
  - Provides clear feedback for fresh installs vs updates
  - Verifies installation success
  - Handles cases where user already has the latest version

### Testing
- Added comprehensive sync functionality tests (3 new tests)
- All 78 tests now pass (75 existing + 3 new sync tests)
- Tests verify sync preserves rule IDs and handles edge cases correctly

### Technical Details
- Modified `src/cli/commands/sync.rs` to override converter-generated IDs with filename-based IDs
- Added version support using clap's built-in version handling
- Enhanced error handling and user feedback in sync operations

## [0.1.0] - 2024-12-19

### Added
- Initial release of Rulesify
- Support for 4 AI tools: Cursor, Cline, Claude Code, Goose
- Universal Rule Format (URF) for managing rules across tools
- Rule management commands: create, edit, list, show, delete
- Deploy rules to multiple AI tools simultaneously
- Import existing rules from AI tool formats
- Comprehensive validation system
- Configuration management
- Template system for rule creation
- 75 comprehensive tests with 100% pass rate
