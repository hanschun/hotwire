/** Hotwire's page: a top-down city to walk and drive, on the whole tier, played by the game's own bindings (keys, or one finger). */
export default {
  name: 'hotwire',
  package: 'hotwire',
  title: 'Hotwire',
  tier: 'whole',
  // The page sends each key, the pointer and focus; the session applies the game's bindings, as the window does.
  devices: true,
  html: 'web/index.html',
  // The seed a page's world starts from: `SEED` in src/lib.rs, which the build holds this to.
  seed: 1,
  shaders: 'tiles, sprites and shapes in fixture.wasm; sounds are synthesized in code and played by the mixer module; the atlas is painted at startup',
  start: options => ({ paused: !!options.paused }),
  // Names a delivery still holds until the engine's owners of them change. Each list only falls.
  namesHeld: {
    nightly: ['Args', 'Down', 'Entity', 'Entry', 'Layer', 'PagedMap', 'Pointer', 'Pose', 'Quat', 'Shape', 'Sprite', 'Stick', 'TileLayer', 'Vec2', 'Vec3'],
    stable: ['Args', 'Cell', 'Down', 'Entity', 'Entry', 'Heat', 'Layer', 'Mission', 'PagedMap', 'Pointer', 'Pose', 'Quat', 'Shape', 'Sprite', 'Stick', 'TileLayer', 'Touch', 'Vec2', 'Vec3', 'WorldPose'],
  },
};
