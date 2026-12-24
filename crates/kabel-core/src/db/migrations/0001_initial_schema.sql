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
    feeder_conductor_material TEXT CHECK (
        feeder_conductor_material IS NULL OR feeder_conductor_material IN ('copper', 'aluminum')
    ),
    feeder_cable_type TEXT,
    feeder_conductor_count INTEGER CHECK (feeder_conductor_count IS NULL OR feeder_conductor_count > 0),
    feeder_raceway TEXT,
    feeder_status TEXT CHECK (
        feeder_status IS NULL OR feeder_status IN ('planned', 'roughed_in', 'terminated', 'energized')
    ),
    notes TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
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
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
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
    conductor_material TEXT NOT NULL DEFAULT 'copper' CHECK (
        conductor_material IN ('copper', 'aluminum')
    ),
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
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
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
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    -- Enforce exactly one unit source per load row
    CHECK ((watts_each IS NOT NULL) != (amps_each IS NOT NULL))
) STRICT;

CREATE INDEX idx_breakers_panel ON breakers (panel_id);
CREATE INDEX idx_circuits_panel ON branch_circuits (panel_id);
CREATE INDEX idx_circuit_loads_circuit ON circuit_loads (circuit_id);

CREATE TRIGGER trg_panels_updated_at
AFTER UPDATE ON panels
FOR EACH ROW
WHEN NEW.updated_at = OLD.updated_at
BEGIN
    UPDATE panels
    SET updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
    WHERE id = OLD.id;
END;

CREATE TRIGGER trg_breakers_updated_at
AFTER UPDATE ON breakers
FOR EACH ROW
WHEN NEW.updated_at = OLD.updated_at
BEGIN
    UPDATE breakers
    SET updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
    WHERE id = OLD.id;
END;

CREATE TRIGGER trg_branch_circuits_updated_at
AFTER UPDATE ON branch_circuits
FOR EACH ROW
WHEN NEW.updated_at = OLD.updated_at
BEGIN
    UPDATE branch_circuits
    SET updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
    WHERE id = OLD.id;
END;

CREATE TRIGGER trg_circuit_loads_updated_at
AFTER UPDATE ON circuit_loads
FOR EACH ROW
WHEN NEW.updated_at = OLD.updated_at
BEGIN
    UPDATE circuit_loads
    SET updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
    WHERE id = OLD.id;
END;
