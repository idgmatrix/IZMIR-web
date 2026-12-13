use std::f32::consts::TAU;

use izmir_assets::bod::{EnMap, ObjectBank, STAGE_MAX_OBJ};

use crate::builtins::BuiltinCourses;
use crate::collision::{run_beam_collisions, run_player_collisions};
use crate::course::run_courses;
use crate::types::{
    BillboardCmd, CourseSpace, DamageTint, GameObject, InputState, PlayStyle, RunState, SfxEvent,
    SpriteBankId, SpriteDimLookup, StageFlag, BEAMNO, BEAM_START, BOSSCREA, BSPEED, BULLETNO,
    BULLET_START, CLEAR_DELAY, COPSON, COPX, ENEMYNO, ENEMY_START, FLAMENO, FLAME_START, OBJNO,
    PERS, SCROL,
};

#[derive(Debug, Clone, Copy, Default)]
struct PrevObjSnap {
    active: bool,
    obj_no: u32,
    x: i16,
    y: i16,
    z: i16,
}

pub struct StageSim {
    pub stage_no: u8,
    pub max_obj: u32,
    pub object_bank: ObjectBank,
    pub enmap: EnMap,
    pub sintable: [i16; 256],
    pub builtins: BuiltinCourses,
    pub objects: Vec<GameObject>,

    pub eye_x: i16,
    pub eye_y: i16,
    pub eye_z: i16,
    pub eye_th: i16,
    pub dif: i16,

    pub cops_x: i16,
    pub cops_y: i16,
    pub copstat: u8,
    pub cops_spr_no: usize,
    pub cops_energy: i32,
    pub shield: i32,
    pub lives: u8,
    pub weapon: usize,
    pub weapon_ammo: [u32; 5],
    pub score: u32,
    pub cops_on: u32,
    pub godmode: bool,
    pub play_style: PlayStyle,
    pub boss_rush: bool,

    pub old_enmap: Option<usize>,
    pub obj_counter: u32,
    pub boss_on: bool,
    pub boss_max_hp: i32,
    pub end_delay: u32,
    pub seed: u32,
    pub frames: u32,
    pub stage_flag: StageFlag,
    pub pending_sfx: Vec<SfxEvent>,
    pub shake_impulse: f32,

    prev_eye_x: i16,
    prev_eye_y: i16,
    prev_eye_z: i16,
    prev_eye_th: i16,
    prev_cops_x: i16,
    prev_cops_y: i16,
    prev_objects: Vec<PrevObjSnap>,
}

impl StageSim {
    pub fn new(
        stage_no: u8,
        object_bank: ObjectBank,
        enmap: EnMap,
        sintable: [i16; 256],
    ) -> Self {
        let run = RunState {
            stage_no,
            ..RunState::default()
        };
        Self::from_run_state(&run, object_bank, enmap, sintable)
    }

    pub fn from_run_state(
        run: &RunState,
        object_bank: ObjectBank,
        enmap: EnMap,
        sintable: [i16; 256],
    ) -> Self {
        let stage_no = run.stage_no.clamp(1, 7);
        let max_obj = STAGE_MAX_OBJ[usize::from(stage_no - 1)] as u32;
        let is_arrange = run.play_style == PlayStyle::Arrange;
        let mut ammo = run.weapon_ammo;
        if is_arrange {
            let floor = [999, 250, 150, 100, 30];
            for (slot, min_val) in ammo.iter_mut().zip(floor.iter()) {
                if *slot < *min_val && run.stage_no == 1 && run.score == 0 {
                    *slot = *min_val;
                }
            }
        }
        let mut sim = Self {
            stage_no,
            max_obj,
            object_bank,
            enmap,
            sintable,
            builtins: BuiltinCourses::build(),
            objects: vec![GameObject::default(); OBJNO],
            eye_x: COPX,
            eye_y: -100,
            eye_z: 0,
            eye_th: 0,
            dif: SCROL,
            cops_x: 160 - 20,
            cops_y: 104,
            copstat: 1,
            cops_spr_no: 1,
            cops_energy: if is_arrange { 21 } else { 15 },
            shield: if is_arrange { 1 } else { 0 },
            lives: run.lives,
            weapon: run.weapon.min(4),
            weapon_ammo: ammo,
            score: run.score,
            cops_on: COPSON,
            godmode: false,
            play_style: run.play_style,
            boss_rush: run.boss_rush,
            old_enmap: None,
            obj_counter: 0,
            boss_on: false,
            boss_max_hp: 0,
            end_delay: if run.boss_rush { 35 } else { CLEAR_DELAY },
            seed: 0x1234_5678,
            frames: 0,
            stage_flag: StageFlag::Playing,
            pending_sfx: vec![SfxEvent {
                id: 12,
                pan: 0.0,
                gain: 1.0,
            }],
            shake_impulse: 0.0,
            prev_eye_x: COPX,
            prev_eye_y: -100,
            prev_eye_z: 0,
            prev_eye_th: 0,
            prev_cops_x: 160 - 20,
            prev_cops_y: 104,
            prev_objects: vec![PrevObjSnap::default(); OBJNO],
        };
        if run.boss_rush && stage_no < 7 {
            sim.spawn_boss_now();
        }
        sim
    }

    pub fn rand(&mut self, n: u16) -> u16 {
        if n == 0 {
            return 0;
        }
        self.seed = self.seed.wrapping_mul(1107030247).wrapping_add(97177);
        ((self.seed >> 15) as u16) % n
    }

    pub fn step(&mut self, input: &InputState, dims: &dyn SpriteDimLookup) {
        self.prev_eye_x = self.eye_x;
        self.prev_eye_y = self.eye_y;
        self.prev_eye_z = self.eye_z;
        self.prev_eye_th = self.eye_th;
        self.prev_cops_x = self.cops_x;
        self.prev_cops_y = self.cops_y;
        for (snap, obj) in self.prev_objects.iter_mut().zip(self.objects.iter()) {
            *snap = PrevObjSnap {
                active: obj.stat > 0,
                obj_no: obj.obj_no,
                x: obj.x,
                y: obj.y,
                z: obj.z,
            };
        }

        self.frames = self.frames.wrapping_add(1);

        if input.weapon_next_edge {
            self.push_sfx_center(11);
            self.weapon = (self.weapon + 1) % 5;
        }

        let eff_x: i16 = if input.move_x != 0 {
            i16::from(input.move_x.clamp(-100, 100))
        } else if input.left {
            -100
        } else if input.right {
            100
        } else {
            0
        };
        let eff_y: i16 = if input.move_y != 0 {
            i16::from(input.move_y.clamp(-100, 100))
        } else if input.up {
            -100
        } else if input.down {
            100
        } else {
            0
        };

        let mut cops_dx: i16 = if eff_x == 0 {
            0
        } else {
            let d = ((eff_x * 4) / 100).clamp(-4, 4);
            if d == 0 && eff_x.abs() >= 15 {
                eff_x.signum()
            } else {
                d
            }
        };
        let mut cops_dy: i16 = if eff_y == 0 {
            0
        } else {
            let d = ((eff_y * 4) / 100).clamp(-4, 4);
            if d == 0 && eff_y.abs() >= 15 {
                eff_y.signum()
            } else {
                d
            }
        };

        if eff_y != 0 {
            let eye_dy = (eff_y * 5) / 100;
            let eye_dy = if eye_dy == 0 && eff_y.abs() >= 15 {
                eff_y.signum()
            } else {
                eye_dy
            };
            self.eye_y = (self.eye_y + eye_dy).clamp(-200, -100);
        }
        if eff_x != 0 {
            let eye_dx = (eff_x * 15) / 100;
            self.eye_x = (self.eye_x + eye_dx).clamp(-400 + COPX, 400 + COPX);
        }

        // Clamp cops_dx/cops_dy cleanly when already at borders
        let _ = (&mut cops_dx, &mut cops_dy);

        self.eye_z = self.eye_z.wrapping_add(self.dif);

        self.cops_x = (self.cops_x + cops_dx).clamp(1, 319 - 42);
        self.cops_y = (self.cops_y + cops_dy).clamp(0, 104);

        self.copstat = if self.dif == 0 { 0 } else { 1 };
        if self.cops_y < 100 {
            self.copstat = 7;
        }
        if eff_y < -15 {
            self.copstat = 5;
        } else if eff_y > 15 {
            self.copstat = 6;
        }
        if eff_x < -15 {
            self.copstat = 4;
        } else if eff_x > 15 {
            self.copstat = 3;
        }

        if input.fire {
            if self.copstat == 7 {
                self.copstat = 8;
            }
            if self.frames & 1 != 0 {
                self.crea_beam(self.weapon);
            }
        }

        self.read_enmap();

        if self.frames & 0x5F == 0 {
            let ship_x = 1024 + self.cops_x;
            let ship_tpl = self.builtins.ship_template();
            self.spawn_builtin_enemy(ship_tpl, ship_x);
        }

        // Collisions before courses & animations (matches IZIZ.ASM lines 5602-5615)
        run_beam_collisions(self, dims);
        run_player_collisions(self, dims);

        run_courses(self);
        self.obj_ani();
        self.flm_ani();
        self.blt_ani();

        if self.cops_on > 0 {
            self.cops_on -= 1;
        }
        self.cops_ani();

        if self.copstat == 2 {
            self.dif = -16;
        }
        self.dif = (self.dif + 4).clamp(-20, SCROL);

        if self.cops_energy <= 0 {
            self.stage_flag = StageFlag::Dead;
        } else if self.stage_flag == StageFlag::Clear && self.end_delay > 0 {
            self.end_delay -= 1;
        }
    }

    pub fn is_cops_visible(&self) -> bool {
        self.cops_on == 0 || ((self.frames >> 1) & 1) != 0
    }

    pub fn active_tint(&self) -> DamageTint {
        match self.copstat {
            2 => DamageTint::Red,
            9 => DamageTint::Blue,
            _ => DamageTint::Normal,
        }
    }

    pub fn is_stage_finished(&self) -> bool {
        match self.stage_flag {
            StageFlag::Dead | StageFlag::Escape => true,
            StageFlag::Clear => self.end_delay == 0,
            StageFlag::Playing => false,
        }
    }

    pub fn export_run_state(&self) -> RunState {
        let bonus = if self.stage_flag == StageFlag::Clear {
            50_000
        } else {
            0
        };
        RunState {
            stage_no: self.stage_no,
            lives: self.lives,
            score: self.score + bonus,
            weapon: self.weapon,
            weapon_ammo: self.weapon_ammo,
            play_style: self.play_style,
            boss_rush: self.boss_rush,
        }
    }

    pub fn spawn_boss_now(&mut self) {
        self.obj_counter = BOSSCREA;
        if self.boss_on {
            return;
        }
        let boss_type_idx = (self.max_obj as usize).saturating_sub(1);
        self.crea_stage_obj(boss_type_idx, self.eye_x);
    }

    pub fn active_object_count(&self) -> usize {
        self.objects.iter().filter(|o| o.stat > 0).count()
    }

    pub(crate) fn push_sfx_center(&mut self, id: u16) {
        self.pending_sfx.push(SfxEvent {
            id,
            pan: 0.0,
            gain: 1.0,
        });
    }

    pub(crate) fn push_sfx_world(&mut self, id: u16, wx: i16, wz: i16) {
        let rel_x = f32::from(wx.wrapping_sub(self.eye_x));
        let z = f32::from(wz.max(128));
        let pan = ((rel_x * f32::from(PERS)) / (z * 160.0)).clamp(-0.85, 0.85);
        let gain = (1.0 / (1.0 + ((z - 128.0).max(0.0) / 1400.0))).clamp(0.32, 1.0);
        self.pending_sfx.push(SfxEvent { id, pan, gain });
    }

    pub fn drain_sfx(&mut self) -> Vec<u16> {
        self.pending_sfx.drain(..).map(|e| e.id).collect()
    }

    pub fn drain_sfx_events(&mut self) -> Vec<SfxEvent> {
        std::mem::take(&mut self.pending_sfx)
    }

    pub fn take_shake_impulse(&mut self) -> f32 {
        std::mem::take(&mut self.shake_impulse)
    }

    pub fn boss_hp(&self) -> Option<(i32, i32)> {
        if !self.boss_on {
            return None;
        }
        self.objects[ENEMY_START..ENEMY_START + ENEMYNO]
            .iter()
            .find(|o| o.stat > 0 && o.obj_no == self.max_obj)
            .map(|o| (o.stat, self.boss_max_hp.max(o.stat).max(1)))
    }

    pub fn interpolated_eye(&self, alpha: f32) -> (f32, f32, f32, f32) {
        if alpha >= 0.999 {
            return (
                f32::from(self.eye_x),
                f32::from(self.eye_y),
                f32::from(self.eye_z),
                f32::from(self.eye_th),
            );
        }
        let a = alpha.clamp(0.0, 1.0);
        (
            f32::from(self.prev_eye_x) + f32::from(self.eye_x - self.prev_eye_x) * a,
            f32::from(self.prev_eye_y) + f32::from(self.eye_y - self.prev_eye_y) * a,
            f32::from(self.prev_eye_z) + f32::from(self.eye_z.wrapping_sub(self.prev_eye_z)) * a,
            f32::from(self.prev_eye_th) + f32::from(self.eye_th - self.prev_eye_th) * a,
        )
    }

    pub fn interpolated_cops(&self, alpha: f32) -> (f32, f32) {
        if alpha >= 0.999 {
            return (f32::from(self.cops_x), f32::from(self.cops_y));
        }
        let a = alpha.clamp(0.0, 1.0);
        (
            f32::from(self.prev_cops_x) + f32::from(self.cops_x - self.prev_cops_x) * a,
            f32::from(self.prev_cops_y) + f32::from(self.cops_y - self.prev_cops_y) * a,
        )
    }

    pub fn reticle_target(&self, dims: &dyn SpriteDimLookup, alpha: f32) -> (f32, f32, bool) {
        let (eye_x, eye_y, _, _) = self.interpolated_eye(alpha);
        let (cops_x, cops_y) = self.interpolated_cops(alpha);
        let beam_x = eye_x + cops_x - 135.0;
        let beam_y = eye_y + cops_y - 39.0;

        let mut best_z: Option<i16> = None;
        for obj in &self.objects[ENEMY_START..ENEMY_START + ENEMYNO] {
            if obj.stat <= 0 || obj.interaction != 1 || obj.obj_no >= 500 || obj.z <= PERS {
                continue;
            }
            let frame = (obj.spr_no & 255) as usize;
            let Some((sw, sh)) = dims.sprite_dims(obj.spr_bank, frame) else {
                continue;
            };
            let (iix, iiy) = if obj.sfactor == 0 {
                (f32::from(sw >> 1), f32::from(sh >> 1))
            } else {
                (f32::from(sw), f32::from(sh))
            };
            if (f32::from(obj.x) - beam_x).abs() > iix {
                continue;
            }
            let ey = if obj.spr_rt == 1 {
                f32::from(obj.y)
            } else {
                f32::from(obj.y) - iiy
            };
            if (ey - beam_y).abs() > iiy {
                continue;
            }
            if best_z.is_none_or(|bz| obj.z < bz) {
                best_z = Some(obj.z);
            }
        }

        let locked = best_z.is_some();
        let target_z = best_z.map_or(380.0, f32::from);
        let sx = ((beam_x - eye_x) * f32::from(PERS)) / target_z + 160.0;
        let sy = ((beam_y - eye_y) * f32::from(PERS)) / target_z + 49.0;
        (sx, sy, locked)
    }

    pub fn collect_billboards(&mut self, dims: &dyn SpriteDimLookup) -> Vec<BillboardCmd> {
        self.collect_billboards_interpolated(dims, 1.0)
    }

    pub fn collect_billboards_interpolated(
        &mut self,
        dims: &dyn SpriteDimLookup,
        alpha: f32,
    ) -> Vec<BillboardCmd> {
        let mut order: Vec<usize> = (0..OBJNO)
            .filter(|&i| self.objects[i].stat > 0)
            .collect();
        order.sort_by(|&a, &b| self.objects[b].z.cmp(&self.objects[a].z));

        let use_interp = alpha < 0.999;
        let a = alpha.clamp(0.0, 1.0);
        let (eye_xf, eye_yf, _, eye_thf) = self.interpolated_eye(a);

        let th = (self.eye_th & 255) as usize;
        let sin_thi = i32::from(self.sintable[th]);
        let cos_thi = i32::from(self.sintable[(th + 64) & 255]);
        let (sin_thf, cos_thf) = (eye_thf * TAU / 256.0).sin_cos();

        let mut out = Vec::with_capacity(order.len());
        for idx in order {
            let (ox, oy, oz) = {
                let o = &self.objects[idx];
                let prev = self.prev_objects[idx];
                let can_interp = use_interp
                    && prev.active
                    && prev.obj_no == o.obj_no
                    && (o.x - prev.x).abs() < 400
                    && (o.y - prev.y).abs() < 400
                    && (o.z - prev.z).abs() < 400;
                if can_interp {
                    (
                        f32::from(prev.x) + f32::from(o.x - prev.x) * a,
                        f32::from(prev.y) + f32::from(o.y - prev.y) * a,
                        f32::from(prev.z) + f32::from(o.z - prev.z) * a,
                    )
                } else {
                    (f32::from(o.x), f32::from(o.y), f32::from(o.z))
                }
            };

            let o = &self.objects[idx];
            if use_interp {
                let rx = ox - eye_xf;
                let ry = oy - eye_yf;
                let ex = rx * cos_thf - oz * sin_thf;
                let ez = oz * cos_thf + rx * sin_thf;
                if ez <= 1.0 || o.z <= 0 {
                    continue;
                }
                if i32::from(o.z) > i32::from(o.z_clip) {
                    self.objects[idx].stat = 0;
                    continue;
                }
                let frame = (o.spr_no & 255) as usize;
                let Some((sw, sh)) = dims.sprite_dims(o.spr_bank, frame) else {
                    continue;
                };
                let pers_scaled = (i32::from(PERS) + o.sfactor) as f32;
                let xd = (f32::from(sw) * pers_scaled) / ez;
                let yd = (f32::from(sh) * pers_scaled) / ez;
                if xd < 2.0 || yd < 2.0 {
                    continue;
                }
                let sx = (ex * f32::from(PERS)) / ez + 160.0;
                let sy = (ry * f32::from(PERS)) / ez + 49.0;
                let dst_x = sx - xd * 0.5;
                let dst_y = if o.spr_rt == 0 { sy - yd } else { sy - yd * 0.5 };
                let casts_shadow =
                    (ENEMY_START..BULLET_START).contains(&idx) && o.obj_no < 500;
                out.push(BillboardCmd {
                    bank: o.spr_bank,
                    frame,
                    x: dst_x,
                    y: dst_y,
                    w: xd,
                    h: yd,
                    mirror_x: o.spr_no >= 256,
                    z: o.z,
                    world_x: ox,
                    world_y: oy,
                    world_z: ez,
                    casts_shadow,
                });
            } else {
                let rx = i32::from(o.x - self.eye_x);
                let ry = i32::from(o.y - self.eye_y);
                let rz = i32::from(o.z);
                let ex = (rx * cos_thi - rz * sin_thi) >> 15;
                let ez = (rz * cos_thi + rx * sin_thi) >> 15;

                if ez <= 0 {
                    continue;
                }
                if ez > i32::from(o.z_clip) {
                    self.objects[idx].stat = 0;
                    continue;
                }

                let sx = (ex * i32::from(PERS)) / ez + 160;
                let sy = (ry * i32::from(PERS)) / ez + 49;

                let mirror_x = o.spr_no >= 256;
                let frame = (o.spr_no & 255) as usize;
                let Some((sw, sh)) = dims.sprite_dims(o.spr_bank, frame) else {
                    continue;
                };

                let pers_scaled = i32::from(PERS) + o.sfactor;
                let xd = (i32::from(sw) * pers_scaled) / ez;
                let yd = (i32::from(sh) * pers_scaled) / ez;
                if xd < 2 || yd < 2 {
                    continue;
                }

                let dst_x = sx - (xd >> 1);
                let dst_y = if o.spr_rt == 0 {
                    sy - yd
                } else {
                    sy - (yd >> 1)
                };
                let casts_shadow =
                    (ENEMY_START..BULLET_START).contains(&idx) && o.obj_no < 500;

                out.push(BillboardCmd {
                    bank: o.spr_bank,
                    frame,
                    x: dst_x as f32,
                    y: dst_y as f32,
                    w: xd as f32,
                    h: yd as f32,
                    mirror_x,
                    z: o.z,
                    world_x: f32::from(o.x),
                    world_y: f32::from(o.y),
                    world_z: ez as f32,
                    casts_shadow,
                });
            }
        }
        out
    }

    fn read_enmap(&mut self) {
        let ez_u32 = u32::from(self.eye_z as u16);
        let row = ((ez_u32.wrapping_add(2500)).wrapping_neg() >> 7) as usize & 127;
        if self.old_enmap == Some(row) {
            return;
        }
        self.old_enmap = Some(row);

        let base = row * 16;
        for lane in 0..16usize {
            let id = self.enmap.grid[base + lane];
            if self.stage_no < 7 && id == self.max_obj && self.obj_counter < BOSSCREA {
                continue;
            }
            if id == 0 || id > self.max_obj {
                continue;
            }
            let x = ((lane as i16) << 7) + 64;
            self.crea_stage_obj((id - 1) as usize, x);
        }
    }

    pub fn crea_stage_obj(&mut self, type_idx: usize, x: i16) {
        let Some(def) = self.object_bank.objects.get(type_idx).copied() else {
            return;
        };
        if self.boss_on && def.interaction == 1 {
            return;
        }
        for i in (ENEMY_START..ENEMY_START + ENEMYNO).rev() {
            if self.objects[i].stat <= 0 {
                self.obj_counter += 1;
                if self.stage_no < 7 && def.obj_no == self.max_obj {
                    self.boss_on = true;
                    self.boss_max_hp = def.stat.max(1);
                }
                self.objects[i] = GameObject {
                    obj_no: def.obj_no,
                    x,
                    y: def.y,
                    z: def.z,
                    dlx: def.dlx,
                    dly: def.dly,
                    dlz: def.dlz,
                    interaction: def.interaction,
                    z_clip: def.z_clip,
                    sco: def.sco,
                    stat: def.stat,
                    spr_no: def.spr_no,
                    sfactor: def.sfactor,
                    spr_bank: SpriteBankId::StageTable(def.spr_data_offset),
                    course_space: if def.course_offset == 0 {
                        CourseSpace::None
                    } else {
                        CourseSpace::StageBod
                    },
                    course_pc: def.course_offset,
                    spr_rt: def.spr_rt,
                };
                return;
            }
        }
    }

    fn spawn_builtin_enemy(&mut self, mut tpl: GameObject, x: i16) {
        if self.boss_on && tpl.interaction == 1 {
            return;
        }
        for i in (ENEMY_START..ENEMY_START + ENEMYNO).rev() {
            if self.objects[i].stat <= 0 {
                self.obj_counter += 1;
                tpl.x = x;
                self.objects[i] = tpl;
                return;
            }
        }
    }

    fn crea_beam(&mut self, weapon: usize) {
        if self.weapon_ammo[weapon] == 0 {
            return;
        }
        for i in (BEAM_START..BEAM_START + BEAMNO).rev() {
            if self.objects[i].stat <= 0 {
                let mut obj = self.builtins.beam_template(weapon);
                obj.x = self.eye_x + self.cops_x - 135;
                obj.y = self.eye_y + self.cops_y - 39;
                obj.z = PERS;
                obj.spr_no = 0;
                obj.dlz = SCROL + 35;
                let ox = obj.x;
                let oz = obj.z;
                self.objects[i] = obj;
                self.push_sfx_world(0, ox, oz);
                self.weapon_ammo[weapon] = self.weapon_ammo[weapon].saturating_sub(1);
                return;
            }
        }
    }

    pub(crate) fn crea_bullet(&mut self, btype: usize, src_idx: usize, blx: i16, bly: i16) {
        let sx = self.objects[src_idx].x;
        let sy = self.objects[src_idx].y;
        let sz = self.objects[src_idx].z;
        if sz <= 150 {
            return;
        }
        for i in (BULLET_START..BULLET_START + BULLETNO).rev() {
            if self.objects[i].stat <= 0 {
                let bx = sx.wrapping_add(blx);
                let by = sy.wrapping_add(bly);
                let aimx = i32::from(self.eye_x + self.cops_x - 136 - bx);
                let aimy = i32::from(self.eye_y + self.cops_y - 30 - by);
                let aimz = i32::from(128 - sz);
                let dist_sq = aimx * aimx + aimy * aimy + aimz * aimz;
                if dist_sq <= 0 || dist_sq >= 9_998_001 {
                    return;
                }
                let dist = (dist_sq as f64).sqrt() as i32;
                if dist == 0 {
                    return;
                }
                let mut obj = self.builtins.bullet_template(btype);
                obj.x = bx;
                obj.y = by;
                obj.z = sz;
                obj.dlx = ((aimx * BSPEED) / dist) as i16;
                obj.dly = ((aimy * BSPEED) / dist - 1) as i16;
                obj.dlz = ((aimz * BSPEED) / dist) as i16;
                obj.spr_no = 0;
                self.objects[i] = obj;
                return;
            }
        }
    }

    pub(crate) fn crea_flm(&mut self, ftype: usize, enemy_idx: usize, bx: i16, by: i16) {
        let enemy = self.objects[enemy_idx].clone();
        for i in (FLAME_START..FLAME_START + FLAMENO).rev() {
            if self.objects[i].stat <= 0 {
                let mut obj = self.builtins.flame_template(ftype);
                obj.x = bx;
                obj.y = by;
                obj.z = enemy.z - 2;
                obj.dlx = enemy.dlx;
                obj.dly = enemy.dly;
                obj.dlz = enemy.dlz;
                obj.spr_no = 0;
                let ez = enemy.z;
                self.objects[i] = obj;
                self.push_sfx_world(1, bx, ez);
                return;
            }
        }
    }

    pub(crate) fn crea_flm0(&mut self, ftype: usize, src_idx: usize, flmx: i16, flmy: i16) {
        let src = self.objects[src_idx].clone();
        for i in (FLAME_START..FLAME_START + FLAMENO).rev() {
            if self.objects[i].stat <= 0 {
                let mut obj = self.builtins.flame_template(ftype);
                obj.x = src.x.wrapping_add(flmx);
                obj.y = src.y.wrapping_add(flmy);
                obj.z = src.z - 5;
                obj.dlx = src.dlx;
                obj.dly = src.dly;
                obj.dlz = src.dlz;
                obj.spr_no = 0;
                let ox = obj.x;
                let oz = obj.z;
                self.objects[i] = obj;
                self.push_sfx_world(9, ox, oz);
                self.shake_impulse = self.shake_impulse.max(4.5);
                return;
            }
        }
    }

    pub(crate) fn crea_item(&mut self, item_idx: usize, src_idx: usize) {
        let src_x = self.objects[src_idx].x;
        let src_y = self.objects[src_idx].y;
        let src_z = self.objects[src_idx].z;
        for i in (ENEMY_START..ENEMY_START + ENEMYNO).rev() {
            if self.objects[i].stat <= 0 {
                let mut obj = self.builtins.item_template(item_idx);
                obj.x = src_x;
                obj.y = src_y;
                obj.z = src_z;
                self.objects[i] = obj;
                return;
            }
        }
    }

    fn obj_ani(&mut self) {
        for obj in &mut self.objects {
            if obj.stat <= 0 {
                continue;
            }
            obj.x = obj.x.wrapping_add(obj.dlx);
            obj.y = obj.y.wrapping_add(obj.dly);
            let dz = if obj.obj_no < 300 || obj.obj_no >= 400 {
                obj.dlz.wrapping_sub(self.dif)
            } else {
                obj.dlz
            };
            obj.z = obj.z.wrapping_add(dz);
            if obj.z < 120 {
                obj.stat = 0;
            }
        }
    }

    fn flm_ani(&mut self) {
        for i in FLAME_START..FLAME_START + FLAMENO {
            let obj = &mut self.objects[i];
            if obj.stat <= 0 {
                continue;
            }
            let max_frame = match obj.obj_no {
                200 => 9,
                201 => 12,
                _ => 4,
            };
            obj.spr_no += 1;
            if obj.spr_no > max_frame {
                obj.stat = 0;
            }
        }
    }

    fn blt_ani(&mut self) {
        for i in BULLET_START..BULLET_START + BULLETNO {
            let obj = &mut self.objects[i];
            if obj.stat <= 0 {
                continue;
            }
            let max_frame = if obj.obj_no == 300 { 2 } else { 1 };
            obj.spr_no += 1;
            if obj.spr_no > max_frame {
                obj.spr_no = 0;
            }
        }
    }

    fn cops_ani(&mut self) {
        let f = self.frames as usize;
        self.cops_spr_no = match self.copstat {
            0 => 0,
            1 => {
                if (1..=10).contains(&self.cops_spr_no) {
                    if self.cops_spr_no >= 10 {
                        1
                    } else {
                        self.cops_spr_no + 1
                    }
                } else {
                    1
                }
            }
            2 => 14,
            3 => {
                if (15..=17).contains(&self.cops_spr_no) {
                    (self.cops_spr_no + 1).min(17)
                } else {
                    15
                }
            }
            4 => {
                if (18..=20).contains(&self.cops_spr_no) {
                    (self.cops_spr_no + 1).min(20)
                } else {
                    18
                }
            }
            5 => {
                let base = if (21..=23).contains(&self.cops_spr_no) {
                    self.cops_spr_no + (f & 1)
                } else {
                    21
                };
                if base > 23 {
                    22
                } else {
                    base
                }
            }
            6 => {
                let base = if (24..=26).contains(&self.cops_spr_no) {
                    self.cops_spr_no + (f & 1)
                } else {
                    24
                };
                if base > 26 {
                    25
                } else {
                    base
                }
            }
            7 => 27 + (f & 1),
            8 => 29 + (f & 1),
            _ => self.cops_spr_no,
        };
    }
}
