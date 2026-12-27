//! What is drawn into the shadow maps.

use super::solid::Wanted;
use super::*;

impl Shared<'_> {
    pub(super) fn shadow_passes(
        &self,
        work: &mut Work,
        sight: &Sight,
        casters: &[Caster],
    ) -> Vec<ShadowPass> {
        let maps = &sight.maps;
        let mut shadow_passes = Vec::new();
        for map in 0..maps.len() {
            let matrix = maps.matrix_of(map);
            let mut still_number = number_of(&matrix);
            let (mut still, mut moving) = (Vec::new(), Vec::new());
            for caster in casters {
                if !maps.holds(map, caster.place, caster.radius) {
                    continue;
                }
                // As simple as the pixels of the map allow, wherever
                // the camera is: a kept shadow stays right.
                let steps = self
                    .renderer
                    .meshes
                    .get(&caster.mesh)
                    .map(|mesh| &mesh.steps);
                let step = match (steps, caster.look.surface) {
                    (Some(Some(errors)), Surface::Lit | Surface::Toon) if self.culling.steps => {
                        let mut pixels = caster.scale * maps.pixels(map);
                        if caster.look.blend == Blend::Cutout {
                            pixels *= 8.0;
                        }
                        fitting(errors, pixels, self.quality.detail_reach())
                    }
                    _ => None,
                };
                let mesh = step.map_or(caster.mesh, |step| step_of(caster.mesh, step));
                if caster.still {
                    // In whatever order they come.
                    let number = mix(caster.number, mesh as u64);
                    still_number = still_number.wrapping_add(number);
                    still.push((mesh, caster));
                } else if !maps.is_covered(map, caster.place, caster.radius) {
                    moving.push((mesh, caster));
                }
            }
            let still_number = (!still.is_empty()).then_some(still_number);
            let mut passes: Vec<(bool, bool, Casting)> = Vec::new();
            match work.kept.redraw(map, still_number, !moving.is_empty()) {
                Redraw::Nothing => {}
                Redraw::All => {
                    still.append(&mut moving);
                    passes.push((false, false, still));
                }
                Redraw::Moving { keep } => {
                    if keep {
                        passes.push((true, false, still));
                    }
                    passes.push((false, true, moving));
                }
            }
            let lit = Frustum::new(matrix);
            for (keep, from_kept, casters) in passes {
                shadow_passes.push(ShadowPass {
                    map,
                    matrix,
                    keep,
                    from_kept,
                    casters: self.casting(work, sight, &lit, casters),
                });
            }
        }
        shadow_passes
    }

    /// The draws for what throws a shadow into the box of a map.
    fn casting(
        &self,
        work: &mut Work,
        sight: &Sight,
        lit: &Frustum,
        casters: Casting,
    ) -> Vec<Draw> {
        let mut casting: BTreeMap<(Look, (u32, u32), u32), Batch> = BTreeMap::new();
        for (mesh, caster) in casters {
            casting
                .entry((caster.look, (caster.material, caster.variant), mesh))
                .or_default()
                .push((caster.instance, caster.room));
        }
        let draws = casting.into_iter();
        let draws = draws.filter_map(|((look, material, mesh), batch)| {
            let wanted = Wanted {
                within: lit,
                not_hidden: false,
                layers: u8::MAX,
            };
            let ranges = self.parts(work, sight, mesh, &batch, wanted)?;
            let start = work.instances.len() as u32;
            let batch = batch.into_iter().map(|(instance, _)| instance);
            work.instances.extend(batch);
            Some(Draw {
                ranges,
                pipeline: Pipeline::Mesh(look),
                binding: Binding::Material(material.0, material.1),
                mesh: Some(mesh),
                instances: start..work.instances.len() as u32,
                late: false,
            })
        });
        draws.collect()
    }
}
