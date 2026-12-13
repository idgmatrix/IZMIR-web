use std::fs;
use std::path::{Path, PathBuf};

use izmir_assets::bnk::BnkBank;
use izmir_assets::bod::{BackPic, EnMap, ObjectBank, TexMap, STAGE_MAX_OBJ};
use izmir_assets::cfg::{ConfigDat, IzmirCfg};
use izmir_assets::cops_bin::CopsDat;
use izmir_assets::fli::FliAnimation;
use izmir_assets::lzexe::{decompress as lzexe_decompress, validate_smf};
use izmir_assets::mrv::MrvSound;
use izmir_assets::palette::{Palette, PaletteTint};
use izmir_assets::pcx::PcxImage;
use izmir_assets::text_data::{
    parse_gamma_lut, parse_pass_table, parse_sintable, parse_syspal, parse_syspal_full,
    parse_tasm_sprite,
};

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
    let path = repo_root().join(name);
    fs::read(&path).unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()))
}

fn read_asset_text(name: &str) -> String {
    String::from_utf8_lossy(&read_asset(name)).into_owned()
}

#[test]
fn verify_cops_dat_extraction_and_pack_roundtrip() {
    let bin = read_asset("IZMIR.BIN");
    let cops = CopsDat::extract_from_izmir_bin(&bin).expect("extract cops_dat");

    assert_eq!(cops.cops.len(), 33);
    assert_eq!((cops.cops[0].width, cops.cops[0].height), (48, 47));
    assert_eq!(cops.ship.len(), 3);
    assert_eq!(cops.beam2.len(), 7);
    assert_eq!(cops.beam3.len(), 7);
    assert_eq!(cops.flm1.len(), 10);
    assert_eq!(cops.flm2.len(), 13);
    assert_eq!(cops.flm3.len(), 5);
    assert_eq!(cops.bullet1.len(), 3);
    assert_eq!(cops.bullet2.len(), 2);
    assert_eq!(cops.gcl.len(), 9);
    assert_eq!(cops.valk.len(), 4);
    assert_eq!(cops.bigf.len(), 17);
    assert_eq!(cops.wnumber.len(), 10);
    assert_eq!(cops.snumber.len(), 10);
    assert_eq!((cops.panback.width, cops.panback.height), (38, 16));
    assert_eq!((cops.wnumback.width, cops.wnumback.height), (20, 8));
    assert_eq!((cops.snumback.width, cops.snumback.height), (47, 5));
    assert_eq!((cops.player_no.width, cops.player_no.height), (6, 4));
    assert_eq!(cops.total_sprite_count(), 161);

    let pack = cops.to_pack_bytes();
    let unpacked = CopsDat::from_pack_bytes(&pack).expect("unpack IZCP");
    assert_eq!(cops, unpacked);
}

#[test]
fn verify_all_seven_stages() {
    let syspal = parse_syspal(&read_asset_text("SYSPAL.INC")).expect("SYSPAL.INC");
    let expected_tiles = [15, 3, 23, 23, 23, 23, 12];

    for stage in 1..=7usize {
        let (tex_fn, obj_fn, pal_fn) = if stage < 7 {
            (
                format!("TEXMAP{stage}.BOD"),
                format!("OBJECT{stage}.BOD"),
                format!("ST{stage}.PAL"),
            )
        } else {
            (
                "ENDMAP.BOD".to_string(),
                "NAMEOBJ.BOD".to_string(),
                "END.PAL".to_string(),
            )
        };
        let en_fn = format!("ENMAP{stage}.BOD");
        let back_fn = format!("BACK{stage}.BOD");

        let tex = TexMap::parse(&read_asset(&tex_fn)).expect(&tex_fn);
        assert_eq!(tex.tiles.len(), expected_tiles[stage - 1]);
        assert_eq!(tex.tile_map.len(), 16 * 128);

        let back = BackPic::parse(&read_asset(&back_fn)).expect(&back_fn);
        assert_eq!((back.width, back.height), (320, 55));

        let en = EnMap::parse(&read_asset(&en_fn)).expect(&en_fn);
        assert!(en.grid.iter().any(|&v| v != 0));

        let obj = ObjectBank::parse(read_asset(&obj_fn), STAGE_MAX_OBJ[stage - 1]).expect(&obj_fn);
        assert_eq!(obj.objects.len(), STAGE_MAX_OBJ[stage - 1]);
        assert!(!obj.sprite_tables.is_empty());

        let mut pal = Palette::parse_vga6(&read_asset(&pal_fn)).expect(&pal_fn);
        pal.apply_syspal(&syspal);
        assert_eq!(pal.rgb6[..76], syspal);
    }
}

#[test]
fn verify_pcx_and_headerless_grp_equivalence() {
    let menu_pcx = PcxImage::parse(&read_asset("MENU.PCX")).expect("MENU.PCX");
    let menu_grp = PcxImage::parse(&read_asset("MENU.GRP")).expect("MENU.GRP");
    assert_eq!(menu_pcx, menu_grp);

    let help_pcx = PcxImage::parse(&read_asset("HELP.PCX")).expect("HELP.PCX");
    let help_grp = PcxImage::parse(&read_asset("HELP.GRP")).expect("HELP.GRP");
    assert_eq!(help_pcx, help_grp);

    let helpe_pcx = PcxImage::parse(&read_asset("HELPE.PCX")).expect("HELPE.PCX");
    let helpe_grp = PcxImage::parse(&read_asset("HELPE.GRP")).expect("HELPE.GRP");
    assert_eq!(helpe_pcx, helpe_grp);

    for name in ["MENUITEM.PCX", "MENU-TXT.PCX"] {
        let img = PcxImage::parse(&read_asset(name)).expect(name);
        assert_eq!((img.width, img.height), (320, 200));
        assert_eq!(img.pixels.len(), 64_000);
    }
}

#[test]
fn verify_all_19_fli_animations() {
    let fli_files = [
        "MIRE.GRP", "MIR.GRP", "A1.GRP", "A2.GRP", "A3.GRP", "A4.GRP", "A5.GRP", "A6.GRP",
        "A7.GRP", "A8.GRP", "C01.GRP", "NEW1.GRP", "NEW2.GRP", "NEW3.GRP", "NEW4.GRP", "NEW5.GRP",
        "NEW6.GRP", "E1.GRP", "EXIT.GRP",
    ];
    for name in fli_files {
        let anim = FliAnimation::parse(read_asset(name)).expect(name);
        assert_eq!((anim.header.width, anim.header.height), (320, 200));
        let mut dec = anim.decoder();
        let mut count = 0u16;
        while dec.next_frame().unwrap_or_else(|e| panic!("{name}: {e}")) {
            count += 1;
        }
        assert_eq!(count, anim.header.frames, "{name} frame count mismatch");
    }
}

#[test]
fn verify_all_audio_assets() {
    let bnk = BnkBank::parse(&read_asset("MIRINAE.BNK")).expect("MIRINAE.BNK");
    assert_eq!(bnk.instruments.len(), 120);

    let stems = [
        "PROL", "MENU", "OVER", "END", "STAF", "S1", "S2", "S3", "S4", "S5", "S6",
    ];
    for stem in stems {
        let adlib_name = format!("A-I-{stem}.MUE");
        let adlib_mid = lzexe_decompress(&read_asset(&adlib_name)).expect(&adlib_name);
        let adlib_info = validate_smf(&adlib_mid).expect(&adlib_name);
        assert!(adlib_info.track_count > 0);
        for &(ch, prog) in &adlib_info.programs {
            assert!(
                usize::from(prog) < bnk.instruments.len(),
                "{adlib_name} ch {ch} program {prog} out of BNK bounds"
            );
        }

        let gm_name = format!("S-I-{stem}.MUE");
        let gm_mid = lzexe_decompress(&read_asset(&gm_name)).expect(&gm_name);
        let gm_info = validate_smf(&gm_mid).expect(&gm_name);
        assert!(gm_info.track_count > 0);
    }

    let mrv_files = [
        "IZBEAM1.MRV",
        "IZBOMB2.MRV",
        "IZ01.MRV",
        "IZ02.MRV",
        "IZ03.MRV",
        "IZ04.MRV",
        "IZ05.MRV",
        "IZ06.MRV",
        "IZ07.MRV",
        "IZ08.MRV",
        "IZ09.MRV",
        "IZ10.MRV",
        "IZ11.MRV",
    ];
    for name in mrv_files {
        let mrv = MrvSound::parse(read_asset(name)).expect(name);
        let samples = mrv.to_f32_centered();
        assert_eq!(samples.len(), mrv.raw_u8.len());
    }
}

#[test]
fn verify_text_data_and_configs() {
    let pannel = parse_tasm_sprite(&read_asset_text("PANNEL.INC")).expect("PANNEL.INC");
    assert_eq!((pannel.width, pannel.height), (320, 50));

    let full_pal = parse_syspal_full(&read_asset_text("SYSPAL.INC")).expect("SYSPAL full");
    let gamma11 = parse_gamma_lut(&read_asset_text("GAMMA11.DAT")).expect("GAMMA11.DAT");
    for g in ["GAMMA12.DAT", "GAMMA13.DAT", "GAMMA14.DAT", "GAMMA15.DAT"] {
        let _ = parse_gamma_lut(&read_asset_text(g)).expect(g);
    }
    let rgba_normal = full_pal.to_rgba8(Some(&gamma11), PaletteTint::Normal);
    let rgba_red = full_pal.to_rgba8(None, PaletteTint::RedOnly);
    let rgba_blue = full_pal.to_rgba8(None, PaletteTint::BlueOnly);
    assert_eq!(rgba_normal[0][3], 255);
    assert_eq!((rgba_red[1][1], rgba_red[1][2]), (0, 0));
    assert_eq!((rgba_blue[1][0], rgba_blue[1][1]), (0, 0));

    let sin_tbl = parse_sintable(&read_asset_text("SINTABLE.INC")).expect("SINTABLE.INC");
    assert_eq!(sin_tbl[0], 0);
    assert_eq!(sin_tbl[64], 32767);
    assert_eq!(sin_tbl[128], 0);
    assert_eq!(sin_tbl[192], -32767);

    let pass = parse_pass_table(&read_asset_text("PASS.INC")).expect("PASS.INC");
    assert_eq!(pass[0], [0, 28, 12, 0]);
    assert_eq!(pass[19], [30, 12, 20, 0]);

    for (fn_name, dims) in [
        ("ENBAR.SPR", (4, 7)),
        ("ENBAR0.SPR", (4, 7)),
        ("SLDBAR.SPR", (27, 4)),
        ("SLDBAR0.SPR", (27, 4)),
        ("PLY0.SPR", (4, 4)),
        ("PLY1.SPR", (4, 4)),
    ] {
        let s = parse_tasm_sprite(&read_asset_text(fn_name)).expect(fn_name);
        assert_eq!((s.width, s.height), dims, "{fn_name}");
    }

    let cfg_dat = ConfigDat::parse(&read_asset("CONFIG.DAT")).expect("CONFIG.DAT");
    assert_eq!(cfg_dat.sound, 3);
    let iz_cfg = IzmirCfg::parse(&read_asset("IZMIR.CFG")).expect("IZMIR.CFG");
    assert_eq!(iz_cfg.delay_time, 2);
}
