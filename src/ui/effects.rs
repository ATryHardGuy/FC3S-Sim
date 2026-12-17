use macroquad::prelude::*;

const VERTEX_SHADER_120: &str = r#"#version 120
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;

varying vec2 uv;
varying vec4 v_color;

uniform mat4 Model;
uniform mat4 Projection;

void main() {
    uv = texcoord;
    v_color = color0;
    gl_Position = Projection * Model * vec4(position, 1.0);
}
"#;

// GLSL 120 / OpenGL 2.1 compatible post-process shader for macOS:
// Adds subtle amber phosphor warmth, radial vignette, and diagonal cluster glass sheen.
const FRAGMENT_SHADER_120: &str = r#"#version 120
varying vec2 uv;
varying vec4 v_color;

uniform sampler2D Texture;
uniform float u_amber_strength;
uniform float u_time;

void main() {
    vec4 base = texture2D(Texture, uv) * v_color;

    // Sample cardinal neighbors for soft phosphor glow around bright amber/red elements
    vec2 texel = vec2(1.0 / 1280.0, 1.0 / 720.0);
    vec3 glow = texture2D(Texture, uv + vec2(texel.x * 2.0, 0.0)).rgb
              + texture2D(Texture, uv - vec2(texel.x * 2.0, 0.0)).rgb
              + texture2D(Texture, uv + vec2(0.0, texel.y * 2.0)).rgb
              + texture2D(Texture, uv - vec2(0.0, texel.y * 2.0)).rgb;
    glow *= 0.25;

    // Warm amber boost on bright regions
    float lum = dot(glow, vec3(0.299, 0.587, 0.114));
    vec3 amber_tint = vec3(1.0, 0.52, 0.14);
    vec3 col = base.rgb + glow * amber_tint * (0.28 * u_amber_strength) * smoothstep(0.15, 0.85, lum);

    // Subtle curved glass reflection band
    float diag = (uv.x * 0.65 + (1.0 - uv.y) * 0.35);
    float sheen = smoothstep(0.76, 0.82, diag) * (1.0 - smoothstep(0.82, 0.89, diag));
    col += vec3(1.0, 0.92, 0.82) * sheen * 0.035;

    // Gentle edge vignette
    vec2 centered = uv * 2.0 - 1.0;
    float dist = length(centered * vec2(1.15, 0.9));
    float vig = 1.0 - smoothstep(0.85, 1.55, dist) * 0.28;
    col *= vig;

    gl_FragColor = vec4(clamp(col, 0.0, 1.0), base.a);
}
"#;

pub struct ClusterEffects {
    render_target: RenderTarget,
    material: Option<Material>,
    target_w: u32,
    target_h: u32,
}

impl ClusterEffects {
    pub fn new() -> Self {
        let w = (screen_width().max(1.0)) as u32;
        let h = (screen_height().max(1.0)) as u32;
        let render_target = render_target(w, h);
        render_target.texture.set_filter(FilterMode::Linear);

        let material = load_material(
            ShaderSource::Glsl {
                vertex: VERTEX_SHADER_120,
                fragment: FRAGMENT_SHADER_120,
            },
            MaterialParams {
                uniforms: vec![
                    UniformDesc::new("u_amber_strength", UniformType::Float1),
                    UniformDesc::new("u_time", UniformType::Float1),
                ],
                ..Default::default()
            },
        )
        .ok();

        Self {
            render_target,
            material,
            target_w: w,
            target_h: h,
        }
    }

    pub fn ensure_size(&mut self) {
        let w = (screen_width().max(1.0)) as u32;
        let h = (screen_height().max(1.0)) as u32;
        if w != self.target_w || h != self.target_h {
            self.render_target = render_target(w, h);
            self.render_target.texture.set_filter(FilterMode::Linear);
            self.target_w = w;
            self.target_h = h;
        }
    }

    pub fn begin_scene(&mut self) {
        self.ensure_size();
        set_camera(&Camera2D {
            render_target: Some(self.render_target.clone()),
            zoom: vec2(2.0 / screen_width(), -2.0 / screen_height()),
            target: vec2(screen_width() * 0.5, screen_height() * 0.5),
            ..Default::default()
        });
    }

    pub fn end_scene_and_composite(&self, amber_strength: f32) {
        set_default_camera();
        clear_background(BLACK);

        if let Some(mat) = &self.material {
            mat.set_uniform("u_amber_strength", amber_strength.clamp(0.0, 1.5));
            mat.set_uniform("u_time", get_time() as f32);
            gl_use_material(mat);
        }

        draw_texture_ex(
            &self.render_target.texture,
            0.0,
            0.0,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(screen_width(), screen_height())),
                flip_y: true,
                ..Default::default()
            },
        );

        if self.material.is_some() {
            gl_use_default_material();
        }
    }
}
