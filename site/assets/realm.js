// Facts of the realm that the home page shows. Keep them in step with the game's own tables:
//   EVENTS: prototype/osfr-tools/data/content/client_areas.json, "seasons" (every year, by the date in UTC)
//   clock:  prototype/osfr-tools/data/content/game_clock.json and src/game_clock.rs
//   JOBS:   prototype/osfr-tools/data/content/jobs.json, with the number of quests that are switched on

export const EVENTS = [
  ["Festival of Hearts", [2, 1], [3, 31]], ["Saint Patrick's", [3, 14], [3, 20]], ["Spring Eggstravaganza", [3, 28], [4, 7]],
  ["Birthday Bash", [4, 28], [5, 24]], ["Summer Camp", [6, 4], [9, 6]], ["World Cup", [6, 11], [7, 11]],
  ["Seaside Summer Splash", [7, 3], [7, 15]], ["Super Spooktacular", [10, 1], [11, 12]], ["Turkey Dance", [11, 22], [11, 29]],
  ["Snow Days", [12, 1], [1, 14]], ["Child's Play Charity Drive", [12, 6], [12, 31], "This is only an event inside the game. We collect no money."], ["12 Days of Presents", [12, 13], [12, 25]],
];
const MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
export const dayName = ([month, day]) => `${day} ${MONTHS[month - 1]}`;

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
  ["adventurer", "Adventurer", "", 615, "Walks up to everybody with something to say. Most of the story is here."],
  ["archer", "Archer", "fights", 31, "Stays far away and lets the arrows do the walking."],
  ["blacksmith", "Blacksmith", "makes things", 37, "Smelts ore, then hits it until it is a weapon."],
  ["brawler", "Brawler", "fights", 45, "Has two fists and one plan."],
  ["card_duelist", "Card Duelist", "", 69, "Plays the card game against Kai, or against another player."],
  ["chef", "Chef", "makes things", 33, "Harvests, stirs, and gets the timing right. Mostly."],
  ["demo_derby_driver", "Demo Derby Driver", "", 41, "Drives into other people on purpose."],
  ["fisherman", "Fisherman", "", 56, "Knows six places and 47 kinds of fish."],
  ["kart_driver", "Kart Driver", "", 48, "Turns left, boosts, regrets nothing."],
  ["medic", "Medic", "fights", 32, "Heals friends, and is not to be messed with alone either."],
  ["miner", "Miner", "makes things", 23, "Matches gems and brings home the ore."],
  ["ninja", "Ninja", "fights", 47, "You did not see anything here."],
  ["postman", "Postman", "", 32, "Sorts the mail and carries what cannot wait."],
  ["soccer_star", "Soccer Star", "", 26, "Plays with a team of computer players."],
  ["warrior", "Warrior", "fights", 26, "Stands in front. Somebody has to."],
  ["wizard", "Wizard", "fights", 34, "Has read the book about fire. Twice."],
];

export const LOST = [
  ["sock", "Left sock, one", "It hangs where the leaves are.", "One of nineteen. The right ones are fine."],
  ["duck", "Duck, yellow", "Look where it is wet.", "It says it was on duty."],
  ["jar", "Jar with a giggle, slightly used", "Something behind the leaf house laughs.", "Please keep the lid on."],
  ["clock", "Clock, runs", "It is hiding by the big stone on the left.", "It ran away. It had its reasons."],
  ["umbrella", "Umbrella, one", "Have you looked under the island?", "Nobody knows how it got down there."],
  ["button", "Button, blue", "It is on the way, right at the front.", "Chatty says it tastes of blue."],
  ["biscuit", "Biscuit, one", "Somebody balanced it on a lamp.", "One at a time. Those are the rules."],
];
