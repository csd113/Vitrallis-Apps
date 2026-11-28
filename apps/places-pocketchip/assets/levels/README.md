# Shipped levels

`assets/levels/` contains the four official levels. The game still starts on
Places Demo behind the title screen. All four are available in Level Select,
along with user levels kept under the separate AppData directory.

| ID | Level |
| --- | --- |
| `places_demo` | Places Demo |
| `office_after_hours` | Office After Hours |
| `home_wrong_scale` | The House That Shrunk |
| `pool_closing_time` | Closing Time at the Pool |

The three new maps are deterministic exports from the checked-in PocketCHIP
editor's model, editing operations, validation and JSON serializer. Change
`tools/levels/export_maps.cjs`, then run it with Node. It keeps engine-only
stairs, floor regions, ramps and finish markers in its export overlay so the
legacy browser editor cannot silently strip them. Add `--check` to compare
the shipped files without writing them.

## Regression fixtures

The fixtures live in `tests/fixtures/levels/`, outside the shipped content, so
they do not appear in a packaged game's Level Select menu. They are
load-bearing: each one is named by an automated test or a documented manual
check.

| id | name | what depends on it |
| --- | --- | --- |
| `test_room` | Test Room | The minimal single-room sample with a door and a window, used by the loader, renderer and level-editor round-trip tests. |
| `prop_showcase` | Prop Showcase (dev) | `test_showcase_level_collision_matches_the_solid_flags` and `the_showcase_level_renders_every_core_prop_with_real_geometry`. |
| `prop_stress` | Prop Stress Test (dev) | `the_stress_level_batches_repeats_into_one_draw_per_model_and_cell` — ~150 repeated placements across nine models. |
| `pool_showcase` | Pool Showcase | The Pool-family geometry and collision checks in `src/render/tests.rs` and `tests/test_package.py`. |
| `vertical_diagnostic` | Vertical Diagnostic | The vertical-geometry fixtures: an elevated room reached by a region staircase, a walkable recess and a blocked deep recess, a gable room with eave and ridge fixtures, RGB-lit corners, decals. Used by the loader and renderer geometry tests. |
| `rendering_diagnostic` | Rendering Diagnostic | The decal-sheet coverage test (eight placements covering every decal sheet) and the stain-overlay test. |
| `lighting_isolation` | Lighting Isolation | The whole `src/lighting_isolation.rs` suite (13 cells, one per wall-boundary rule: blocked white light, blocked colour, doorway transmission, window sill and header, two coloured rooms, dark neighbour, interior partition, lit corners, unlit control). The acceptance fixture for wall-boundary lighting isolation. |
| `lighting_diagnostic` | Lighting Diagnostic | `emitted_wall_faces_are_lit_by_the_room_they_open_into` — a wall authored across a room boundary. |
| `home_showcase` | Home Showcase (dev) | The Home theme and every generic architectural piece: four rooms (living room, hall, kitchen, bedroom), a split-level platform reached by a staircase and a ramp, an archway, a knee wall, columns, guardrails, thresholds, baseboards, both hardwoods, carpet, tile and both ceilings. Depended on by `test_validate_accepts_the_home_showcase_fixture`, `test_the_home_showcase_bakes_lightmaps_with_every_surface_vertex_charted`, `test_the_home_showcase_architecture_is_well_formed`, `the_home_showcase_has_no_coincident_architecture_surfaces`, the collision and controller tests, and `tests/test_package.py`'s Home checks. |

`prop_showcase` and `prop_stress` are **generated**: running
`python3 tools/levels/build_fixture_levels.py` overwrites them. Change the
generator, not the JSON. Every other fixture is hand-authored and safe to edit
directly.

`home_showcase` is the level to boot when working on the Home theme or the
generic architectural pieces. It is a fixture rather than shipped content, so it
does not appear in a packaged game's menu; copy it into `levels/` (the drop-in
directory for development only) when you want it in Level Select:

```sh
cp tests/fixtures/levels/home_showcase.json levels/
LIMINAL_LEVEL=home_showcase cargo run
```

## Retired shipped levels

Before 0.12.0 the packaged content shipped only the official demo. `level_1`, the three
residential levels, the Office and Pool showcases, the texture diagnostic
and the two generated asset demos (`asset_demo`, `asset_maintained`) are no
longer bundled, along with the tests that only asserted those levels' own
design. The demo, and any user level, still resolve the complete catalog, so
no asset was removed: every model, texture and material in `assets/catalog.json`
remains available to `Places Demo`, the engine and user-created levels.
