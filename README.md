# kabel

Tracking system for electrical wiring.

## Planned

### CLI Commands

_Please note that the commands listed below are only a guiding reference for
development and may not reflect the final command hierarchy._

- [ ] `kabel init`: Initialize database and other required files
- [ ] `kabel panel`
  - [ ] `add`: Add a top-level panel
    - `--name`
    - `--bus-amps`
    - `--voltage`
    - `--phases 1|2|3`
    - `--slots`
    - `--location`
    - `--notes`
  - [ ] `add-sub`: Add a subpanel fed by existing breaker
    - `--fed-by <breaker-id>`
    - `--name`
    - `--bus-amps`
    - `--voltage`
    - `--phases 1|2|3`
    - `--slots`
    - `--location`
    - `--notes`
  - [ ] `list`: List all panels and subpanels with parent breaker, slot usage,
    etc.
  - [ ] `show <panel-id>`: Display panel specs, slot map, and downstream
    subpanels
  - [ ] `update <panel-id>`: Edit name, location, etc.
  - [ ] `delete <panel-id>`: Delete an empty / unused panel
- [ ] `kabel breaker`
  - [ ] `add <panel-id>`: Add a breaker to a panel
    - [ ] `--slot`
    - [ ] `--poles 1|2|3`
    - [ ] `--amps`
    - [ ] `--type standard|gfci|afci|dual_function|subpanel_feed`
    - [ ] `--label`
    - [ ] `--notes`
  - [ ] `list <panel-id>`: Show breakers and what they feed
  - [ ] `show <breaker-id>`: Display breaker specs, occupied slots, and
    immediate downstream target
  - [ ] `update <breaker-id>`: Edit label, amperage rating, slot, etc.
  - [ ] `delete <breaker-id>`: Delete an unused breaker
- [ ] `kabel circuit`
  - [ ] `add <breaker-id>`: Add a branch circuit to an unused breaker
    - [ ] `--name`
    - [ ] `--gauge`
    - [ ] `--type`
    - [ ] `--location`
    - [ ] `--notes`
  - [ ] `list [--panel <id>]`: List branch circuits with breaker slot,
    amperage, wire gauge, and estimated wattage
  - [ ] `show <circuit-id>`: Display circuit specs and attached loads
  - [ ] `update <circuit-id>`: Edit name, gauge, type, location, etc.
  - [ ] `delete <circuit-id>`: Delete a branch circuit and all loads
- [ ] `kabel load`
  - [ ] `add <circuit-id>`: Add a device / load
    - [ ] `--name`
    - [ ] `--watts`
    - [ ] `--continuous`
  - [ ] `list <circuit-id>`: List all loads for a circuit
  - [ ] `delete <load-id>`: Delete a load
