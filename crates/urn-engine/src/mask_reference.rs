// SPDX-License-Identifier: MPL-2.0
//! CPU reference for per-pixel CSS mask coverage and composition.
//! This is not connected to Servo's WebRender display list or GPU compositor.
//! All input components are normalized, straight alpha, in the resolved color
//! space. The caller must perform color-space conversion and sampling first.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaskMode { Alpha, Luminance }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaskComposite { Add, Subtract, Intersect, Exclude }

fn unit(x: f32) -> f32 { if x.is_finite() { x.clamp(0.0, 1.0) } else { 0.0 } }

/// CSS Masking luminance-to-alpha coefficients. RGB is not premultiplied.
pub fn coverage(rgba: [f32; 4], mode: MaskMode) -> f32 {
    let [r,g,b,a] = rgba.map(unit);
    match mode {
        MaskMode::Alpha => a,
        MaskMode::Luminance => unit((0.2125*r + 0.7154*g + 0.0721*b)*a),
    }
}

/// Porter-Duff mask composition. Source is the current upper mask layer;
/// destination is the already-composited lower layers, not page content.
pub fn composite(source: f32, destination: f32, op: MaskComposite) -> f32 {
    let s = unit(source);
    let d = unit(destination);
    unit(match op {
        MaskComposite::Add => s + d * (1.0-s),
        MaskComposite::Subtract => s * (1.0-d),
        MaskComposite::Intersect => s*d,
        MaskComposite::Exclude => s*(1.0-d) + d*(1.0-s),
    })
}

/// Apply a completed mask once to an isolated premultiplied content group.
/// The content is not composited against the page background here.
pub fn apply_to_premultiplied(rgba: [f32;4], mask: f32) -> [f32;4] {
    let m = unit(mask);
    let alpha = unit(rgba[3]);
    [unit(rgba[0]).min(alpha)*m, unit(rgba[1]).min(alpha)*m,
        unit(rgba[2]).min(alpha)*m, alpha*m]
}

#[cfg(test)]
mod tests {
    use super::*;
    fn close(a: f32, b: f32) { assert!((a-b).abs() < 0.00001, "{a} != {b}"); }
    #[test]
    fn alpha_and_luminance_differ_and_respect_transparency() {
        close(coverage([0.,0.,0.,1.],MaskMode::Alpha),1.);
        close(coverage([0.,0.,0.,1.],MaskMode::Luminance),0.);
        close(coverage([1.,1.,1.,0.5],MaskMode::Luminance),0.5);
        close(coverage([0.,1.,0.,1.],MaskMode::Luminance),0.7154);
        close(coverage([1.,1.,1.,0.],MaskMode::Luminance),0.);
        close(coverage([1.,1.,1.,f32::NAN],MaskMode::Alpha),0.);
    }
    #[test]
    fn operators_are_directional_and_group_application_is_premultiplied() {
        close(composite(0.25,0.5,MaskComposite::Add),0.625);
        close(composite(0.25,0.5,MaskComposite::Subtract),0.125);
        close(composite(0.5,0.25,MaskComposite::Subtract),0.375);
        close(composite(0.25,0.5,MaskComposite::Intersect),0.125);
        close(composite(0.25,0.5,MaskComposite::Exclude),0.5);
        assert_eq!(apply_to_premultiplied([0.5,0.25,0.125,0.5],0.5),[0.25,0.125,0.0625,0.25]);
        assert_eq!(apply_to_premultiplied([0.5,0.25,0.125,0.5],0.),[0.;4]);
    }
}
