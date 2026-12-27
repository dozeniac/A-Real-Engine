//! Smaller passes: the scene depth, ambient occlusion and auto exposure.

use super::*;

/// How fast the eye gets used to another light and finds what to look at: after one by
/// this many seconds, two thirds of it are done.
pub(super) const METER_SPEED: f32 = 2.5;
/// After this many seconds without a picture it starts anew.
pub(super) const METER_FORGETS: f32 = 2.0;

impl Renderer {
    /// Draws solid things without color into the scene depth, as the camera
    /// sees them.
    pub(super) fn draw_scene_depth(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &View,
        slot: &ViewSlot,
        targets: &Targets,
    ) {
        let objects = view.seams.then_some({
            Some(wgpu::RenderPassColorAttachment {
                view: &targets.objects,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("scene depth"),
            color_attachments: objects.as_slice(),
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &targets.scene_depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_bind_group(0, &slot.shadow, &[]);
        for draw in &view.opaque {
            let Pipeline::Mesh(look) = draw.pipeline else {
                continue;
            };
            let Some(pipeline) = look.depth(view.seams) else {
                continue;
            };
            let Some(material) = self.group(draw, pipeline) else {
                continue;
            };
            if !self.is_ready(pipeline) {
                continue;
            }
            pass.set_pipeline(self.pipelines.get(pipeline));
            if look.depth_reads_material() {
                pass.set_bind_group(1, material, &[]);
            }
            self.draw_geometry(&mut pass, draw);
        }
    }

    /// Finds how open the place behind every pixel is, then blurs the result.
    pub(super) fn draw_occlusion(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        slot: &ViewSlot,
        targets: &Targets,
    ) {
        let Some((_, groups)) = &slot.main else {
            return;
        };
        let scene_depth = &groups.scene_depth;
        let steps = [
            (Pipeline::Occlusion, &targets.occlusion_raw, None),
            (
                Pipeline::OcclusionBlur,
                &targets.occlusion,
                Some(&targets.occlusion_raw_group),
            ),
        ];
        for (pipeline, target, image) in steps {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("occlusion"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(self.pipelines.get(pipeline));
            pass.set_bind_group(0, scene_depth, &[]);
            if let Some(image) = image {
                pass.set_bind_group(1, image, &[]);
            }
            pass.draw(0..3, 0..1);
        }
    }

    /// Finds how bright the picture is, and how far away its middle.
    pub(super) fn draw_meter(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        globals: &wgpu::BindGroup,
        targets: &Targets,
        passed: f32,
    ) {
        let starts = targets.metered.replace(true);
        let part = match starts && passed < METER_FORGETS {
            true => 1.0 - (-passed * METER_SPEED).exp(),
            false => 1.0,
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("meter"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &targets.meter,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: match part < 1.0 {
                        true => wgpu::LoadOp::Load,
                        false => wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    },
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(self.pipelines.get(Pipeline::Meter));
        let part = part as f64;
        pass.set_blend_constant(wgpu::Color {
            r: part,
            g: part,
            b: part,
            a: part,
        });
        pass.set_bind_group(0, globals, &[]);
        pass.set_bind_group(1, &targets.resolved_alone, &[]);
        pass.draw(0..3, 0..1);
    }
}
