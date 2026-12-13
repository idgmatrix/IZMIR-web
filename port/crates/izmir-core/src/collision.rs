use crate::stage_sim::StageSim;
use crate::types::{
    PlayStyle, SpriteDimLookup, BEAMNO, BEAM_START, BULLETNO, ENEMYNO, ENEMY_START, ENERGY_ADD,
};

/// 3D AABB collision between player beams (`0..10`) and enemies/items (`10..30`).
/// Exact port of `collision` in `IZIZ.ASM` (lines 4882-5035).
pub fn run_beam_collisions(sim: &mut StageSim, dims: &dyn SpriteDimLookup) {
    for beam_idx in (BEAM_START..BEAM_START + BEAMNO).rev() {
        if sim.objects[beam_idx].stat <= 0 {
            continue;
        }
        for enemy_idx in (ENEMY_START..ENEMY_START + ENEMYNO).rev() {
            if sim.objects[enemy_idx].stat <= 0 || sim.objects[enemy_idx].interaction == -1 {
                continue;
            }
            let frame = (sim.objects[enemy_idx].spr_no & 255) as usize;
            let Some((sw, sh)) = dims.sprite_dims(sim.objects[enemy_idx].spr_bank, frame) else {
                continue;
            };
            let (iix, iiy) = if sim.objects[enemy_idx].sfactor == 0 {
                ((sw >> 1) as i16, (sh >> 1) as i16)
            } else {
                (sw as i16, sh as i16)
            };

            let beam = &sim.objects[beam_idx];
            let enemy = &sim.objects[enemy_idx];

            if (enemy.x - beam.x).abs() > iix {
                continue;
            }
            let ey = if enemy.spr_rt == 1 {
                enemy.y
            } else {
                enemy.y - iiy
            };
            if (ey - beam.y).abs() > iiy {
                continue;
            }
            if (enemy.z - beam.z).abs() > 40 {
                continue;
            }

            let bx = beam.x;
            let by = beam.y;
            let beam_dmg = if sim.play_style == PlayStyle::Arrange {
                beam.stat + 1
            } else {
                beam.stat
            };
            let enemy_obj_no = enemy.obj_no;
            let enemy_inter = enemy.interaction;
            let enemy_sco = enemy.sco;
            let enemy_y = enemy.y;

            sim.objects[beam_idx].stat = 0;

            if enemy_obj_no >= 500 {
                if enemy_obj_no == 507 {
                    sim.shield = 3;
                }
            } else {
                if enemy_inter == 1 {
                    sim.objects[enemy_idx].stat -= beam_dmg;
                }
                let ftype = if sim.objects[enemy_idx].stat <= 0 {
                    sim.shake_impulse = sim.shake_impulse.max(if enemy_obj_no == sim.max_obj {
                        7.5
                    } else {
                        2.2
                    });
                    if enemy_sco > 0 {
                        sim.score += u32::from(enemy_sco as u16) << 4;
                    }
                    if enemy_y < 0 {
                        0
                    } else {
                        1
                    }
                } else {
                    2
                };
                sim.crea_flm(ftype, enemy_idx, bx, by);
            }
            break;
        }
    }
}

/// 3D AABB collision between player COPS and enemies/bullets/items (`10..35`).
/// Exact port of `collision2` in `IZIZ.ASM` (lines 5040-5242).
pub fn run_player_collisions(sim: &mut StageSim, dims: &dyn SpriteDimLookup) {
    if sim.godmode || sim.cops_on > 0 {
        return;
    }

    let player_x = sim.eye_x + sim.cops_x - (160 - 24);
    let player_y = sim.eye_y + sim.cops_y - (99 - 70);

    for obj_idx in (ENEMY_START..ENEMY_START + ENEMYNO + BULLETNO).rev() {
        if sim.objects[obj_idx].stat <= 0 || sim.objects[obj_idx].interaction == -1 {
            continue;
        }
        let frame = (sim.objects[obj_idx].spr_no & 255) as usize;
        let Some((sw, sh)) = dims.sprite_dims(sim.objects[obj_idx].spr_bank, frame) else {
            continue;
        };
        let (pad_x, pad_y) = if sim.play_style == PlayStyle::Arrange {
            (6, 10)
        } else {
            (12, 16)
        };
        let (iix, iiy) = if sim.objects[obj_idx].sfactor == 0 {
            ((sw >> 1) as i16 + pad_x, (sh >> 1) as i16 + pad_y)
        } else {
            (sw as i16 + pad_x, sh as i16 + pad_y)
        };

        let obj = &sim.objects[obj_idx];
        if (player_x - obj.x).abs() > iix {
            continue;
        }
        let by = if obj.spr_rt == 1 {
            obj.y
        } else {
            obj.y - iiy
        };
        if (player_y - by).abs() > iiy {
            continue;
        }
        if (128 - obj.z).abs() > 20 {
            continue;
        }

        let dmg = obj.stat.clamp(0, 7);
        let obj_no = obj.obj_no;
        if obj_no >= 300 {
            sim.objects[obj_idx].stat = 0;
        }

        if obj_no >= 500 {
            sim.copstat = 9;
            sim.push_sfx_center(7);
            match obj_no {
                505 => {
                    for w in 0..5usize {
                        sim.weapon_ammo[w] = (sim.weapon_ammo[w] + ENERGY_ADD[w]).min(999);
                    }
                }
                506 => {
                    sim.cops_energy = (sim.cops_energy + 15).min(21);
                }
                507 => {
                    sim.shield = 3;
                }
                500..=504 => {
                    let w = (obj_no - 500) as usize;
                    sim.weapon_ammo[w] = (sim.weapon_ammo[w] + ENERGY_ADD[w]).min(999);
                }
                _ => {}
            }
        } else {
            if sim.shield > 0 {
                sim.shield = (sim.shield - 1).max(0);
            } else {
                sim.cops_energy = (sim.cops_energy - dmg).max(0);
                if sim.play_style == PlayStyle::Arrange {
                    sim.cops_on = sim.cops_on.max(12);
                }
            }
            sim.copstat = 2;
            sim.push_sfx_center(8);
            sim.shake_impulse = sim.shake_impulse.max(5.5);
        }
    }
}
