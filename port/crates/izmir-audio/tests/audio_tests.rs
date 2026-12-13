use std::fs;
use std::path::{Path, PathBuf};

use izmir_assets::lzexe::decompress as lzexe_decompress;
use izmir_audio::midi::MidiSong;
use izmir_audio::{BgmPlayer, SynthMode};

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

#[test]
fn parse_all_22_mue_songs() {
    let stems = [
        "PROL", "MENU", "OVER", "END", "STAF", "S1", "S2", "S3", "S4", "S5", "S6",
    ];
    for stem in stems {
        for prefix in ["A-I-", "S-I-"] {
            let mid = lzexe_decompress(&read_asset(&format!("{prefix}{stem}.MUE"))).unwrap();
            let song = MidiSong::parse_smf(&mid).unwrap();
            assert!(!song.events.is_empty(), "{prefix}{stem}.MUE had 0 events");
        }
    }
}

#[test]
fn render_stage1_bgm_in_gm_and_adlib_modes_and_switch_live() {
    let mut player = BgmPlayer::new(44_100.0);
    player.load_bnk(&read_asset("MIRINAE.BNK")).unwrap();
    player
        .load_track_pair(&read_asset("A-I-S1.MUE"), &read_asset("S-I-S1.MUE"), true)
        .unwrap();
    player.play();

    // 1. Render 2 seconds in GM/GS mode
    let mut gm_buf = vec![0.0f32; 44_100 * 2 * 2];
    player.render_interleaved(&mut gm_buf);
    let gm_rms = rms(&gm_buf);
    assert!(gm_rms > 0.01, "GM output too quiet: rms={gm_rms}");
    assert!(gm_buf.iter().all(|s| s.is_finite() && s.abs() <= 1.0));

    // 2. Live switch to AdLib OPL2 FM mode and render 2 seconds
    player.set_mode(SynthMode::AdLib);
    let mut adlib_buf = vec![0.0f32; 44_100 * 2 * 2];
    player.render_interleaved(&mut adlib_buf);
    let adlib_rms = rms(&adlib_buf);
    assert!(adlib_rms > 0.01, "AdLib output too quiet: rms={adlib_rms}");
    assert!(adlib_buf.iter().all(|s| s.is_finite() && s.abs() <= 1.0));

    // 3. Switch back to GM/GS mode
    player.set_mode(SynthMode::GmGs);
    let mut gm_buf2 = vec![0.0f32; 44_100 * 2];
    player.render_interleaved(&mut gm_buf2);
    assert!(rms(&gm_buf2) > 0.01);
}

#[test]
fn non_looping_over_track_finishes_cleanly() {
    let mut player = BgmPlayer::new(44_100.0);
    player.load_bnk(&read_asset("MIRINAE.BNK")).unwrap();
    player
        .load_track_pair(
            &read_asset("A-I-OVER.MUE"),
            &read_asset("S-I-OVER.MUE"),
            false,
        )
        .unwrap();
    player.play();

    let mut chunk = vec![0.0f32; 44_100 * 2];
    for _ in 0..15 {
        player.render_interleaved(&mut chunk);
        if player.is_finished() {
            break;
        }
    }
    assert!(player.is_finished(), "OVER track should finish when non-looping");
}

fn rms(samples: &[f32]) -> f32 {
    let sum_sq: f64 = samples.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
    (sum_sq / (samples.len() as f64)).sqrt() as f32
}
