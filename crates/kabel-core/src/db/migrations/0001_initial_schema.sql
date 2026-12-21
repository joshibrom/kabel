-- Physical panels and subpanels (top-level or nested)
CREATE TABLE panels (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    location TEXT,
    bus_rating_amps INTEGER NOT NULL CHECK (bus_rating_amps > 0),
    voltage TEXT NOT NULL CHECK (voltage != '0'),
    phases INTEGER NOT NULL DEFAULT 1 CHECK (phases IN (1, 3)),
    slot_count INTEGER NOT NULL CHECK (slot_count > 0),
    parent_breaker_id TEXT UNIQUE REFERENCES breakers (id) ON DELETE RESTRICT,
    notes TEXT
) STRICT;

-- Breakers mounted inside a panel
CREATE TABLE breakers (
    id TEXT PRIMARY KEY,
    panel_id TEXT NOT NULL REFERENCES panels (id) ON DELETE CASCADE,
    label TEXT NOT NULL,
    slot_start INTEGER NOT NULL CHECK (slot_start > 0),
    pole_count INTEGER NOT NULL DEFAULT 1 CHECK (pole_count IN (1, 2, 3)),
    rating_amps INTEGER NOT NULL CHECK (rating_amps > 0),
    breaker_type TEXT NOT NULL DEFAULT 'standard'
    CHECK (
        breaker_type IN (
            'standard', 'gfci', 'afci', 'dual_function', 'subpanel_feed'
        )
    ),
    notes TEXT,
    UNIQUE (panel_id, slot_start)
) STRICT;

-- End branch circuits fed by a breaker
CREATE TABLE branch_circuits (
    id TEXT PRIMARY KEY,
    breaker_id TEXT NOT NULL UNIQUE REFERENCES breakers (id) ON DELETE RESTRICT,
    name TEXT NOT NULL,
    wire_gauge_awg TEXT,
    circuit_type TEXT,
    location TEXT,
    notes TEXT
) STRICT;

-- Individual loads/devices on a circuit (single source of truth for wattage)
CREATE TABLE circuit_loads (
    id TEXT PRIMARY KEY,
    circuit_id TEXT NOT NULL REFERENCES branch_circuits (id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    watts INTEGER NOT NULL CHECK (watts >= 0),
    continuous INTEGER NOT NULL DEFAULT 0 CHECK (continuous IN (0, 1)),
    notes TEXT
) STRICT;

CREATE INDEX idx_breakers_panel ON breakers (panel_id);
CREATE INDEX idx_circuit_loads_circuit ON circuit_loads (circuit_id);
