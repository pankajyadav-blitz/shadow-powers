// The world is stored darker than it is, so light up to twice the brightness of the screen fits into eight bits.
const PICTURE_RANGE: f32 = 2.0;

const BRIGHTEST_LIGHT: f32 = 60.0;

// One broken point without an upper end would fill the whole glow.
fn stored(color: vec3<f32>) -> vec3<f32> {
    return clamp(color / PICTURE_RANGE, vec3(0.0), vec3(BRIGHTEST_LIGHT));
}

// Quantised gradients show as bands in dark skies, so each point moves by less than one step.
fn speckle(spot: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(floor(spot), vec2(0.06711056, 0.00583715)))) - 0.5;
}
