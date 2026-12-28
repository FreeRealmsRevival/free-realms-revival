// Facts of the realm that the home page shows. Keep them in step with the game's own tables:
//   EVENTS: prototype/osfr-tools/data/content/client_areas.json, "seasons" (every year, by the date in UTC)
//   clock:  prototype/osfr-tools/data/content/game_clock.json and src/game_clock.rs
//   JOBS:   prototype/osfr-tools/data/content/jobs.json, with the number of quests that are switched on

export const EVENTS = [
  ["Festival of Hearts", [2, 1], [3, 31]], ["Saint Patrick's", [3, 14], [3, 20]], ["Spring Eggstravaganza", [3, 28], [4, 7]],
  ["Birthday Bash", [4, 28], [5, 24]], ["Summer Camp", [6, 4], [9, 6]], ["World Cup", [6, 11], [7, 11]],
  ["Seaside Summer Splash", [7, 3], [7, 15]], ["8-Bit Month", [9, 1], [10, 7]],
  ["Super Spooktacular", [10, 1], [11, 12]], ["Lost Treasures Month", [11, 1], [12, 10]], ["Turkey Dance", [11, 22], [11, 29]],
  ["Snow Days", [12, 1], [1, 14]], ["Child's Play Charity Drive", [12, 6], [12, 31], "This is just an event in the game. We don't collect any money."], ["12 Days of Presents", [12, 13], [12, 25]],
  ["HeroRealms Month", [1, 14], [2, 13]],
];
const MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
export const dayName = ([month, day]) => `${MONTHS[month - 1]} ${day}`;

export function eventsOn(date) {
  const today = [date.getUTCMonth() + 1, date.getUTCDate()], key = ([m, d]) => m * 100 + d, now = key(today);
  const on = EVENTS.filter(([, from, to]) => (key(from) <= key(to) ? now >= key(from) && now <= key(to) : now >= key(from) || now <= key(to)));
  const start = Date.UTC(date.getUTCFullYear(), today[0] - 1, today[1]);
  const next = EVENTS.filter((event) => !on.includes(event)).map((event) => {
    const [m, d] = event[1], year = date.getUTCFullYear();
    const at = Date.UTC(year, m - 1, d) > start ? Date.UTC(year, m - 1, d) : Date.UTC(year + 1, m - 1, d);
    return { event, days: Math.round((at - start) / 864e5) };
  }).sort((a, b) => a.days - b.days)[0];
  return { on, next };
}
export function seasonOf(date) {
  const day = (date.getUTCMonth() + 1) * 100 + date.getUTCDate();
  if (day >= 1201 || day <= 228) return "snow";
  if (day >= 320 && day <= 531) return "petals";
  if (day >= 922) return "leaves";
  return "clear";
}

// Eight days pass there in one of ours. The game shows its time of day in the player's own time zone, so this does too.
export function realmHour(ms) {
  const there = new Date(Math.max(0, (ms / 1000 - 1221361670) * 8000));
  return there.getHours() + there.getMinutes() / 60 + there.getSeconds() / 3600;
}

export const JOBS = [
  ["adventurer", "Adventurer", "", 748, "Talks to everyone who has something to say. Most of the story is here."],
  ["archer", "Archer", "fights", 34, "Stays far away and lets the arrows do the walking."],
  ["blacksmith", "Blacksmith", "makes things", 43, "Smelts ore, then hits it until it's a weapon."],
  ["brawler", "Brawler", "fights", 46, "Has two fists and one plan."],
  ["card_duelist", "Card Duelist", "", 71, "Plays the card game against Kai, or against another player."],
  ["chef", "Chef", "makes things", 48, "Harvests, stirs, and gets the timing right. Mostly."],
  ["demo_derby_driver", "Demo Derby Driver", "", 44, "Drives into other people on purpose."],
  ["fisherman", "Fisherman", "", 59, "Knows six places and 47 kinds of fish."],
  ["kart_driver", "Kart Driver", "", 50, "Turns left, boosts, regrets nothing."],
  ["medic", "Medic", "fights", 35, "Heals friends, and can hold their own in a fight."],
  ["miner", "Miner", "makes things", 33, "Matches gems and brings home the ore."],
  ["ninja", "Ninja", "fights", 85, "You didn't see anything here."],
  ["postman", "Postman", "", 34, "Sorts the mail and delivers what can't wait."],
  ["soccer_star", "Soccer Star", "", 29, "Plays with a team of computer players."],
  ["warrior", "Warrior", "fights", 27, "Stands in front. Someone has to."],
  ["wizard", "Wizard", "fights", 34, "Has read the book about fire. Twice."],
];

export const LOST = [
  ["sock", "Left sock, one", "It's hanging where the leaves are.", "One of 19. The right ones are fine."],
  ["duck", "Duck, yellow", "Look where it's wet.", "It says it was on duty."],
  ["jar", "Jar with a giggle, slightly used", "Something is laughing behind the leaf house.", "Please keep the lid on."],
  ["clock", "Clock, runs", "It's hiding by the big stone on the left.", "It ran away. It had its reasons."],
  ["umbrella", "Umbrella, one", "Have you looked under the island?", "Nobody knows how it got down there."],
  ["button", "Button, blue", "It's on the path, right at the front.", "Chatty says it tastes like blue."],
  ["biscuit", "Biscuit, one", "Someone balanced it on a lamp.", "One at a time. Those are the rules."],
];
