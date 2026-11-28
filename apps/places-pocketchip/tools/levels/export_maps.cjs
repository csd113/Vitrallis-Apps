#!/usr/bin/env node
'use strict';

// The checked-in PocketCHIP editor owns plan operations and JSON serialization.
// Run from any directory with Node 22+: node apps/places-pocketchip/tools/levels/export_maps.cjs [--check]
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const app = path.resolve(__dirname, '../..');
const editor = path.resolve(app, '../../source/places-pocketchip/level-editor/js');
const { Level, Decal, validateLevel } = require(path.join(editor, 'model.js'));
const ops = require(path.join(editor, 'ops.js'));
const { PropCatalog } = require(path.join(editor, 'props.js'));
const catalog = PropCatalog.fromJSON(JSON.parse(fs.readFileSync(path.join(app, 'assets/catalog.json'), 'utf8')));
const ioSource = fs.readFileSync(path.join(editor, 'io.js'), 'utf8');
const LevelIO = vm.runInNewContext(ioSource + '\nLevelIO', {}, { filename: 'level-editor/js/io.js' });
const io = new LevelIO();
const wallThickness = 0.24;
const officeLight = 'core:fluorescent_panel_01';
const homeLight = 'home:ceiling_light_round';
const poolLight = 'core:pool_light_round';
const dryTile = 'core:pool_tile_deck_01';
const wetTile = 'core:pool_deck_wet_01';

function grid(id, name, defaults, xs, zs, rooms, doors) {
  const level = new Level({ id, name, author: 'Places Team', defaults });
  level.rooms.length = 0;
  const cells = new Map();
  let i = 0;
  for (let row = 0; row < zs.length - 1; row += 1) {
    for (let col = 0; col < xs.length - 1; col += 1) {
      const [label, height, material, ceilingMaterial] = rooms[i++];
      const x = xs[col], z = zs[row];
      const width = xs[col + 1] - x, depth = zs[row + 1] - z;
      const room = ops.createRoom(level, { x, z, width, depth, height });
      room.material = material ?? null;
      room.ceiling_material = ceilingMaterial ?? null;
      cells.set(label, { x, z, width, depth, height, col, row });
    }
  }
  assert.equal(rooms.length, cells.size);
  const connections = new Map();
  for (const [labels, width, position = 0.5, height = 2.05, material] of doors) {
    const [a, b] = labels.split('');
    const ca = cells.get(a), cb = cells.get(b);
    assert.equal(Math.abs(ca.col - cb.col) + Math.abs(ca.row - cb.row), 1, labels);
    const key = [a, b].sort().join('');
    assert(!connections.has(key), labels);
    connections.set(key, { width, position, height, material });
  }
  const ids = rooms.map(([label]) => label);
  const columns = xs.length - 1;
  const rows = zs.length - 1;
  function partition(horizontal, axis, start, length, a, b) {
    const height = Math.max(cells.get(a)?.height ?? 0, cells.get(b)?.height ?? 0);
    const half = wallThickness / 2;
    const [x, z, width, depth] = horizontal
      ? [start, axis - half, length, wallThickness]
      : [axis - half, start, wallThickness, length];
    const wall = ops.createWall(level, { x, z, width, depth, height });
    const door = connections.get([a, b].sort().join(''));
    if (!door) return;
    ops.addOpening(wall, { kind: 'passage', offset: length * door.position - door.width / 2,
      width: door.width, height: door.height });
    if (door.material) wall.material = door.material;
    connections.delete([a, b].sort().join(''));
  }
  for (let row = 0; row <= rows; row += 1) {
    for (let col = 0; col < columns; col += 1) {
      partition(true, zs[row], xs[col], xs[col + 1] - xs[col],
        row ? ids[(row - 1) * columns + col] : '', row < rows ? ids[row * columns + col] : '');
    }
  }
  for (let row = 0; row < rows; row += 1) {
    for (let col = 0; col <= columns; col += 1) {
      partition(false, xs[col], zs[row], zs[row + 1] - zs[row],
        col ? ids[row * columns + col - 1] : '', col < columns ? ids[row * columns + col] : '');
    }
  }
  assert.equal(connections.size, 0, 'every passage needs a partition');
  return { level, cells };
}
function at({ cells }, label, u, v) {
  const cell = cells.get(label);
  return { x: cell.x + u * cell.width, z: cell.z + v * cell.depth };
}
function spawn(map, label, u, v, yaw) {
  ops.setSpawn(map.level, { ...at(map, label, u, v), yaw_degrees: yaw });
}
function finish(map, label, u, v, radius = 1) {
  map.runtime ??= {};
  map.runtime.finish = { ...at(map, label, u, v), radius };
}
function light(map, label, u, v, fixture, brightness = 1, color) {
  const placed = ops.addLight(map.level, { ...at(map, label, u, v), fixture, brightness });
  if (color) placed.color = color;
  return placed;
}
function props(map, label, specs) {
  for (const [model, u, v, yaw = 0, scale = 1, y = 0, solid] of specs) {
    assert(catalog.has(model), model);
    ops.addProp(map.level, { ...at(map, label, u, v), model, rotation_degrees: yaw,
      scale, y, solid }, catalog);
  }
}
function paint(map, label, u, v, width, depth, material) {
  ops.addFloorPatch(map.level, { ...at(map, label, u, v), width, depth, material });
}
function marker(map, label, u, v, material = 'core:decal_stripes_01', rotation = 0, width = 1.5) {
  map.level.decals.push(new Decal({ ...at(map, label, u, v), surface: 'floor',
    material, rotation_degrees: rotation, width, height: width }));
}

function office() {
  const map = grid('office_after_hours', 'Office After Hours', {
    wall: 'core:wallpaper_yellow_01', floor: 'core:carpet_beige_01', ceiling: 'core:ceiling_panel_01',
  }, [0, 9, 17, 27, 36], [0, 7, 15, 22, 31], [
    ['A', 3], ['B', 3], ['C', 3, 'core:carpet_damp_01'], ['D', 3],
    ['E', 3, 'core:carpet_damp_01', 'core:ceiling_stained_01'], ['F', 3], ['G', 3.8], ['H', 3],
    ['I', 3], ['J', 3, 'core:linoleum_polished_01'], ['K', 3], ['L', 3],
    ['M', 2.7], ['N', 3], ['O', 3, 'core:carpet_damp_01'], ['P', 3.4, 'core:linoleum_polished_01'],
  ], [
    ['AB', 1.7, 0.65], ['BC', 1.25, 0.27], ['CD', 1.5, 0.66], ['DH', 1.6, 0.75],
    ['BF', 1.8, 0.65], ['EF', 1.3, 0.24], ['FG', 1.45, 0.7], ['GH', 2.3, 0.43],
    ['EI', 1.6, 0.3], ['IJ', 1.4, 0.56], ['JK', 1.6, 0.71], ['GK', 1.5, 0.2],
    ['HL', 1.8, 0.35], ['KL', 1.4, 0.34], ['LP', 2.05, 0.68, 2.45, 'core:metal_brushed_01'],
    ['IM', 1.3, 0.67], ['MN', 1.5, 0.3], ['JN', 1.35, 0.79], ['NO', 1.4, 0.6],
    ['OP', 1.6, 0.34, 2.2, 'core:metal_brushed_01'],
  ]);
  spawn(map, 'A', 0.33, 0.65, 90);
  finish(map, 'P', 0.67, 0.77, 1.1);
  for (const [label] of map.cells) {
    const special = { E: [0.65, [0.76, 0.9, 0.58]], G: [1.45, [0.74, 0.89, 1]],
      J: [1.15, [0.92, 1, 0.69]], P: [1.75, [0.67, 0.88, 1]] }[label];
    light(map, label, 0.51, 0.47, officeLight, special?.[0] ?? 1, special?.[1]);
  }
  props(map, 'A', [['core:desk', 0.29, 0.23], ['core:chair', 0.29, 0.36, 180],
    ['core:plant', 0.75, 0.29]]);
  props(map, 'B', [['core:vending_machine', 0.62, 0.21, 180], ['core:water_cooler', 0.78, 0.21],
    ['spooner-man', 0.74, 0.34, 135, 1, 0, false]]);
  props(map, 'C', [['core:crate', 0.65, 0.76, 25], ['core:cardboard_box', 0.22, 0.64, 12]]);
  props(map, 'D', [['core:desk', 0.52, 0.3, 90], ['core:chair', 0.69, 0.3, 270]]);
  props(map, 'E', [['core:cabinet', 0.2, 0.45]]);
  props(map, 'F', [['core:desk', 0.46, 0.43]]);
  props(map, 'G', [['core:table', 0.53, 0.50, 0, 1.45], ['core:chair', 0.34, 0.50, 90],
    ['core:chair', 0.70, 0.50, 270], ['core:chair', 0.53, 0.66, 0],
    ['spooner-man', 0.53, 0.50, 45, 1, 1.05, false]]);
  props(map, 'H', [['core:bookshelf', 0.81, 0.70, 270], ['core:plant', 0.78, 0.86]]);
  props(map, 'I', [['core:desk', 0.38, 0.31, 180], ['core:lamp', 0.18, 0.28]]);
  props(map, 'J', [['core:water_cooler', 0.43, 0.84], ['core:water_cooler', 0.58, 0.84],
    ['core:water_cooler', 0.73, 0.84]]);
  props(map, 'L', [['core:cardboard_box', 0.73, 0.62, 18], ['core:cardboard_box', 0.78, 0.7, 22]]);
  props(map, 'M', [['core:couch', 0.39, 0.5, 90], ['core:tv', 0.23, 0.5, 270]]);
  props(map, 'N', [['core:cabinet', 0.58, 0.24], ['core:crate', 0.66, 0.7]]);
  props(map, 'O', [['core:cabinet', 0.62, 0.77, 0], ['spooner-man', 0.74, 0.76, 330, 0.85, 0, false]]);
  props(map, 'P', [['core:desk', 0.69, 0.44, 180], ['core:lamp', 0.42, 0.74], ['core:plant', 0.82, 0.66]]);
  for (const l of ['B', 'F', 'G', 'K', 'L', 'O']) marker(map, l, 0.5, 0.51);
  paint(map, 'P', 0.67, 0.77, 2.25, 2.25, 'core:carpet_beige_01');
  marker(map, 'P', 0.67, 0.77, 'core:decal_stripes_01', 0, 1.8);
  return map;
}

function home() {
  const map = grid('home_wrong_scale', 'The House That Shrunk', {
    wall: 'home:wallpaper_offwhite_01', floor: 'home:hardwood_oak_01', ceiling: 'home:ceiling_white_01',
  }, [0, 6, 17, 23], [0, 7, 14, 23], [
    ['A', 2.45, 'home:tile_home_01'], ['B', 3.3], ['C', 2.55, 'home:tile_home_01'],
    ['D', 2.45, 'home:hardwood_walnut_02'], ['E', 5.2, 'home:carpet_cream_01', 'home:ceiling_plaster_01'],
    ['F', 3.6, 'home:tile_home_01'], ['G', 3.3, 'home:tile_home_01'],
    ['H', 2.6, 'home:hardwood_walnut_02'], ['I', 4.2, 'home:carpet_cream_01'],
  ], [
    ['AB', 1.27, 0.61, 1.98], ['BC', 1.4, 0.32, 2.03],
    ['BE', 2.8, 0.65, 2.8, 'home:wallpaper_pattern_01'],
    ['CF', 1.35, 0.57], ['DE', 1.2, 0.73, 1.99], ['EF', 1.55, 0.27],
    ['DG', 1.55, 0.3], ['GH', 1.32, 0.65, 2.0], ['EH', 1.38, 0.22],
    ['HI', 2.15, 0.34, 2.33, 'home:wallpaper_pattern_01'],
  ]);
  spawn(map, 'A', 0.42, 0.61, 90);
  finish(map, 'I', 0.66, 0.71, 1.1);
  for (const [label] of map.cells) {
    const special = { D: [0.65, [1, 0.78, 0.58]], E: [1.65, [1, 0.92, 0.68]],
      G: [1.02, [0.61, 0.84, 1]], I: [1.4, [1, 0.91, 0.72]] }[label];
    light(map, label, 0.53, 0.51, homeLight, special?.[0] ?? 1, special?.[1]);
  }
  props(map, 'A', [['core:plant', 0.17, 0.22], ['core:lamp', 0.81, 0.82]]);
  props(map, 'B', [['home:cabinet_base', 0.38, 0.22, 0, 0.62], ['core:sink', 0.51, 0.22, 0, 0.62],
    ['core:stove', 0.65, 0.22, 0, 0.62], ['core:fridge', 0.74, 0.22, 0, 0.62],
    ['spooner-man', 0.37, 0.22, 120, 0.85, 0.59, false]]);
  props(map, 'C', [['core:bed', 0.32, 0.45, 90, 0.78], ['core:table', 0.68, 0.18, 0, 0.72]]);
  props(map, 'D', [['core:bookshelf', 0.45, 0.16, 0, 0.95], ['core:lamp', 0.73, 0.43]]);
  props(map, 'E', [['core:armchair', 0.55, 0.53, 200, 2.25], ['core:table', 0.75, 0.64, 0, 1.2],
    ['core:rug', 0.55, 0.56, 0, 2.2], ['core:lamp', 0.38, 0.63, 0, 1.4],
    ['spooner-man', 0.77, 0.63, 210, 1.25, 0.9, false]]);
  props(map, 'F', [['core:tv', 0.62, 0.68, 135, 0.8], ['core:tv', 0.62, 0.85, 135, 1.05],
    ['core:couch', 0.34, 0.58, 270, 0.95]]);
  props(map, 'G', [['core:washer_drum', 0.38, 0.68, 90, 2], ['core:washing_machine', 0.38, 0.27, 180]]);
  props(map, 'H', [['core:bed', 0.58, 0.58, 270, 0.82], ['core:bookshelf', 0.73, 0.87, 180, 0.85]]);
  props(map, 'I', [['core:chair', 0.3, 0.41, 90, 0.65], ['core:lamp', 0.82, 0.78, 0, 1.3],
    ['spooner-man', 0.61, 0.42, 180, 0.88, 0, false]]);
  paint(map, 'I', 0.66, 0.71, 2.4, 2.1, 'home:hardwood_oak_01');
  marker(map, 'I', 0.66, 0.71, 'core:decal_stripes_01', 0, 1.5);
  return map;
}

function pool() {
  const map = grid('pool_closing_time', 'Closing Time at the Pool', {
    wall: 'core:pool_tile_wall_01', floor: dryTile, ceiling: 'core:pool_ceiling_01',
  }, [0, 22], [-6, 0, 26, 32], [
    ['A', 2.8, 'home:tile_home_01'], ['B', 5.5], ['C', 2.9, 'home:tile_home_01'],
  ], [['AB', 2.1, 0.5], ['BC', 2.1, 0.5]]);
  spawn(map, 'A', 0.5, 0.35, 180);
  finish(map, 'C', 0.5, 0.68, 1.1);
  light(map, 'A', 0.5, 0.48, homeLight, 1.1);
  light(map, 'B', 0.25, 0.29, poolLight, 1.55, [0.58, 0.86, 1]);
  light(map, 'B', 0.50, 0.49, poolLight, 1.60, [0.88, 1, 1]);
  light(map, 'B', 0.75, 0.69, poolLight, 1.25, [0.57, 0.87, 0.96]);
  light(map, 'C', 0.50, 0.63, homeLight, 1.42, [1, 0.76, 0.43]);
  props(map, 'A', [['core:water_cooler', 0.37, 0.56], ['core:pool_chair', 0.68, 0.61, 150],
    ['spooner-man', 0.62, 0.55, 300, 1, 0, false]]);
  props(map, 'B', [['core:pool_ladder', 0.17, 0.21, 90], ['core:pool_guardrail_straight', 0.425, 0.47, 90],
    ['core:pool_guardrail_straight', 0.578, 0.47, 90], ['core:pool_chair', 0.78, 0.32, 270],
    ['core:pool_chair', 0.81, 0.45, 270], ['core:pool_curtain_straight', 0.81, 0.59, 90],
    ['core:pool_curtain_corner', 0.85, 0.64], ['spooner-man', 0.85, 0.60, 240, 0.85, 0, false],
    ['spooner-man', 0.556, 0.60, 180, 1.1, 0, false]]);
  props(map, 'C', [['core:washing_machine', 0.32, 0.56, 90], ['core:cardboard_box', 0.63, 0.75, 20],
    ['core:washer_drum', 0.34, 0.28, 45], ['core:stove', 0.67, 0.48, 270, 0.8]]);
  marker(map, 'B', 0.28, 0.18, 'core:decal_no_diving_01');
  marker(map, 'C', 0.5, 0.68);
  map.runtime = { ...map.runtime,
    floor_regions: [
      { x: 2.5, z: 7, width: 5.5, depth: 13, offset_y: -0.16, material: wetTile },
      { x: 9, z: 9, width: 4, depth: 9, offset_y: 1.05, material: dryTile },
    ],
    stairs: [{ x: 9, z: 4, width: 4, depth: 5, rise: 1.05, steps: 7, material: dryTile }],
    ramps: [{ x: 9, z: 18, width: 4, depth: 5, offset_y: 1.05, rise: -1.05, material: dryTile }],
  };
  paint(map, 'B', 0.76, 0.60, 3.3, 5.5, wetTile);
  return map;
}

const check = process.argv.slice(2).includes('--check');
for (const map of [office(), home(), pool()]) {
  const { level, runtime } = map;
  const validation = validateLevel(level);
  assert(validation.valid, validation.errors.join('\n'));
  // The legacy editor cannot represent raised floors, stairs or finish markers.
  // Keep their authored overlay separate and preserve it at the export boundary.
  const payload = io.levelJSON({ toJSON: () => ({ ...level.toJSON(), ...runtime }) });
  const dest = path.join(app, 'assets/levels', level.id + '.json');
  if (check) {
    assert.equal(fs.readFileSync(dest, 'utf8'), payload, dest + ' differs from the editor export');
  } else {
    fs.writeFileSync(dest, payload);
  }
  console.log(level.name + ' (' + level.rooms.length + ' rooms, ' + level.walls.length + ' walls)');
}
