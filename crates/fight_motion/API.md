# fight_motion

Turns fight state into bone rotations. Metres, radians, Y up, right-handed, glam 0.33. Models face +Z in their rest pose.

## Set up

```rust
let moves: Arc<MoveLibrary> = Arc::new(MoveLibrary::from_json(&moves_json_text, &personalities_json_text)?);
let skeleton: Arc<Skeleton> = Arc::new(Skeleton::from_glb(&glb_bytes)?);     // or Skeleton::from_bones(Vec<BoneRest>)?
let mut puppet = Puppet::new(skeleton, FighterName::Kenji, Weapon::Nunchaku, moves)?;
```

`BoneRest { name: String, parent: Option<usize>, translation: Vec3, rotation: Quat, world_translation: Vec3, world_rotation: Quat }`.
World values are relative to the model's own origin. Include `Root` and every `Bip01_*` bone. `Skeleton::bones()` gives the order used by the output; `Skeleton::bone_index(name)` finds one.

Errors are `MotionError` (implements `std::error::Error`).

## Every rendered frame

Keep the last two `Match` states of the fixed 60 Hz loop and `share` = how far the screen is between them (0..1).

The fight is a round 3D arena. With 2 to 4 fighters the opponent of a puppet is its `partner()`: the one it holds, is held by, or has as target.

```rust
let views = [0, 1].map(|p| FighterView::between(&before.fighters()[p], &after.fighters()[p], share));
let opponents = [1, 0].map(|p| puppets[p].points().as_opponent());        // read both before updating either
puppets[0].update(real_seconds, &views[0], &views[1], opponents[0]);
puppets[1].update(real_seconds, &views[1], &views[0], opponents[1]);
let frame: &PuppetFrame = puppets[0].frame();
```

`real_seconds` is the unscaled time since the last rendered frame. Hit-stop, slow motion and the super pause are read from the fight states.
On `FightEvent::Hit` call `puppet.feel_hit(zone: HitZone, direction: Vec3)` on the victim before its next `update`. `direction` is the way the blow travels
in the world (victim's spot minus attacker's spot; length does not matter). The head snaps, the trunk folds or a knee buckles that way.
Without the call a loss of health is shown as a blow to the body, away from the opponent.

Walking, running, circling, dodges (rolls, flips and slips along `velocity`), tool throws and protection gestures need no calls; they follow from the fight state.

After a rollback just pass the corrected states; small jumps are hidden. When the round number changes call `puppet.reset(&view)`; `FighterView::of(&fighter)` makes a view of a single state.

Menu: `puppet.show_idle(real_seconds, position: Vec3, heading: f32)` (heading 0 looks at +Z, `FRAC_PI_2` looks at +X). It plays the fighter's own emote loop from personalities.json.
Change of weapon: `puppet.choose_weapon(Weapon)`, at any moment. `frame().weapons` is empty until the next `show_idle` or `update`.

## Output

```rust
pub struct PuppetFrame {
    pub root_position: Vec3,            // entity holding the glb scene
    pub root_heading: f32,              // rotation = Quat::from_rotation_y(root_heading)
    pub bone_rotations: Vec<Quat>,      // local rotation of skeleton.bones()[i]
    pub pelvis_bone: usize,             // this bone also gets
    pub pelvis_translation: Vec3,       // this local translation; all other bones keep their rest translation
    pub weapons: [Option<WeaponTransform>; 2],   // world space; second = off hand or the swinging nunchaku stick
    pub chain: Option<[Vec3; 2]>,       // world ends of the nunchaku chain
    pub trail: Vec<TrailSample>,        // oldest first, { base, tip, age_seconds }, gone after TRAIL_SECONDS
    pub cloth: Vec<ClothStrip>,         // { points: [Vec3; 8], half_width }, tied end first
    pub tossing_hand: usize,            // points.hands[tossing_hand] throws the tool: right with bare fists, left when a weapon is held
    pub points: BodyPoints,             // world: head, chest, hips, hands[2], feet[2]; index 0 = left, 1 = right
}
pub struct WeaponTransform { pub translation: Vec3, pub rotation: Quat, pub scale: f32 }
```

While a fighter is `Fallen` or `Held` the root stays on the ground (`y = 0`) and the bones carry the height of the body, so never add the fight's height yourself.
`TRAIL_SECONDS` is exported.

Weapon models: glb axes as exported (handle along +Y in glTF space, main hand at the origin).

Motion clips: `crates/shadow_powers/assets/motion/moves.json`, made by `tools/bake_moves.py`.
