// Records poses of the browser version: node make_fixture.mjs <preview folder> > browser_poses.json
import { readFileSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { pathToFileURL } from 'node:url';

const preview = process.argv[2];
const threeUrl = pathToFileURL(`${preview}/vendor/three.module.js`).href;
registerHooks({ resolve: (name, context, next) => (name === 'three' ? { url: threeUrl, format: 'module', shortCircuit: true } : next(name, context)) });
const load = (path) => import(pathToFileURL(`${preview}/${path}`).href);
const THREE = await load('vendor/three.module.js');
const { FighterBody } = await load('play/body.js');
const { Fighter } = await load('play/fighter.js');
const { MoveLibrary, JOINTS } = await load('play/pose.js');
const { victimPlace } = await load('play/throwing.js');
const { WEAPONS } = await load('play/weapons.js');

function readModel(id) {
  const file = readFileSync(`${preview}/assets/warriors/${id}.glb`);
  const { nodes, scenes } = JSON.parse(file.subarray(20, 20 + file.readUInt32LE(12)));
  const objects = nodes.map(({ name, translation, rotation, scale }) => {
    const object = name.startsWith('Bip01') ? new THREE.Bone() : new THREE.Object3D();
    object.name = name;
    if (translation) object.position.fromArray(translation);
    if (rotation) object.quaternion.fromArray(rotation);
    if (scale) object.scale.fromArray(scale);
    return object;
  });
  nodes.forEach(({ children = [] }, index) => children.forEach((child) => objects[index].add(objects[child])));
  return new THREE.Group().add(...scenes[0].nodes.map((index) => objects[index]));
}

const personalities = JSON.parse(readFileSync(`${preview}/assets/motion/personalities.json`));
const moves = new MoveLibrary(JSON.parse(readFileSync(`${preview}/assets/motion/moves.json`)));
const world = { scene: { add() {} }, weaponRack: { build: () => new THREE.Group() } };
const opponentPoints = { head: [0.86, 1.36, 0.03], neck: [0.88, 1.2, 0.02], chest: [0.9, 1.1, 0.01] };
const opponent = {
  x: 0.9, body: { worldPoint: (_, joint) => new THREE.Vector3(...opponentPoints[joint]) }, chestPosition: () => new THREE.Vector3(...opponentPoints.chest),
};
const FISTS = [['jab', { target: 'head', keepsStance: true }], ['cross', { target: 'head', keepsStance: true }], ['hook', { target: 'head' }], ['heavyPunch', { target: 'neck' }]];
const KICKS = [['lowKick', { target: 'chest' }], ['roundhouse', { target: 'head' }], ['frontKick', { target: 'chest' }]];
const seconds = [0.05, 0.15, 0.22, 0.3, 0.4, 0.6];

const cases = [];
for (const clock of [0, 0.31, 0.77]) cases.push({ weapon: 'Fists', clock }, { weapon: 'Sword', clock }, { weapon: 'Daggers', clock }, { weapon: 'Spear', clock });
for (const speed of [2.3, 1.1, -1.8]) for (const stridePhase of [0.1, 0.35, 0.7, 0.9]) cases.push({ weapon: 'Fists', speed, stridePhase });
for (const weapon of ['Fists', 'Sword', 'Hammer']) cases.push({ weapon, isBlocking: true });
for (const [clip, settings] of [...FISTS, ...KICKS]) for (const strikeSeconds of seconds) cases.push({ weapon: 'Fists', state: 'strike', strikeSeconds, strike: { clip, reach: 1.1, ...settings } });
for (const weapon of ['Sword', 'Daggers', 'Hammer']) for (const [step, strike] of [...WEAPONS[weapon].combo, WEAPONS[weapon].heavy].entries()) for (const strikeSeconds of seconds) cases.push({ weapon, step, state: 'strike', strikeSeconds, strike });
for (const element of ['fire', 'lightning', 'earth']) for (const stateSeconds of [0.1, 0.26, 0.31, 0.5, 0.65]) cases.push({ weapon: 'Fists', element, state: 'cast', stateSeconds });
for (const stateSeconds of [0.05, 0.3, 0.5, 0.75]) cases.push({ weapon: 'Fists', state: 'gettingUp', stateSeconds });
for (const weapon of ['Fists', 'Nunchaku', 'Spear']) for (const [height, liftSpeed] of [[0.05, 4.4], [0.4, 3.1], [0.8, 0.3], [0.5, -2.7], [0.1, -4.4]]) cases.push({ weapon, height, liftSpeed });
cases.push({ weapon: 'Fists', height: 0.6, state: 'strike', strikeSeconds: 0.2, strike: { clip: 'frontKick', target: 'chest', reach: 1.1 } });
for (const weapon of ['Fists', 'Sword']) cases.push({ weapon, isDucking: true });
for (const stateSeconds of [0.06, 0.12]) cases.push({ weapon: 'Fists', state: 'throwing', stateSeconds });
for (const stateSeconds of [0.2, 0.3, 0.45]) cases.push({ weapon: 'Fists', state: 'throwing', stateSeconds, hasHit: true });
for (const stateSeconds of [0.12, 0.24, 0.37, 0.5, 0.61]) for (const throwStyle of ['slam', 'wheel']) cases.push({ weapon: 'Fists', state: 'held', stateSeconds, place: victimPlace(throwStyle, stateSeconds, 0.9) });
for (const clock of [0.3, 1.1, 2.4, 3.9, 5.2]) cases.push({ weapon: 'Sword', clock, isPresenting: true });
cases.push({ weapon: 'Fists', state: 'victory' });

const rounded = (numbers) => numbers.map((number) => Math.round(number * 1e6) / 1e6);
const recorded = [];
for (const model of ['kai', 'brutus', 'ronin']) {
  for (const setup of cases) {
    const profile = { element: setup.element ?? 'fire', color: new THREE.Color(1, 1, 1) };
    const fighter = new Fighter({ profile, personality: personalities[model], body: new FighterBody(readModel(model), 0xffffff), moves, world });
    fighter.chooseWeapon(setup.weapon);
    fighter.reset(0, 1);
    fighter.smoother.apply = () => {};
    fighter.soften = () => {};
    Object.assign(fighter, { clock: 0.4, state: 'stand' }, setup, { profile, weapon: fighter.weapon });
    fighter.root.position.y = setup.height ?? 0;
    if (setup.strike) fighter.strike = { ...setup.strike, impactAt: moves.impactSeconds(setup.strike.clip), limb: moves.moves[setup.strike.clip].limb };
    fighter.stridePhase += Math.ceil(Math.abs(fighter.speed) * 20);
    fighter.updatePose(10, opponent);
    recorded.push({
      model, weapon: setup.weapon, state: fighter.state, state_seconds: fighter.stateSeconds, clock: fighter.clock, element: profile.element,
      clip: setup.strike?.clip ?? null, step: setup.step ?? null, strike_seconds: fighter.strikeSeconds,
      stride: fighter.stride, stride_phase: fighter.stridePhase, forward: Math.sign(fighter.speed), block: fighter.blockWeight, victory: fighter.victoryWeight,
      height: fighter.root.position.y, lift_speed: fighter.liftSpeed, duck: fighter.duckWeight, presenting: fighter.isPresenting, pitch: fighter.pitch, looseness: fighter.looseness, place_height: setup.place?.height ?? null, joined: fighter.handsTogether,
      joints: JOINTS.map((joint) => rounded(fighter.pose[joint].toArray())),
      bones: Object.fromEntries(fighter.body.bones.map((bone) => [bone.name, rounded(bone.quaternion.toArray())])),
      pelvis: rounded(fighter.body.bones[0].position.toArray()),
      grips: ['left', 'right'].map((side) => rounded(fighter.root.worldToLocal(fighter.body.gripPoint(side)).toArray())),
      direction: rounded(fighter.weapon.direction.toArray()),
    });
  }
}
process.stdout.write(JSON.stringify({ opponent: opponentPoints, poses: recorded }));
