use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use izmir_assets::bod::{EnMap, ObjectBank, STAGE_MAX_OBJ};
use izmir_assets::cops_bin::CopsDat;
use izmir_assets::text_data::parse_sintable;
use izmir_core::types::{
    CourseSpace, DamageTint, InputState, PlayStyle, RunState, SpriteBankId, SpriteDimLookup,
    StageFlag, BEAM_START, BULLET_START, COPSON, ENEMY_START, FLAME_START,
};
use izmir_core::{ReplayData, ReplayFrame, StageSim};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn read_asset(name: &str) -> Vec<u8> {
    fs::read(repo_root().join(name)).unwrap()
}

struct TestDims {
    cops: CopsDat,
    stage_tables: HashMap<u32, Vec<(u16, u16)>>,
}

impl TestDims {
    fn new(cops: CopsDat, bank: &ObjectBank) -> Self {
        let mut stage_tables = HashMap::new();
        for (off, sprites) in &bank.sprite_tables {
            stage_tables.insert(
                *off,
                sprites.iter().map(|s| (s.width, s.height)).collect(),
            );
        }
        Self { cops, stage_tables }
    }
}

impl SpriteDimLookup for TestDims {
    fn sprite_dims(&self, bank: SpriteBankId, frame: usize) -> Option<(u16, u16)> {
        let slice = match bank {
            SpriteBankId::StageTable(off) => {
                return self.stage_tables.get(&off)?.get(frame).copied()
            }
            SpriteBankId::Cops => &self.cops.cops,
            SpriteBankId::Ship => &self.cops.ship,
            SpriteBankId::Beam2 => &self.cops.beam2,
            SpriteBankId::Beam3 => &self.cops.beam3,
            SpriteBankId::Flm1 => &self.cops.flm1,
            SpriteBankId::Flm2 => &self.cops.flm2,
            SpriteBankId::Flm3 => &self.cops.flm3,
            SpriteBankId::Bullet1 => &self.cops.bullet1,
            SpriteBankId::Bullet2 => &self.cops.bullet2,
            SpriteBankId::Gcl => &self.cops.gcl,
            SpriteBankId::Valk => &self.cops.valk,
            SpriteBankId::BigF => &self.cops.bigf,
            SpriteBankId::Item1 => &self.cops.item1,
            SpriteBankId::Item2 => &self.cops.item2,
            SpriteBankId::Item3 => &self.cops.item3,
            SpriteBankId::Item4 => &self.cops.item4,
            SpriteBankId::Item5 => &self.cops.item5,
            SpriteBankId::Item6 => &self.cops.item6,
            SpriteBankId::Ien => &self.cops.ien,
            SpriteBankId::Isld => &self.cops.isld,
        };
        slice.get(frame).map(|s| (s.width, s.height))
    }
}

fn load_stage1() -> (StageSim, TestDims) {
    let cops = CopsDat::extract_from_izmir_bin(&read_asset("IZMIR.BIN")).unwrap();
    let sintable = parse_sintable(&String::from_utf8_lossy(&read_asset("SINTABLE.INC"))).unwrap();
    let obj_bank = ObjectBank::parse(read_asset("OBJECT1.BOD"), STAGE_MAX_OBJ[0]).unwrap();
    let enmap = EnMap::parse(&read_asset("ENMAP1.BOD")).unwrap();
    let dims = TestDims::new(cops, &obj_bank);
    let sim = StageSim::new(1, obj_bank, enmap, sintable);
    (sim, dims)
}

#[test]
fn simulate_all_seven_stages_and_bosses() {
    let cops = CopsDat::extract_from_izmir_bin(&read_asset("IZMIR.BIN")).unwrap();
    let sintable = parse_sintable(&String::from_utf8_lossy(&read_asset("SINTABLE.INC"))).unwrap();

    for stage in 1..=7u8 {
        let obj_fn = if stage < 7 {
            format!("OBJECT{stage}.BOD")
        } else {
            "NAMEOBJ.BOD".to_string()
        };
        let en_fn = format!("ENMAP{stage}.BOD");
        let obj_bank =
            ObjectBank::parse(read_asset(&obj_fn), STAGE_MAX_OBJ[(stage - 1) as usize]).unwrap();
        let enmap = EnMap::parse(&read_asset(&en_fn)).unwrap();
        let dims = TestDims::new(cops.clone(), &obj_bank);

        let mut sim = StageSim::new(stage, obj_bank, enmap, sintable);
        sim.godmode = true;
        let mut saw_active = false;
        let mut saw_billboard = false;

        for tick in 0..600 {
            if tick == 200 && stage < 7 {
                sim.spawn_boss_now();
            }
            let input = InputState {
                fire: tick % 5 == 0,
                weapon_next_edge: tick == 100 || tick == 250,
                left: (10..30).contains(&tick),
                right: (40..60).contains(&tick),
                ..Default::default()
            };
            sim.step(&input, &dims);
            if sim.active_object_count() > 0 {
                saw_active = true;
            }
            let bbs = sim.collect_billboards(&dims);
            if !bbs.is_empty() {
                saw_billboard = true;
            }
            for bb in &bbs {
                assert!(bb.w >= 2.0 && bb.h >= 2.0);
                assert!(dims.sprite_dims(bb.bank, bb.frame).is_some());
            }
        }

        assert!(saw_active, "stage {stage} never spawned objects");
        assert!(saw_billboard, "stage {stage} never projected billboards");
        assert_eq!(sim.stage_flag, StageFlag::Playing);
        if stage < 7 {
            assert!(sim.boss_on, "stage {stage} boss did not spawn");
        }
    }
}

#[test]
fn beam_destroys_enemy_awards_score_and_spawns_flame() {
    let (mut sim, dims) = load_stage1();
    sim.cops_on = 0;

    // Place a tank directly ahead of the player at z = 200
    sim.crea_stage_obj(0, sim.eye_x + sim.cops_x - 135);
    sim.objects[ENEMY_START + 19].z = 200;
    sim.objects[ENEMY_START + 19].y = sim.eye_y + sim.cops_y - 39;
    sim.objects[ENEMY_START + 19].course_space = CourseSpace::None;
    sim.objects[ENEMY_START + 19].dlz = 0;
    let sco = sim.objects[ENEMY_START + 19].sco as u32;

    // Place a strong player beam right on it
    let mut beam = sim.builtins.beam_template(1);
    beam.x = sim.objects[ENEMY_START + 19].x;
    beam.y = sim.objects[ENEMY_START + 19].y;
    beam.z = 200;
    sim.objects[BEAM_START] = beam;

    sim.step(&InputState::default(), &dims);

    assert!(sim.objects[ENEMY_START + 19].stat <= 0);
    assert_eq!(sim.objects[BEAM_START].stat, 0);
    assert_eq!(sim.score, sco << 4);
    assert!(sim.objects[FLAME_START..FLAME_START + 5]
        .iter()
        .any(|f| f.stat > 0));
}

#[test]
fn player_invincibility_shield_damage_and_death() {
    let (mut sim, dims) = load_stage1();
    assert_eq!(sim.cops_on, COPSON);

    let px = sim.eye_x + sim.cops_x - 136;
    let py = sim.eye_y + sim.cops_y - 29;

    // Bullet at player position should NOT hurt while cops_on > 0
    let mut b = sim.builtins.bullet_template(1);
    b.x = px;
    b.y = py;
    b.z = 128;
    sim.objects[BULLET_START] = b.clone();
    sim.step(&InputState::default(), &dims);
    assert_eq!(sim.cops_energy, 15);

    // Expire invincibility, enable shield, take 1 hit -> shield absorbs
    sim.cops_on = 0;
    sim.shield = 2;
    sim.objects[BULLET_START] = b.clone();
    sim.step(&InputState::default(), &dims);
    assert_eq!(sim.shield, 1);
    assert_eq!(sim.cops_energy, 15);
    assert_eq!(sim.active_tint(), DamageTint::Red);

    // Drain shield and energy down to death
    sim.shield = 0;
    sim.cops_energy = 2;
    sim.objects[BULLET_START] = b;
    sim.step(&InputState::default(), &dims);
    assert_eq!(sim.cops_energy, 0);
    assert_eq!(sim.stage_flag, StageFlag::Dead);
    assert!(sim.is_stage_finished());
}

#[test]
fn item_pickups_update_ammo_energy_shield_and_tint() {
    let (mut sim, dims) = load_stage1();
    sim.cops_on = 0;
    sim.cops_energy = 5;

    let px = sim.eye_x + sim.cops_x - 136;
    let py = sim.eye_y + sim.cops_y - 29;

    // Pickup 506 (energy +15)
    let mut i_en = sim.builtins.item_template(6);
    i_en.x = px;
    i_en.y = py;
    i_en.z = 128;
    i_en.course_space = CourseSpace::None;
    i_en.spr_rt = 1;
    sim.objects[ENEMY_START] = i_en;

    // Pickup 507 (shield = 3)
    let mut i_sh = sim.builtins.item_template(7);
    i_sh.x = px;
    i_sh.y = py;
    i_sh.z = 128;
    i_sh.course_space = CourseSpace::None;
    i_sh.spr_rt = 1;
    sim.objects[ENEMY_START + 1] = i_sh;

    // Pickup 505 (all weapon rounds)
    let mut i_all = sim.builtins.item_template(5);
    i_all.x = px;
    i_all.y = py;
    i_all.z = 128;
    i_all.course_space = CourseSpace::None;
    i_all.spr_rt = 1;
    sim.objects[ENEMY_START + 2] = i_all;

    sim.step(&InputState::default(), &dims);

    assert_eq!(sim.cops_energy, 20);
    assert_eq!(sim.shield, 3);
    assert_eq!(sim.weapon_ammo[2], 150);
    assert_eq!(sim.weapon_ammo[3], 100);
    assert_eq!(sim.weapon_ammo[4], 30);
    assert_eq!(sim.active_tint(), DamageTint::Blue);
}

#[test]
fn boss_defeat_triggers_clear_delay_and_50k_bonus() {
    let (mut sim, dims) = load_stage1();
    sim.godmode = true;
    sim.spawn_boss_now();
    assert!(sim.boss_on);

    // Step until boss reaches active combat phase, then reduce HP below 4500 (5000 - 500)
    for _ in 0..40 {
        sim.step(&InputState::default(), &dims);
    }
    let boss_slot = (ENEMY_START..ENEMY_START + 20)
        .find(|&i| sim.objects[i].obj_no == sim.max_obj && sim.objects[i].stat > 0)
        .expect("boss active");
    sim.objects[boss_slot].stat = 4400;

    // Run until bosskill script hits opcode 209 (StageFlag::Clear) and end_delay finishes
    for _ in 0..160 {
        sim.step(&InputState::default(), &dims);
        if sim.is_stage_finished() {
            break;
        }
    }

    assert_eq!(sim.stage_flag, StageFlag::Clear);
    assert!(sim.is_stage_finished());
    let exported = sim.export_run_state();
    assert_eq!(exported.score, sim.score + 50_000);
}

#[test]
fn remaster_interpolation_spatial_sfx_boss_hp_and_shake() {
    let (mut sim, dims) = load_stage1();
    sim.cops_on = 0;

    // 1. Eye and billboard interpolation mid-tick
    sim.step(&InputState::default(), &dims);
    let (ix, iy, iz, _) = sim.interpolated_eye(0.5);
    assert!((iz - (sim.eye_z as f32 - 8.0)).abs() < 1.5);
    assert_eq!(ix, sim.eye_x as f32);
    assert_eq!(iy, sim.eye_y as f32);
    let bbs = sim.collect_billboards_interpolated(&dims, 0.5);
    for bb in &bbs {
        assert!(bb.x.is_finite() && bb.y.is_finite() && bb.w > 0.0 && bb.h > 0.0);
    }

    // 2. Spatial SFX panning & distance attenuation
    sim.drain_sfx_events();
    sim.cops_x = 12; // far left
    sim.frames = 0; // increments to 1 (odd) -> fires beam
    sim.step(&InputState { fire: true, ..Default::default() }, &dims);
    let left_ev = sim.drain_sfx_events();
    assert!(left_ev.iter().any(|e| e.id == 0 && e.pan < -0.1));

    sim.cops_x = 260; // far right
    sim.frames = 2; // increments to 3 (odd) -> fires beam
    sim.step(&InputState { fire: true, ..Default::default() }, &dims);
    let right_ev = sim.drain_sfx_events();
    assert!(right_ev.iter().any(|e| e.id == 0 && e.pan > 0.1));

    // 3. Boss HP tracking & player damage shake
    sim.spawn_boss_now();
    let (hp0, max_hp0) = sim.boss_hp().expect("boss hp available");
    assert_eq!(hp0, max_hp0);
    assert!(max_hp0 > 100);

    let px = sim.eye_x + sim.cops_x - 136;
    let py = sim.eye_y + sim.cops_y - 29;
    let mut b = sim.builtins.bullet_template(1);
    b.x = px;
    b.y = py;
    b.z = 128;
    sim.objects[BULLET_START] = b;
    sim.step(&InputState::default(), &dims);
    assert!(sim.take_shake_impulse() > 0.0);
}

#[test]
fn arrange_boss_rush_analog_and_replay_determinism() {
    let cops = CopsDat::extract_from_izmir_bin(&read_asset("IZMIR.BIN")).unwrap();
    let sintable = parse_sintable(&String::from_utf8_lossy(&read_asset("SINTABLE.INC"))).unwrap();
    let obj_bank = ObjectBank::parse(read_asset("OBJECT1.BOD"), STAGE_MAX_OBJ[0]).unwrap();
    let enmap = EnMap::parse(&read_asset("ENMAP1.BOD")).unwrap();
    let dims = TestDims::new(cops, &obj_bank);

    // 1. Arrange mode starting buffs & invulnerability on unshielded damage
    let arrange_run = RunState {
        stage_no: 1,
        play_style: PlayStyle::Arrange,
        ..RunState::default()
    };
    let mut sim_arr = StageSim::from_run_state(&arrange_run, obj_bank.clone(), enmap.clone(), sintable);
    assert_eq!(sim_arr.cops_energy, 21);
    assert_eq!(sim_arr.shield, 1);
    sim_arr.cops_on = 0;
    sim_arr.shield = 0;
    let px = sim_arr.eye_x + sim_arr.cops_x - 136;
    let py = sim_arr.eye_y + sim_arr.cops_y - 29;
    let mut b = sim_arr.builtins.bullet_template(1);
    b.x = px;
    b.y = py;
    b.z = 128;
    sim_arr.objects[BULLET_START] = b;
    sim_arr.step(&InputState::default(), &dims);
    assert_eq!(sim_arr.cops_on, 11);

    // 2. Boss Rush spawns Stage 1 boss immediately
    let rush_run = RunState {
        stage_no: 1,
        boss_rush: true,
        ..RunState::default()
    };
    let sim_rush = StageSim::from_run_state(&rush_run, obj_bank.clone(), enmap.clone(), sintable);
    assert!(sim_rush.boss_on);
    assert!(sim_rush.boss_hp().is_some());

    // 3. Analog input + replay serialization determinism
    let init_run = RunState {
        stage_no: 1,
        play_style: PlayStyle::Arrange,
        ..RunState::default()
    };
    let mut sim_rec = StageSim::from_run_state(&init_run, obj_bank.clone(), enmap.clone(), sintable);
    let mut replay = ReplayData {
        stage_no: 1,
        play_style: PlayStyle::Arrange,
        boss_rush: false,
        initial_run: init_run,
        frames: Vec::new(),
    };

    for tick in 0..120i32 {
        let input = InputState {
            fire: tick % 3 != 0,
            weapon_next_edge: tick == 40,
            move_x: (((tick * 7) % 160) - 80) as i8,
            move_y: (((tick * 5) % 140) - 70) as i8,
            ..Default::default()
        };
        replay.frames.push(ReplayFrame::from_input(&input));
        sim_rec.step(&input, &dims);
    }

    let bytes = replay.to_bytes();
    let parsed = ReplayData::from_bytes(&bytes).expect("valid replay bytes");
    assert_eq!(parsed.frames.len(), 120);

    let mut sim_play = StageSim::from_run_state(&parsed.initial_run, obj_bank, enmap, sintable);
    for frame in &parsed.frames {
        sim_play.step(&frame.to_input(), &dims);
    }

    assert_eq!(sim_play.score, sim_rec.score);
    assert_eq!(sim_play.eye_x, sim_rec.eye_x);
    assert_eq!(sim_play.eye_y, sim_rec.eye_y);
    assert_eq!(sim_play.eye_z, sim_rec.eye_z);
    assert_eq!(sim_play.cops_x, sim_rec.cops_x);
    assert_eq!(sim_play.cops_y, sim_rec.cops_y);
    assert_eq!(sim_play.cops_energy, sim_rec.cops_energy);
    assert_eq!(sim_play.weapon, sim_rec.weapon);
    assert_eq!(sim_play.active_object_count(), sim_rec.active_object_count());
}
