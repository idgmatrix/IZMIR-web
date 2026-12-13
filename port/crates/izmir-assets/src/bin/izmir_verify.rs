use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use izmir_assets::bnk::BnkBank;
use izmir_assets::bod::{BackPic, EnMap, ObjectBank, TexMap, STAGE_MAX_OBJ};
use izmir_assets::cfg::{ConfigDat, IzmirCfg};
use izmir_assets::cops_bin::CopsDat;
use izmir_assets::fli::FliAnimation;
use izmir_assets::lzexe::{decompress as lzexe_decompress, validate_smf};
use izmir_assets::mrv::{MrvSound, MRV_SAMPLE_RATE};
use izmir_assets::palette::{Palette, PaletteTint};
use izmir_assets::pcx::PcxImage;
use izmir_assets::text_data::{
    parse_gamma_lut, parse_pass_table, parse_sintable, parse_syspal, parse_tasm_sprite,
};

const FLI_FILES: &[&str] = &[
    "MIRE.GRP", "MIR.GRP", "A1.GRP", "A2.GRP", "A3.GRP", "A4.GRP", "A5.GRP", "A6.GRP", "A7.GRP",
    "A8.GRP", "C01.GRP", "NEW1.GRP", "NEW2.GRP", "NEW3.GRP", "NEW4.GRP", "NEW5.GRP", "NEW6.GRP",
    "E1.GRP", "EXIT.GRP",
];

const PCX_FILES: &[&str] = &[
    "MENU.PCX",
    "MENUITEM.PCX",
    "MENU-TXT.PCX",
    "HELP.PCX",
    "HELPE.PCX",
    "MENU.GRP",
    "HELP.GRP",
    "HELPE.GRP",
];

const MUE_STEMS: &[&str] = &[
    "PROL", "MENU", "OVER", "END", "STAF", "S1", "S2", "S3", "S4", "S5", "S6",
];

const MRV_FILES: &[&str] = &[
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

fn main() {
    let mut data_dir = PathBuf::from("..");
    let mut dump_dir: Option<PathBuf> = None;

    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--data-dir" => {
                let p = args.next().expect("--data-dir requires a path");
                data_dir = PathBuf::from(p);
            }
            "--dump" => {
                let p = args.next().expect("--dump requires a path");
                dump_dir = Some(PathBuf::from(p));
            }
            other => {
                eprintln!("Unknown argument: {other}");
                std::process::exit(2);
            }
        }
    }

    if let Err(err) = run(&data_dir, dump_dir.as_deref()) {
        eprintln!("Verification failed: {err}");
        std::process::exit(1);
    }
}

fn read_bytes(dir: &Path, name: &str) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    Ok(fs::read(dir.join(name))?)
}

fn read_text(dir: &Path, name: &str) -> Result<String, Box<dyn std::error::Error>> {
    let bytes = read_bytes(dir, name)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn run(dir: &Path, dump_dir: Option<&Path>) -> Result<(), Box<dyn std::error::Error>> {
    println!("Verifying IZMIR assets in {}", dir.display());

    // 1. IZMIR.BIN -> cops_dat
    let bin_bytes = read_bytes(dir, "IZMIR.BIN")?;
    let cops_dat = CopsDat::extract_from_izmir_bin(&bin_bytes)?;
    let pack = cops_dat.to_pack_bytes();
    let roundtrip = CopsDat::from_pack_bytes(&pack)?;
    assert_eq!(cops_dat, roundtrip);
    println!(
        "[OK] IZMIR.BIN -> cops_dat: {} sprites (pack {} bytes)",
        cops_dat.total_sprite_count(),
        pack.len()
    );

    // 2. Text includes & sprites
    let syspal = parse_syspal(&read_text(dir, "SYSPAL.INC")?)?;
    let pannel = parse_tasm_sprite(&read_text(dir, "PANNEL.INC")?)?;
    let sintable = parse_sintable(&read_text(dir, "SINTABLE.INC")?)?;
    let pass_tbl = parse_pass_table(&read_text(dir, "PASS.INC")?)?;
    for g in ["GAMMA11.DAT", "GAMMA12.DAT", "GAMMA13.DAT", "GAMMA14.DAT", "GAMMA15.DAT"] {
        let _ = parse_gamma_lut(&read_text(dir, g)?)?;
    }
    for spr in [
        "ENBAR.SPR",
        "ENBAR0.SPR",
        "SLDBAR.SPR",
        "SLDBAR0.SPR",
        "PLY0.SPR",
        "PLY1.SPR",
    ] {
        let _ = parse_tasm_sprite(&read_text(dir, spr)?)?;
    }
    println!(
        "[OK] Text data: SYSPAL(76), PANNEL({}x{}), SINTABLE({}), PASS({}), 5 gamma LUTs, 6 HUD sprites",
        pannel.width,
        pannel.height,
        sintable.len(),
        pass_tbl.len()
    );

    // 3. Configs
    let cfg_dat = ConfigDat::parse(&read_bytes(dir, "CONFIG.DAT")?)?;
    let iz_cfg = IzmirCfg::parse(&read_bytes(dir, "IZMIR.CFG")?)?;
    println!(
        "[OK] Config: sound={}, speed={}, control={}, gamma={}, delay={}",
        cfg_dat.sound, cfg_dat.game_speed, cfg_dat.control1, iz_cfg.gamma_no, iz_cfg.delay_time
    );

    // 4. Stages 1..=7
    let mut stage1_pal = None;
    let mut stage1_obj = None;
    for s in 1..=7usize {
        let (tex_name, obj_name, pal_name) = if s < 7 {
            (
                format!("TEXMAP{s}.BOD"),
                format!("OBJECT{s}.BOD"),
                format!("ST{s}.PAL"),
            )
        } else {
            (
                "ENDMAP.BOD".to_string(),
                "NAMEOBJ.BOD".to_string(),
                "END.PAL".to_string(),
            )
        };
        let en_name = format!("ENMAP{s}.BOD");
        let back_name = format!("BACK{s}.BOD");

        let tex = TexMap::parse(&read_bytes(dir, &tex_name)?)?;
        let back = BackPic::parse(&read_bytes(dir, &back_name)?)?;
        let en = EnMap::parse(&read_bytes(dir, &en_name)?)?;
        let obj = ObjectBank::parse(read_bytes(dir, &obj_name)?, STAGE_MAX_OBJ[s - 1])?;
        let mut pal = Palette::parse_vga6(&read_bytes(dir, &pal_name)?)?;
        pal.apply_syspal(&syspal);

        let spawns = en.grid.iter().filter(|&&id| id != 0).count();
        let spr_count: usize = obj.sprite_tables.iter().map(|(_, v)| v.len()).sum();
        println!(
            "[OK] Stage {s}: tiles={}, back={}x{}, spawns={spawns}, obj_types={}, sprites={spr_count}",
            tex.tiles.len(),
            back.width,
            back.height,
            obj.objects.len()
        );

        if s == 1 {
            stage1_pal = Some(pal);
            stage1_obj = Some(obj);
        }
    }

    // 5. PCX & headerless PCX
    let mut menu_pcx = None;
    let mut helpe_pcx = None;
    for name in PCX_FILES {
        let img = PcxImage::parse(&read_bytes(dir, name)?)?;
        println!("[OK] PCX {name:12}: {}x{}", img.width, img.height);
        if *name == "MENU.PCX" {
            menu_pcx = Some(img);
        } else if *name == "HELPE.PCX" {
            helpe_pcx = Some(img);
        }
    }

    // 6. FLI animations
    let mut first_fli_frame = None;
    for name in FLI_FILES {
        let anim = FliAnimation::parse(read_bytes(dir, name)?)?;
        let mut dec = anim.decoder();
        let mut decoded = 0usize;
        while dec.next_frame()? {
            if first_fli_frame.is_none() && *name == "A1.GRP" {
                first_fli_frame = Some((
                    anim.header.width,
                    anim.header.height,
                    dec.framebuffer.clone(),
                    dec.palette.clone(),
                ));
            }
            decoded += 1;
        }
        println!(
            "[OK] FLI {name:12}: {}x{}, frames={decoded}/{}",
            anim.header.width, anim.header.height, anim.header.frames
        );
    }

    // 7. Audio (MUE, BNK, MRV)
    let bnk = BnkBank::parse(&read_bytes(dir, "MIRINAE.BNK")?)?;
    println!(
        "[OK] BNK MIRINAE.BNK: v{}.{}, instruments={}",
        bnk.version_major,
        bnk.version_minor,
        bnk.instruments.len()
    );

    let mut sample_midi = None;
    for stem in MUE_STEMS {
        for prefix in ["A-I-", "S-I-"] {
            let name = format!("{prefix}{stem}.MUE");
            let dec = lzexe_decompress(&read_bytes(dir, &name)?)?;
            let smf = validate_smf(&dec)?;
            println!(
                "[OK] MUE {name:12}: {} -> {} bytes, tracks={}, ppqn={}",
                fs::metadata(dir.join(&name))?.len(),
                dec.len(),
                smf.track_count,
                smf.ppqn
            );
            if name == "S-I-S1.MUE" {
                sample_midi = Some(dec);
            }
        }
    }

    let mut sample_mrv = None;
    for name in MRV_FILES {
        let mrv = MrvSound::parse(read_bytes(dir, name)?)?;
        println!(
            "[OK] MRV {name:12}: {} samples ({:.3}s)",
            mrv.raw_u8.len(),
            mrv.duration_seconds()
        );
        if *name == "IZBEAM1.MRV" {
            sample_mrv = Some(mrv);
        }
    }

    if let Some(out) = dump_dir {
        fs::create_dir_all(out)?;
        if let Some(img) = menu_pcx {
            write_bmp(
                &out.join("menu.bmp"),
                img.width,
                img.height,
                &img.pixels,
                &img.palette,
            )?;
        }
        if let Some(img) = helpe_pcx {
            write_bmp(
                &out.join("helpe.bmp"),
                img.width,
                img.height,
                &img.pixels,
                &img.palette,
            )?;
        }
        if let Some(pal) = stage1_pal {
            write_bmp(
                &out.join("pannel.bmp"),
                pannel.width,
                pannel.height,
                &pannel.pixels,
                &pal,
            )?;
            write_bmp(
                &out.join("cops_0.bmp"),
                cops_dat.cops[0].width,
                cops_dat.cops[0].height,
                &cops_dat.cops[0].pixels,
                &pal,
            )?;
            if let Some(obj) = stage1_obj {
                let (_, boss_sprites) = obj.sprite_tables.last().unwrap();
                write_bmp(
                    &out.join("stage1_boss_0.bmp"),
                    boss_sprites[0].width,
                    boss_sprites[0].height,
                    &boss_sprites[0].pixels,
                    &pal,
                )?;
            }
        }
        if let Some((w, h, fb, pal)) = first_fli_frame {
            write_bmp(&out.join("a1_frame0.bmp"), w, h, &fb, &pal)?;
        }
        if let Some(mid) = sample_midi {
            fs::write(out.join("s_i_s1.mid"), mid)?;
        }
        if let Some(mrv) = sample_mrv {
            write_wav_u8(&out.join("izbeam1.wav"), MRV_SAMPLE_RATE, &mrv.raw_u8)?;
        }
        println!("[OK] Dumped verification previews to {}", out.display());
    }

    Ok(())
}

fn write_bmp(
    path: &Path,
    width: u16,
    height: u16,
    pixels: &[u8],
    palette: &Palette,
) -> Result<(), Box<dyn std::error::Error>> {
    let rgba = palette.to_rgba8(None, PaletteTint::Normal);
    let w = usize::from(width);
    let h = usize::from(height);
    let row_stride = (w * 3 + 3) & !3;
    let img_size = row_stride * h;
    let file_size = 54 + img_size;

    let mut buf = Vec::with_capacity(file_size);
    buf.extend_from_slice(b"BM");
    buf.extend_from_slice(&(file_size as u32).to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&54u32.to_le_bytes());
    buf.extend_from_slice(&40u32.to_le_bytes());
    buf.extend_from_slice(&(w as i32).to_le_bytes());
    buf.extend_from_slice(&(h as i32).to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&24u16.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&(img_size as u32).to_le_bytes());
    buf.extend_from_slice(&2835u32.to_le_bytes());
    buf.extend_from_slice(&2835u32.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());

    let pad = row_stride - w * 3;
    for y in (0..h).rev() {
        for x in 0..w {
            let c = rgba[usize::from(pixels[y * w + x])];
            buf.push(c[2]);
            buf.push(c[1]);
            buf.push(c[0]);
        }
        buf.resize(buf.len() + pad, 0);
    }
    fs::write(path, buf)?;
    Ok(())
}

fn write_wav_u8(
    path: &Path,
    sample_rate: u32,
    samples: &[u8],
) -> Result<(), Box<dyn std::error::Error>> {
    let data_len = samples.len() as u32;
    let mut buf = Vec::with_capacity(44 + samples.len());
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&(36 + data_len).to_le_bytes());
    buf.extend_from_slice(b"WAVEfmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&8u16.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_len.to_le_bytes());
    buf.extend_from_slice(samples);
    fs::write(path, buf)?;
    Ok(())
}
