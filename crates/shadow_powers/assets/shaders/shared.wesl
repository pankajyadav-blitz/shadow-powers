// The world is stored darker than it is, so light up to twice the brightness of the screen fits into eight bits.
const PICTURE_RANGE: f32 = 2.0;

fn stored(color: vec3<f32>) -> vec3<f32> {
    return color / PICTURE_RANGE;
}

// Quantised gradients show as bands in dark skies, so each point moves by less than one step.
fn speckle(spot: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(floor(spot), vec2(0.06711056, 0.00583715)))) - 0.5;
}
