use crate::stage_sim::StageSim;
use crate::types::{CourseSpace, StageFlag, BEAMNO, ENEMYNO};

pub fn run_courses(sim: &mut StageSim) {
    for idx in (0..(BEAMNO + ENEMYNO)).rev() {
        if sim.objects[idx].stat <= 0 {
            continue;
        }
        step_object_course(sim, idx);
    }
}

fn step_object_course(sim: &mut StageSim, idx: usize) {
    for _ in 0..64 {
        let space = sim.objects[idx].course_space;
        let pc = sim.objects[idx].course_pc as usize;
        if space == CourseSpace::None {
            return;
        }
        let buf: &[u8] = match space {
            CourseSpace::StageBod => &sim.object_bank.raw_data,
            CourseSpace::Builtin => &sim.builtins.data,
            CourseSpace::None => return,
        };
        if pc + 2 > buf.len() {
            sim.objects[idx].course_space = CourseSpace::None;
            return;
        }
        let op = read_i16(buf, pc);
        if op == -1 {
            sim.objects[idx].course_space = CourseSpace::None;
            return;
        }

        // Normal sprite/velocity frame: op < 200 or op >= 256 (mirror bit)
        if !(200..256).contains(&op) {
            if pc + 8 > buf.len() {
                sim.objects[idx].course_space = CourseSpace::None;
                return;
            }
            let dlx = read_i16(buf, pc + 2);
            let dly = read_i16(buf, pc + 4);
            let dlz = read_i16(buf, pc + 6);
            let obj = &mut sim.objects[idx];
            obj.spr_no = op as u16 as u32;
            obj.dlx = dlx;
            obj.dly = dly;
            obj.dlz = dlz;
            obj.course_pc = (pc + 8) as u32;
            return;
        }

        match op {
            // 200: SFX [200, sfx_no]
            200 => {
                let sfx = read_u16(buf, pc + 2);
                sim.push_sfx_world(sfx, sim.objects[idx].x, sim.objects[idx].z);
                sim.objects[idx].course_pc = (pc + 4) as u32;
            }
            // 201: fire aimed bullet [201, bullet_type, blx, bly]
            201 => {
                let btype = usize::from(read_u16(buf, pc + 2));
                let blx = read_i16(buf, pc + 4);
                let bly = read_i16(buf, pc + 6);
                sim.crea_bullet(btype, idx, blx, bly);
                sim.objects[idx].course_pc = (pc + 8) as u32;
            }
            // 202: sprite no change [202, no] (yields)
            202 => {
                let spr_no = u32::from(read_u16(buf, pc + 2));
                sim.objects[idx].spr_no = spr_no;
                sim.objects[idx].course_pc = (pc + 4) as u32;
                return;
            }
            // 203: set Y [203, y]
            203 => {
                let y = read_i16(buf, pc + 2);
                sim.objects[idx].y = y;
                sim.objects[idx].course_pc = (pc + 4) as u32;
            }
            // 204: set interaction [204, interaction]
            204 => {
                let inter = read_i16(buf, pc + 2);
                sim.objects[idx].interaction = inter;
                sim.objects[idx].course_pc = (pc + 4) as u32;
            }
            // 205: crea flame [205, flame_type, flmx, flmy]
            205 => {
                let ftype = usize::from(read_u16(buf, pc + 2));
                let flmx = read_i16(buf, pc + 4);
                let flmy = read_i16(buf, pc + 6);
                sim.crea_flm0(ftype, idx, flmx, flmy);
                sim.objects[idx].course_pc = (pc + 8) as u32;
            }
            // 206: crea random item [206, item_type_unused]
            206 => {
                let item_idx = usize::from(sim.rand(8));
                sim.crea_item(item_idx, idx);
                sim.objects[idx].course_pc = (pc + 4) as u32;
            }
            // 209: BOSS self destruct & stage clear
            209 => {
                sim.objects[idx].stat = 0;
                sim.stage_flag = StageFlag::Clear;
                return;
            }
            // 210: speed change [210, dlx, dly, dlz] (yields)
            210 => {
                let dlx = read_i16(buf, pc + 2);
                let dly = read_i16(buf, pc + 4);
                let dlz = read_i16(buf, pc + 6);
                let obj = &mut sim.objects[idx];
                obj.dlx = dlx;
                obj.dly = dly;
                obj.dlz = dlz;
                obj.course_pc = (pc + 8) as u32;
                return;
            }
            // 230: _GOTO [230, target_u32]
            230 => {
                let target = read_u32(buf, pc + 2);
                sim.objects[idx].course_pc = target;
            }
            // 231: Y check [231, y_cmp, addr_lt, addr_eq, addr_gt]
            231 => {
                let cmp_val = read_i16(buf, pc + 2);
                let target = select_branch(buf, pc + 4, sim.objects[idx].y.cmp(&cmp_val));
                sim.objects[idx].course_pc = target;
            }
            // 232: Z check [232, z_cmp, addr_lt, addr_eq, addr_gt]
            232 => {
                let cmp_val = read_i16(buf, pc + 2);
                let target = select_branch(buf, pc + 4, sim.objects[idx].z.cmp(&cmp_val));
                sim.objects[idx].course_pc = target;
            }
            // 233: stat check [233, stat_cmp, addr_lt, addr_eq, addr_gt]
            233 => {
                let cmp_val = i32::from(read_u16(buf, pc + 2));
                let target = select_branch(buf, pc + 4, sim.objects[idx].stat.cmp(&cmp_val));
                sim.objects[idx].course_pc = target;
            }
            // 234: COPS X check [234, range, addr_lt, addr_eq, addr_gt]
            234 => {
                let range = read_i16(buf, pc + 2);
                let dx = sim.cops_x.wrapping_add(sim.eye_x).wrapping_sub(140)
                    .wrapping_sub(sim.objects[idx].x);
                let ord = if dx > range {
                    std::cmp::Ordering::Greater
                } else if dx >= -range {
                    std::cmp::Ordering::Equal
                } else {
                    std::cmp::Ordering::Less
                };
                sim.objects[idx].course_pc = select_branch(buf, pc + 4, ord);
            }
            // 235: COPS Y check [235, range, addr_lt, addr_eq, addr_gt]
            235 => {
                let range = read_i16(buf, pc + 2);
                let dy = sim.cops_y.wrapping_add(sim.eye_y)
                    .wrapping_sub(sim.objects[idx].y);
                let ord = if dy > range {
                    std::cmp::Ordering::Greater
                } else if dy >= -range {
                    std::cmp::Ordering::Equal
                } else {
                    std::cmp::Ordering::Less
                };
                sim.objects[idx].course_pc = select_branch(buf, pc + 4, ord);
            }
            _ => {
                sim.objects[idx].course_space = CourseSpace::None;
                return;
            }
        }
    }
}

fn select_branch(buf: &[u8], base: usize, ord: std::cmp::Ordering) -> u32 {
    match ord {
        std::cmp::Ordering::Less => read_u32(buf, base),
        std::cmp::Ordering::Equal => read_u32(buf, base + 4),
        std::cmp::Ordering::Greater => read_u32(buf, base + 8),
    }
}

fn read_u16(buf: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([buf[off], buf[off + 1]])
}

fn read_i16(buf: &[u8], off: usize) -> i16 {
    read_u16(buf, off) as i16
}

fn read_u32(buf: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}
