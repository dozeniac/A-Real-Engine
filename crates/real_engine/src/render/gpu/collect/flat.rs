//! What is drawn from back to front: sprites, tiles, particles, and see-through models.

use super::*;

impl Shared<'_> {
    pub(super) fn add_sprites(&self, sight: &Sight, blended: &mut Vec<Blended>) {
        for (sprite, back, model, layers) in &self.scene.sprites {
            if !sight.shows(*layers) {
                continue;
            }
            let mut region = sprite.region;
            if sprite.flip_x {
                (region.x, region.z) = (region.z, region.x);
            }
            if sprite.flip_y {
                (region.y, region.w) = (region.w, region.y);
            }
            blended.push(Blended {
                order: (false, 0),
                depth: sight.depth(model.w_axis.truncate()) + back,
                turn: 0,
                pipeline: Pipeline::Sprite,
                binding: Binding::Image(sprite.image.map(|image| image.index)),
                mesh: None,
                instance: Instance {
                    model: {
                        let mut model = *model * Mat4::from_scale(sprite.size.extend(1.0));
                        // The last row is always the same, so it has
                        // room for this.
                        model.x_axis.w = !sprite.unlit as u32 as f32;
                        model
                    },
                    color: sprite.color,
                    region,
                },
            });
        }
    }

    pub(super) fn add_tiles(&self, sight: &Sight, blended: &mut Vec<Blended>) {
        for (block, matrix, layers) in &self.scene.tiles {
            let (middle, reach) = block.ball(*matrix);
            if !sight.shows(*layers) || !sight.seen.touches(middle, reach) {
                continue;
            }
            let mut model = *matrix;
            model.x_axis.w = 1.0;
            blended.push(Blended {
                order: (false, 0),
                depth: sight.depth(matrix.w_axis.truncate()),
                turn: 0,
                pipeline: Pipeline::Tiles,
                binding: Binding::Tiles(block.pictures.index, block.cells.index),
                mesh: Some(block.layer),
                instance: Instance {
                    model,
                    color: block.color,
                    region: block.region(),
                },
            });
        }
    }

    /// Gives whether any of them ends softly where it touches something.
    pub(super) fn add_billboards(&self, sight: &Sight, blended: &mut Vec<Blended>) -> bool {
        let facing = Quat::from_mat4(&sight.transform);
        let perspective = matches!(sight.camera.projection, Projection::Perspective { .. });
        let mut soft = false;
        let billboards = self
            .world
            .resource::<Billboards>()
            .0
            .iter()
            .filter(|_| sight.shows(Layers::FIRST));
        for billboard in billboards {
            let depth = sight.depth(billboard.position);
            // Right in front of the camera, a single flake would cover
            // the whole picture, so it fades out on its way there.
            let near = match perspective {
                true => ((depth / billboard.size.max(1e-4) - 0.5) / 2.0).clamp(0.0, 1.0),
                false => 1.0,
            };
            let reach = billboard.size + billboard.stretch.length();
            if near == 0.0 || !sight.seen.touches(billboard.position, reach) {
                continue;
            }
            soft |= billboard.soft > 0.0;
            let mut scale = Vec3::splat(billboard.size);
            scale.x *= billboard.squeeze;
            let mut angle = billboard.rotation;
            if billboard.stretch != Vec3::ZERO {
                let seen = facing.inverse() * billboard.stretch;
                scale.x += seen.x.hypot(seen.y);
                angle = seen.y.atan2(seen.x);
            }
            let mut model = Mat4::from_scale_rotation_translation(
                scale,
                facing * Quat::from_rotation_z(angle),
                billboard.position - billboard.stretch * 0.5,
            );
            // The last row of the matrix is always the same, so it has
            // room for what only billboards need.
            model.x_axis.w = billboard.soft;
            model.y_axis.w = if sight.camera.sky { billboard.lit } else { 0.0 };
            blended.push(Blended {
                order: (false, 0),
                depth,
                turn: 0,
                pipeline: Pipeline::Billboard {
                    additive: billboard.additive,
                },
                binding: Binding::Image(billboard.image.map(|image| image.index)),
                mesh: None,
                instance: Instance {
                    model,
                    color: billboard.color * Vec4::new(1.0, 1.0, 1.0, near),
                    region: billboard.region,
                },
            });
        }
        soft
    }
}

/// Sorts everything from back to front and draws neighbors together.
pub(super) fn merge(mut blended: Vec<Blended>, instances: &mut Vec<Instance>) -> Vec<Draw> {
    // Back to front. Things that are equally far away, such as all
    // sprites of a flat game's layer, are put next to their like:
    // one call draws all neighbours with the same image. In the
    // order they happened to come in, every change of image
    // between two of them cost a call of its own.
    let alike = |item: &Blended| {
        // Figures stand in front of the tiles of their layer.
        let kind = match item.pipeline {
            Pipeline::Tiles => 0,
            Pipeline::Sprite => 1,
            Pipeline::Billboard { additive: false } => 2,
            Pipeline::Billboard { additive: true } => 3,
            _ => 4,
        };
        let image = match item.binding {
            Binding::Image(image) => (image.map_or(0, |image| image as u64 + 1), 0),
            Binding::Material(material, variant) => (material as u64 + (1 << 32), variant),
            // The number of the layer, which stands in for a mesh.
            Binding::Tiles(..) => (item.mesh.unwrap_or(0) as u64, 0),
        };
        (kind, image, item.mesh)
    };
    blended.sort_by(|a, b| {
        a.order
            .cmp(&b.order)
            .then_with(|| b.depth.total_cmp(&a.depth))
            .then_with(|| a.turn.cmp(&b.turn))
            .then_with(|| alike(a).cmp(&alike(b)))
    });
    let mut draws: Vec<Draw> = Vec::new();
    for item in blended {
        let index = instances.len() as u32;
        instances.push(item.instance);
        match draws.last_mut() {
            Some(last)
                if last.pipeline == item.pipeline
                    && last.binding == item.binding
                    && last.mesh == item.mesh =>
            {
                last.instances.end = index + 1;
            }
            _ => draws.push(Draw {
                ranges: Vec::new(),
                late: false,
                pipeline: item.pipeline,
                binding: item.binding,
                mesh: item.mesh.filter(|_| item.pipeline != Pipeline::Tiles),
                instances: index..index + 1,
            }),
        }
    }
    draws
}
