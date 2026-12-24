# `kabel` Refactor & Implementation Plan

## Goal & Scope

Refactor `kabel` around an explicit **US 120/240V split-phase** electrical domain tailored for tracking shop circuits, panels, subpanels, Plug-on Neutral (PoN) devices/SPDs, tandem breakers, wiring/conduit metadata, generated breaker/box labels, panel door schedules, and Leg A / Leg B capacity summaries.

- **Suggested branch**: `refactor/split-phase-domain` (branched off `main`)
- **Migration note**: Because `kabel` is pre-1.0, update [0001_initial_schema.sql](../crates/kabel-core/src/db/migrations/0001_initial_schema.sql) directly. If you already ran `kabel init` locally, delete your old `project.db` before running the updated schema.

---

## Proposed SQLite Schema (`0001_initial_schema.sql`)

Key schema design decisions:
- **Integer primary keys (`INTEGER PRIMARY KEY`)** on all entities so names, codes, and slots can be updated without breaking foreign keys or causing slug collisions.
- **US split-phase boundary**: `panels.phases` is removed (`120/240V` split-phase is implicit).
- **Tandem & PoN SPD support**: `breakers.sub_slot` (`'full' | 'a' | 'b'`) enables tandem 1-pole breakers; `breakers.breaker_type` includes `'spd'` with nullable `rating_amps`; `plug_on_neutral` flags on both `panels` and `breakers` allow validating PoN compatibility.
- **Composite `(id, panel_id)` FK on `branch_circuits`**: Ensures DB-level enforcement that a circuit's `tag` (e.g. `C01`) is unique within its panel without storing a redundant `panel.code` prefix inside `branch_circuits.tag`.
- **Subpanel feeder metadata**: Optional `feeder_*` columns on `panels` track the wire gauge, cable type, conductor count, raceway, and installation status of a subpanel's feeder run.

```sql
-- Physical panels and subpanels (US 120/240V split-phase)
CREATE TABLE panels (
    id INTEGER PRIMARY KEY,
    code TEXT NOT NULL UNIQUE,              -- Short uppercase prefix, e.g. 'MAIN', 'SUB1'
    name TEXT NOT NULL UNIQUE,              -- Human name, e.g. 'Shop Subpanel'
    zone TEXT,                              -- Area/building tag for labels, e.g. 'SHOP'
    location TEXT,                          -- Specific physical location, e.g. 'West Wall'
    bus_rating_amps INTEGER NOT NULL CHECK (bus_rating_amps > 0),
    main_breaker_amps INTEGER CHECK (main_breaker_amps IS NULL OR main_breaker_amps > 0), -- NULL = Main Lug Only
    slot_count INTEGER NOT NULL CHECK (slot_count > 0),
    plug_on_neutral INTEGER NOT NULL DEFAULT 0 CHECK (plug_on_neutral IN (0, 1)),
    parent_breaker_id INTEGER UNIQUE REFERENCES breakers (id) ON DELETE RESTRICT,
    -- Optional feeder run specs when parent_breaker_id IS NOT NULL
    feeder_wire_gauge TEXT,
    feeder_cable_type TEXT,
    feeder_conductor_count INTEGER CHECK (feeder_conductor_count IS NULL OR feeder_conductor_count > 0),
    feeder_raceway TEXT,
    feeder_status TEXT CHECK (
        feeder_status IS NULL OR feeder_status IN ('planned', 'roughed_in', 'terminated', 'energized')
    ),
    notes TEXT
) STRICT;

-- Breakers and slot-occupying panel devices (including tandem breakers and PoN SPDs)
CREATE TABLE breakers (
    id INTEGER PRIMARY KEY,
    panel_id INTEGER NOT NULL REFERENCES panels (id) ON DELETE CASCADE,
    slot_start INTEGER NOT NULL CHECK (slot_start > 0),
    sub_slot TEXT NOT NULL DEFAULT 'full' CHECK (sub_slot IN ('full', 'a', 'b')),
    pole_count INTEGER NOT NULL DEFAULT 1 CHECK (pole_count IN (1, 2)),
    rating_amps INTEGER CHECK (rating_amps IS NULL OR rating_amps > 0),
    breaker_type TEXT NOT NULL DEFAULT 'standard' CHECK (
        breaker_type IN ('standard', 'gfci', 'afci', 'dual_function', 'subpanel_feed', 'spd')
    ),
    plug_on_neutral INTEGER NOT NULL DEFAULT 0 CHECK (plug_on_neutral IN (0, 1)),
    label_override TEXT,                    -- Optional override for generated breaker label
    box_label_override TEXT,                -- Optional override for generated box label
    notes TEXT,
    UNIQUE (panel_id, slot_start, sub_slot),
    UNIQUE (id, panel_id),                  -- Supports composite FK from branch_circuits
    CHECK (sub_slot = 'full' OR pole_count = 1),
    CHECK (
        (breaker_type = 'spd' AND rating_amps IS NULL)
        OR (breaker_type != 'spd' AND rating_amps IS NOT NULL)
    )
) STRICT;

-- Branch circuits fed 1:1 by a breaker
CREATE TABLE branch_circuits (
    id INTEGER PRIMARY KEY,
    breaker_id INTEGER NOT NULL UNIQUE,
    panel_id INTEGER NOT NULL,
    tag TEXT NOT NULL,                      -- Local per-panel tag, e.g. 'C01', 'C02'
    name TEXT NOT NULL,                     -- Full description, e.g. '15A Lighting Circuit'
    short_name TEXT,                        -- Compact label token, e.g. 'LTG', 'CNC'
    voltage TEXT NOT NULL CHECK (voltage IN ('120V', '240V', '120/240V')),
    wire_gauge TEXT,                        -- AWG enum string, e.g. '14', '12', '10', '6'
    cable_type TEXT,                        -- e.g. 'NM-B', 'MC', 'THHN', 'UF-B', 'SER'
    conductor_count INTEGER CHECK (conductor_count IS NULL OR conductor_count > 0),
    raceway TEXT,                           -- e.g. '1/2" EMT', '3/4" PVC'
    termination TEXT,                       -- e.g. 'hardwired', '5-20R', '6-20R', '14-50R'
    status TEXT NOT NULL DEFAULT 'planned' CHECK (
        status IN ('planned', 'roughed_in', 'terminated', 'energized')
    ),
    zone TEXT,                              -- Overrides panel.zone in generated labels if set
    location TEXT,
    notes TEXT,
    UNIQUE (panel_id, tag),
    FOREIGN KEY (breaker_id, panel_id) REFERENCES breakers (id, panel_id) ON DELETE RESTRICT
) STRICT;

-- Individual loads/devices attached to a branch circuit
CREATE TABLE circuit_loads (
    id INTEGER PRIMARY KEY,
    circuit_id INTEGER NOT NULL REFERENCES branch_circuits (id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    quantity INTEGER NOT NULL DEFAULT 1 CHECK (quantity > 0),
    watts_each INTEGER CHECK (watts_each IS NULL OR watts_each >= 0),
    amps_each REAL CHECK (amps_each IS NULL OR amps_each >= 0.0),
    continuous INTEGER NOT NULL DEFAULT 0 CHECK (continuous IN (0, 1)),
    notes TEXT,
    -- Enforce exactly one unit source per load row
    CHECK ((watts_each IS NOT NULL) != (amps_each IS NOT NULL))
) STRICT;

CREATE INDEX idx_breakers_panel ON breakers (panel_id);
CREATE INDEX idx_circuits_panel ON branch_circuits (panel_id);
CREATE INDEX idx_circuit_loads_circuit ON circuit_loads (circuit_id);
```

---

## Core Architecture & Domain Rules (`kabel-core`)

### 1. Project & Config Resolution
- Store `config.toml` in `ProjectDirs::config_dir()` containing `default_project = "shop"` (created automatically on first `kabel init`).
- Store SQLite databases in `ProjectDirs::data_dir()/projects/<project>.db`.
- Resolve the target DB in precedence order: `--project <name>` > `KABEL_PROJECT` > `config.toml`'s `default_project` (direct `--db` path overrides are intentionally not supported; all databases are project-managed).

### 2. Split-Phase Slot Math & Validation
In standard US split-phase panels:
- **Odd slots** (`1, 3, 5, ...`) sit on the **left** column; **even slots** (`2, 4, 6, ...`) sit on the **right** column.
- **Row index** for slot `s` is `(s - 1) / 2` (0-indexed):
  - Even row (`0, 2, 4, ...`, i.e., slots `1, 2, 5, 6, ...`) connects to **Leg A**.
  - Odd row (`1, 3, 5, ...`, i.e., slots `3, 4, 7, 8, ...`) connects to **Leg B**.
- **Occupied slots**:
  - `1`-pole breaker at `slot_start`: occupies `[slot_start]` (either `'full'`, `'a'`, or `'b'`).
  - `2`-pole breaker (or 2-pole PoN SPD) at `slot_start`: occupies `[slot_start, slot_start + 2]` (both `'full'`, spanning one Leg A row and one Leg B row).
- **Hard errors** (reject save):
  - `slot_start + 2 > panel.slot_count` for 2-pole, or `slot_start > panel.slot_count` for 1-pole.
  - Overlapping slots: `'full'` collides with `'full'`, `'a'`, or `'b'` in any occupied slot; `'a'` collides with `'full'` or `'a'`; `'b'` collides with `'full'` or `'b'`.
  - Attaching a `240V` or `120/240V` circuit (or a subpanel) to a `1`-pole breaker.
  - Attaching a `branch_circuit` or subpanel to an `'spd'` device.
  - Installing a `plug_on_neutral = true` breaker/SPD into a panel with `plug_on_neutral = false`.
- **Soft warnings** (allow save, return `Vec<ValidationWarning>` to print in CLI & flag in schedules):
  - Wire gauge below standard NEC copper ampacity for breaker `rating_amps` (e.g., `14 AWG` on `20A`, `12 AWG` on `30A`).
  - Circuit effective load (continuous loads × `1.25` + non-continuous loads) exceeding `80%` or `100%` of breaker rating.
  - Panel total / per-leg demand exceeding `main_breaker_amps` or `bus_rating_amps`.

### 3. Label Generation
Derive labels from structured fields unless `label_override` / `box_label_override` is set:
- **Branch circuit**:
  - Full code: `<PANEL.code>-<CIRCUIT.tag>` (e.g. `SUB1-C01`)
  - Breaker label: `<PANEL.code>-<CIRCUIT.tag> | <AMPS>A <SHORT_OR_NAME> | <ZONE>` (e.g. `SUB1-C01 | 15A LTG | SHOP`)
  - Box label: `<PANEL.code>-<CIRCUIT.tag> <AMPS>A <SHORT_OR_NAME>` (e.g. `SUB1-C01 15A LTG`)
- **Subpanel feed breaker**:
  - Breaker label: `<PARENT.code>-FEED | <AMPS>A <SUBPANEL.code> | <ZONE>` (e.g. `MAIN-FEED | 100A SUB1 | SHOP`)
  - Box label: `<SUBPANEL.code> FEED <AMPS>A` (e.g. `SUB1 FEED 100A`)
- **PoN SPD**:
  - Breaker label: `SPD (PoN) | <ZONE>` (or custom override)

### 4. Load & Leg Rollup Calculations
- Convert each load row to VA/watts and amps using the circuit's nominal voltage (`120V` or `240V`; for `120/240V`, use `240V` unless specified).
- **Leg allocation**:
  - `120V` 1-pole circuit: 100% of amps placed on the breaker's leg (`Leg A` or `Leg B`).
  - `240V` / `120/240V` 2-pole circuit: amps placed equally on **both** `Leg A` and `Leg B`.
  - `'spd'` device: `0A` on both legs.
  - `subpanel_feed` breaker: recursively sums the downstream subpanel's `Leg A` and `Leg B` amps (using `total_va / 240V` or per-leg rollup, showing both connected VA and per-leg amp draw).

---

## Incremental Vertical Milestones

### Milestone 1: Config, Projects, Schema & Core Domain Types
- **Files**: [crates/kabel-core/Cargo.toml](../crates/kabel-core/Cargo.toml), [storage/mod.rs](../crates/kabel-core/src/storage/mod.rs), [db/mod.rs](../crates/kabel-core/src/db/mod.rs), [0001_initial_schema.sql](../crates/kabel-core/src/db/migrations/0001_initial_schema.sql), [models.rs](../crates/kabel-core/src/db/models.rs), [cmd.rs](../crates/kabel-cli/src/cmd.rs), [actions/system.rs](../crates/kabel-cli/src/actions/system.rs).
- **Work**:
  - Add `toml` to workspace/core dependencies; implement `Config` read/write in `storage/mod.rs` and project DB path resolution.
  - Replace [0001_initial_schema.sql](../crates/kabel-core/src/db/migrations/0001_initial_schema.sql) with the schema above.
  - Define strongly-typed domain enums (`Voltage`, `WireGauge`, `CableType`, `CircuitStatus`, `BreakerType` + `Spd`, `SubSlot`, `Leg`) with consistent `serde` + `strum` `snake_case` serialization, and separate validated input/patch structs from DB row models.
  - Implement the global `--project` flag, `kabel init [name]`, and `kabel project list|create|use|delete`.
- **Tests**: Unit tests for config resolution, migrations on an in-memory SQLite DB, and enum/validation constraints.

### Milestone 2: Panel CRUD, Addressing & Base Door Schedule
- **Files**: [repositories/panel.rs](../crates/kabel-core/src/db/repositories/panel.rs), [actions/panel.rs](../crates/kabel-cli/src/actions/panel.rs), [cmd.rs](../crates/kabel-cli/src/cmd.rs), [main.rs](../crates/kabel-cli/src/main.rs).
- **Work**:
  - Update panel repository to use `INTEGER` IDs, `&str` lookups by ID, `code`, or `name`, and check affected row counts (returning `NotFound` instead of silent `Ok(())`).
  - Support optional `main_breaker_amps`, `plug_on_neutral`, `code`, `zone`, and `feeder_*` fields.
  - Implement `kabel panel add|list|show|update|delete` (fixing the `--amps` help string typo in `cmd.rs`).
  - Add initial two-column split-phase schedule view model and ASCII renderer (showing slots `1..N` left/right with empty slots clearly marked).
- **Tests**: Repository CRUD tests (including `NotFound` on missing ID and `RESTRICT` behavior on non-empty panels) + slot-grid layout unit tests.

### Milestone 3: Breakers, Slot Validation & PoN SPDs
- **Files**: `crates/kabel-core/src/db/repositories/breaker.rs`, `crates/kabel-core/src/domain/slots.rs` (new), `crates/kabel-cli/src/actions/breaker.rs`, [cmd.rs](../crates/kabel-cli/src/cmd.rs).
- **Work**:
  - Implement split-phase slot occupancy & overlap checker (`1`-pole, `2`-pole `slot_start + 2`, tandem `'a'`/`'b'`, and PoN compatibility check).
  - Add `<panel>:<slot>` parser (e.g. `SUB1:1`, `SUB1:1a`, `SUB1:2b`) so CLI commands address breakers cleanly without raw IDs.
  - Implement `kabel breaker add|list|show|update|delete`, including `--type spd` (no amps required, PoN flag supported).
  - Wire breakers and subpanel feeds into `kabel panel show` door schedule (including 2-pole spanning rows and generated `MAIN-FEED` / `SPD (PoN)` labels).
- **Tests**: Extensive unit/integration tests for slot overlaps, tandem collisions, out-of-bounds 2-pole breakers, PoN panel warnings/errors, and `<panel>:<slot>` parsing.

### Milestone 4: Branch Circuits, Wiring Specs & Label Generation
- **Files**: `crates/kabel-core/src/db/repositories/circuit.rs`, `crates/kabel-core/src/domain/labels.rs` (new), `crates/kabel-cli/src/actions/circuit.rs`, [cmd.rs](../crates/kabel-cli/src/cmd.rs).
- **Work**:
  - Implement auto-incrementing per-panel `tag` generation (`C01`, `C02`, ...) with optional custom `--tag`.
  - Enforce `1:1` breaker-to-circuit, reject circuits on `'spd'` or `'subpanel_feed'` breakers, reject `240V`/`120/240V` on `1`-pole breakers, and emit NEC wire-gauge ampacity warnings.
  - Implement `kabel circuit add|list|show|update|delete` (supporting lookup by ID or `<panel.code>-<tag>`).
  - Implement `format_breaker_label` and `format_box_label` (displayed in `circuit list`, `circuit show`, and `panel show`).
- **Tests**: Label formatting tests (branch circuit, subpanel feed, custom overrides), tag auto-numbering tests, voltage/pole validation tests, and gauge-vs-ampacity warning tests.

### Milestone 5: Loads, NEC Capacity Warnings & Recursive Panel Summaries
- **Files**: `crates/kabel-core/src/db/repositories/load.rs`, `crates/kabel-core/src/domain/capacity.rs` (new), `crates/kabel-cli/src/actions/load.rs`, [actions/panel.rs](../crates/kabel-cli/src/actions/panel.rs).
- **Work**:
  - Implement `kabel load add|list|update|delete` accepting `--amps` or `--watts` (mutually exclusive) plus `--qty` and `--continuous`.
  - Build capacity calculator computing per-circuit connected VA/amps, NEC continuous-weighted effective amps (`125%` continuous + `100%` non-continuous), and utilization `%` with `>80%` / `>100%` warnings.
  - Build recursive subpanel load rollup so `panel show` displays per-slot loads, **Leg A vs Leg B amps**, imbalance, and total panel utilization against `main_breaker_amps` / `bus_rating_amps`.
- **Tests**: Unit tests for `--amps` vs `--watts` normalization, `--qty` multiplication, continuous 125% math, 120V single-leg vs 240V two-leg placement, and multi-level subpanel rollup.

### Milestone 6: Documentation & Polish
- **Files**: [README.md](../README.md).
- **Work**: Update [README.md](../README.md) to reflect the implemented CLI commands, US split-phase scope, project workflow, and example panel door schedule output.
