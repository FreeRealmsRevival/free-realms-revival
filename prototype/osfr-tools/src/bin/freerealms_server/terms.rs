//! The operator terms: a server that other people can reach starts only after its host accepted them.
//! The file and its rules are in `osfr_tools::operator_terms`.
use super::Arguments;
use super::config::{Access, Config};
use super::files::World;
use super::run::say;
use osfr_tools::operator_terms::{ADDRESS, Answer, FILE, SUMMARY, VERSION, answer, write};

/// For hosts who cannot edit a file, such as in a container. It holds the version, so that a value from
/// earlier never accepts a text that came later.
const VARIABLE: &str = "FREEREALMS_ACCEPT_TERMS";

fn failed(world: &World, error: std::io::Error) -> String {
    format!("Cannot use {}: {error}", world.data.join(FILE).display())
}

/// Whether nothing is left to accept: also for a server that only this computer can reach.
pub fn settled(world: &World, config: &Config) -> Result<bool, String> {
    Ok(config.access == Access::Private || answer(&world.data).map_err(|error| failed(world, error))? == Answer::Accepted)
}

pub fn accept(world: &World) -> Result<(), String> {
    write(&world.data, true).map_err(|error| failed(world, error))
}

pub fn what_to_do(world: &World) -> String {
    format!(
        "Whoever runs a server for other people accepts the operator terms first. Read them in {} (a few lines). If you accept \
         them, change false to true there, or type: freerealms-server terms accept",
        world.data.join(FILE).display()
    )
}

/// Leaves the file to fill in if it is not there, or is older or damaged.
fn ask(world: &World) -> Result<(), String> {
    match answer(&world.data).and_then(|answer| if answer == Answer::NotAsked { write(&world.data, false) } else { Ok(()) }) {
        Ok(()) => Ok(()),
        Err(error) => Err(failed(world, error)),
    }
}

fn by_variable(world: &World) -> Result<bool, String> {
    let typed = std::env::var(VARIABLE).unwrap_or_default();
    if typed.trim() == VERSION {
        accept(world)?;
        say(&format!("The host accepted the operator terms of {VERSION} with {VARIABLE}."));
        return Ok(true);
    }
    if !typed.is_empty() {
        say(&format!("{VARIABLE} doesn't name the current version of the terms, which is {VERSION}."));
    }
    Ok(false)
}

/// For `run`. `false` ends it without an error: a service would start a failed server again and again.
pub fn may_start(world: &World, config: &Config) -> Result<bool, String> {
    if settled(world, config)? {
        return Ok(true);
    }
    if by_variable(world)? {
        return Ok(true);
    }
    ask(world)?;
    // The launcher and scripts look for the words before the colon.
    say("Operator terms not accepted: this server was not started.");
    say(&what_to_do(world));
    say("Then start the server again. Nothing was changed: players and settings are as they were.");
    Ok(false)
}

pub fn show() {
    println!("The terms for running a server, version {VERSION}, in short:");
    for part in SUMMARY {
        println!("  - {part}");
    }
    println!("Full terms: {ADDRESS}");
}

/// `terms`: 0 when nothing is left to accept, else 3. `terms accept` is for a person to type.
pub fn command(world: &World, args: &Arguments) -> Result<u8, String> {
    let config = world.load_config()?;
    show();
    match args.words.first().map(String::as_str) {
        None => {}
        Some("accept") => {
            accept(world)?;
            println!("\nYou accepted them. That's saved in {}", world.data.join(FILE).display());
            return Ok(0);
        }
        Some(_) => return Err("Use: terms, or: terms accept".into()),
    }
    if settled(world, &config)? || by_variable(world)? {
        let private = config.access == Access::Private;
        println!("\n{}", if private { "Only this computer can join your server, so there is nothing to accept." } else { "Accepted." });
        return Ok(0);
    }
    ask(world)?;
    println!("\nNot accepted yet. If you accept them, type: freerealms-server terms accept");
    Ok(3)
}
