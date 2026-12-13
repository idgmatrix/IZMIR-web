use crate::types::{CourseSpace, GameObject, SpriteBankId};

pub struct BuiltinCourses {
    pub data: Vec<u8>,
    pub beam_course: u32,
    pub valk_course: u32,
    pub gcl_course: u32,
    pub bigf_course: u32,
    pub ship_course: u32,
    pub item_course: u32,
}

impl BuiltinCourses {
    pub fn build() -> Self {
        let mut b = Builder::default();

        // beam_course
        let beam_course = b.here();
        b.words(&[202, 257, 202, 259, 202, 260, 202, 261, 202, 262, 230]);
        b.u32(beam_course);

        // valk_course
        let valk_course = b.here();
        b.words(&[
            0, 0, 0, 50, 1, 5, 5, 50, 2, 10, 10, 50, 3, 5, 5, 50, 0, 0, 0, 50, 1, -5, -5, 50, 2,
            -10, -10, 50, 3, -5, -5, 50, 230,
        ]);
        b.u32(valk_course);

        // gcl_course
        let gcl_course = b.here();
        b.words(&[0, 0, 0, 45, 1, 0, 5, 40, 2, 0, 10, 35, 1, 0, 15, 30]);
        let ddown = b.here();
        b.words(&[2, 0, 20, 20, 231, 0]);
        let gcl_p1 = b.patch_slot();
        let gcl_p2 = b.patch_slot();
        let gcl_p3 = b.patch_slot();
        let conti1 = b.here();
        b.words(&[203, 0]);
        let conti2 = b.here();
        b.words(&[1, 0, 0, 30, 202, 3, 202, 4, 202, 5, 202, 6, 202, 7, 202, 8]);
        for _ in 0..6 {
            b.words(&[3, 0, 0, 45, 202, 4, 202, 5, 202, 6, 202, 7, 202, 8]);
        }
        b.words(&[-1]);
        b.patch(gcl_p1, ddown);
        b.patch(gcl_p2, conti2);
        b.patch(gcl_p3, conti1);

        // bigf_course
        let bigf_course = b.here();
        b.words(&[0, 0, 0, 50, 202, 1, 202, 2, 202, 3, 202, 4, 232, 500]);
        let bf_p1 = b.patch_slot();
        let bf_p2 = b.patch_slot();
        let bf_p3 = b.patch_slot();
        let bloom = b.here();
        for sp in 5..=16 {
            b.words(&[202, sp]);
        }
        b.words(&[-1]);
        b.patch(bf_p1, bigf_course);
        b.patch(bf_p2, bigf_course);
        b.patch(bf_p3, bloom);

        // ship_course
        let ship_course = b.here();
        b.words(&[
            0, 0, 0, 60, 0, 0, 0, 60, 200, 6, 0, 0, 0, 60, 0, 0, 0, 60, 0, 0, 0, 60, 1, 0, 5, 60,
            1, 0, 5, 60, 1, 0, 10, 60, 1, 0, 10, 60, 1, 0, 10, 60, 2, 0, 10, 60,
        ]);
        let rept = b.here();
        b.words(&[2, 0, 0, 60, 232, 1200]);
        let sh_p1 = b.patch_slot();
        let sh_p2 = b.patch_slot();
        let sh_p3 = b.patch_slot();
        let itemgo = b.here();
        b.words(&[
            2, 0, 0, 60, 206, 6, 2, 0, 0, 60, 2, 0, 0, 60, 2, 0, 0, 60, 206, 7, 2, 0, 0, 60, 2, 0,
            0, 60, 2, 0, 0, 60, -1,
        ]);
        b.patch(sh_p1, rept);
        b.patch(sh_p2, itemgo);
        b.patch(sh_p3, itemgo);

        // item_course
        let item_course = b.here();
        b.words(&[0, 0, 15, 0, 202, 1, 202, 2, 231, 0]);
        let it_p1 = b.patch_slot();
        let it_p2 = b.patch_slot();
        let it_p3 = b.patch_slot();
        let icont1 = b.here();
        b.words(&[203, 0]);
        let icont2 = b.here();
        b.words(&[0, 0, 0, 0, 202, 1, 202, 2, 230]);
        b.u32(icont2);
        b.patch(it_p1, item_course);
        b.patch(it_p2, icont2);
        b.patch(it_p3, icont1);

        Self {
            data: b.data,
            beam_course,
            valk_course,
            gcl_course,
            bigf_course,
            ship_course,
            item_course,
        }
    }

    pub fn beam_template(&self, weapon: usize) -> GameObject {
        match weapon {
            0 => GameObject {
                obj_no: 100,
                z_clip: 800,
                stat: 1,
                sfactor: 0,
                spr_bank: SpriteBankId::Beam3,
                course_space: CourseSpace::Builtin,
                course_pc: self.beam_course,
                spr_rt: 1,
                ..Default::default()
            },
            1 => GameObject {
                obj_no: 101,
                z_clip: 800,
                stat: 2,
                sfactor: 0,
                spr_bank: SpriteBankId::Beam2,
                course_space: CourseSpace::Builtin,
                course_pc: self.beam_course,
                spr_rt: 1,
                ..Default::default()
            },
            2 => GameObject {
                obj_no: 102,
                z_clip: 800,
                stat: 3,
                sfactor: 64,
                spr_bank: SpriteBankId::Gcl,
                course_space: CourseSpace::Builtin,
                course_pc: self.gcl_course,
                spr_rt: 0,
                ..Default::default()
            },
            3 => GameObject {
                obj_no: 103,
                z_clip: 700,
                stat: 2,
                sfactor: 64,
                spr_bank: SpriteBankId::Valk,
                course_space: CourseSpace::Builtin,
                course_pc: self.valk_course,
                spr_rt: 0,
                ..Default::default()
            },
            _ => GameObject {
                obj_no: 104,
                z_clip: 800,
                stat: 4,
                sfactor: 64,
                spr_bank: SpriteBankId::BigF,
                course_space: CourseSpace::Builtin,
                course_pc: self.bigf_course,
                spr_rt: 1,
                ..Default::default()
            },
        }
    }

    pub fn flame_template(&self, flame_type: usize) -> GameObject {
        let (obj_no, spr_bank) = match flame_type {
            0 => (200, SpriteBankId::Flm1),
            1 => (201, SpriteBankId::Flm2),
            _ => (202, SpriteBankId::Flm3),
        };
        GameObject {
            obj_no,
            z_clip: 2500,
            stat: 1,
            sfactor: 128,
            spr_bank,
            course_space: CourseSpace::None,
            course_pc: 0,
            spr_rt: 1,
            ..Default::default()
        }
    }

    pub fn bullet_template(&self, bullet_type: usize) -> GameObject {
        let (obj_no, stat, spr_bank) = if bullet_type == 0 {
            (300, 1, SpriteBankId::Bullet1)
        } else {
            (301, 2, SpriteBankId::Bullet2)
        };
        GameObject {
            obj_no,
            z_clip: 1000,
            stat,
            sfactor: 64,
            spr_bank,
            course_space: CourseSpace::None,
            course_pc: 0,
            spr_rt: 1,
            ..Default::default()
        }
    }

    pub fn ship_template(&self) -> GameObject {
        GameObject {
            obj_no: 400,
            x: 0,
            y: -400,
            z: 150,
            z_clip: 2500,
            stat: 2,
            sfactor: 128,
            spr_bank: SpriteBankId::Ship,
            course_space: CourseSpace::Builtin,
            course_pc: self.ship_course,
            spr_rt: 1,
            ..Default::default()
        }
    }

    pub fn item_template(&self, item_idx: usize) -> GameObject {
        // Matches item_type in IZIZ.ASM lines 483-490 (502->item4, 503->item3)
        let (obj_no, spr_bank) = match item_idx {
            0 => (500, SpriteBankId::Item1),
            1 => (501, SpriteBankId::Item2),
            2 => (502, SpriteBankId::Item4),
            3 => (503, SpriteBankId::Item3),
            4 => (504, SpriteBankId::Item5),
            5 => (505, SpriteBankId::Item6),
            6 => (506, SpriteBankId::Ien),
            _ => (507, SpriteBankId::Isld),
        };
        GameObject {
            obj_no,
            z_clip: 2500,
            stat: 1,
            sfactor: 64,
            spr_bank,
            course_space: CourseSpace::Builtin,
            course_pc: self.item_course,
            spr_rt: 0,
            ..Default::default()
        }
    }
}

#[derive(Default)]
struct Builder {
    data: Vec<u8>,
}

impl Builder {
    fn here(&self) -> u32 {
        self.data.len() as u32
    }

    fn words(&mut self, ws: &[i16]) {
        for &w in ws {
            self.data.extend_from_slice(&w.to_le_bytes());
        }
    }

    fn u32(&mut self, v: u32) {
        self.data.extend_from_slice(&v.to_le_bytes());
    }

    fn patch_slot(&mut self) -> usize {
        let pos = self.data.len();
        self.data.extend_from_slice(&0u32.to_le_bytes());
        pos
    }

    fn patch(&mut self, slot: usize, target: u32) {
        self.data[slot..slot + 4].copy_from_slice(&target.to_le_bytes());
    }
}
