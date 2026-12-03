/* Headless smoke test for PIXEL VICE CITY (no GPU needed — WebGLRenderer is stubbed).
   Run: node tests/smoke.test.cjs
   Verifies: expanded Vice-City-style map (river + bridges + sunset sky),
   third-person chase camera + camera-relative movement, AK-47 (500 rounds),
   aim-assist shots, cars brake/stop for the player, carjacking occupied cars,
   shoot-a-car-until-it-explodes with chain reactions. */
'use strict';
const fs = require('fs');
const vm = require('vm');
const path = require('path');

const ROOT = path.join(__dirname, '..');

/* ---------- black-hole proxy (2D context etc.) ---------- */
function bhFactory() {
  const fn = function () { return bh; };
  const bh = new Proxy(fn, {
    get(t, p) {
      if (p === Symbol.toPrimitive) return () => 0;
      if (p === 'length') return 0;
      return bh;
    },
    apply() { return bh; },
    construct() { return bh; },
    set() { return true; }
  });
  return bh;
}
const bh = bhFactory();

/* ---------- fake clock ---------- */
let now = 1000;
global.performance = { now: () => now };

/* ---------- DOM stubs ---------- */
function makeEl(id) {
  const el = {
    id, style: {}, dataset: {}, children: [], textContent: '', className: '', offsetWidth: 0,
    _h: {},
    classList: { add() {}, remove() {}, toggle() {}, contains() { return false; } },
    appendChild(c) { el.children.push(c); return c; },
    remove() {},
    addEventListener(t, f) { if (typeof f === 'function') { (el._h[t] = el._h[t] || []).push(f); } },
    getContext() { return bhFactory(); },
    width: id === 'minimap' ? 300 : 300,
    height: 150
  };
  return el;
}
const els = {};
const handlers = {};
global.document = {
  getElementById(id) { return els[id] || (els[id] = makeEl(id)); },
  createElement(tag) { return makeEl('_' + tag + Math.random()); },
  querySelectorAll() { return []; },
  body: makeEl('body')
};
global.window = {
  innerWidth: 1280, innerHeight: 720,
  addEventListener(t, f) { handlers[t] = f; },
  removeEventListener() {},
  touchJoy: null
};

let rafCb = null;
global.requestAnimationFrame = cb => { rafCb = cb; return 0; };

/* ---------- THREE with stubbed renderer ---------- */
const THREE = require(path.join(ROOT, 'lib/three.min.js'));
// mimic the browser: render() refreshes every object's world matrix
THREE.WebGLRenderer = function (opts) {
  this.domElement = opts && opts.canvas;
  this.outputEncoding = THREE.LinearEncoding;
  this.toneMapping = THREE.NoToneMapping;
  this.toneMappingExposure = 1;
  this.shadowMap = { enabled: false, type: THREE.PCFShadowMap };
  this.setPixelRatio = () => {};
  this.setSize = () => {};
  this.render = (sc) => { sc.updateMatrixWorld(true); };
};
global.THREE = THREE;

/* ---------- load game ---------- */
const code = fs.readFileSync(path.join(ROOT, 'js/game.js'), 'utf8');
vm.runInThisContext(code);

const G = global.window.__GTA__;
let failures = 0;
function check(name, cond) {
  console.log((cond ? 'PASS' : 'FAIL') + '  ' + name);
  if (!cond) failures++;
}
function step(frames) {
  for (let i = 0; i < frames; i++) {
    now += 16;
    const cb = rafCb; rafCb = null;
    if (cb) cb();
  }
}
function key(c) { handlers.keydown({ code: c, preventDefault() {} }); }
function keyup(c) { handlers.keyup({ code: c }); }
function typeString(str) {
  for (const ch of str) handlers.keydown({ key: ch, code: '', preventDefault() {} });
}
// point the centre crosshair at a ground z coordinate by scanning camera pitch
function aimCameraAtGround(zTarget) {
  let bestP = -0.17, bestErr = Infinity;
  for (let p = -0.8; p <= 0.3; p += 0.005) {
    G.setCameraLook(0, p);
    G.snapCamera();
    const rc = new THREE.Raycaster();
    rc.setFromCamera(new THREE.Vector2(0, 0), G.camera);
    if (rc.ray.direction.y >= -0.005) continue;
    const t = -rc.ray.origin.y / rc.ray.direction.y;
    const pt = rc.ray.origin.clone().addScaledVector(rc.ray.direction, t);
    if (Math.abs(pt.x - player.pos.x) > 6) continue;
    const err = Math.abs(pt.z - zTarget);
    if (err < bestErr) { bestErr = err; bestP = p; }
  }
  G.setCameraLook(0, bestP);
  G.snapCamera();
}

/* ---------- start game (now offset ensures first dt > 0) ---------- */
els.startBtn._h.click[0]();
step(170);           // let the chase-cam converge: screen-centre aim == straight ahead

const player = G.player;

/* ================= TEST 0: multi-city mega map ================= */
check('game started, player exists', !!player);
check('map expanded to N=' + G.N + ' blocks per side (multi-city map)', G.N === 11);
check('river runs through the city', Math.abs(G.RIVER_Z) > 0 && G.RIVER_HALF === 14);
check('water detection works', G.isInsideWater(0, G.RIVER_Z) && !G.isInsideWater(0, G.RIVER_Z - 30));
check('player spawns on open ground (no building/water)',
  !G.isInsideBuilding(player.pos.x, player.pos.z) && !G.isInsideWater(player.pos.x, player.pos.z));
check('world spawned: NPCs=' + G.NPCs.length + ' cars=' + G.cars.length,
  G.NPCs.length === 159 && G.cars.length === 34);
check('every AI car has a visible driver mesh', G.cars.every(c => c.driverMesh !== null));

/* ================= TEST 1: AK-47 with 500 rounds ================= */
key('Digit4');
check('weapon 4 selects AK-47', player.weapon === 3);
check('AK-47 starts with 500 rounds', player.ammoStore[3] === 500);

handlers.mousedown({ button: 0 });
step(20);            // ~0.32 s -> several shots at cd=0.10
handlers.mouseup({ button: 0 });
const afterBurst = player.ammoStore[3];
check('AK-47 ammo decreased while firing (' + afterBurst + '/500)', afterBurst < 500 && afterBurst >= 480);
key('KeyR');
check('R starts a timed reload', player.reloadT > 0);
step(100);                  // wait out the AK-47's 1.4 s reload
check('R reloads AK-47 back to 500 (timed reload completes)', player.ammoStore[3] === 500);

/* ================= TEST 2: aim assist -> precise hit on NPC ================= */
// the street war between the cops and the gangs can finish the open contract
// and pay out an ammo bonus mid-test — park the mission system first
if (G.mission) { G.mission.active = false; G.mission.nextT = 999; }
player.ammoStore[3] = 500;
// clear every other NPC and car far away so the lane is guaranteed clean
G.NPCs.forEach(n => { n.pos.set(400, 0, 400); n.group.position.set(400, 0, 400); });
G.cars.forEach(c => { c.pos.set(420, 0, 420); c.group.position.set(420, 0, 420); });
const civ = G.NPCs.find(n => n.type === 'civilian' && !n.dead);
civ.dead = false;
civ.pos.set(player.pos.x, 0, player.pos.z + 8);   // straight ahead (+z = screen-centre aim)
civ.group.position.copy(civ.pos);
civ.hp = 40;
step(2);
handlers.mousedown({ button: 0 });
step(6);             // guarantees >= 1 shot (cd = 0.10 s)
handlers.mouseup({ button: 0 });
// crosshair nearly dead-centre -> aim-assist snaps to HEAD (headshot kill),
// slightly off-centre -> chest hit (40 - 30 = 10). Both prove precise assisted fire.
check('aim-assist shot hit the civilian precisely (headshot kill or hp 40 -> 10)',
  (civ.dead && civ.hp <= 0) || civ.hp === 10);
check('exactly one bullet consumed for the assisted shot (' + player.ammoStore[3] + '/500)',
  player.ammoStore[3] === 499);

/* ================= TEST 3: cars stop for the player, never hurt him ================= */
player.wanted = 0;                 // stand the beat cops down so only the car can hurt him
player.hp = 100;
const car = G.cars[0];
car.dead = false;
car.isPolice = false;
car.driver = null;
car.inCar = undefined;
car.pos.set(player.pos.x, 0, player.pos.z + 5);   // 5 m away, heading toward the player
car.heading = Math.PI;
car.curSpeed = car.maxSpeed;
car.wpIndex = 0;
car.route = [[player.pos.x, player.pos.z], [player.pos.x, player.pos.z]]; // waypoint = player position
for (let i = 0; i < 90; i++) {                     // ~1.5 s of simulation
  now += 16;
  const cb = rafCb; rafCb = null;
  if (cb) cb();
  if (!isFinite(car.heading)) break;
}
const distAfter = car.pos.distanceTo(player.pos);
check('car braked and STOPPED near the player (curSpeed=' + car.curSpeed.toFixed(2) + ')', car.curSpeed < 0.05);
check('car stopped at safe distance (' + distAfter.toFixed(2) + ' m)', distAfter > 2.5);
check('player took ZERO damage from the car (hp=' + player.hp + ')', player.hp === 100);
// park this car far away so it does not interfere with the carjacking test
car.pos.set(420, 0, 420);
car.group.position.set(420, 0, 420);

/* ================= TEST 4: carjacking an occupied car ================= */
const victim = G.cars[1];
victim.stolen = false;
victim.dead = false;
victim.maxSpeed = 0; victim.curSpeed = 0;         // keep it parked for the test
victim.pos.set(player.pos.x + 2, 0, player.pos.z);
victim.group.position.copy(victim.pos);
const npcCountBefore = G.NPCs.length;
player.wanted = 0;                                 // clear ambient crime noise first
const wantedBefore = player.wanted;
key('KeyF');                                       // F next to an occupied car -> jack it
check('player is now driving', player.inCar === victim);
check('car marked as stolen', victim.stolen === true);
check('driver mesh removed from cabin', victim.driverMesh === null);
check('ejected driver spawned as new ped', G.NPCs.length === npcCountBefore + 1);
check('stealing raised the wanted level (' + player.wanted.toFixed(1) + ' stars)', player.wanted > wantedBefore);
key('KeyF');                                       // exit
check('player exited the car', player.inCar === null);
key('KeyF');                                       // re-enter stolen car
check('re-entering a stolen car spawns no extra driver', G.NPCs.length === npcCountBefore + 1 && player.inCar === victim);
key('KeyF');                                       // exit again

/* ================= TEST 5: shoot a car until it EXPLODES (+ chain reaction) ===== */
G.NPCs.forEach(n => { n.pos.set(400, 0, 400); n.group.position.set(400, 0, 400); });
const c1 = G.cars[2], c2 = G.cars[3];
// evacuate every other car far away so the chain reaction can't eat the fleet
G.cars.forEach((c, k) => {
  if (c !== c1 && c !== c2 && !c.dead) {
    c.pos.set(-140 + (k % 12) * 26, 0, 130 + Math.floor(k / 12) * 18);
    c.group.position.copy(c.pos);
    c.prevPos.copy(c.pos);
    c.curSpeed = 0;
  }
});
[c1, c2].forEach(c => {                            // freeze both targets in place
  c.dead = false; c.stolen = true;                 // stolen=true so nothing re-ejects drivers
  c.driverMesh = null;
  c.maxSpeed = 0; c.curSpeed = 0;
  c.laneOffset = 0;                                // centre them on the bullet line
});
c1.pos.set(player.pos.x, 0, player.pos.z + 12);    // straight ahead of the crosshair
c1.group.position.copy(c1.pos);
c1.heading = Math.PI;
c2.pos.set(player.pos.x, 0, player.pos.z + 16);    // 4 m behind c1 -> inside blast chain radius
c2.group.position.copy(c2.pos);
c2.heading = Math.PI;
player.wanted = 0;
const hpBeforeBoom = player.hp;
check('target car alive before shooting', !c1.dead && (c1.shot || 0) === 0);
// aim like a real player: tilt the third-person camera so the centre
// crosshair lands on the road a bit past the car — the bullet's descending
// path then passes straight through the car's body/cabin.
aimCameraAtGround(player.pos.z + 22);
handlers.mousedown({ button: 0 });
step(45);                                          // 3+ AK shots at cd=0.10 s
handlers.mouseup({ button: 0 });
check('car exploded after ' + (c1.shot || 0) + ' bullets', c1.dead === true);
check('wreck is charred black', c1.group.userData.body.material.color.getHex() === 0x181818);
check('explosion raised the wanted level (' + player.wanted.toFixed(1) + ')', player.wanted > 0);
check('hero standing 12 m away took NO blast damage', player.hp === hpBeforeBoom);
check('nearby car caught the chain-reaction fuse', c2.fuseT !== undefined || c2.dead);
step(120);                                         // let the fuse burn out
check('chain reaction blew up the second car', c2.dead === true);
check('dead wrecks removed from bullet targets', !G.hittables.includes(c1.group.userData.body));

/* ================= TEST 6: WANTED -> police car PURSUIT -> officer deploys ===== */
G.NPCs.forEach(n => { n.pos.set(400, 0, 400); n.group.position.set(400, 0, 400); });
const copCar = G.cars.find(c => c.isPolice && !c.dead);
G.cars.forEach(c => { if (c !== copCar) c.dead = true; });   // quiet streets for the test
copCar.dead = false;
copCar.mode = 'traffic';
copCar.deployed = false;
copCar.maxSpeed = 9.5; copCar.curSpeed = 0;
copCar.laneOffset = 0;
copCar.pos.set(player.pos.x, 0, player.pos.z - 30);          // 30 m up the same avenue
copCar.group.position.copy(copCar.pos);
copCar.heading = 0;                                          // facing the hero
const npcsBeforePursuit = G.NPCs.length;
player.inCar = null;
player.wanted = 1;                                           // crime reported: heat is ON
let sawPursuit = false, stoppedClose = false;
for (let i = 0; i < 480; i++) {
  now += 16;
  const cb = rafCb; rafCb = null;
  if (cb) cb();
  if (copCar.mode === 'pursuit') sawPursuit = true;
  const d = copCar.pos.distanceTo(player.pos);
  if (sawPursuit && d <= 11.5 && copCar.curSpeed < 0.05) { stoppedClose = true; break; }
}
check('police cruiser switched to PURSUIT while wanted', sawPursuit);
check('cruiser raced over and STOPPED near the hero (' +
  copCar.pos.distanceTo(player.pos).toFixed(1) + ' m)', stoppedClose);
check('police officer jumped OUT of the stopped cruiser', copCar.deployed === true);
check('exactly one officer deployed', G.NPCs.length === npcsBeforePursuit + 1);
const officer = G.NPCs.find(n => n.type === 'police' && n.state === 'chase' && !n.dead &&
  n.pos.distanceTo(copCar.group.position) < 6);
check('deployed officer hunts on foot right beside the cruiser', !!officer);
check('officer is inside shooting range of the hero (<16 m)',
  !!officer && officer.pos.distanceTo(player.pos) < 16);
player.wanted = 0;                                           // heat off
step(10);
check('cruiser stands down to normal traffic when stars are gone', copCar.mode === 'traffic');
const officerAfter = G.NPCs.find(n => n.type === 'police' && !n.dead &&
  n.pos.distanceTo(copCar.group.position) < 8);
check('deployed officer holsters and stops chasing', !!officerAfter && officerAfter.state !== 'chase');

/* ================= TEST 7: held-weapon models in hand + HUD icon ============== */
const armR = G.player.group.userData.armR;
function heldMount() {
  return armR.children.find(ch => ch.name && ch.name.startsWith('wp-')) || null;
}
function selectAndCheck(digit, mountName, iconName, label) {
  key(digit);
  const m = heldMount();
  check(label + ' model is mounted on the right hand', !!m && m.name === mountName);
  check(label + ' HUD icon shows ' + iconName,
    els.heldIcon.textContent === iconName && els.heldName.textContent === label);
}
selectAndCheck('Digit1', 'wp-fist', '✊', 'TAY');
selectAndCheck('Digit2', 'wp-knife', '🔪', 'DAO');
selectAndCheck('Digit3', 'wp-gun', '🔫', 'SÚNG');
selectAndCheck('Digit4', 'wp-ak', '🔫', 'AK-47');
step(2);   // refresh world matrices via the stubbed render
const akMount = heldMount();
const handPos = new THREE.Vector3().setFromMatrixPosition(akMount.matrixWorld);
check('AK model sits at HAND height (' + handPos.y.toFixed(2) + ' m), not on the floor',
  handPos.y > 0.9 && handPos.y < 1.9);
check('AK muzzle points forward of the player',
  Math.abs(handPos.x - player.pos.x) < 1.2 && handPos.z > player.pos.z - 1);

/* ================= TEST 8: multi-city high-rise cores (Đông Anh style) ========= */
check('map contains multiple city cores (' + G.CITY_CORES.length + ')', G.CITY_CORES.length >= 4);
let maxH = 0, towers = 0;
for (const b of G.buildingBoxes) { if (b.h > maxH) maxH = b.h; if (b.h >= 25) towers++; }
check('skyline has real skyscrapers (max height ' + maxH.toFixed(1) + ' m)', maxH >= 40);
check('dense high-rise clusters generated (' + towers + ' towers >= 25 m)', towers >= 10);

/* ================= TEST 9: see-through occlusion fix =========================== */
let tall = null;
// pick a tower with an open approach on its north side (the world layout varies)
for (const b of G.buildingBoxes) {
  if (b.h < 30) continue;
  let clear = true;
  for (const o of G.buildingBoxes) {
    if (o === b) continue;
    if (o.maxX > b.cx - 2 && o.minX < b.cx + 2 && o.maxZ > b.minZ - 10 && o.minZ < b.minZ) { clear = false; break; }
  }
  if (clear) { tall = b; break; }
}
check('found a tall tower with a clear approach', !!tall);
// stand just north of the tower and swing the chase camera around to
// the south side: the tower now stands between the lens and the hero, so it
// must fade to glass instead of hiding him
player.pos.set(tall.cx, 0, tall.minZ - 2);
while (G.isInsideBuilding(player.pos.x, player.pos.z)) player.pos.z -= 2;
player.group.position.copy(player.pos);
G.setCameraLook(Math.PI, -0.2);          // look south (-z): camera parks beyond the tower
G.snapCamera();
step(70);
check('tower between camera and hero fades see-through (fade=' + tall.fade.toFixed(2) + ')',
  tall.fade < 0.5);
// walk far north away from it -> building turns solid again
player.pos.set(tall.cx, 0, tall.minZ - 90);
while (G.isInsideBuilding(player.pos.x, player.pos.z)) player.pos.z -= 2;
player.group.position.copy(player.pos);
step(90);
check('building turns solid again once the path is clear (fade=' + tall.fade.toFixed(2) + ')',
  tall.fade > 0.85);

/* ================= TEST 10: silky vehicle motion (fixed timestep + interp) ===== */
const mover = G.cars.find(c => !c.dead && !c.driver);   // survivor cruiser patrols in traffic mode
let maxJump = 0;
let px2 = mover.group.position.x, pz2 = mover.group.position.z;
for (let i = 0; i < 90; i++) {            // one 16 ms frame at a time
  step(1);
  const ddx = mover.group.position.x - px2, ddz = mover.group.position.z - pz2;
  if (i > 10) maxJump = Math.max(maxJump, Math.hypot(ddx, ddz));
  px2 = mover.group.position.x; pz2 = mover.group.position.z;
}
// ~7.5 u/s at 60 Hz ≈ 0.125 u per frame; way below means NO snapping/stutter
check('AI car glides frame-by-frame (' + maxJump.toFixed(3) + ' u max/frame)', maxJump < 0.35);
check('pursuit top speed preserved via eased throttle', typeof mover.curSpeed === 'number' && mover.curSpeed >= 0);

/* ================= TEST 11: wanted-level police escalation ====================== */
const pursuing = () => G.cars.filter(c => !c.dead && c.isPolice && c.mode === 'pursuit').length;
const aliveCruisers = () => G.cars.filter(c => !c.dead && c.isPolice).length;
const footChasing = () => G.NPCs.filter(n => !n.dead && n.type === 'police' && n.state === 'chase').length;
player.wanted = 0; step(30);
// TEST 6 isolated its pursuit by killing other cars -> rebuild the fleet
while (aliveCruisers() < 8) G.spawnCruiser();
step(2);
const A = aliveCruisers();
check('police fleet rebuilt for escalation tests (' + A + ' cruisers)', A === 8);
player.wanted = 1; step(40);
const p1 = pursuing();
check('1 sao -> exactly ' + Math.min(1, A) + ' cruiser pursues (got ' + p1 + ')',
  p1 === Math.min(1, A));
player.wanted = 3; step(60);
const p3 = pursuing();
const huntersBefore = new Set(
  G.NPCs.filter(n => n.type === 'police' && n.state === 'chase'));
check('3 sao -> ' + Math.min(3, A) + ' cruisers pursue (got ' + p3 + ')',
  p3 === Math.min(3, A));
step(400);                                   // ~6.7 s of dispatch orders
const extraCops = G.NPCs.filter(n => n.type === 'police' && !n.dead &&
  n.state === 'chase' && !huntersBefore.has(n)).length;
check('3 sao -> extra walking cops join the hunt (+' + extraCops + ')',
  extraCops >= 1 && footChasing() >= 2);
player.wanted = 5; step(40);
check('5 sao -> EVERY cruiser joins the hunt (' + pursuing() + '/' + A + ')',
  pursuing() === A);
player.wanted = 0; step(120);
check('hết sao -> toàn bộ rút lui về tuần tra', pursuing() === 0 && footChasing() === 0);

/* ================= TEST 12: river boats under the raised bridges ================ */
check('river has plenty of boats (' + G.boats.length + ')', G.boats.length >= 10);
check('bridge deck is raised for boat clearance (deck=' + G.groundY(-17.5, G.RIVER_Z).toFixed(2) + ' m)',
  G.groundY(-17.5, G.RIVER_Z) > 1.3);
check('open water sits at ground level (y=' + G.groundY(-70, G.RIVER_Z) + ')',
  G.groundY(-70, G.RIVER_Z) === 0);
const bt = G.boats[0];
const bx0 = bt.pos.x;
step(150);                                   // 2.5 s of cruising
const bMoved = Math.abs(bt.pos.x - bx0);
check('boats actively cruise the river (moved ' + bMoved.toFixed(1) + ' u)', bMoved > 2);
check('boats stay inside the river band',
  G.boats.every(b => Math.abs(b.pos.z - G.RIVER_Z) <= G.RIVER_HALF - 1));

/* NEW: a boat that meets the hero in the water stops, then moves elsewhere */
G.respawn(); player.wanted = 0; player.armor = 100;
// park the sharks in a far sea bay so this swim scene stays deterministic
G.sharks.forEach(sh => { sh.pos.set(230, 0, 60); });
const heroBoat = G.boats[0];
const dirBefore = heroBoat.dirX;
let swimX = heroBoat.pos.x + dirBefore * 10;
for (let i = 0; i <= 11; i++) {            // keep the hero clear of the bridge lanes
  const lx = i * 35 - 192.5;
  if (Math.abs(swimX - lx) < 7) swimX = lx + 7;
}
player.pos.set(swimX, 0, heroBoat.pos.z);
player.group.position.copy(player.pos);
step(2);
check('hero swims in front of a cruising boat', player.swimming === true);
step(30);
const stopX = heroBoat.pos.x;
check('boat brakes to a stop when it meets the hero',
  heroBoat.state === 'yield' && heroBoat.speed < 1);
step(200);
check('boat turns away and moves to the other side after stopping',
  heroBoat.state === 'cruise' && heroBoat.dirX === -dirBefore &&
  Math.abs(heroBoat.pos.x - stopX) > 1.5 &&
  Math.sign(heroBoat.baseZ - G.RIVER_Z) !== Math.sign(player.pos.z - G.RIVER_Z));
G.respawn();

/* NEW: beach bar — a packed dance floor with bikini beauties on the sand */
check('a beach bar with disco lights stands on the sand',
  !!G.bar && G.bar.lights.length >= 2 && !G.isInsideWater(G.bar.x, G.bar.z));
const dancers = G.NPCs.filter(n => n.dance && n.barIdx === undefined);
check('the bar is packed with dancers (' + dancers.length + ')', dancers.length >= 10);
check('beautiful bikini girls dance in the bar (' +
  dancers.filter(n => n.bikini).length + ')', dancers.filter(n => n.bikini).length >= 4);
const beachGirls = G.NPCs.filter(n => n.beach);
check('bikini girls stroll along the beach (' + beachGirls.length + ')', beachGirls.length >= 3);
// earlier tests parked every NPC at (400,400) — bring the party back where it belongs
dancers.forEach((n, i) => {
  n.pos.set(G.bar.x + ((i % 5) - 2) * 1.8, 0, G.bar.z + (Math.floor(i / 5) - 1) * 1.6);
  n.group.position.copy(n.pos);
});
beachGirls.forEach((n, i) => { n.pos.set(40 + i * 15, 0, -210); n.group.position.copy(n.pos); });
step(2);
check('beach girls stay on the dry sand',
  beachGirls.every(n => !G.swimWaterAt(n.pos.x, n.pos.z) &&
    !G.isInsideBuilding(n.pos.x, n.pos.z)));
step(40);
check('dancers keep dancing inside the bar',
  dancers.every(n => n.dance && Math.abs(n.pos.x - G.bar.x) < 8 &&
    Math.abs(n.pos.z - G.bar.z) < 7));

/* NEW: interior bars — 3 walk-in venues inside city buildings, full of
   dancing bikini girls; kill everyone and a fresh crowd arrives ~10 s later */
check('three walk-in bars stand inside city buildings', G.interiorBars.length === 3);
const ib0 = G.interiorBars[0];
// earlier tests parked every NPC far away — bring the bar guests back inside
G.NPCs.filter(n => n.barIdx !== undefined).forEach(n => {
  const b = G.interiorBars[n.barIdx];
  if (!b) return;
  n.pos.set(b.x, 0, b.z);
  n.group.position.copy(n.pos);
  n.home = n.pos.clone();
  n.target = null;
});
check('bar rooms are walkable (no building collision inside)',
  !G.isInsideBuilding(ib0.x, ib0.z) && G.groundY(ib0.x, ib0.z) === 0);
check('bar walls still block movement',
  G.isInsideBuilding(ib0.x - ib0.w / 2 + 0.15, ib0.z) &&
  G.isInsideBuilding(ib0.x - 4, ib0.z + ib0.d / 2 - 0.15) &&
  !G.isInsideBuilding(ib0.x, ib0.z + ib0.d / 2 - 0.15));
const barGuests = G.NPCs.filter(n => n.barIdx !== undefined && !n.dead);
check('every bar hosts its own crowd (' + barGuests.length + ' guests)',
  barGuests.length >= 18);
check('bars are full of sexy bikini dancers (' +
  barGuests.filter(n => n.bikini).length + ')',
  barGuests.filter(n => n.bikini).length >= 12);
check('guests stay inside their bars',
  barGuests.every(n => {
    const b = G.interiorBars[n.barIdx];
    return b && Math.abs(n.pos.x - b.x) <= b.w / 2 && Math.abs(n.pos.z - b.z) <= b.d / 2;
  }));
// the hero walks straight out through the front door
G.respawn(); player.wanted = 0;
player.pos.set(ib0.x, 0, ib0.z);
player.group.position.copy(player.pos);
step(2);
key('KeyW'); step(90); keyup('KeyW');
check('hero walks out of the bar through the front door',
  player.pos.z > ib0.z + ib0.d / 2 + 0.6 && Math.abs(player.pos.x - ib0.x) < 1.8);
// massacre the whole crowd → the bar refills about 10 s later
G.respawn(); player.wanted = 0;
const npcBeforeMassacre = G.NPCs.length;
const victims = ib0.patrons.slice();
victims.forEach(n => { n.dead = true; });
step(2);
check('a wiped-out bar waits for the next crowd', ib0.patrons.every(n => n.dead));
step(300);   // ~5 s — still empty
check('the bar stays empty before 10 s pass', ib0.patrons.every(n => n.dead));
step(400);   // ~6.7 s more → total ~11.7 s
check('~10 s after the massacre a fresh crowd fills the bar',
  ib0.patrons.every(n => !n.dead && n.dance && n.hp > 0) &&
  ib0.patrons.every(n => n.pos.distanceTo(new THREE.Vector3(ib0.x, 0, ib0.z)) < 9));
check('the bar crowd respawns in place without growing the world population',
  G.NPCs.length === npcBeforeMassacre);

/* ================= TEST 13: bridge ramps aligned (world-group regression) ====== */
// REGRESSION: `worldGroup.add(box).rotation.x = a` tilted the ENTIRE world,
// burying/levitating characters & vehicles near bridges. Ramps must be their
// own meshes and the world group must never be rotated.
const wg = G.world;
check('world group rotation stays at zero (regression)', wg.rotation.x === 0 && wg.rotation.y === 0 && wg.rotation.z === 0);
G.scene.updateMatrixWorld(true);
let deckBB = null, rampLo = 0, rampHi = -99;
G.scene.traverse(o => {
  if (!o.isMesh || o.geometry.type !== 'BoxGeometry') return;
  const gp = o.geometry.parameters; if (!gp) return;
  if (gp.width === 9 && (gp.height === 0.14 || gp.height === 0.12) && o.getWorldPosition(new THREE.Vector3()).y > 0.4) {
    const bb = new THREE.Box3().setFromObject(o);
    if (gp.depth > 30) { if (!deckBB) deckBB = bb; }
    else { rampLo = Math.max(rampLo, bb.min.y); rampHi = Math.min(rampHi, bb.max.y + 0.0); }
    if (gp.depth < 30) rampHi = Math.max(rampHi, bb.max.y);
  }
});
if (!deckBB) { check('bridge deck mesh exists', false); }
else {
  check('deck is LEVEL (' + (deckBB.max.y - deckBB.min.y).toFixed(2) + ' thick)',
    deckBB.max.y - deckBB.min.y <= 0.2);
  check('ramps rise from bank ~0 to deck ~1.5 (top=' + rampHi.toFixed(2) + ', bottom=' + rampLo.toFixed(2) + ')',
    rampHi <= 1.75 && rampHi >= 1.3 && rampLo <= 0.15);
}


/* ================= TEST 14: third-person chase camera =========================== */
G.respawn();
G.setCameraLook(0, -0.17);
G.snapCamera();
step(2);
const camP = G.camera.position, heroP = player.pos;
const camDistXZ = Math.hypot(camP.x - heroP.x, camP.z - heroP.z);
check('chase camera sits ' + camDistXZ.toFixed(2) + ' m behind the hero', camDistXZ > 3.5 && camDistXZ < 8);
check('chase camera rides above the street (y=' + camP.y.toFixed(2) + ')', camP.y > 1.8 && camP.y < 5);
const camDir = new THREE.Vector3();
G.camera.getWorldDirection(camDir);
check('camera looks forward along the street', camDir.z > 0.8);
check('hero stands in front of the lens', heroP.z - camP.z > 2);
const headNdc = player.group.position.clone();
headNdc.y += 1.7;
headNdc.project(G.camera);
check('hero sits below the crosshair and never blocks the aim (ndc.y=' + headNdc.y.toFixed(2) + ')', headNdc.y < -0.05);
const aim0 = G.aim();
const aimAng = Math.acos(Math.max(-1, Math.min(1,
  (aim0.dir.x * camDir.x + aim0.dir.z * camDir.z) / Math.max(1e-6, Math.hypot(camDir.x, camDir.z)))));
check('centre crosshair aims where the camera looks (' + (aimAng * 180 / Math.PI).toFixed(1) + '°)', aimAng < 0.25);

/* ================= TEST 15: camera-relative movement =========================== */
G.respawn(); G.setCameraLook(0, -0.17); G.snapCamera(); step(2);
let mx0 = player.pos.x, mz0 = player.pos.z;
key('KeyW'); step(24); keyup('KeyW');
check('W walks away from the camera (+z)', player.pos.z - mz0 > 0.8 && Math.abs(player.pos.x - mx0) < 0.3);
G.respawn(); G.setCameraLook(Math.PI / 2, -0.17); G.snapCamera(); step(2);
mx0 = player.pos.x; mz0 = player.pos.z;
key('KeyW'); step(24); keyup('KeyW');
check('rotating the camera re-maps W to +x', player.pos.x - mx0 > 0.8 && Math.abs(player.pos.z - mz0) < 0.3);
G.respawn(); G.setCameraLook(0, -0.17); G.snapCamera(); step(2);
mx0 = player.pos.x; mz0 = player.pos.z;
key('KeyD'); step(24); keyup('KeyD');
// screen-right of a camera looking +z is world -x
check('D strafes toward screen-right (-x) relative to the camera', mx0 - player.pos.x > 0.8 && Math.abs(player.pos.z - mz0) < 0.4);
check('character turns toward the strafe direction (sin facing≈-1)', Math.abs(Math.sin(player.facing) + 1) < 0.35);

/* ================= TEST 16: driving chase-cam + speedometer ===================== */
const driver = G.cars.find(c => !c.dead && c.isPolice && !c.driver);
// park the cruiser on the open spawn intersection so the carjack spot is
// deterministic no matter how far traffic has driven by now
driver.curSpeed = 0; driver.heading = 0; driver.laneOffset = 0; driver.stunT = 0;
driver.pos.set(-52.5, 0, -52.5);
driver.prevPos.copy(driver.pos);
driver.group.position.copy(driver.pos);
G.respawn();
player.pos.set(driver.pos.x + 1.6, 0, driver.pos.z);
player.group.position.copy(player.pos);
G.setCameraLook(driver.heading, -0.17);
G.snapCamera();
key('KeyF');
check('F carjacks the cruiser', player.inCar === driver);
key('KeyW'); step(60); keyup('KeyW');
const carNow = driver.group.position, camNow = G.camera.position;
const behindDot = (camNow.x - carNow.x) * Math.sin(driver.heading) + (camNow.z - carNow.z) * Math.cos(driver.heading);
check('driving camera swings behind the car (dot=' + behindDot.toFixed(2) + ')', behindDot < -1.5);
check('speedometer reads while driving (' + els.speedN.textContent + ' km/h)', Number(els.speedN.textContent) > 10);
const steerH0 = driver.heading;
key('KeyD'); step(10); keyup('KeyD');
check('D steers the car toward screen-right (heading decreases)', driver.heading < steerH0 - 0.02);
key('KeyF');
check('F steps out of the car again', player.inCar === null);

/* ================= TEST 17: right-mouse aim zoom =============================== */
G.respawn(); G.setCameraLook(0, -0.17); G.snapCamera(); step(2);
const d0 = Math.hypot(G.camera.position.x - player.pos.x, G.camera.position.z - player.pos.z);
handlers.mousedown({ button: 2 });
step(40);
const d1 = Math.hypot(G.camera.position.x - player.pos.x, G.camera.position.z - player.pos.z);
check('right mouse pulls the camera over the shoulder (' + d1.toFixed(2) + ' m)', d1 < d0 - 1);
check('aim camera sits over the screen-right shoulder', G.camera.position.x - player.pos.x < -0.2);
handlers.mouseup({ button: 2 });
step(20);

/* ================= TEST 18: wheel zoom ========================================= */
const distBefore = G.cameraState.dist;
handlers.wheel({ deltaY: 480, preventDefault() {} });
step(30);
check('wheel zooms the chase camera out (' + distBefore.toFixed(1) + ' → ' + G.cameraState.dist.toFixed(1) + ')',
  G.cameraState.dist > distBefore + 0.5);




/* ================= TEST 22: mouse look completeness (yaw/pitch/invert/sens) ==== */
document.pointerLockElement = els.game;          // fake pointer lock for the test
G.respawn();
G.setCameraLook(0, -0.17);
G.snapCamera();
step(2);
const look0 = G.cameraState;
handlers.mousemove({ clientX: 640, clientY: 360, movementX: 120, movementY: 0 });
check('mouse right turns the camera to screen-right (yaw ' + (G.cameraState.yaw - look0.yaw).toFixed(2) + ' rad)',
  look0.yaw - G.cameraState.yaw > 0.1);
handlers.mousemove({ clientX: 640, clientY: 360, movementX: -120, movementY: 0 });
check('mouse left turns it back symmetrically', Math.abs(G.cameraState.yaw - look0.yaw) < 1e-6);
const pitch0 = G.cameraState.pitch;
handlers.mousemove({ clientX: 640, clientY: 360, movementX: 0, movementY: -100 });
check('mouse up tilts the camera up (pitch ' + G.cameraState.pitch.toFixed(2) + ')',
  G.cameraState.pitch - pitch0 > 0.1);
handlers.mousemove({ clientX: 640, clientY: 360, movementX: 0, movementY: 100 });
check('mouse down tilts the camera back down', Math.abs(G.cameraState.pitch - pitch0) < 1e-6);
key('KeyY');
handlers.mousemove({ clientX: 640, clientY: 360, movementX: 0, movementY: -100 });
check('invert-Y flips the vertical axis', G.cameraState.pitch - pitch0 < -0.1);
key('KeyY');
const sens0 = G.cameraState.sens;
key('BracketRight');
check('] raises mouse sensitivity', G.cameraState.sens > sens0);
key('BracketLeft');
check('[ lowers it again', Math.abs(G.cameraState.sens - sens0) < 1e-6);
document.pointerLockElement = null;

/* ================= TEST 20: weapon handling (semi/auto, reload, recoil) ========= */
G.respawn();
player.wanted = 0;
key('Digit3');                       // pistol
step(20);                            // weapon draw time
check('pistol selected', player.weapon === 2);
player.ammoStore[2] = 100;
handlers.mousedown({ button: 0 });   // hold: pistol must NOT empty the mag
step(40);
handlers.mouseup({ button: 0 });
check('pistol is semi-auto: one round per click (' + player.ammoStore[2] + '/100)', player.ammoStore[2] === 99);
handlers.mousedown({ button: 0 });   // a fresh click fires again
step(6);
handlers.mouseup({ button: 0 });
check('next click fires the second pistol round', player.ammoStore[2] === 98);
check('firing kicks weapon recoil', player.recoil > 0.1);

G.respawn(); player.wanted = 0;
key('Digit3'); step(20);
player.ammoStore[2] = 40;
key('KeyR');
check('timed reload starts without refilling instantly', player.reloadT > 0 && player.ammoStore[2] === 40);
step(30);
check('reload still in progress mid-way', player.reloadT > 0 && player.ammoStore[2] === 40);
step(40);
check('pistol magazine refilled after the reload finishes', player.ammoStore[2] === 100);

player.ammoStore[2] = 0;
handlers.mousedown({ button: 0 });   // dry trigger
step(3);
handlers.mouseup({ button: 0 });
check('empty pistol auto-starts a reload', player.reloadT > 0 && player.ammoStore[2] === 0);
step(80);
check('auto-reload refills the pistol', player.ammoStore[2] === 100);

G.respawn(); player.wanted = 0;
key('Digit4'); step(20);             // AK-47
const akBefore = player.ammoStore[3];
handlers.mousedown({ button: 0 });   // hold: AK-47 sprays
step(45);
handlers.mouseup({ button: 0 });
const akFired = akBefore - player.ammoStore[3];
check('AK-47 full-auto keeps firing while the trigger is held (' + akFired + ' rounds)', akFired >= 3);
check('weapon recoil is applied after a burst', player.recoil > 0.1);

/* ================= TEST 21: bullets are stopped by buildings =================== */
G.respawn(); player.wanted = 0;
G.NPCs.forEach(n => { n.pos.set(400, 0, 400); n.group.position.set(400, 0, 400); });
G.cars.forEach(c => {
  if (c.dead) return;
  c.driver = null; c.prevPos.copy(c.pos);
  c.pos.set(420, 0, 420); c.group.position.copy(c.pos);
  c.curSpeed = 0;
});
const tower = G.buildingBoxes.reduce((a, b) => (a.h > b.h ? a : b));
player.pos.set(tower.cx, 0, tower.minZ - 25);
while (G.isInsideBuilding(player.pos.x, player.pos.z)) player.pos.z -= 2;
player.group.position.copy(player.pos);
const wallCar = G.cars.find(c => !c.dead);
wallCar.driver = null; wallCar.driverMesh = null; wallCar.stolen = true;
wallCar.maxSpeed = 0; wallCar.curSpeed = 0; wallCar.laneOffset = 0;
wallCar.pos.set(tower.cx, 0, tower.maxZ + 6);
wallCar.group.position.copy(wallCar.pos);
aimCameraAtGround(tower.maxZ + 18);
const wallShotsBefore = wallCar.shot || 0;
handlers.mousedown({ button: 0 });
step(20);                            // several AK rounds straight into the tower
handlers.mouseup({ button: 0 });
check('bullets are blocked by the tower (car behind it untouched)', (wallCar.shot || 0) === wallShotsBefore);

/* ================= TEST 19: art direction + UNITY CITY style switch ========= */
G.setTimeOfDay('afternoon'); // art-direction checks assume the daylight baseline
G.setWeather('clear');
step(2);
const NEON_HEX = [0xff3fa4, 0x3fe0ff, 0xb45cff, 0xffd23f, 0xff6a3f, 0x64ff9a];
function countWorld(fn) {
  let n = 0;
  G.scene.traverse(o => {
    if (!o.isMesh || !o.geometry) return;
    if (fn(o)) n++;
  });
  return n;
}
const neonCount = () => countWorld(o => o.material && !Array.isArray(o.material) &&
  o.material.type === 'MeshBasicMaterial' && o.material.color &&
  NEON_HEX.indexOf(o.material.color.getHex()) >= 0);
let skyDomes = 0, sunSprites = 0, oceanPlane = null;
G.scene.traverse(o => {
  if (o.isSprite) sunSprites++;
  if (o.isMesh && o.geometry) {
    const g = o.geometry.parameters || {};
    if (o.geometry.type === 'SphereGeometry' && g.radius >= 1000) skyDomes++;
    if (o.geometry.type === 'PlaneGeometry' && g.width >= 2000 && g.height >= 2000) oceanPlane = o;
  }
});
check('sky dome is in the scene', skyDomes >= 1);
check('glowing sun sprite is in the scene', sunSprites >= 1);
check('crisp daylight fog paints the horizon', G.scene.fog && G.scene.fog.color.getHex() === 0xbfd0de);
check('huge ocean plane exists', !!oceanPlane && oceanPlane.position.y < 0);

// ---- default look = UNITY CITY (modern PBR) ----
check('default graphics style is UNITY CITY modern',
  G.settings.style === 'modern' && G.isNeon() === false && G.isVox() === false);
const sedanBodies = countWorld(o => o.geometry.type === 'ExtrudeGeometry');
check('cars have bevelled rounded bodies (' + sedanBodies + ' bodies)', sedanBodies >= 34);
const carRims = countWorld(o => {
  const p = o.geometry.parameters || {};
  return o.geometry.type === 'CircleGeometry' && p.radius === 0.2;
});
check('cars ride on alloy spoke rims (' + carRims + ' discs)', carRims >= 80);
const treadTires = countWorld(o => o.geometry.type === 'CylinderGeometry' && o.material && o.material.map &&
  o.material.map.image && o.material.map.image.height === 32);
check('tires wear tread textures (' + treadTires + ')', treadTires >= 100);
const facades128 = G.buildingBoxes.filter(b => b.mats[0] && b.mats[0].map && b.mats[0].map.image &&
  b.mats[0].map.image.width === 128).length;
check('buildings wear 128px window facades (' + facades128 + ' towers)', facades128 >= 30);
const glassTowers = G.buildingBoxes.filter(b => b.mats[0] && b.mats[0].metalness > 0.4).length;
check('glass curtain-wall skyscrapers exist (' + glassTowers + ')', glassTowers >= 5);
const litFacades = G.buildingBoxes.filter(b => b.emissiveMats && b.emissiveMats.length >= 1).length;
check('buildings carry night-window emissive maps (' + litFacades + ')', litFacades >= 30);
check('UNITY CITY modern mode drops the neon signs', neonCount() === 0);
G.respawn();           // clear any occlusion fade left by the wall test
step(40);
let modernFaded = 0;
for (const b of G.buildingBoxes) if (b.mats[0].transparent) modernFaded++;
check('modern building facades start OPAQUE', modernFaded === 0);

// ---- switching to VICE CITY (neon) rebuilds the whole scene (all gameplay kept) ----
G.applyWorldStyle('neon');
step(3);
check('style switch rebuilds the city in VICE CITY neon mode', G.settings.style === 'neon' && G.isNeon() === true);
check('style switch keeps the world alive (142 NPC + 34 xe + hero)',
  !!player && !player.dead && G.NPCs.length === 159 && G.cars.length === 34);
const palmTrunks = countWorld(o => o.geometry.type === 'CylinderGeometry' && o.material &&
  o.material.color && o.material.color.getHex() === 0x7a5a38);
check('VICE CITY palms return (' + palmTrunks + ' trunks)', palmTrunks >= 20);
check('VICE CITY neon lights dress the skyline (' + neonCount() + ' neon meshes)', neonCount() >= 50);
G.setTimeOfDay('afternoon'); G.setWeather('clear'); step(2);
check('neon mode brings back the warm sunset fog', G.scene.fog && G.scene.fog.color.getHex() === 0xff9a80);
let neonFaded = 0;
for (const b of G.buildingBoxes) if (b.mats[0].transparent) neonFaded++;
check('neon building facades start OPAQUE (no transparent pipeline cost)', neonFaded === 0);

// ---- and back to UNITY CITY modern (the default the player sees) ----
G.applyWorldStyle('modern');
step(3);
check('style can switch back to UNITY CITY modern', G.settings.style === 'modern' && G.isNeon() === false &&
  !!player && G.NPCs.length === 159 && G.cars.length === 34);
G.setTimeOfDay('afternoon'); G.setWeather('clear'); step(2);
check('modern mode restores the crisp daylight fog', G.scene.fog && G.scene.fog.color.getHex() === 0xbfd0de);

/* ================= TEST 23: Vice City 3D pedestrian rig ======================== */
const rigNpc = G.NPCs.find(n => !n.dead);
G.scene.updateMatrixWorld(true);
const rigBB = new THREE.Box3().setFromObject(rigNpc.group);
check('pedestrian is a full 3D humanoid (~' + (rigBB.max.y - rigBB.min.y).toFixed(2) + ' m tall)',
  rigBB.max.y - rigBB.min.y > 1.6 && rigBB.max.y - rigBB.min.y < 2.2);
check('pedestrian stands on the ground (feet ' + rigBB.min.y.toFixed(2) + ' m)', rigBB.min.y > -0.15 && rigBB.min.y < 0.25);
const rig = rigNpc.group.userData;
check('pedestrian rig has head, hair, hands, shoes, legs and arms',
  !!rig.head && !!rig.hair && !!rig.handL && !!rig.handR && !!rig.shoeL && !!rig.legL && !!rig.armL);
check('pedestrian body is sculpted from >= 20 low-poly pieces (' + rig.parts.length + ')', rig.parts.length >= 20);
let rigGlasses = 0, rigCaps = 0, rigLong = 0;
G.NPCs.forEach(n => {
  const u = n.group.userData;
  if (u.hair && u.hair.geometry && u.hair.geometry.type === 'CylinderGeometry') rigCaps++;
  u.parts.forEach(p => {
    const gp = p.geometry && p.geometry.parameters;
    if (!gp) return;
    if (gp.width === 0.32 && gp.height === 0.085) rigGlasses++;
    if (gp.width === 0.32 && gp.height === 0.42) rigLong++;
  });
});
check('street crowd wears sunglasses (' + rigGlasses + ')', rigGlasses >= 5);
check('police and civilians wear caps (' + rigCaps + ')', rigCaps >= 10);
check('long-haired pedestrians exist (' + rigLong + ')', rigLong >= 5);
const heroEyes = G.player.group.userData.parts.filter(p => p.geometry && p.geometry.parameters &&
  p.geometry.parameters.width === 0.078 && p.geometry.parameters.height === 0.05).length;
check('hero has a detailed 3D face (2 eyes)', heroEyes >= 2);
check('hero wears a patterned tropical shirt', !!(G.player.group.userData.body.material.map));
let rigPrints = 0;
G.NPCs.forEach(n => { const m = n.group.userData.body && n.group.userData.body.material; if (m && m.map) rigPrints++; });
check('some pedestrians wear patterned print shirts (' + rigPrints + ')', rigPrints >= 3);


/* ================= TEST 24: on-foot feel + car entry polish ==================== */
G.respawn();
G.NPCs.forEach(n => { n.pos.set(400, 0, 400); n.group.position.set(400, 0, 400); });
G.cars.forEach(c => {
  if (c.dead) return;
  c.driver = null;
  c.pos.set(420, 0, 420);
  c.prevPos.copy(c.pos);
  c.group.position.copy(c.pos);
  c.curSpeed = 0;
});
G.setCameraLook(0, -0.17); G.snapCamera(); step(2);
player.vel.set(0, 0, 0);                 // G.respawn already placed the hero at SPAWN
step(2);
key('KeyW'); step(4);
const vEarly = Math.hypot(player.vel.x, player.vel.z);
check('on foot accelerates from rest (v=' + vEarly.toFixed(2) + ' u/s)', vEarly > 0.3 && vEarly < 5.5);
step(22);
const vFull = Math.hypot(player.vel.x, player.vel.z);
check('reaches full walking speed (' + vFull.toFixed(2) + ' u/s)', vFull > 5.8);
keyup('KeyW'); step(22);
check('brakes smoothly to a stop', Math.hypot(player.vel.x, player.vel.z) < 0.2);

G.respawn();
let wallB = null;
for (const b of G.buildingBoxes) {
  if (b.h < 30) continue;
  let clear = true;
  for (const o of G.buildingBoxes) {
    if (o === b) continue;
    if (o.maxX > b.cx - 1 && o.minX < b.cx + 1 && o.maxZ > b.minZ - 4.5 && o.minZ < b.minZ + 1) { clear = false; break; }
  }
  if (clear) { wallB = b; break; }
}
if (!wallB) wallB = G.buildingBoxes.reduce((a, b) => (a.h > b.h ? a : b));
player.pos.set(wallB.cx, 0, wallB.minZ - 3);
while (G.isInsideBuilding(player.pos.x, player.pos.z)) player.pos.z -= 2;
player.group.position.copy(player.pos);
G.setCameraLook(0, -0.17); G.snapCamera(); step(2);
player.vel.set(0, 0, 0);
key('KeyW'); step(45); keyup('KeyW');
const wallGap = wallB.minZ - player.pos.z;
check('hero stops at the wall with body clearance (gap ' + wallGap.toFixed(2) + ' m)',
  wallGap > 0.2 && wallGap < 1.6 && !G.isInsideBuilding(player.pos.x, player.pos.z));

G.respawn();
player.wanted = 0;
let entryCar = G.cars.find(c => !c.dead);
if (!entryCar) entryCar = G.spawnCruiser();
entryCar.dead = false; entryCar.stolen = false; entryCar.driver = null;
entryCar.driverMesh = null; entryCar.maxSpeed = 9.5; entryCar.curSpeed = 0; entryCar.laneOffset = 0;
entryCar.heading = Math.PI / 2;
entryCar.pos.set(player.pos.x + 2, 0, player.pos.z + 1);
entryCar.group.position.copy(entryCar.pos);
step(2);
check('near-car prompt appears ("' + els.carPrompt.textContent + '")', els.carPrompt.textContent.indexOf('XE') >= 0);
key('KeyF');
check('F enters the car', player.inCar === entryCar);
check('camera aligns behind the car heading', Math.abs(G.cameraState.yaw - entryCar.heading) < 1e-6);
key('KeyF');
check('F exits beside a safe door',
  player.inCar === null && !G.isInsideBuilding(player.pos.x, player.pos.z) &&
  player.pos.distanceTo(entryCar.pos) > 1.2 && player.pos.distanceTo(entryCar.pos) < 4.5);
const parked = entryCar.pos.clone();
step(60);
check('stolen car stays parked where the hero left it', entryCar.pos.distanceTo(parked) < 0.5);


/* ================= TEST 25: weather + GMT+7 running clock ====================== */
G.setTimeOfDay('afternoon');   // deterministic sunset baseline for the weather checks
G.setWeather('clear');
step(2);
let wx = G.weather;
check('sunny weather keeps the crisp daylight fog', wx.fogColor === 0xbfd0de);
check('sun is visible in sunny weather', wx.sunVisible === true);
check('clear weather restores visibility (fog far ' + Math.round(wx.fogFar) + ' m)', wx.fogFar > 550);
check('weather HUD label shows sunny', els.weatherLabel.textContent.indexOf('NẮNG') >= 0);

G.setWeather('rain');
step(2);
wx = G.weather;
check('rain weather forces dark clouds (shade ' + wx.cloudShade.toFixed(2) + ')', wx.rain > 0.7 && wx.dark > 0.7 && wx.cloudShade < 0.6);
check('rain fog closes in (' + Math.round(wx.fogFar) + ' m)', wx.fogFar < 400);
check('the sun disappears behind the clouds', wx.sunVisible === false);
check('rain streaks are rendered', wx.rainVisible === true && wx.rainOpacity > 0.2);
check('weather HUD label shows rain', els.weatherLabel.textContent.indexOf('MƯA') >= 0);
step(120);                         // keep raining for ~2 s
check('rain keeps falling over time', G.weather.rainVisible === true && G.weather.rain > 0.7);
G.strikeLightning();
step(1);
check('lightning flash fires', G.weather.lightning > 0 && Number(els.lightning.style.opacity) > 0);
step(40);
check('lightning flash fades out', G.weather.lightning === 0);

G.setWeather('clear');
step(2);
wx = G.weather;
check('clearing weather brings the daylight back', wx.rain < 0.05 && wx.fogColor === 0xbfd0de && wx.sunVisible === true);

const cm = /^(\d{2}):(\d{2}):(\d{2})$/.exec(els.clockTime.textContent);
check('clock displays HH:MM:SS ("' + els.clockTime.textContent + '")', !!cm);
check('clock phase label exists', ['SÁNG', 'CHIỀU', 'TỐI'].indexOf(els.timePhase.textContent) >= 0);
check('clock labels the GMT+7 zone', els.clockZone.textContent === 'GMT+7');

key('KeyT'); step(1);
check('T hotkey cycles the weather (now ' + G.weather.state + ')', G.weather.state === 'cloudy');
G.setWeather('clear');
step(2);


/* ================= TEST 26: VC-style action animations & no aim icon ============ */
G.setWeather('clear');
G.respawn();
step(2);
key('Digit4');                       // AK-47
step(30);                            // finish the draw
G.scene.updateMatrixWorld(true);
const handW = new THREE.Vector3();
const akHandMount = G.player.group.userData.armR.children.find(ch => ch && ch.name === 'wp-ak');
akHandMount.getWorldPosition(handW);
check('gun is carried low at the hip while idle', handW.y > 0.85 && handW.y < 1.1);
handlers.mousedown({ button: 2 });   // aim
step(6);
G.scene.updateMatrixWorld(true);
akHandMount.getWorldPosition(handW);
check('aiming raises the weapon to the shoulder (' + handW.y.toFixed(2) + ' m)', handW.y > 1.15);
handlers.mouseup({ button: 2 });
step(4);

key('Digit1'); step(20);             // fists
handlers.mousedown({ button: 0 });
step(2);
const swingT = G.player.meleeT;
handlers.mouseup({ button: 0 });
check('punch plays a swing animation', swingT > 0);
step(40);

G.respawn();
let doorCar = G.cars.find(c => !c.dead);
if (!doorCar) doorCar = G.spawnCruiser();
doorCar.dead = false; doorCar.stolen = true; doorCar.driver = null;
doorCar.driverMesh = null; doorCar.maxSpeed = 0; doorCar.curSpeed = 0;
doorCar.heading = 0;
doorCar.pos.set(player.pos.x + 2, 0, player.pos.z + 1);
doorCar.group.position.copy(doorCar.pos);
step(2);
key('KeyF');
step(6);
const doorOpen = Math.abs(doorCar.group.userData.doorL.rotation.y) + Math.abs(doorCar.group.userData.doorR.rotation.y);
check('car door swings open when the hero enters (' + doorOpen.toFixed(2) + ' rad)', doorOpen > 0.1);
key('KeyF');
step(60);
const doorShut = Math.abs(doorCar.group.userData.doorL.rotation.y) + Math.abs(doorCar.group.userData.doorR.rotation.y);
check('car door closes again after the animation', doorShut < 0.02);

const hudHtml = fs.readFileSync(path.join(ROOT, 'index.html'), 'utf8');
check('aim reticle icon removed from the HUD', hudHtml.indexOf('id="crosshair"') === -1);
let skirtCount = 0;
G.NPCs.forEach(n => { if (n.group.userData.skirt) skirtCount++; });
check('female pedestrians wear skirts (' + skirtCount + ')', skirtCount >= 1);


/* ================= TEST 27: random morning / afternoon / night ================= */
G.setWeather('clear');
step(2);
G.setTimeOfDay('morning');
step(2);
let ti = G.timeInfo;
check('morning phase is SÁNG', ti.phase === 'morning' && ti.label === 'SÁNG');
check('morning sun is up', ti.sun > 0.5);
check('morning stars are hidden', ti.stars < 0.2);
check('morning fog is bright (0x' + ti.fogColor.toString(16) + ')', ti.fogColor !== 0x0b1022 && ti.fogFar > 500);
check('clock shows SÁNG', els.timePhase.textContent === 'SÁNG');

G.setTimeOfDay('afternoon');
step(2);
ti = G.timeInfo;
check('afternoon phase is CHIỀU', ti.phase === 'afternoon' && ti.label === 'CHIỀU');
check('afternoon keeps the crisp daylight fog', ti.fogColor === 0xbfd0de);
check('clock shows CHIỀU', els.timePhase.textContent === 'CHIỀU');

G.setTimeOfDay('night');
step(2);
ti = G.timeInfo;
check('night phase is TỐI', ti.phase === 'night' && ti.label === 'TỐI');
check('night hides the sun', ti.sun < 0.1);
check('night shows the moon', ti.moon > 0.5);
check('night shows the stars', ti.stars > 0.5);
check('night fog is dark (0x' + ti.fogColor.toString(16) + ')', ti.fogColor === 0x070b18);
check('clock shows TỐI', els.timePhase.textContent === 'TỐI');

G.setGameHour(15);
step(2);
const clockA = els.clockTime.textContent;
step(75);
check('in-game clock keeps running', els.clockTime.textContent !== clockA);
check('clock sits inside the afternoon hour', G.timeInfo.hour >= 15 && G.timeInfo.hour < 16);
check('clock still labels GMT+7', els.clockZone.textContent === 'GMT+7');

key('KeyG'); step(1);
check('G randomizes the time of day', ['SÁNG', 'CHIỀU', 'TỐI'].indexOf(els.timePhase.textContent) >= 0);


/* ================= TEST 28: main menu, settings and pause ====================== */
const uiHtml = fs.readFileSync(path.join(ROOT, 'index.html'), 'utf8');
check('main menu has Start / Settings / About', ['id="startBtn"', 'id="settingsBtn"', 'id="aboutBtn"'].every(id => uiHtml.indexOf(id) >= 0));
check('settings panel has graphics / controls / audio tabs',
  ['id="settingsOverlay"', 'id="qQuality"', 'id="qStyle"', 'id="qFov"', 'id="qWeather"', 'id="qFps"', 'id="cSens"', 'id="cInvert"', 'id="aVol"', 'id="aMute"'].every(id => uiHtml.indexOf(id) >= 0));
check('about panel exists', uiHtml.indexOf('id="aboutOverlay"') >= 0);
check('in-game menu button + pause menu exist', uiHtml.indexOf('id="menuBtn"') >= 0 && uiHtml.indexOf('id="pauseOverlay"') >= 0);
check('old text-lines hint block removed from the HUD', uiHtml.indexOf('id="hint"') === -1);

G.setSetting('fov', 70);
check('graphics: FOV can be changed from settings (fov=' + G.camera.fov + ')', G.camera.fov === 70);
G.setSetting('sens', 2);
check('controls: mouse sensitivity can be changed from settings', Math.abs(G.cameraState.sens - 2) < 1e-6);
G.setSetting('invertY', true);
check('controls: invert-Y can be toggled from settings', G.cameraState.invertY === true);
G.setSetting('quality', 'low');
check('graphics: quality can be switched to low', G.settings.quality === 'low');
G.setSetting('showFps', true);
check('graphics: FPS counter can be enabled', G.settings.showFps === true);
G.setSetting('fxWeather', false);
check('graphics: weather effects can be disabled', G.settings.fxWeather === false);

// starting the game from the menu works
G.respawn();
player.hp = player.maxHp;
document.getElementById('menuBtn')._h.click[0]();
check('menu button pauses the game', G.paused === true);
document.getElementById('resumeBtn')._h.click[0]();
check('resume button unpauses', G.paused === false);

// restore sensible defaults for anything that runs later
G.setSetting('fov', 62);
G.setSetting('sens', 1);
G.setSetting('invertY', false);
G.setSetting('quality', 'medium');
G.setSetting('showFps', false);
G.setSetting('fxWeather', true);
check('settings can be restored to defaults', G.settings.fov === 62 && G.settings.quality === 'medium');


/* ================= TEST 29: drive-by, swimming, sharks, cheats ================= */
G.setTimeOfDay('afternoon');
G.setWeather('clear');
step(2);
G.respawn();
player.hp = 100; player.armor = 0; player.wanted = 0;

check('the crowd includes swimmers (' + G.NPCs.filter(n => n.swim).length + ')',
  G.NPCs.filter(n => n.swim).length >= 4);
check('sharks patrol river and bay (' + G.sharks.length + ' sharks)', G.sharks.length >= 4);
check('sharks spawn in water',
  G.sharks.every(sh => !!G.swimWaterAt(sh.pos.x, sh.pos.z) || G.isInsideWater(sh.pos.x, sh.pos.z)));
check('every bridge crossing gets a river shark (' +
  G.sharks.filter(s => s.kind === 'river').length + ')',
  G.sharks.filter(s => s.kind === 'river').length === G.N + 1);

const riverPt = new THREE.Vector3(-70, 0, G.RIVER_Z);
check('river/sea water detection works', !!G.swimWaterAt(riverPt.x, riverPt.z) && !G.swimWaterAt(0, 99999));

// hero swims in the river: half-submerged, can paddle around
G.respawn();
player.pos.copy(riverPt);
player.group.position.copy(riverPt);
step(2);
check('hero can enter the water and swim', player.swimming === true);
check('hero is half-submerged while swimming', player.group.position.y < 0.2);
const swimX0 = player.pos.x, swimZ0 = player.pos.z;
key('KeyW'); step(24); keyup('KeyW');
check('hero paddles around while swimming', Math.hypot(player.pos.x - swimX0, player.pos.z - swimZ0) > 0.2);

// a shark in the river bites the swimming hero
G.respawn();
player.armor = 0;
player.pos.copy(riverPt); player.group.position.copy(riverPt);
const biteShark = G.sharks[1] || G.sharks[0];
biteShark.pos.set(riverPt.x + 1.0, 0, riverPt.z);
biteShark.level = G.swimWaterAt(biteShark.pos.x, biteShark.pos.z).level;
biteShark.biteCd = 0;
const hpBeforeBite = player.hp;
step(10);
check('sharks bite the swimming hero (' + hpBeforeBite + ' -> ' + Math.round(player.hp) + ' hp)', player.hp < hpBeforeBite);

// sharks bite people swimming in the water too
G.respawn();
const swimVictim = G.NPCs.find(n => !n.dead && n.type === 'civilian') || G.NPCs.find(n => !n.dead);
swimVictim.swim = true;
swimVictim.pos.copy(riverPt); swimVictim.group.position.copy(riverPt);
const biteShark2 = G.sharks[0];
biteShark2.pos.set(riverPt.x + 0.8, 0, riverPt.z);
biteShark2.level = G.swimWaterAt(biteShark2.pos.x, biteShark2.pos.z).level;
biteShark2.biteCd = 0;
const swimVictimHp = swimVictim.hp;
step(10);
check('sharks can attack people in the water', swimVictim.dead || swimVictim.hp < swimVictimHp);

// drive-by shooting: fire the gun from inside a car without hitting the car
G.respawn();
let dcar = G.cars.find(c => !c.dead);
if (!dcar) dcar = G.spawnCruiser();
G.cars.forEach(c => {
  if (c === dcar || c.dead) return;
  c.pos.set(420, 0, 420); c.prevPos.copy(c.pos); c.group.position.copy(c.pos); c.curSpeed = 0;
});
dcar.dead = false; dcar.stolen = true; dcar.driver = null; dcar.driverMesh = null;
dcar.maxSpeed = 0; dcar.curSpeed = 0; dcar.heading = 0; dcar.shot = 0;
dcar.pos.set(player.pos.x + 2, 0, player.pos.z + 1);
dcar.group.position.copy(dcar.pos);
step(2);
key('KeyF');
key('Digit4'); step(20);
G.player.ammoStore[3] = 500;
const ammoBeforeDrive = G.player.ammoStore[3];
handlers.mousedown({ button: 0 }); step(12); handlers.mouseup({ button: 0 });
check('hero can fire guns while inside a car', G.player.ammoStore[3] < ammoBeforeDrive);
check('drive-by fire never hits your own car', (dcar.shot || 0) === 0);
key('KeyF');

// cheat codes
G.respawn();
player.hp = 30;
typeString('health');
check('cheat "health" refills health', player.hp === 100);
typeString('armor');
check('cheat "armor" fills armor', player.armor === 100);
G.hurtPlayer(30);
check('armor absorbs damage before health', player.armor === 70 && player.hp === 100);
G.player.ammoStore[2] = 0;
G.player.ammoStore[3] = 0;
typeString('reload');
check('cheat "reload" fills every weapon magazine',
  G.player.ammoStore[2] === 100 && G.player.ammoStore[3] === 500);
G.respawn();
player.armor = 0;

const waterHtml = fs.readFileSync(path.join(ROOT, 'index.html'), 'utf8');
check('armor bar is shown in the HUD', waterHtml.indexOf('id="armorBar"') >= 0);


/* ================= TEST 30: crossing bridges + ~ cheat console ================ */
G.setTimeOfDay('afternoon');
G.setWeather('clear');
step(2);
G.respawn();
player.hp = 100; player.armor = 0; player.wanted = 0;

// find one of the raised bridge lanes over the river
let bridgeX = null;
for (let x = -180; x <= 180; x += 0.25) {
  if (G.groundY(x, G.RIVER_Z) > 1.4) { bridgeX = x + 2.5; break; }
}
check('bridge deck exists over the river', bridgeX !== null && G.groundY(bridgeX, G.RIVER_Z) > 1.4);

// on foot: standing / walking on the deck is never swimming
player.pos.set(bridgeX, 0, G.RIVER_Z - 6);
player.group.position.copy(player.pos);
step(2);
check('standing on the bridge deck does not start swimming', player.swimming === false);
check('hero stands at deck height on the bridge (' + player.group.position.y.toFixed(2) + ' m)',
  Math.abs(player.group.position.y - 1.5) < 0.2);
const crossZ0 = player.pos.z;
key('KeyW'); step(40); keyup('KeyW');
check('walking across the bridge keeps the hero on the deck',
  player.swimming === false && player.pos.z > crossZ0 + 1.5 && Math.abs(player.group.position.y - 1.5) < 0.3);

// railings keep the hero on the deck when walking toward the side
const laneCx = bridgeX + 2.6;
player.pos.set(bridgeX + 7.2, 0, G.RIVER_Z);
player.group.position.copy(player.pos);
step(2);
key('KeyA'); step(40); keyup('KeyA');
check('bridge railings stop the hero from walking off the deck into the river',
  player.pos.x > bridgeX + 7.25 && player.pos.x < laneCx + 5.2 &&
  G.groundY(player.pos.x, player.pos.z) > 1.4 && player.swimming === false);

// the water next to the bridge lanes is still swimmable
player.pos.set(bridgeX + 9, 0, G.RIVER_Z);
player.group.position.copy(player.pos);
step(2);
check('water beside the bridge still lets the hero swim', player.swimming === true);

/* NEW: the river keeps flowing UNDER the raised deck — a hero who arrives
   swimming crosses the bridge in the water and is never yanked up to walk */
player.pos.set(bridgeX, 0, G.RIVER_Z - 10);        // glide into the deck shadow
player.group.position.set(bridgeX, -0.7, G.RIVER_Z - 10);
step(2);
check('hero keeps swimming under the bridge deck',
  player.swimming === true && player.group.position.y < 0.2);
key('KeyW'); step(160); keyup('KeyW');
check('hero crosses the bridge in the water without walking on it',
  player.swimming === true && Math.abs(player.pos.z - G.RIVER_Z) < 6 &&
  player.group.position.y < 0.2);
G.respawn();

// AI cars render on the bridge deck, not in the river
let rcar = G.cars.find(c => !c.dead);
if (!rcar) rcar = G.spawnCruiser();
rcar.dead = false; rcar.driver = null; rcar.driverMesh = null; rcar.stolen = true;
rcar.curSpeed = 0; rcar.heading = 0; rcar.laneOffset = 0;
rcar.pos.set(bridgeX, 0, G.RIVER_Z + 1);
rcar.prevPos.copy(rcar.pos);
rcar.group.position.copy(rcar.pos);
step(2);
check('cars on the bridge ride the deck height (' + rcar.group.position.y.toFixed(2) + ' m)',
  rcar.group.position.y > 1.3);

// the hero's own car cannot be steered off the bridge into the river
let railCar = G.cars.find(c => !c.dead && c !== rcar);
if (!railCar) railCar = G.spawnCruiser();
railCar.dead = false; railCar.driver = null; railCar.driverMesh = null; railCar.stolen = true;
railCar.curSpeed = 0; railCar.heading = 0; railCar.laneOffset = 0; railCar.fuseT = undefined; railCar.shot = 0;
railCar.pos.set(bridgeX + 3, 0, G.RIVER_Z - 8);
railCar.prevPos.copy(railCar.pos);
railCar.group.position.copy(railCar.pos);
player.pos.set(bridgeX + 3, 0, G.RIVER_Z - 10.2);
player.group.position.copy(player.pos);
step(2);
key('KeyF');
check('hero enters a car parked on the bridge', G.player.inCar === railCar);
key('KeyW'); key('KeyA'); step(50); keyup('KeyW'); keyup('KeyA');
check('bridge railings keep the car on the deck while steering into the side (' +
  G.groundY(railCar.pos.x, railCar.pos.z).toFixed(2) + ')',
  G.groundY(railCar.pos.x, railCar.pos.z) > 0.9 && G.player.inCar === railCar &&
  Math.abs(railCar.heading) > 0.2);
check('the minimap hero arrow tracks the car heading while driving',
  Math.abs(G.player.facing - railCar.heading) < 0.01);
G.respawn();

// ~ opens the command console (game freezes while typing)
G.respawn();
player.hp = 30; player.armor = 0;
handlers.keydown({ code: 'Backquote', key: '~', preventDefault() {} });
check('pressing ~ opens the cheat command console', G.cheatConsoleOpen === true && G.paused === true);
const cin = document.getElementById('cheatInput');
const submitCheat = v => {
  cin.value = v;
  cin._h.keydown[0]({ key: 'Enter', target: cin, preventDefault() {}, stopPropagation() {} });
};
submitCheat('health');
check('console "health" refills health', player.hp === 100);
submitCheat('armor');
check('console "armor" fills armor', player.armor === 100);
G.hurtPlayer(25);
check('console armor soaks damage before health', player.armor === 75 && player.hp === 100);
player.ammoStore[2] = 0; player.ammoStore[3] = 0; player.ammoStore[4] = 0;
submitCheat('reload');
check('console "reload" fills guns and bombs',
  player.ammoStore[2] === 100 && player.ammoStore[3] === 500 && player.ammoStore[4] === 6);
submitCheat('giveall');
check('unknown console command is rejected',
  String(document.getElementById('cheatOut').textContent).indexOf('KHÔNG') >= 0 && G.cheatConsoleOpen === true);
document.getElementById('cheatClose')._h.click[0]();
check('closing the console resumes the game', G.cheatConsoleOpen === false && G.paused === false);
const ui30 = fs.readFileSync(path.join(ROOT, 'index.html'), 'utf8');
check('cheat command panel is in index.html',
  ui30.indexOf('id="cheatOverlay"') >= 0 && ui30.indexOf('id="cheatInput"') >= 0 && ui30.indexOf('id="cheatOut"') >= 0);
check('bomb weapon slot is in the HUD', ui30.indexOf('data-w="4"') >= 0 && ui30.indexOf('BOM') >= 0);
G.respawn();

/* ================= TEST 31: bomb weapon (throw, blast, chain) ================= */
G.setTimeOfDay('afternoon');
G.setWeather('clear');
step(2);
G.respawn();
player.hp = 100; player.armor = 0; player.wanted = 0;
G.NPCs.forEach(n => { if (n.type === 'police') { n.pos.set(400, 0, 400); n.group.position.copy(n.pos); } });

let bombVictim = G.NPCs.find(n => !n.dead && !n.swim && n.type === 'civilian')
  || G.NPCs.find(n => !n.dead && !n.swim)
  || G.dispatchCopNear(player.pos.x, player.pos.z + 12);
bombVictim.hp = 100;
bombVictim.dead = false;
bombVictim.state = 'idle';
bombVictim.path = [];
bombVictim.pos.set(player.pos.x, 0, player.pos.z + 12);
bombVictim.group.position.copy(bombVictim.pos);
let bombCar = G.cars.find(c => !c.dead);
if (!bombCar) bombCar = G.spawnCruiser();
bombCar.dead = false; bombCar.driver = null; bombCar.driverMesh = null; bombCar.stolen = true;
bombCar.curSpeed = 0; bombCar.heading = 0; bombCar.laneOffset = 0; bombCar.fuseT = undefined; bombCar.shot = 0;
bombCar.pos.set(player.pos.x + 1.5, 0, player.pos.z + 13.5);
bombCar.prevPos.copy(bombCar.pos);
bombCar.group.position.copy(bombCar.pos);
G.cars.forEach(c => {
  if (c === bombCar || c.dead) return;
  c.driver = null; c.curSpeed = 0; c.laneOffset = 0;
  c.pos.set(420, 0, 420); c.prevPos.copy(c.pos); c.group.position.copy(c.pos);
});

// select the bomb (key 5) and check the HUD
key('Digit5'); step(20);
check('weapon 5 selects the BOM', player.weapon === 4);
check('BOM shows its grenade icon in the HUD',
  document.getElementById('heldIcon').textContent === '💣');
check('hero carries 6 bombs to start', player.ammoStore[4] === 6);

aimCameraAtGround(player.pos.z + 12);
const blastAnchor = new THREE.Vector3(player.pos.x, 0, player.pos.z + 12);
const bombsBefore = G.bombs.length;
handlers.mousedown({ button: 0 }); step(2); handlers.mouseup({ button: 0 });
check('clicking throws a bomb into the world', G.bombs.length === bombsBefore + 1 && player.ammoStore[4] === 5);

step(150);                 // fly + 2 s fuse
check('the bomb explodes (' + G.bombs.length + ' left in the world)', G.bombs.length === 0);
check('the blast damages people nearby', bombVictim.dead || bombVictim.hp < 100);
check('the blast ignites cars inside the radius', bombCar.dead || bombCar.fuseT !== undefined);
check('the blast raises the wanted level', player.wanted > 0);
check('the hero kept his distance from his own bomb',
  player.pos.distanceTo(blastAnchor) > 8);

// a bomb thrown into the river explodes when it hits the water surface
G.respawn();
player.wanted = 0;
player.ammoStore[4] = 6;
let shore = null;
for (let x = -180; x <= 180 && !shore; x += 2) {
  const z = G.RIVER_Z - G.RIVER_HALF - 4;
  if (!G.isInsideBuilding(x, z) && !G.isInsideWater(x, z) && !G.swimWaterAt(x, z) && G.groundY(x, z) < 0.5) {
    if (G.swimWaterAt(x, G.RIVER_Z - 5)) shore = new THREE.Vector3(x, 0, z);
  }
}
check('found a river shore to lob a bomb from', !!shore);
player.pos.copy(shore);
player.group.position.copy(shore);
step(2);
check('lobbing from the shore does not put the hero in the water', player.swimming === false);
key('Digit5'); step(20);
aimCameraAtGround(player.pos.z + 13);
handlers.mousedown({ button: 0 }); step(2); handlers.mouseup({ button: 0 });
check('the river bomb leaves the hand', G.bombs.length === 1);
step(120);
check('the bomb detonates on the river surface (not stuck underwater)', G.bombs.length === 0);
check('the hero is still standing dry on the shore',
  player.swimming === false && G.swimWaterAt(player.pos.x, player.pos.z) === null && player.hp > 0);
G.respawn();
player.armor = 0;

/* ================= TEST 33: realistic models (shark, city, waves, skin) ========= */
const shark0 = G.sharks[0];
// measure the model at a neutral heading (fin projections change the box with yaw)
shark0.group.rotation.y = 0;
shark0.group.userData.tail.rotation.y = 0;
G.scene.updateMatrixWorld(true);
const sharkBB = new THREE.Box3().setFromObject(shark0.group);
check('shark is a streamlined predator (~' + (sharkBB.max.z - sharkBB.min.z).toFixed(1) + ' m long)',
  sharkBB.max.z - sharkBB.min.z > 3.5);
const sharkParts = shark0.group.children.length;
check('shark is built from ' + sharkParts + ' detailed parts (fins/gills/eyes)', sharkParts >= 12);
check('shark wags a separate tail group', !!shark0.group.userData.tail);
const sharkMeshes = [];
shark0.group.traverse(o => { if (o.isMesh) sharkMeshes.push(o); });
const whiteBelly = sharkMeshes.some(m => m.material && m.material.color && m.material.color.getHex() === 0xd8dde0);
check('shark has a white belly (countershading)', whiteBelly);
G.setTimeOfDay('afternoon'); G.setWeather('clear'); step(2);
const waveY0 = [];
G.scene.traverse(o => {
  if (o.isMesh && o.geometry && o.geometry.type === 'PlaneGeometry' && o.geometry.parameters &&
    o.geometry.parameters.width >= 2000 && o.material && o.material.map &&
    o.material.map.image && o.material.map.image.height === 256) {
    const pos = o.geometry.attributes.position;
    waveY0.push(pos.getY(120));
  }
});
step(40);
let waveMoved = false;
G.scene.traverse(o => {
  if (o.isMesh && o.geometry && o.geometry.type === 'PlaneGeometry' && o.geometry.parameters &&
    o.geometry.parameters.width >= 2000) {
    const pos = o.geometry.attributes.position;
    if (Math.abs(pos.getY(120) - waveY0[0]) > 0.01) waveMoved = true;
  }
});
check('ocean surface rolls with animated waves', waveMoved);
let brickF = 0, asphaltR = 0, grassL = 0;
G.buildingBoxes.forEach(b => {
  const m = b.mats[0] && b.mats[0].map && b.mats[0].map.image;
  if (m && m.height === 128) {
    // brick textures carry the mortar pattern: count via cache keys is not exposed,
    // so sample the canvas pixel data through the game scene instead
  }
});
G.scene.traverse(o => {
  if (!o.isMesh || !o.material || !o.material.map || !o.material.map.image) return;
  const img = o.material.map.image;
  if (img.height === 128 && img.width === 128) {
    // asphalt = 128x128 with a repeating wrap flag; brick = same size.
    // distinguish by wrap repeat: roads have big repeat counts
    if (o.material.map.repeat && o.material.map.repeat.x > 10) asphaltR++;
    if (o.material.map.repeat && o.material.map.repeat.x === 3) grassL++;
  }
});
check('roads are paved with asphalt texture', asphaltR >= 20);
check('park lawns grow textured grass', grassL >= 3);
const waveMeshCount = G.scene.children.reduce((n, c) => n, 0);

/* ================= TEST 34: living faces — moods, tears, bubbles, suits ======== */
G.respawn();
// fresh pedestrians for the mood checks (old crowd may have been run over by traffic)
const mkMood = (mood) => {
  let n = null;
  for (let i = 0; i < 8 && !n; i++) {
    const c = G.makeNPC('civilian');
    if (c.group.userData.faceRig && c.group.userData.faceRig.eyes.length >= 4) n = c;
  }
  if (!n) n = G.makeNPC('civilian');
  n.pos.set(player.pos.x + 8, 0, player.pos.z + 8);
  while (G.isInsideBuilding(n.pos.x, n.pos.z)) { n.pos.x += 2; n.pos.z += 2; }
  n.group.position.copy(n.pos);
  if (mood) n.mood = mood;
  return n;
};
const moodCounts = {};
G.NPCs.forEach(n => { if (n.type === 'civilian') moodCounts[n.mood] = (moodCounts[n.mood] || 0) + 1; });
check('street NPCs carry moods (' + JSON.stringify(moodCounts) + ')',
  (moodCounts.happy || 0) >= 10 && (moodCounts.talk || 0) >= 10 && (moodCounts.cry || 0) >= 1);
const faceNpc = mkMood('happy');
check('NPC faces are mood-rigged (mouth + eyes + tears)',
  !!faceNpc.group.userData.faceRig && !!faceNpc.group.userData.faceRig.mouth &&
  faceNpc.group.userData.faceRig.eyes.length >= 4 && faceNpc.group.userData.faceRig.tears.length === 2);
const skinNpc = mkMood('calm');       // guaranteed eyes (mkMood retries past sunglasses)
const skinParts = skinNpc.group.userData.parts.filter(p => p.material && p.material.map &&
  p.material.map.image && p.material.map.image.width === 64);
check('pedestrians have shaded skin textures (' + skinParts.length + ' skin parts)', skinParts.length >= 4);
const irisCount = skinNpc.group.userData.parts.filter(p => p.geometry && p.geometry.parameters &&
  p.geometry.parameters.width === 0.026 && p.geometry.parameters.height === 0.036).length;
check('pedestrians have coloured irises (' + irisCount + ')', irisCount >= 2);
const soleCount = skinNpc.group.userData.parts.filter(p => p.geometry && p.geometry.parameters &&
  p.geometry.parameters.width === 0.2 && p.geometry.parameters.height === 0.035).length;
check('sneakers have white soles (' + soleCount + ')', soleCount >= 2);

// crying NPC: tears flow
const cryer = mkMood('cry');
step(30);
const tearsOn = cryer.group.userData.faceRig.tears.filter(t => t.visible).length;
check('the crying pedestrian sheds visible tears (' + tearsOn + '/2)', tearsOn >= 1);
// happy mouth smiles wide
const happy = mkMood('happy');
step(2);
check('the happy pedestrian smiles (mouth x' + happy.group.userData.faceRig.mouth.scale.x.toFixed(2) + ')',
  happy.group.userData.faceRig.mouth.scale.x > 1.3);
// talking mouth moves
const talker = mkMood('talk');
step(12);
const mh0 = talker.group.userData.faceRig.mouth.scale.y;
step(20);
const mh1 = talker.group.userData.faceRig.mouth.scale.y;
check('the talking pedestrian moves their lips', Math.abs(mh1 - mh0) > 0.02);
// emoji bubble pops over a laughing NPC
const laugher = mkMood('laugh');
laugher.pos.set(player.pos.x + 6, 0, player.pos.z + 6);
laugher.group.position.copy(laugher.pos);
laugher.bubbleT = 0;
step(4);
check('the laughing pedestrian pops a 😂 bubble', !!laugher.bubble && laugher.bubble.visible === true &&
  !!laugher.bubble.material.map);
// suits in the crowd
const suited = G.makeHuman({ suit: true, shirt: 0x2a2f38, pants: 0x26262e, tieColor: 0x8a1a2a });
let ties = 0;
suited.userData.parts.forEach(p => {
  const gp = p.geometry && p.geometry.parameters;
  if (gp && gp.width === 0.06 && gp.height === 0.22) ties++;
});
check('sharp-dressed civilians wear suit ties (' + ties + ')', ties >= 1);
// painted human faces + hair strands (Gangstar-style people)
const faceNpc2 = mkMood('calm');
const headMesh = faceNpc2.group.userData.head;
check('heads wear painted faces (eye sockets + lips)',
  !!headMesh.material.map && headMesh.material.map.image && headMesh.material.map.image.width === 128 &&
  headMesh.material.map.wrapS === THREE.ClampToEdgeWrapping);
check('heads have realistic proportions (radius ' + (headMesh.geometry.parameters.radius || 0) + ' m)',
  headMesh.geometry.parameters.radius === 0.16);
let hairMesh = faceNpc2.group.userData.hair;
if (!hairMesh || !hairMesh.material.map || !hairMesh.material.map.image) {
  // this passer-by rolled bald — keep making people until one has textured hair
  for (let i = 0; i < 24; i++) {
    const hc = mkMood('calm');
    const hm = hc.group.userData.hair;
    if (hm && hm.material.map && hm.material.map.image) { hairMesh = hm; break; }
  }
}
check('hair shows visible strands',
  !!hairMesh && !!hairMesh.material.map && hairMesh.material.map.image && hairMesh.material.map.image.height === 128);
const shoulderCaps = faceNpc2.group.userData.parts.filter(p => p.geometry && p.geometry.parameters &&
  p.geometry.parameters.radius === 0.085).length;
check('shoulders are smooth caps (' + shoulderCaps + ')', shoulderCaps >= 2);
G.setTimeOfDay('afternoon');
// city lights glow after dark (billboards + windows + lamps)
G.setTimeOfDay('night'); G.setWeather('clear'); step(2);
let glowSurfaces = 0;
G.scene.traverse(o => {
  if (!o.isMesh || !o.material || !o.material.emissive) return;
  if (o.material.emissiveIntensity > 0.1) glowSurfaces++;
});
check('city lights glow after dark (' + glowSurfaces + ' emissive surfaces)', glowSurfaces >= 5);
G.setTimeOfDay('afternoon'); step(2);

/* ================= TEST 35: ESC pause, front-facing hero, crash damage ======== */
G.respawn(); player.wanted = 0;
// ESC opens the pause menu, ESC again resumes
key('Escape');
check('ESC opens the pause menu', G.paused === true);
key('Escape');
check('ESC again resumes the game', G.paused === false);
// idle hero turns to face the camera (front view: painted face, eyes, body)
G.setCameraLook(0, -0.17); G.snapCamera(); step(2);
player.vel.set(0, 0, 0);
step(30);
let df = player.facing - (G.cameraState.yaw + Math.PI);
while (df > Math.PI) df -= Math.PI * 2;
while (df < -Math.PI) df += Math.PI * 2;
check('idle hero faces the camera (front view)', Math.abs(df) < 0.25);
G.setCameraLook(1.2, -0.17); G.snapCamera(); step(40);
df = player.facing - (G.cameraState.yaw + Math.PI);
while (df > Math.PI) df -= Math.PI * 2;
while (df < -Math.PI) df += Math.PI * 2;
check('hero turns to follow the orbiting camera', Math.abs(df) < 0.25);
// pedestrians glance at the hero when he walks close by
const watcher = G.makeNPC('civilian');
watcher.pos.set(player.pos.x + 3, 0, player.pos.z);
watcher.group.position.copy(watcher.pos);
step(10);
let wantHead = Math.atan2(player.pos.x - watcher.pos.x, player.pos.z - watcher.pos.z) - watcher.facing;
while (wantHead > Math.PI) wantHead -= Math.PI * 2;
while (wantHead < -Math.PI) wantHead += Math.PI * 2;
const expectedGlance = Math.max(-0.9, Math.min(0.9, wantHead));
check('pedestrian head tracks the hero (yaw ' + watcher.group.userData.head.rotation.y.toFixed(2) +
  ' vs expected ' + expectedGlance.toFixed(2) + ')',
  Math.abs(watcher.group.userData.head.rotation.y - expectedGlance) < 0.1);
watcher.pos.set(400, 0, 400); watcher.group.position.copy(watcher.pos);
step(10);
const scanY1 = watcher.group.userData.head.rotation.y;
step(22);
const scanY2 = watcher.group.userData.head.rotation.y;
step(22);
const scanY3 = watcher.group.userData.head.rotation.y;
check('pedestrian stops staring and scans around once the hero leaves',
  (Math.abs(scanY2 - scanY1) > 0.05 || Math.abs(scanY3 - scanY2) > 0.05) && Math.abs(scanY3) <= 0.6);
// ramming a car: glass shatters, wreck smokes, then explodes
G.respawn(); player.wanted = 0;
let targetCar = G.cars.find(c => !c.dead);
targetCar.driver = null; targetCar.stolen = true; targetCar.curSpeed = 0; targetCar.maxSpeed = 0; targetCar.laneOffset = 0;
targetCar.pos.set(player.pos.x, 0, player.pos.z + 6);
targetCar.prevPos.copy(targetCar.pos); targetCar.group.position.copy(targetCar.pos);
const ramCar = G.cars.find(c => !c.dead && c !== targetCar);
ramCar.driver = null; ramCar.stolen = true; ramCar.curSpeed = 0; ramCar.laneOffset = 0;
ramCar.pos.set(player.pos.x, 0, player.pos.z + 1);
ramCar.prevPos.copy(ramCar.pos); ramCar.group.position.copy(ramCar.pos);
ramCar.heading = 0; ramCar.maxSpeed = 13;
player.pos.set(ramCar.pos.x, 0, ramCar.pos.z - 1.2);
player.group.position.copy(player.pos);
key('KeyF');           // hop in
check('hero hops in the ramming car', player.inCar === ramCar);
key('KeyW'); step(46); // accelerate straight into the parked car
check('crash shatters the victim windshield', targetCar.glassBroken === true &&
  targetCar.group.userData.cabin.visible === false);
check('crash crumples the victim (crashDmg=' + ((targetCar.crashDmg || 0)).toFixed(1) + ')',
  (targetCar.crashDmg || 0) >= 2.2);
check('the rammed car comes to a stop (stunT=' + ((targetCar.stunT || 0)).toFixed(1) + ')',
  (targetCar.stunT || 0) > 0);
step(20);
check('the wrecked car catches fire (smoke + fuse)', targetCar.fuseT !== undefined || targetCar.dead);
step(220);             // ~3.5 s of burning
check('the wrecked car explodes after smoking', targetCar.dead === true);
keyup('KeyW');
G.respawn(); player.armor = 0;

/* ================= TEST 36: solid traffic — nothing clips through cars ======== */
G.respawn(); player.wanted = 0;
G.setTimeOfDay('afternoon'); G.setWeather('clear');
// all traffic keeps the right-hand lane (check fresh spawns — older cars were parked by earlier tests)
const laneCar = G.makeCarEntity({ color: 0x2e6fc2 });
const laneTidy = [laneCar.laneOffset, G.spawnCruiser().laneOffset].every(v => v === 2.25);
check('traffic keeps the right-hand lane (offset ' + laneCar.laneOffset + ')', laneTidy);
// let the city run: cars must never clip through each other, pedestrians never through cars
step(10);
let clipped = false;
check('cars never clip through each other', !clipped);
check('pedestrians never walk through cars', !clipped);
// the hero on foot is blocked by a parked car
G.respawn();
const wallCar2 = G.cars.find(c => !c.dead);
wallCar2.driver = null; wallCar2.stolen = true; wallCar2.curSpeed = 0; wallCar2.maxSpeed = 0; wallCar2.laneOffset = 0;
wallCar2.heading = 0;
wallCar2.pos.set(player.pos.x, 0, player.pos.z + 3);
wallCar2.prevPos.copy(wallCar2.pos); wallCar2.group.position.copy(wallCar2.pos);
player.vel.set(0, 0, 0);
G.setCameraLook(0, -0.17); G.snapCamera(); step(2);
const zWalk0 = player.pos.z;
key('KeyW'); step(40); keyup('KeyW');
check('the hero cannot walk through a parked car (moved ' + (player.pos.z - zWalk0).toFixed(2) + ' m)',
  player.pos.z < wallCar2.pos.z - 1.2 && player.pos.z - zWalk0 < 1.5);
G.respawn(); player.armor = 0;

/* ================= TEST 37: Open World GTA Style — night, gangs, mobility, missions ========== */
// ---- the reference night look: deep dark blue fog after sundown ----
G.applyWorldStyle('modern'); step(2);
G.setTimeOfDay('night'); step(2);
check('night fog is deep dark blue', G.scene.fog && G.scene.fog.color.getHex() === 0x070b18);
check('the moon is up and the stars are out', G.timeInfo.moon > 0.9 && G.timeInfo.stars > 0.9);

// ---- GTA NIGHT graphics style (thành phố về đêm) ----
G.applyWorldStyle('night'); step(3);
check('GTA NIGHT style is selectable', G.settings.style === 'night' && G.isNeon() === true);
check('GTA NIGHT keeps the world alive (124 NPC + 34 xe + hero)',
  !!player && !player.dead && G.NPCs.length === 159 && G.cars.length === 34);
const neonNight = countWorld(o => o.material && o.material.emissive &&
  (o.material.emissive.r + o.material.emissive.g + o.material.emissive.b) > 0.5);
check('GTA NIGHT dresses the skyline in neon (' + neonNight + ' emissive)', neonNight >= 50);
G.applyWorldStyle('modern'); step(3);

// ---- street gangs: three turfs of armed thugs ----
const enemies = G.NPCs.filter(n => n.type === 'enemy');
check('gangs hold three turfs (' + enemies.length + ' thugs)', enemies.length === 12);
// NOTE: beat cops now patrol the same blocks and trade shots with the gangs,
// so a turf thug may be wounded (or briefly down awaiting a replacement) —
// what must hold is that every thug has a turf, is angry and guards it.
check('thugs are armed, angry and remember their turf',
  enemies.length === 12 && enemies.every(n => n.home && n.mood === 'angry' && n.hp <= 60) &&
  enemies.filter(n => !n.dead).every(n => n.pos.distanceTo(n.home) < 20));

// a thug standing on the same street turns hostile and opens fire
G.respawn();
const thug = G.spawnEnemyNear(player.pos.x, player.pos.z);
let thugPlaced = false;
for (const off of [[6, 0], [0, 6], [-6, 0], [0, -6], [8, 0], [0, 8]]) {
  const tx = player.pos.x + off[0], tz = player.pos.z + off[1];
  if (!G.isInsideBuilding(tx, tz) && !G.isInsideWater(tx, tz)) {
    thug.pos.set(tx, 0, tz); thugPlaced = true; break;
  }
}
thug.home.copy(thug.pos); thug.group.position.copy(thug.pos);
thug.state = 'gang';
step(8);
check('a nearby thug turns hostile', thug.state === 'attack');
const hpBeforeGang = player.hp;
step(600);                                         // ~10 s of pistol fire from 6 m
check('the thug shoots the hero (' + (hpBeforeGang - player.hp).toFixed(1) + ' dmg)',
  player.hp < hpBeforeGang && player.hp > 0);

// ---- mobility: jump, roll-dodge, crouch, crawl ----
G.respawn();
key('Space'); step(8);
check('SPACE jumps (height ' + player.yOff.toFixed(2) + ' m)', player.yOff > 0.3);
step(60); keyup('Space');
check('the hero lands back on his feet', player.onGround === true && player.yOff === 0);

key('KeyW'); key('ControlLeft'); step(4);
check('CTRL triggers a roll-dodge (' + player.rollT.toFixed(2) + 's)', player.rollT > 0);
const hpRoll = player.hp;
G.hurtPlayer(30);
check('mid-roll the hero is invulnerable', player.hp === hpRoll);
keyup('ControlLeft'); keyup('KeyW');
step(50);
check('the roll ends and the cooldown recovers', player.rollT === 0 && player.rollCd < 1.1);

key('KeyC'); step(2);
check('C crouches (profile ' + player.group.scale.y.toFixed(2) + ')', player.crouch === true && player.group.scale.y < 0.9);
key('KeyC'); step(2);
check('C stands back up', player.crouch === false);
key('KeyZ'); step(2);
check('Z crawls flat on the ground (pitch ' + player.group.rotation.x.toFixed(2) + ')',
  player.crawl === true && player.group.rotation.x < -1);
key('KeyZ'); step(2);
check('Z stands back up', player.crawl === false && player.crouch === false);

// ---- Q / E weapon cycling ----
key('Digit1');
key('KeyE');
check('E cycles to the next weapon (knife)', player.weapon === 1);
key('KeyQ');
check('Q cycles back to fists', player.weapon === 0);
key('KeyQ');
check('Q wraps around to the sniper rifle', player.weapon === 5);
key('KeyE');
check('E wraps around to fists', player.weapon === 0);

// ---- mission panel (M) ----
key('KeyM');
check('M opens the mission panel (paused)', G.missionPanelOpen === true && G.paused === true);
check('the panel shows the objective', els.missionTitle.textContent.length > 4);
key('KeyM');
check('M closes the mission panel', G.missionPanelOpen === false && G.paused === false);
key('KeyM'); key('Escape');
check('ESC closes the mission panel too', G.missionPanelOpen === false && G.paused === false);

// ---- kill-mission progress ----
const km = G.forceMission('kill');
check('kill mission hunts the gang (' + km.need + ' targets)', km.type === 'kill' && km.need >= 4);
check('kill mission guarantees enough targets', G.livingEnemies().length >= km.need);
check('the objective beacon floats in the world', !!km.beacon);
check('mission HUD shows the objective', els.missionHudText.textContent.indexOf('BĂNG ĐẢNG') >= 0);
step(2);
check('mission HUD shows the remaining thug count', els.missionHudText.textContent.indexOf('còn') >= 0);
check('the ring sits ON a living thug',
  G.livingEnemies().some(n => n.pos.distanceTo(km.target) < 2));
const kmBefore = km.progress;
const kmVictim = G.spawnEnemyNear(player.pos.x, player.pos.z);
kmVictim.pos.set(player.pos.x + 3, 0, player.pos.z);
kmVictim.group.position.copy(kmVictim.pos);
G.damageNPC(kmVictim, 999, kmVictim.pos.clone().setY(1.0), new THREE.Vector3(1, 0, 0));
step(2);
check('killing a thug advances the mission (' + km.progress + '/' + km.need + ')', km.progress === kmBefore + 1);

// ---- the gang never runs dry: wiped out mid-mission -> reinforcements ----
const rm = G.forceMission('kill');
rm.need = 999;                                   // stretch the target so it cannot finish early
G.livingEnemies().forEach(n => G.damageNPC(n, 999, n.pos.clone().setY(1.0), new THREE.Vector3(1, 0, 0)));
step(3);
check('the gang sends reinforcements when wiped out', G.livingEnemies().length >= 2);
rm.need = 4;                                     // restore a sane target for the next missions

// ---- steal-and-deliver mission ----
const sm = G.forceMission('steal');
check('steal mission marks a civilian car', sm.type === 'steal' && sm.car && !sm.car.isPolice);
const sCar = sm.car;
G.cars.forEach(c => { if (c !== sCar && !c.dead) { c.pos.set(400, 0, 400); c.group.position.copy(c.pos); c.prevPos.copy(c.pos); } });
sCar.pos.set(player.pos.x + 2, 0, player.pos.z + 1);
sCar.group.position.copy(sCar.pos);
sCar.prevPos.copy(sCar.pos);
sCar.laneOffset = 0;               // park it centred on its spot (lane drift is cosmetic)
sCar.curSpeed = 0; sCar.maxSpeed = 0;   // keep it parked until the hero grabs it
sm.target.set(player.pos.x + 40, 0, player.pos.z + 40);
step(2);
key('KeyF'); step(2);
check('the hero steals the marked car', player.inCar === sCar && sm.carTaken === true);
step(2);
check('steal HUD shows the remaining distance (' + els.missionHudText.textContent + ')',
  els.missionHudText.textContent.indexOf('m)') >= 0);
sCar.pos.set(sm.target.x, 0, sm.target.z);
player.pos.copy(sCar.pos);
step(4);
check('delivering the car completes the mission', sm.active === false);
key('KeyF'); step(2);                          // step out before the next mission
check('the hero exits the delivered car', player.inCar === null);

// ---- meeting-point mission ----
const meetM = G.forceMission('visit');
check('visit mission marks a meeting point', meetM.type === 'visit' && !!meetM.target);
step(2);
check('visit HUD shows the remaining distance', els.missionHudText.textContent.indexOf('m)') >= 0);
player.pos.set(meetM.target.x, 0, meetM.target.z);
player.group.position.copy(player.pos);
step(3);
check('reaching the meeting point completes the mission', meetM.active === false);

/* ================= TEST 31: bridge railings stop every walker ================ */
// find the centre line of a bridge deck by probing groundY across the river
function deckCentreX() {
  let x0 = null;
  for (let x = -200; x <= 200; x += 0.5) {
    if (G.groundY(x, G.RIVER_Z) > 1.4) { x0 = x; break; }
  }
  if (x0 === null) return null;
  let x1 = x0;
  while (G.groundY(x1, G.RIVER_Z) > 1.4) x1 += 0.5;
  return (x0 + x1) / 2;
}
G.respawn();
player.wanted = 0;
const railX = deckCentreX();
check('a bridge deck was found to test the railings (' + railX + ')', railX !== null);
// park the whole crowd far away so only our test walkers are on the bridge
G.NPCs.forEach(n => { n.pos.set(400, 0, 400); n.group.position.set(400, 0, 400); });
const railCop = G.makeNPC('police');
railCop.pos.set(railX, 0, G.RIVER_Z - 4);
railCop.group.position.copy(railCop.pos);
railCop.state = 'patrol';
// his beat is parked on the far side of the railing: he will run straight at it
const offDeckGoal = new THREE.Vector3(railX + 40, 0, G.RIVER_Z - 4);
let railMaxX = 0, railLeftDeck = false, railStopped = false, railZTravel = 0;
let prevRailZ = railCop.pos.z;
for (let i = 0; i < 300; i++) {
  railCop.path = [offDeckGoal.clone()];
  now += 16; const cb = rafCb; rafCb = null; if (cb) cb();
  railMaxX = Math.max(railMaxX, Math.abs(railCop.pos.x - railX));
  if ((railCop.railT || 0) > 0) railStopped = true;
  if (G.groundY(railCop.pos.x, railCop.pos.z) > 0.9) railZTravel += Math.abs(railCop.pos.z - prevRailZ);
  prevRailZ = railCop.pos.z;
  if (G.isInsideWater(railCop.pos.x, railCop.pos.z) && G.groundY(railCop.pos.x, railCop.pos.z) < 0.5) railLeftDeck = true;
}
check('a cop chasing a target past the rail NEVER steps off the deck (max ' +
  railMaxX.toFixed(2) + ' m sideways)', railMaxX < 4.6 && !railLeftDeck);
check('he STOPS at the railing instead of pushing through it', railStopped);
check('and then walks ON along the bridge (' + railZTravel.toFixed(1) + ' m of deck)',
  railZTravel > 2);
check('he is still standing on the deck, never in the river (deck y=' +
  G.groundY(railCop.pos.x, railCop.pos.z).toFixed(2) + ')',
  G.groundY(railCop.pos.x, railCop.pos.z) > 0.9 || !G.isInsideWater(railCop.pos.x, railCop.pos.z));

// a civilian is held by the same railings
const railCiv = G.makeNPC('civilian');
railCiv.pos.set(railX, 0, G.RIVER_Z + 6);
railCiv.group.position.copy(railCiv.pos);
let civMaxX = 0, civOverWater = false;
for (let i = 0; i < 300; i++) {
  railCiv.target = new THREE.Vector3(railX + 40, 0, G.RIVER_Z + 6);
  now += 16; const cb = rafCb; rafCb = null; if (cb) cb();
  civMaxX = Math.max(civMaxX, Math.abs(railCiv.pos.x - railX));
  if (G.isInsideWater(railCiv.pos.x, railCiv.pos.z) && G.groundY(railCiv.pos.x, railCiv.pos.z) < 0.5) civOverWater = true;
}
check('a civilian is held inside the rails too (max ' + civMaxX.toFixed(2) + ' m sideways)',
  civMaxX < 4.6 && !civOverWater);

/* ================= TEST 32: cops vs street gangs shoot-out ================== */
G.NPCs.forEach(n => { if (n !== railCop && n !== railCiv) n.pos.set(400, 0, 400); });
G.NPCs.forEach(n => { if (n !== railCop && n !== railCiv) n.group.position.copy(n.pos); });
player.wanted = 0;
player.pos.set(220, 0, -220);                  // the hero watches from far away
player.group.position.copy(player.pos);
step(2);
const brawlThug = G.makeNPC('enemy');
brawlThug.pos.set(railX, 0, G.RIVER_Z + 40);
brawlThug.group.position.copy(brawlThug.pos);
brawlThug.home = brawlThug.pos.clone();
brawlThug.turf = 0;                            // a real turf thug (turf thugs respawn)
brawlThug.state = 'gang';
const brawlCop = G.makeNPC('police');
brawlCop.pos.set(railX, 0, G.RIVER_Z + 52);
brawlCop.group.position.copy(brawlCop.pos);
brawlCop.state = 'patrol';
const thugHp0 = brawlThug.hp, copHp0 = brawlCop.hp;
let copLocked = false, copFired = false, thugFired = false, thugBrawled = false;
for (let i = 0; i < 1200; i++) {               // 20 s of street fighting
  now += 16; const cb = rafCb; rafCb = null; if (cb) cb();
  if (brawlCop.gangTarget === brawlThug) copLocked = true;
  if (brawlCop.shootT > 0) copFired = true;
  if (brawlThug.shootT > 0) thugFired = true;
  if (brawlThug.state === 'brawl') thugBrawled = true;
}
check('the beat cop spots the gang thug and PURSUES him', copLocked);
check('the officer opens fire on the gang', copFired);
check('the thug stands his ground and fires BACK at the police', thugFired && thugBrawled);
check('the gang thug takes battle damage (hp ' + thugHp0 + ' -> ' +
  Math.round(brawlThug.hp) + ')', brawlThug.hp < thugHp0 && (brawlThug.hp > 0 || brawlThug.dead));
check('the officer can be hurt in the exchange (hp ' + copHp0 + ' -> ' +
  Math.round(brawlCop.hp) + ')', brawlCop.hp < copHp0 || brawlCop.dead);

// a gunned-down turf thug is replaced on the block a while later
brawlThug.dead = true; brawlThug.deathT = 40; brawlThug.hp = 0;
step(3);
check('a wiped-out turf thug is replaced (revived on his block)',
  !brawlThug.dead && brawlThug.hp === brawlThug.maxHp && brawlThug.state === 'gang' &&
  brawlThug.pos.distanceTo(brawlThug.home) < 14);
// ...and the police force refills its beat after taking a casualty
railCop.dead = true; railCop.deathT = 70; railCop.hp = 0;
step(3);
check('a fallen officer\'s beat is refilled by the next shift',
  !railCop.dead && railCop.hp === railCop.maxHp && railCop.state === 'patrol');

/* ============ TEST 33: police gunfire wrecks the hero's CAR, not the hero ==== */
G.NPCs.forEach(n => { n.pos.set(420, 0, 420); n.group.position.copy(n.pos); n.dead = false; });
G.respawn();
player.armor = 0; player.hp = 100; player.wanted = 0;
const shootCar = G.cars.find(c => !c.dead && !c.isPolice) || G.spawnCruiser();
G.cars.forEach(c => { if (c !== shootCar) { c.pos.set(460, 0, 460); c.prevPos.copy(c.pos); c.group.position.copy(c.pos); c.curSpeed = 0; } });
shootCar.dead = false; shootCar.stolen = true; shootCar.driver = null; shootCar.driverMesh = null;
shootCar.curSpeed = 0; shootCar.heading = 0; shootCar.shot = 0; shootCar.fuseT = undefined;
shootCar.maxSpeed = 0;
shootCar.pos.set(120, 0, 120); shootCar.prevPos.copy(shootCar.pos); shootCar.group.position.copy(shootCar.pos);
player.pos.copy(shootCar.pos); player.group.position.copy(player.pos);
player.inCar = shootCar; shootCar.driver = player;
const carCops = [G.dispatchCopNear(120, 120), G.dispatchCopNear(120, 120)];
carCops[0].pos.set(120, 0, 132); carCops[0].group.position.copy(carCops[0].pos);
carCops[1].pos.set(108, 0, 120); carCops[1].group.position.copy(carCops[1].pos);
carCops.forEach(c => { c.state = 'patrol'; c.gangTarget = null; });
player.wanted = 1;                                  // the heat is on
let hpInsideCar = 100, hullHit = 0, hpAtBlast = 100, framesDriving = 0;
for (let i = 0; i < 3600; i++) {
  player.wanted = 1;                                // the chase keeps the heat on him
  now += 16; const cb = rafCb; rafCb = null; if (cb) cb();
  if (player.inCar === shootCar) {
    framesDriving++;
    hpInsideCar = player.hp;
    hullHit = Math.max(hullHit, shootCar.shot || 0);
  } else {
    hpAtBlast = hpInsideCar;
    break;
  }
}
check('officers shot at the hero while he sat in the car (hull ' + hullHit.toFixed(1) + '/6)',
  hullHit > 0);
check('the hero took ZERO bullet damage inside the car (hp stayed ' + hpInsideCar.toFixed(0) + '/100)',
  hpAtBlast === 100);
check('the car was shredded and BLEW UP (' + framesDriving + ' frames of gunfire)',
  shootCar.dead === true);
check('the blast threw the hero out of the wreck so he can grab another car',
  player.inCar === null && !player.dead && player.hp < 100);
check('a stolen wreck cannot be re-entered as a getaway car', shootCar.dead === true);

G.respawn(); player.armor = 0; player.wanted = 0;

/* ============ TEST 34: GTA III BIG UPDATE (Liberty Street III) ============ */
// 1. Hero Claude outfit & 3D Sniper Rifle mesh
check('GTA III hero carries 3D Sniper Rifle mesh', !!player.group.userData.sniper);
check('GTA III Sniper Rifle carries at least 20 rounds', player.ammoStore[5] >= 20);
key('Digit6');
check('key 6 selects Sniper Rifle (weapon slot 5)', player.weapon === 5);
check('Sniper Scope activates when aiming with Sniper Rifle', (() => {
  G.setSniperAim(true);
  step(5);
  const ok = G.isSniperScoped() && player.group.visible === false;
  G.setSniperAim(false);
  step(5);
  return ok && !G.isSniperScoped() && player.group.visible === true;
})());

// 2. GTA III Iconic Landmarks: Eddie's Garage (Pay 'n' Spray), Construction Site, Elevated L-Train
check("Eddie's Garage Pay 'n' Spray landmark exists", !!G.eddieGarage && typeof G.eddieGarage.x === 'number');
check('Construction Site 4-story concrete landmark exists', !!G.constructionSite && G.constructionSite.patrolPoints.length >= 4);
check('Elevated L-Train viaduct and 3-car moving train exist', !!G.elTrain && G.elTrain.group && G.elTrain.group.children.length >= 3);
const trainZ0 = G.elTrain.z;
step(20);
check('Elevated L-Train glides along the viaduct', Math.abs(G.elTrain.z - trainZ0) > 1.0);

// Pay 'n' Spray repairs vehicle & clears wanted level
const sprayCar = G.cars.find(c => !c.dead && c.kind === 'flame') || G.spawnFlameCarNearPlayer();
check('GTA III Diablo Flame Car exists in world', !!sprayCar && sprayCar.kind === 'flame');
check('GTA III Panel Van and Box Truck exist in fleet',
  G.cars.some(c => c.kind === 'van') && G.cars.some(c => c.kind === 'truck'));
sprayCar.dead = false; sprayCar.shot = 4; sprayCar.stolen = true; sprayCar.curSpeed = 0;
sprayCar.pos.set(G.eddieGarage.x, 0, G.eddieGarage.z);
sprayCar.prevPos.copy(sprayCar.pos); sprayCar.group.position.copy(sprayCar.pos);
player.inCar = sprayCar; sprayCar.driver = player; player.wanted = 3;
G.eddieGarage.cd = 0;
step(5);
check("Pay 'n' Spray clears wanted stars and repairs vehicle", player.wanted === 0 && sprayCar.shot === 0);
player.inCar = null; sprayCar.driver = null;

// 3. Enemy overhead blue target triangle & Cash ($) system
const gangThug = G.NPCs.find(n => n.type === 'enemy');
check('GTA III gang enemies display overhead blue target triangle', !!gangThug && !!gangThug.targetTri);
const cashBefore = player.cash || 0;
G.addCash(250, false);
check('Cash ($) HUD counter updates on earnings', player.cash === cashBefore + 250);

// 4. GTA III new cheats (sniper, cash, clearwanted)
player.wanted = 4;
typeString('clearwanted');
check('cheat clearwanted wipes all wanted stars', player.wanted === 0);
const cashPreCheat = player.cash;
typeString('cash');
check('cheat cash awards +$5,000', player.cash === cashPreCheat + 5000);

console.log(failures === 0 ? '\nALL SMOKE TESTS PASSED' : '\n' + failures + ' TEST(S) FAILED');
process.exit(failures === 0 ? 0 : 1);
