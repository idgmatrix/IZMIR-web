use crate::renderer::OverlayInstance;

const MAX_PARTICLES: usize = 256;

#[derive(Clone, Copy)]
struct Particle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    size: f32,
    color: [f32; 3],
    alpha: f32,
    age: f32,
    life: f32,
    additive: bool,
    drag: f32,
    gravity: f32,
}

fn next_f32(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    ((*seed >> 8) as f32) / 16_777_216.0
}

fn rand_range(seed: &mut u32, lo: f32, hi: f32) -> f32 {
    lo + (hi - lo) * next_f32(seed)
}

fn push_particle(list: &mut Vec<Particle>, p: Particle) {
    if list.len() >= MAX_PARTICLES {
        list.swap_remove(0);
    }
    list.push(p);
}

pub struct ParticleSystem {
    particles: Vec<Particle>,
    seed: u32,
    thruster_acc_ms: f32,
}

impl ParticleSystem {
    pub fn new() -> Self {
        Self {
            particles: Vec::with_capacity(MAX_PARTICLES),
            seed: 0x9E37_79B9,
            thruster_acc_ms: 0.0,
        }
    }

    pub fn clear(&mut self) {
        self.particles.clear();
        self.thruster_acc_ms = 0.0;
    }

    pub fn len(&self) -> usize {
        self.particles.len()
    }

    pub fn step(&mut self, dt_s: f32) {
        if dt_s <= 0.0 {
            return;
        }
        let mut i = 0;
        while i < self.particles.len() {
            let p = &mut self.particles[i];
            p.age += dt_s;
            if p.age >= p.life {
                self.particles.swap_remove(i);
                continue;
            }
            let damp = (1.0 - p.drag * dt_s).max(0.0);
            p.vx *= damp;
            p.vy = p.vy * damp + p.gravity * dt_s;
            p.x += p.vx * dt_s;
            p.y += p.vy * dt_s;
            i += 1;
        }
    }

    pub fn emit_explosion(&mut self, cx: f32, cy: f32, scale: f32, big: bool) {
        let spark_count = if big { 16 } else { 10 };
        let smoke_count = if big { 6 } else { 4 };
        let s = scale.clamp(0.45, 2.2);
        let seed = &mut self.seed;
        let list = &mut self.particles;

        for k in 0..spark_count {
            let ang = rand_range(seed, 0.0, std::f32::consts::TAU);
            let spd = rand_range(seed, 38.0, 145.0) * s;
            let (col, size, alpha) = if k % 4 == 0 {
                ([1.0, 0.95, 0.72], rand_range(seed, 2.2, 4.0) * s, 0.92)
            } else {
                (
                    [1.0, rand_range(seed, 0.42, 0.78), 0.14],
                    rand_range(seed, 2.6, 5.2) * s,
                    0.88,
                )
            };
            push_particle(
                list,
                Particle {
                    x: cx + rand_range(seed, -3.0, 3.0) * s,
                    y: cy + rand_range(seed, -3.0, 3.0) * s,
                    vx: ang.cos() * spd,
                    vy: ang.sin() * spd * 0.82 - 18.0,
                    size,
                    color: col,
                    alpha,
                    age: 0.0,
                    life: rand_range(seed, 0.25, 0.55),
                    additive: true,
                    drag: 2.8,
                    gravity: 70.0,
                },
            );
        }

        for _ in 0..smoke_count {
            push_particle(
                list,
                Particle {
                    x: cx + rand_range(seed, -6.0, 6.0) * s,
                    y: cy + rand_range(seed, -4.0, 4.0) * s,
                    vx: rand_range(seed, -22.0, 22.0) * s,
                    vy: rand_range(seed, -28.0, -8.0),
                    size: rand_range(seed, 6.5, 11.5) * s,
                    color: [0.22, 0.14, 0.10],
                    alpha: 0.42,
                    age: 0.0,
                    life: rand_range(seed, 0.35, 0.75),
                    additive: false,
                    drag: 1.6,
                    gravity: -10.0,
                },
            );
        }
    }

    pub fn emit_muzzle_flash(&mut self, x: f32, y: f32, color: [f32; 3]) {
        let seed = &mut self.seed;
        let list = &mut self.particles;
        for _ in 0..4 {
            let ang = rand_range(seed, -std::f32::consts::PI, std::f32::consts::PI);
            let spd = rand_range(seed, 22.0, 62.0);
            push_particle(
                list,
                Particle {
                    x: x + rand_range(seed, -1.5, 1.5),
                    y: y + rand_range(seed, -1.5, 1.5),
                    vx: ang.cos() * spd,
                    vy: ang.sin() * spd - 12.0,
                    size: rand_range(seed, 1.8, 3.4),
                    color,
                    alpha: 0.55,
                    age: 0.0,
                    life: rand_range(seed, 0.08, 0.16),
                    additive: true,
                    drag: 4.5,
                    gravity: 0.0,
                },
            );
        }
    }

    pub fn emit_thruster(&mut self, x: f32, y: f32, dt_ms: f32, airborne: bool) {
        self.thruster_acc_ms += dt_ms;
        let interval = if airborne { 16.0 } else { 26.0 };
        if self.thruster_acc_ms < interval {
            return;
        }
        self.thruster_acc_ms -= interval;
        let count = if airborne { 2 } else { 1 };
        let seed = &mut self.seed;
        let list = &mut self.particles;
        for _ in 0..count {
            let cyan = next_f32(seed) > 0.3;
            push_particle(
                list,
                Particle {
                    x: x + rand_range(seed, -3.0, 3.0),
                    y: y + rand_range(seed, -1.5, 1.5),
                    vx: rand_range(seed, -10.0, 10.0),
                    vy: rand_range(seed, 35.0, 70.0),
                    size: rand_range(seed, 2.0, 3.8),
                    color: if cyan {
                        [0.35, 0.88, 1.0]
                    } else {
                        [0.90, 0.96, 1.0]
                    },
                    alpha: if airborne { 0.45 } else { 0.30 },
                    age: 0.0,
                    life: rand_range(seed, 0.14, 0.28),
                    additive: true,
                    drag: 1.5,
                    gravity: 12.0,
                },
            );
        }
    }

    pub fn emit_player_hit(&mut self, cx: f32, cy: f32) {
        let seed = &mut self.seed;
        let list = &mut self.particles;
        for k in 0..12 {
            let ang = rand_range(seed, 0.0, std::f32::consts::TAU);
            let spd = rand_range(seed, 45.0, 130.0);
            let col = if k % 3 == 0 {
                [1.0, 0.85, 0.35]
            } else {
                [1.0, 0.28, 0.18]
            };
            push_particle(
                list,
                Particle {
                    x: cx,
                    y: cy,
                    vx: ang.cos() * spd,
                    vy: ang.sin() * spd,
                    size: rand_range(seed, 2.5, 4.8),
                    color: col,
                    alpha: 0.95,
                    age: 0.0,
                    life: rand_range(seed, 0.20, 0.42),
                    additive: true,
                    drag: 2.5,
                    gravity: 55.0,
                },
            );
        }
    }

    pub fn append_overlays(
        &self,
        shake_x: f32,
        shake_y: f32,
        alpha_out: &mut Vec<OverlayInstance>,
        add_out: &mut Vec<OverlayInstance>,
    ) {
        for p in &self.particles {
            let t = (p.age / p.life).clamp(0.0, 1.0);
            let fade = 1.0 - t;
            let cur_size = if p.additive {
                p.size * (0.45 + 0.55 * fade)
            } else {
                p.size * (0.8 + 0.65 * t)
            };
            let inst = OverlayInstance::glow(
                p.x + shake_x,
                p.y + shake_y,
                cur_size,
                [p.color[0], p.color[1], p.color[2], p.alpha * fade],
            );
            if p.additive {
                add_out.push(inst);
            } else {
                alpha_out.push(inst);
            }
        }
    }
}
