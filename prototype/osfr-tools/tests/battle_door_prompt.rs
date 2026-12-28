//! Every battle door is what press X picks at its own place, by what the server sends.
//!
//! The client's rule (`00baf6e0`, notes/Research/Native Interaction Acquisition Range.md): of the
//! actors with a hover cursor (35/12) within their reach (AddNpc float +237, else the session's
//! 7 m) and in front of the player, the nearest one wins. People have no priority over doors.
#[path = "common/content_copy.rs"]
#[allow(dead_code)]
mod content_copy;
#[path = "common/gateway_packets.rs"]
#[allow(dead_code)]
mod gateway_packets;

use gateway_packets::{body, login_with_version, wrap};
use osfr_tools::{
    gateway::Gateway,
    startup_world::{NpcSpawn, parse_add_npc},
};
use serde_json::Value;
use std::{fs, path::Path};

const GUID: u64 = 0x0137_0000_0001;
const SESSION_REACH_M: f32 = 7.0;
/// (R) A player who wants the door stands about this near to it.
const STAND_M: f32 = 1.0;

fn read(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

/// What a new player at `at` is sent, and which of those actors have a hover cursor.
fn drawn(content: &Path, version: &str, at: [f32; 3]) -> Vec<(NpcSpawn, bool)> {
    let mut state = Gateway::content_state(content).unwrap();
    (state.guid, state.zone_id, state.position) = (GUID, 0, at);
    let mut gateway = Gateway::load_live(None, state, content, None).unwrap();
    gateway.handle_at(&login_with_version(GUID, version), 0).unwrap();
    gateway.handle_at(&wrap(&[13, 0]), 200).unwrap();
    let out = gateway.handle_at(&wrap(&[10, 0]), 300).unwrap();
    let packets: Vec<&[u8]> = out.replies.iter().map(|r| body(r)).collect();
    let cursor = |guid: u64| {
        (packets.iter().filter(|p| p.starts_with(&[35, 0, 12, 0])))
            .any(|p| p.windows(9).any(|w| w[..8] == guid.to_le_bytes() && w[8] == 1))
    };
    (packets.iter().filter(|p| p.starts_with(&[35, 0, 2, 0])))
        .map(|p| parse_add_npc(p).unwrap())
        .map(|npc| (cursor(npc.actor_id), npc))
        .map(|(cursor, npc)| (npc, cursor))
        .collect()
}

#[test]
fn every_battle_door_is_what_press_x_picks_at_its_own_place() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let content = Path::new(env!("CARGO_TARGET_TMPDIR")).join("battle-door-prompt");
    let _ = fs::remove_dir_all(&content);
    content_copy::copy_tree(&manifest.join("data/content"), &content);
    content_copy::copy_tree(&manifest.join("data/release"), &content);
    let startup = read(&content.join("startup/manifest.json"));
    let version = startup["client_version"].as_str().unwrap();
    let table = read(&content.join("entrances.json"));
    let (mut doors, mut wrong) = (0, Vec::new());
    for row in table["entrances"].as_array().unwrap().iter().filter(|r| r["kind"] == "door") {
        let (id, guid) = (row["id"].as_str().unwrap(), row["guid"].as_u64().unwrap());
        let at = [0, 1, 2].map(|i| row["at"][i].as_f64().unwrap() as f32);
        let actors = drawn(&content, version, at);
        doors += 1;
        for side in 0..8 {
            let (sin, cos) = (side as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
            let stand = [at[0] - sin * STAND_M, at[1], at[2] - cos * STAND_M];
            let picked = (actors.iter())
                .filter(|(npc, cursor)| *cursor && npc.is_interactable != 0)
                .filter_map(|(npc, _)| {
                    let to = [0, 1, 2].map(|i| npc.position[i] - stand[i]);
                    let far = to.iter().map(|v| v * v).sum::<f32>().sqrt();
                    let own = npc.unknown_float_51;
                    let reach = if own > 0.0 { own } else { SESSION_REACH_M };
                    (far <= reach && to[0] * sin + to[2] * cos > 0.0).then_some((far, npc))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if picked.is_none_or(|(_, npc)| npc.actor_id != guid) {
                wrong.push(format!("{id}: {:?}", picked.map(|(m, npc)| (npc.actor_id, m))));
            }
        }
    }
    assert!(doors > 40, "only {doors} doors");
    assert!(wrong.is_empty(), "press X picks something else at the door: {wrong:#?}");
}
