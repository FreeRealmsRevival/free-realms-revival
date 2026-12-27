//! Clicking a quest NPC opens its quest window: no wheel, no empty dialogue first
//! (`XzhxhHmpXfs` 0-2 s), and an offer left open never locks a character out.

#[path = "support/npc_quest_chain.rs"]
mod npc_quest_chain;

use npc_quest_chain::{
    ADVENTURER, CHARACTER, Fixture, character_at_for, content_position, interact, talk, zone_player,
};

const DARREL: u64 = 9_500_000_118;

fn offers(replies: &[Vec<u8>]) -> usize {
    let offer = |packet: &&Vec<u8>| packet.starts_with(&[49, 0, 1, 0]);
    replies.iter().filter(offer).count()
}

#[test]
fn a_lone_action_skips_the_wheel_and_a_giver_opens_on_its_quest_window() {
    let fixture = Fixture::minimal(CHARACTER).with_bulk_quests();
    let mut game = zone_player(&fixture, CHARACTER, ADVENTURER);
    game.open_quests_directly();
    let character = character_at_for(CHARACTER, 0, content_position("briarwood.json", DARREL));

    let menu = interact(&mut game, &character, DARREL, 1_000);
    let list = menu
        .replies
        .iter()
        .find(|packet| packet.starts_with(&[26, 0, 9, 0]))
        .expect("the click answers 26/9");
    assert_eq!(list[12], 1, "the 26/9 auto-select byte (client popup +0x18)");

    let talked = talk(&mut game, &character, DARREL, 1_100);
    assert_eq!(offers(&talked.replies), 1);
    assert!(
        !talked.replies.iter().any(|packet| packet.starts_with(&[26, 0, 3, 0])),
        "no dialogue before the quest window"
    );
}

#[test]
fn a_trainers_talk_selection_is_consumed_but_declining_allows_another_offer() {
    use npc_quest_chain::{TALK_LABEL, accept, menu_option, npc_select, pending_offer, quest_reply, send};
    const FELIPE: u64 = 9_000_000_086;
    const REFERRAL: u32 = 3_130_001;
    let fixture = Fixture::minimal(CHARACTER);
    let mut game = fixture.game(None);
    game.open_quests_directly();
    let here = character_at_for(CHARACTER, 0, content_position("sanctuary.json", FELIPE));
    let menu = interact(&mut game, &here, FELIPE, 1_000);
    let choose = npc_select(FELIPE, menu_option(&menu, TALK_LABEL));
    assert!(menu_option(&menu, 412_445) > 0, "the distinct direct lesson");
    assert_eq!(offers(&send(&mut game, &here, &choose, 1_001).replies), 1);
    assert_eq!(pending_offer(&game), Some(REFERRAL));
    let again = send(&mut game, &here, &choose, 1_002);
    assert!(!again.changed && offers(&again.replies) == 0);
    assert_eq!(pending_offer(&game), Some(REFERRAL));
    send(&mut game, &here, &quest_reply(REFERRAL, false), 1_003);
    assert_eq!(offers(&talk(&mut game, &here, FELIPE, 1_010).replies), 1);
    let accepted = accept(&mut game, &here, REFERRAL, 1_020);
    assert_eq!(offers(&accepted.replies), 0);
    for kind in [3, 8] {
        assert_eq!(accepted.replies.iter().filter(|p| p.starts_with(&[49, 0, kind, 0])).count(), 1);
    }
}

#[test]
fn an_offer_left_open_is_offered_again_in_session_and_after_a_reload() {
    let fixture = Fixture::minimal(CHARACTER).with_bulk_quests();
    let mut game = zone_player(&fixture, CHARACTER, ADVENTURER);
    game.open_quests_directly();
    let character = character_at_for(CHARACTER, 0, content_position("briarwood.json", DARREL));

    assert_eq!(offers(&talk(&mut game, &character, DARREL, 1_000).replies), 1);
    // Escape closes the client's window with no reply; the next click just offers again.
    assert_eq!(offers(&talk(&mut game, &character, DARREL, 2_000).replies), 1);

    // The game closed with the window open: the next session is not locked out.
    let saved = game.state();
    let mut back = fixture.game_as(CHARACTER, Some(saved));
    back.open_quests_directly();
    assert_eq!(offers(&talk(&mut back, &character, DARREL, 3_000).replies), 1);
}

/// Alonzo answers for the Captain's errand and has a quest of his own to give: the answer is
/// heard first and his offer waits as a choice. Glerga's step has no line, so hers opens at once.
#[test]
fn a_goals_own_line_is_heard_before_the_speakers_next_offer() {
    use npc_quest_chain::{QUEST_CHOICE, dialogue_choice, send};
    use osfr_tools::npc_interaction::{decode_dialogue_26_3, decode_quest_offer_49_1};
    use osfr_tools::quest_engine::{QuestProgress, QuestStatus};
    let fixture = Fixture::minimal(CHARACTER).with_bulk_quests();
    for (quest, counts, npc, file, line, next) in [
        (3_958_727, vec![1, 1, 0, 0, 0], 9_500_000_548, "seaside.json", Some(5_101_033), 3_950_175),
        (3_950_125, vec![0, 0, 0, 0], 9_000_000_332, "wilds.json", None, 3_954_498),
    ] {
        let mut state = zone_player(&fixture, CHARACTER, ADVENTURER).state();
        let goal = counts.iter().position(|&n| n == 0).unwrap();
        state.npc_quests.as_mut().unwrap().quests
            .insert(quest, QuestProgress { status: QuestStatus::Active, counts });
        let mut game = fixture.game_as(CHARACTER, Some(state));
        game.open_quests_directly();
        let here = character_at_for(CHARACTER, 0, content_position(file, npc));
        let mut heard = talk(&mut game, &here, npc, 1_000);
        assert_eq!(game.state().npc_quests.unwrap().quests[&quest].counts[goal], 1, "{quest}");
        let bubble = heard.replies.iter().find(|p| p.starts_with(&[26, 0, 3, 0]));
        assert_eq!(bubble.map(|p| decode_dialogue_26_3(p).unwrap().initial_dwords[0]), line, "{quest}");
        if line.is_some() {
            assert_eq!(offers(&heard.replies), 0, "{quest}: the offer covered the line");
            heard = send(&mut game, &here, &dialogue_choice(QUEST_CHOICE), 1_010);
        }
        let card = heard.replies.iter().find(|p| p.starts_with(&[49, 0, 1, 0])).expect("the next offer");
        let card = decode_quest_offer_49_1(card).unwrap();
        assert_eq!(card.quest_id, next);
    }
}

/// The Captain opens the Seaside line at level 3: before that he says so instead of only "Hello!".
#[test]
fn a_giver_whose_quest_waits_for_a_level_names_it() {
    use osfr_tools::quest_engine::{QuestProgress, QuestStatus};
    let fixture = Fixture::minimal(CHARACTER).with_bulk_quests();
    for (giver, file, how) in [
        (9_500_000_565, "seaside.json", "playing a job of level 3"),
        // Docaloc takes any trained combat job, whichever is being played.
        (9_000_000_071, "briarwood.json", "with a combat job of level 15"),
    ] {
        // The Captain's errand to Queensfields (3958814) is open to everybody and comes first.
        // Once it is done, only the quests that want a level are left.
        let mut state = zone_player(&fixture, CHARACTER, ADVENTURER).state();
        state.npc_quests.as_mut().unwrap().quests
            .insert(3_958_814, QuestProgress { status: QuestStatus::Completed, counts: vec![1] });
        let mut game = fixture.game_as(CHARACTER, Some(state));
        let here = character_at_for(CHARACTER, 0, content_position(file, giver));
        let talked = talk(&mut game, &here, giver, 1_000);
        assert_eq!(offers(&talked.replies), 0);
        let said: Vec<_> = talked.replies.iter().filter_map(|p| osfr_tools::chat::system_text(p)).collect();
        assert_eq!(said, [format!("There is a quest here for you. Come back {how} or higher.")]);
    }
}
