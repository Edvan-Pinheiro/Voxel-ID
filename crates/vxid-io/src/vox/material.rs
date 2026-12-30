//! `MATL` ↔ [`Material`] mapping.

use super::{dict_get, VoxDict};
use vxid_core::palette::{Material, MaterialKind};

fn num(d: &VoxDict, key: &str) -> Option<f32> {
    dict_get(d, key)
        .and_then(|s| s.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
}

/// Reads a MagicaVoxel material dictionary (0.98 `_weight` style and the
/// newer per-property keys are both understood).
pub(crate) fn material_from_dict(d: &VoxDict) -> Material {
    let def = Material::default();
    let kind = match dict_get(d, "_type").map(str::trim) {
        Some("_metal") => MaterialKind::Metal,
        Some("_glass") => MaterialKind::Glass,
        Some("_emit") => MaterialKind::Emissive,
        _ => MaterialKind::Diffuse,
    };
    let weight = num(d, "_weight");
    let flux = num(d, "_flux").unwrap_or(0.0).max(0.0);
    let metalness = num(d, "_metal")
        .or(if kind == MaterialKind::Metal {
            weight
        } else {
            None
        })
        .unwrap_or(def.metalness);
    let transparency = num(d, "_trans")
        .or_else(|| num(d, "_alpha"))
        .or(if kind == MaterialKind::Glass {
            weight
        } else {
            None
        })
        .unwrap_or(def.transparency);
    let emission = num(d, "_emit")
        .or(if kind == MaterialKind::Emissive {
            weight
        } else {
            None
        })
        .map(|e| e * (1.0 + flux))
        .unwrap_or(def.emission);
    let ior = num(d, "_ri")
        .or_else(|| num(d, "_ior").map(|v| if v < 1.0 { v + 1.0 } else { v }))
        .unwrap_or(def.ior);
    Material {
        kind,
        roughness: num(d, "_rough").unwrap_or(def.roughness),
        metalness,
        emission,
        transparency,
        ior,
    }
}

/// Writes a material as a MagicaVoxel dictionary.
///
/// Emission is split into `_emit` (≤ 1) and `_flux` (the excess) so that
/// [`material_from_dict`] restores it exactly.
pub(crate) fn material_to_dict(m: &Material) -> VoxDict {
    let ty = match m.kind {
        MaterialKind::Diffuse => "_diffuse",
        MaterialKind::Metal => "_metal",
        MaterialKind::Glass => "_glass",
        MaterialKind::Emissive => "_emit",
    };
    let emit = m.emission.min(1.0);
    let flux = (m.emission - 1.0).max(0.0);
    let weight = match m.kind {
        MaterialKind::Diffuse => 1.0,
        MaterialKind::Metal => m.metalness,
        MaterialKind::Glass => m.transparency,
        MaterialKind::Emissive => emit,
    };
    let mut d: VoxDict = vec![
        ("_type".into(), ty.into()),
        ("_weight".into(), weight.to_string()),
        ("_rough".into(), m.roughness.to_string()),
        ("_metal".into(), m.metalness.to_string()),
        ("_ior".into(), (m.ior - 1.0).max(0.0).to_string()),
        ("_ri".into(), m.ior.to_string()),
        ("_trans".into(), m.transparency.to_string()),
        ("_alpha".into(), m.transparency.to_string()),
        ("_emit".into(), emit.to_string()),
    ];
    if flux > 0.0 {
        d.push(("_flux".into(), flux.to_string()));
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        for m in [
            Material::default(),
            Material {
                kind: MaterialKind::Metal,
                roughness: 0.15,
                metalness: 0.9,
                ..Material::default()
            },
            Material {
                kind: MaterialKind::Glass,
                transparency: 0.6,
                ior: 1.52,
                ..Material::default()
            },
            Material {
                kind: MaterialKind::Emissive,
                emission: 2.3,
                ..Material::default()
            },
        ] {
            assert_eq!(material_from_dict(&material_to_dict(&m)), m);
        }
    }
}
