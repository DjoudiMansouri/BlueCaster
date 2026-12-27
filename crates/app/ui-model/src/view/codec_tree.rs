//! The codec tester's tree: the catalogue of codecs and LC3 presets a device
//! can be tested against, grouped by type (classic A2DP, voice/call, LE Audio),
//! each node coloured by its rollup verdict and flagged *known* (has a recorded
//! result) for the Declared|All filter. Pure over `ipc` types; see
//! `app/src/crates/core/src/codec-tester-design.md`.
//!
//! The catalogue mirrors `codec::CodecKind::ALL` (classic + voice keys) and
//! `le_audio::presets::PresetTable` (LC3 presets by branch). ui-model depends
//! only on `ipc`, so those lists are kept here by hand — keep them in step with
//! those crates when a codec or preset is added.

use ipc::CodecTestStore;

use crate::view::codec_test::{RollupColor, classic_rollup, lc3_mic_rollup, lc3_rollup};

/// What a leaf tests: a specific classic codec, voice codec, or LC3 preset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestTarget {
    /// Classic A2DP codec, by its `codec::CodecKind` key.
    Classic(String),
    /// Classic voice/call codec, by key (`cvsd`, `msbc`, `lc3_swb`).
    Voice(String),
    /// LE Audio LC3 preset, by name; `mic` marks the microphone (source) side,
    /// `game` the GMAP game-mode branch.
    Lc3 { preset: String, mic: bool, game: bool },
}

/// Decode an LC3 preset name (`rate_frame[_class]`) into a short human line,
/// e.g. `48_6_2` -> "48 kHz · 10 ms · 124 kbps". `None` for an unknown shape.
pub fn preset_detail(preset: &str) -> Option<String> {
    let mut it = preset.split('_');
    let rate: u32 = it.next()?.parse().ok()?;
    let frame: u32 = it.next()?.parse().ok()?;
    // Octets per frame from the BAP/GMAP preset table (by rate and frame
    // number); the frame number's parity gives the frame duration.
    let octets: u32 = match (rate, frame) {
        (16, 1) => 30,
        (16, 2) => 40,
        (24, 1) => 45,
        (24, 2) => 60,
        (32, 1) => 60,
        (32, 2) => 80,
        (48, 1) => 75,
        (48, 2) => 100,
        (48, 3) => 90,
        (48, 4) => 120,
        (48, 5) => 117,
        (48, 6) => 155,
        _ => return Some(format!("{rate} kHz")),
    };
    let (dur, dur_tenths) = if frame % 2 == 1 { ("7.5", 75) } else { ("10", 100) };
    // kbps = octets * 8 bits / frame-ms; integer-exact with ms in tenths.
    let kbps = octets * 8 * 10 / dur_tenths;
    Some(format!("{rate} kHz · {dur} ms · {kbps} kbps"))
}

/// One row of the tester tree, flattened with `depth` for indentation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecNode {
    /// Stable id, e.g. `classic`, `classic/ldac`, `le/media`, `le/media/48_6_2`.
    pub id: String,
    /// Display label.
    pub label: String,
    /// 0 = type, 1 = leaf or LE sub-branch, 2 = LE leaf.
    pub depth: u8,
    /// A branch header (a future Sweep target) rather than an actionable leaf.
    pub branch: bool,
    /// The rollup colour across the device's scans (the sink direction).
    pub color: RollupColor,
    /// For a game-duplex leaf (microphone active), the microphone (source)
    /// direction's own rollup colour, beside `color` (the sink). `None` for
    /// every other node — only the duplex leaves carry a second direction.
    pub mic_color: Option<RollupColor>,
    /// Has a recorded result (colour is not grey): what the Declared filter keeps.
    pub known: bool,
    /// A short characteristics line shown dimmed after the label (LC3 presets);
    /// empty when there is none.
    pub detail: String,
    /// For a leaf: what pressing Test checks. `None` for a branch.
    pub target: Option<TestTarget>,
}

/// Classic A2DP codecs: (key, display name, developer-only). Order is highest
/// sound quality first, then the manual-only codecs. Mirror of
/// `codec::CodecKind` (`key()` / `name()` / `developer_only()`).
const CLASSIC: &[(&str, &str, bool)] = &[
    ("ldac", "LDAC", false),
    ("lhdcv5", "LHDC V5", false),
    ("aptxad", "aptX Adaptive", false),
    ("opus", "Opus", false),
    ("aptxhd", "aptX HD", false),
    ("aptx", "aptX", false),
    ("aptxll", "aptX Low Latency", false),
    ("aac", "AAC", false),
    ("sbcxq", "SBC XQ", false),
    ("sbc", "SBC", false),
    ("faststream", "FastStream", false),
    ("opus05", "Opus 05", true),
    ("ssc", "SSC", true),
];

/// The display name of a classic A2DP codec by its key (mirrors
/// `codec::CodecKind::name`), for matching a live stream's reported codec
/// against a test target. `None` for an unknown key.
pub fn classic_codec_name(key: &str) -> Option<&'static str> {
    CLASSIC.iter().find(|(k, _, _)| *k == key).map(|(_, name, _)| *name)
}

/// Classic voice/call codecs: (key, display name). No tunable options.
const VOICE: &[(&str, &str)] = &[("cvsd", "CVSD"), ("msbc", "mSBC"), ("lc3_swb", "LC3-SWB")];

/// LE Audio LC3 media presets (high reliability), best first.
const LE_MEDIA: &[&str] = &["48_6_2", "48_4_2", "48_2_2", "32_2_2", "24_2_2", "16_2_2"];
/// LE Audio LC3 low-latency presets.
const LE_LOWLAT: &[&str] = &[
    "48_6_1", "48_5_1", "48_4_1", "48_3_1", "48_2_1", "48_1_1", "32_2_1", "32_1_1", "24_2_1", "24_1_1", "16_2_1",
    "16_1_1",
];
/// LE Audio game-mode presets (GMAP): to the headset (`_gr`) and its mic (`_gs`).
const LE_GAME: &[&str] = &[
    "48_6_gr", "48_5_gr", "48_4_gr", "48_3_gr", "48_2_gr", "48_1_gr", "32_2_gr", "32_1_gr", "48_2_gs", "48_1_gs",
    "32_2_gs", "32_1_gs",
];
/// LE Audio microphone (source) presets.
const LE_MIC: &[&str] = &["32_2_1", "32_1_1", "24_2_1", "24_1_1", "16_2_1", "16_1_1"];
/// LE Audio game sinks tested in duplex, with the game microphone active. The
/// sink and the microphone each carry their own verdict. The `_gr` sinks only:
/// each pairs with a frame-matched `_gs` at test time (the vendor `game_48`
/// duplex is added separately, behind the Game Mode gate).
const LE_GAME_DUPLEX: &[&str] =
    &["48_6_gr", "48_5_gr", "48_4_gr", "48_3_gr", "48_2_gr", "48_1_gr", "32_2_gr", "32_1_gr"];

/// The aggregate colour of a branch from its leaves' colours: green only when
/// every known leaf is green, yellow when some work, red when some were tried
/// and none work, declared when only declared, grey when nothing is known.
fn fold<I: IntoIterator<Item = RollupColor>>(colors: I) -> RollupColor {
    let (mut any, mut all_green, mut any_work, mut any_red, mut any_unstable) = (false, true, false, false, false);
    for c in colors {
        match c {
            RollupColor::Grey => {}
            RollupColor::Green => {
                any = true;
                any_work = true;
            }
            RollupColor::Orange => {
                any = true;
                any_unstable = true;
                all_green = false;
            }
            RollupColor::Yellow => {
                any = true;
                any_work = true;
                all_green = false;
            }
            RollupColor::Red => {
                any = true;
                any_red = true;
                all_green = false;
            }
            RollupColor::Declared => {
                any = true;
                all_green = false;
            }
        }
    }
    if !any {
        RollupColor::Grey
    } else if any_unstable {
        // Any unstable leaf surfaces the whole branch as orange.
        RollupColor::Orange
    } else if all_green && any_work {
        RollupColor::Green
    } else if any_work {
        RollupColor::Yellow
    } else if any_red {
        RollupColor::Red
    } else {
        RollupColor::Declared
    }
}

/// The whole tester tree for a device (by store identity, upper-cased as the
/// store keys it): the type branches and their leaves, each coloured by its
/// rollup across the device's scans. Developer-only codecs appear only when
/// `dev_mode`. Branch headers are always present (so the structure shows even
/// before a scan); the screen hides leaves that are not `known` when the filter
/// is Declared rather than All. A device with no scans yields an all-grey tree.
/// `game_mode` (Developer > LC3 > Game Mode) adds the vendor game codec leaf
/// `game_48` under Game, but only together with `dev_mode` — its encoder runs
/// only then, so testing it otherwise is meaningless.
pub fn codec_tree(store: &CodecTestStore, identity: &str, dev_mode: bool, game_mode: bool) -> Vec<CodecNode> {
    let device = store.devices.get(&identity.trim().to_uppercase());
    let classic_color = |key: &str| device.map_or(RollupColor::Grey, |d| classic_rollup(d, key));
    let lc3_color =
        |preset: &str, mic: bool, game: bool| device.map_or(RollupColor::Grey, |d| lc3_rollup(d, preset, mic, game));
    let lc3_mic_color =
        |preset: &str, game: bool| device.map_or(RollupColor::Grey, |d| lc3_mic_rollup(d, preset, game));

    let mut out: Vec<CodecNode> = Vec::new();
    let leaf =
        |id: String, label: String, depth: u8, color: RollupColor, detail: String, target: TestTarget| CodecNode {
            id,
            label,
            depth,
            branch: false,
            color,
            mic_color: None,
            known: color != RollupColor::Grey,
            detail,
            target: Some(target),
        };
    let branch = |id: &str, label: &str, depth: u8, color: RollupColor| CodecNode {
        id: id.to_string(),
        label: label.to_string(),
        depth,
        branch: true,
        color,
        mic_color: None,
        known: color != RollupColor::Grey,
        detail: String::new(),
        target: None,
    };

    // Classic A2DP.
    let classic: Vec<CodecNode> = CLASSIC
        .iter()
        .filter(|(_, _, dev)| dev_mode || !dev)
        .map(|(key, name, _)| {
            leaf(
                format!("classic/{key}"),
                (*name).into(),
                1,
                classic_color(key),
                String::new(),
                TestTarget::Classic((*key).into()),
            )
        })
        .collect();
    out.push(branch("classic", "Classic (A2DP)", 0, fold(classic.iter().map(|n| n.color))));
    out.extend(classic);

    // Voice / call (classic). No recorded data yet (swept in a later stage), so
    // these read grey until then.
    let voice: Vec<CodecNode> = VOICE
        .iter()
        .map(|(key, name)| {
            leaf(
                format!("voice/{key}"),
                (*name).into(),
                1,
                RollupColor::Grey,
                String::new(),
                TestTarget::Voice((*key).into()),
            )
        })
        .collect();
    out.push(branch("voice", "Voice / call", 0, fold(voice.iter().map(|n| n.color))));
    out.extend(voice);

    // LE Audio (LC3): media / low latency / game / microphone.
    let le_leaves = |ids: &[&str], sub: &str, mic: bool, game: bool| -> Vec<CodecNode> {
        ids.iter()
            .map(|p| {
                leaf(
                    format!("le/{sub}/{p}"),
                    (*p).into(),
                    2,
                    lc3_color(p, mic, game),
                    preset_detail(p).unwrap_or_default(),
                    TestTarget::Lc3 { preset: (*p).into(), mic, game },
                )
            })
            .collect()
    };
    let media = le_leaves(LE_MEDIA, "media", false, false);
    let lowlat = le_leaves(LE_LOWLAT, "lowlat", false, false);
    let mut game = le_leaves(LE_GAME, "game", false, true);
    // The vendor game codec (experimental): its own preset "game_48", not a GMAP
    // cell. Its encoder is active only while Developer > LC3 > Game Mode is on,
    // so it is testable — and listed — only then (mirrors `le_presets`).
    if dev_mode && game_mode {
        game.push(leaf(
            "le/game/game_48".to_string(),
            "game_48".to_string(),
            2,
            lc3_color("game_48", false, true),
            "vendor game codec".to_string(),
            TestTarget::Lc3 { preset: "game_48".into(), mic: false, game: true },
        ));
    }
    let mic = le_leaves(LE_MIC, "mic", true, false);
    // Game sinks with the microphone active (duplex): the sink carries `color`,
    // and the microphone (source) direction its own `mic_color` beside it, so a
    // duplex leaf shows both — e.g. a green sink next to a red microphone.
    let mut game_mic = le_leaves(LE_GAME_DUPLEX, "game_mic", true, true);
    // The vendor game codec in duplex: its native Game Mode with the microphone
    // (the vendor's own game mic, not a GMAP `_gs`). Listed on the same
    // developer + Game Mode gate as the sink-only `game_48` leaf.
    if dev_mode && game_mode {
        game_mic.push(leaf(
            "le/game_mic/game_48".to_string(),
            "game_48".to_string(),
            2,
            lc3_color("game_48", true, true),
            "vendor game codec".to_string(),
            TestTarget::Lc3 { preset: "game_48".into(), mic: true, game: true },
        ));
    }
    for n in &mut game_mic {
        if let Some(TestTarget::Lc3 { preset, .. }) = &n.target {
            n.mic_color = Some(lc3_mic_color(preset, true));
        }
    }
    let le_color = fold(media.iter().chain(&lowlat).chain(&game).chain(&game_mic).chain(&mic).map(|n| n.color));
    out.push(branch("le", "LE Audio (LC3)", 0, le_color));

    for (id, label, leaves) in [
        ("le/media", "Media", media),
        ("le/lowlat", "Low latency", lowlat),
        ("le/game", "Game (GMAP)", game),
        ("le/game_mic", "Game + mic (duplex)", game_mic),
        ("le/mic", "Microphone (source)", mic),
    ] {
        out.push(branch(id, label, 1, fold(leaves.iter().map(|n| n.color))));
        out.extend(leaves);
    }

    out
}

#[cfg(test)]
mod tests {
    use ipc::{CodecClassicCell, CodecMatrixCell, CodecScan, CodecVerdict, DeviceScans, ScanAdapter};

    use super::*;

    fn store_with(lc3: Vec<(&str, bool, bool, CodecVerdict)>, classic: Vec<(&str, CodecVerdict)>) -> CodecTestStore {
        let scan = CodecScan {
            adapter: ScanAdapter { vid: 1, pid: 2, chip: "c".into(), instance_id: "u1".into() },
            fingerprint: "fp".into(),
            label: None,
            timestamp_ms: 0,
            lc3: lc3
                .into_iter()
                .map(|(preset, mic, game, verdict)| CodecMatrixCell {
                    preset: preset.into(),
                    mic,
                    game,
                    verdict,
                    mic_verdict: None,
                })
                .collect(),
            classic: classic
                .into_iter()
                .map(|(codec, verdict)| CodecClassicCell { codec: codec.into(), verdict })
                .collect(),
            declared_sink_presets: Vec::new(),
            declared_source_presets: Vec::new(),
        };
        let mut store = CodecTestStore::default();
        store.devices.insert("AA".into(), DeviceScans { identity: "AA".into(), name: "n".into(), scans: vec![scan] });
        store
    }

    fn find<'a>(tree: &'a [CodecNode], id: &str) -> &'a CodecNode {
        tree.iter().find(|n| n.id == id).unwrap_or_else(|| panic!("no node {id}"))
    }

    #[test]
    fn has_the_three_type_branches_and_le_subbranches() {
        let tree = codec_tree(&CodecTestStore::default(), "AA", false, false);
        for id in ["classic", "voice", "le", "le/media", "le/lowlat", "le/game", "le/game_mic", "le/mic"] {
            assert!(find(&tree, id).branch, "{id} should be a branch");
        }
        // The game-duplex leaves carry a with-microphone game target, and a
        // microphone colour beside the sink's; no other leaf has a mic colour.
        let dup = find(&tree, "le/game_mic/48_4_gr");
        assert_eq!(dup.target, Some(TestTarget::Lc3 { preset: "48_4_gr".into(), mic: true, game: true }));
        assert!(dup.mic_color.is_some());
        assert!(find(&tree, "le/media/48_6_2").mic_color.is_none());
        assert!(find(&tree, "le/game/48_4_gr").mic_color.is_none());
        // Every leaf carries a test target; every branch carries none.
        for n in &tree {
            assert_eq!(n.branch, n.target.is_none());
        }
    }

    #[test]
    fn game_duplex_leaf_mic_colour_follows_the_mic_verdict() {
        // A duplex cell: sink negotiated, microphone unstable. The leaf's own
        // colour (sink) is green; its mic colour is orange — the two directions
        // read apart.
        let mut store = store_with(vec![("48_4_gr", true, true, CodecVerdict::Negotiated)], vec![]);
        store.devices.get_mut("AA").unwrap().scans[0].lc3[0].mic_verdict = Some(CodecVerdict::Unstable);
        let tree = codec_tree(&store, "AA", false, false);
        let dup = find(&tree, "le/game_mic/48_4_gr");
        assert_eq!(dup.color, RollupColor::Green);
        assert_eq!(dup.mic_color, Some(RollupColor::Orange));
    }

    #[test]
    fn developer_only_codecs_appear_only_in_developer_mode() {
        let plain = codec_tree(&CodecTestStore::default(), "AA", false, false);
        assert!(!plain.iter().any(|n| n.id == "classic/opus05" || n.id == "classic/ssc"));
        let dev = codec_tree(&CodecTestStore::default(), "AA", true, false);
        assert!(dev.iter().any(|n| n.id == "classic/opus05"));
        assert!(dev.iter().any(|n| n.id == "classic/ssc"));
    }

    #[test]
    fn vendor_game_leaf_only_with_dev_mode_and_game_mode() {
        // game_48 is the vendor game codec: present only when both developer mode
        // and Game Mode are on; it carries a testable LC3 game target.
        let find_game = |dev, game| {
            codec_tree(&CodecTestStore::default(), "AA", dev, game).into_iter().find(|n| n.id == "le/game/game_48")
        };
        assert!(find_game(false, false).is_none());
        assert!(find_game(true, false).is_none()); // Game Mode off
        assert!(find_game(false, true).is_none()); // developer mode off
        let leaf = find_game(true, true).expect("game_48 leaf");
        assert_eq!(leaf.target, Some(TestTarget::Lc3 { preset: "game_48".into(), mic: false, game: true }));
        assert!(!leaf.branch);
    }

    #[test]
    fn vendor_game_duplex_leaf_only_with_dev_mode_and_game_mode() {
        // The vendor game codec in duplex (game_48 + its mic) is listed on the
        // same gate as the sink-only vendor leaf, under Game + mic (duplex), and
        // carries a with-microphone game target plus a mic colour.
        let find_dup = |dev, game| {
            codec_tree(&CodecTestStore::default(), "AA", dev, game).into_iter().find(|n| n.id == "le/game_mic/game_48")
        };
        assert!(find_dup(false, false).is_none());
        assert!(find_dup(true, false).is_none());
        assert!(find_dup(false, true).is_none());
        let leaf = find_dup(true, true).expect("game_48 duplex leaf");
        assert_eq!(leaf.target, Some(TestTarget::Lc3 { preset: "game_48".into(), mic: true, game: true }));
        assert!(leaf.mic_color.is_some());
        assert!(!leaf.branch);
    }

    #[test]
    fn leaf_colour_and_known_flag_follow_the_store() {
        let store = store_with(
            vec![("48_6_2", false, false, CodecVerdict::Negotiated)],
            vec![("ldac", CodecVerdict::Declared)],
        );
        let tree = codec_tree(&store, "aa", false, false); // identity lookup is case-insensitive
        let media = find(&tree, "le/media/48_6_2");
        assert_eq!(media.color, RollupColor::Green);
        assert!(media.known);
        assert_eq!(media.target, Some(TestTarget::Lc3 { preset: "48_6_2".into(), mic: false, game: false }));
        assert_eq!(media.detail, "48 kHz · 10 ms · 124 kbps");
        let ldac = find(&tree, "classic/ldac");
        assert_eq!(ldac.color, RollupColor::Declared);
        assert!(ldac.known);
        // An untouched preset is grey / not known (hidden under the Declared filter).
        let other = find(&tree, "le/media/16_2_2");
        assert_eq!(other.color, RollupColor::Grey);
        assert!(!other.known);
    }

    #[test]
    fn branch_colour_aggregates_its_leaves() {
        // One green media preset, the rest untested -> the Media branch is green
        // (every *known* leaf works); the LE branch likewise rolls up green.
        let store = store_with(vec![("48_6_2", false, false, CodecVerdict::Negotiated)], vec![]);
        let tree = codec_tree(&store, "AA", false, false);
        assert_eq!(find(&tree, "le/media").color, RollupColor::Green);
        assert_eq!(find(&tree, "le").color, RollupColor::Green);
        // A failed classic codec next to a declared one -> yellow is not reached
        // (no work), red wins over declared at the branch.
        let store2 = store_with(vec![], vec![("sbc", CodecVerdict::Failed), ("aac", CodecVerdict::Declared)]);
        let tree2 = codec_tree(&store2, "AA", false, false);
        assert_eq!(find(&tree2, "classic").color, RollupColor::Red);
    }

    #[test]
    fn unknown_device_is_all_grey() {
        let tree = codec_tree(&CodecTestStore::default(), "ZZ", false, false);
        assert!(tree.iter().all(|n| n.color == RollupColor::Grey && !n.known));
    }

    #[test]
    fn preset_detail_decodes_rate_duration_bitrate() {
        // 10 ms (even frame) and 7.5 ms (odd frame).
        assert_eq!(preset_detail("48_6_2").as_deref(), Some("48 kHz · 10 ms · 124 kbps"));
        assert_eq!(preset_detail("48_1_1").as_deref(), Some("48 kHz · 7.5 ms · 80 kbps"));
        assert_eq!(preset_detail("16_2_2").as_deref(), Some("16 kHz · 10 ms · 32 kbps"));
        // Game presets carry the class suffix after the frame number.
        assert_eq!(preset_detail("32_2_gs").as_deref(), Some("32 kHz · 10 ms · 64 kbps"));
        // An unknown shape falls back to the rate, or None when unparseable.
        assert_eq!(preset_detail("96_9_1").as_deref(), Some("96 kHz"));
        assert_eq!(preset_detail("nonsense"), None);
    }
}
