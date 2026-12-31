//! What New Super Mario Forever 2012 forgets when it ends: the language, the checkpoint, and which power-up Mario wears.
//!
//! The game keeps these only in its global variables. They are kept in one more file here, `extras.dat`; the game's own
//! save files are only read. Both the original and the "Slightly-Fixed Edition" are supported.
//!
//! The Slightly-Fixed Edition is always played in its widescreen mode.
//!
//! Explosions and cannon smoke create particle systems and types which the game never destroys. That's done here, once
//! nothing uses them.
//!
//! Escape ends the game in the original. Here, holding it goes back: from a level to the map, from there to the room
//! with the save slots, and from there to the title screen.
//!
//! What is kept for a save slot is only used as long as the slot in the game's save file is the one it belongs to: with
//! it is kept a hash of that slot. When the game saves, `before_save` writes the new hash first. So whenever the program
//! is killed, the file matches either what the slot was or what it has become.

use crate::{
    game::{Game, SceneChange},
    gml::file::to_path,
    input::Button,
    instance::DummyFieldHolder,
    storage,
};
use std::{
    cell::Cell,
    path::Path,
    time::{Duration, Instant},
};

const FILE: &str = "extras.dat";
const MAGIC: &[u8; 8] = b"NSMFmore";
const VERSION: u8 = 1;
const SLOTS: usize = 3;
/// What a slot takes in the game's save file: whole numbers of four bytes
const SLOT_BYTES: usize = 20000 * 4;
/// The first of the eight numbers that say which worlds were reached. In an empty slot, all are 0.
const WORLDS: usize = 1041;
/// The first of the twelve numbers that count the items
const ITEMS: usize = 1007;

// The game's variables, and where they are in this list
const POWER: usize = 0;
const GHOST_ENERGY: usize = 1;
const CHECKPOINT_LEVEL: usize = 2;
const CHECKPOINT_FLAG: usize = 3;
const CHECKPOINT_ROOM: usize = 4;
const CHECKPOINT_USED: usize = 5;
const LANGUAGE: usize = 6;
const SLOT: usize = 7;
const LEVEL_COMPLETES: usize = 8;
const WIDESCREEN: usize = 9;
const PAUSE: usize = 10;
const LEVEL_WON: usize = 11;
const ENTERING: usize = 12;
const MAP_LOADS: usize = 13;
const KNOCKED_BACK: usize = 14;
const GAME_OVER: usize = 15;
const MAP_TIME: usize = 16;
const MAP_ROOM: usize = 17;
const LIVES: usize = 18;
const COMPLETED: usize = 19;
const FIRST_ITEM: usize = 20;
const GLOBALS: [&str; 32] = [
    "rodzaj_mario",
    "ducher_energy",
    "chpoint_lvl_selected",
    "chpoint_id",
    "chpoint_sublevel",
    "chpoint_canuse",
    "english_or_polish",
    "choosed_save",
    "mario_ktory_pokonal",
    "widescreen",
    "pauza",
    "sequence_level_completed",
    "mario_wszedl_do_etapu",
    "map_wgraj_wartosci",
    "mario_skusil",
    "game_over",
    "delayer",
    "return_name_of_map",
    "zycia",
    "mario_completed_stage",
    "map_item_grzyby",
    "map_item_kwiatki",
    "map_item_listek",
    "map_item_burak",
    "map_item_boomer",
    "map_item_hammer",
    "map_item_duch",
    "map_item_bomber",
    "map_item_tanoki",
    "map_item_latacz",
    "map_item_gwiazdka",
    "map_item_budzik",
];

/// Mario's largest power-up number
const POWERS: i32 = 10;
/// For how many frames a value must have been the same to count
const SETTLED: u32 = 60;
const MIN_PAUSE: Duration = Duration::from_secs(1);

/// What the game sets when Mario is back on the map after losing a life (`map_wgraj_wartosci` has the map loaded, and
/// `mario_skusil` has Mario and his opponent step back)
const AFTER_DEATH: [(&str, f64); 13] = [
    ("mario_wszedl_do_etapu", 2.0),
    ("mario_completed_stage", 0.0),
    ("map_wgraj_wartosci", 2.0),
    ("mario_skusil", 2.0),
    ("kill_atacker", 0.0),
    ("delayer", 0.0),
    ("uzyto_stoppera", 0.0),
    ("chwilowy_stopper", 0.0),
    ("sequence_map_completed", 0.0),
    ("map_key_level_id", 0.0),
    ("map_key_level_collected", 0.0),
    ("used_power_star_on_start", 0.0),
    ("used_budzix_on_start", 0.0),
];
/// What Mario takes along to the map: points, lives, coins, red coins and stars. Loading the map resets them.
const TAKEN_ALONG: [&str; 5] = ["punkty", "zycia", "coins", "coins_red", "happy_stars"];
/// The objects that create particle systems and types while the game is played, and the variables they keep them in
const EXPLOSIONS: [&str; 6] = [
    "o_wystrzal_z_armaty",
    "o_fajny_duzy_wybuch_1",
    "o_fajny_duzy_wybuch_1_light",
    "o_dymek_za_mario_armaty",
    "o_duel_ball",
    "o_duel_ball_life",
];
const EXPLOSION_SYSTEM: &str = "explosion";
const EXPLOSION_TYPES: [&str; 3] = ["prt1", "prt2", "prt3"];
/// How often to look for particle systems that aren't used any more, in frames
const CLEANING: u32 = 60;
/// How long Escape has to be held, in seconds
const HOLD: f64 = 0.5;
/// The game starts this in the room with the flags, and lets it go on at the title screen
const TITLE_MUSIC: &str = "data/m/title_screen.ogg";

/// The save files of the Slightly-Fixed Edition and of the original
const SAVES: [&str; 2] = ["savegame.dat", "data/gfx/beetlee_h.jpg"];

const LANGUAGE_ROOM: &[u8] = b"room_wybierz_jezyk";
const SLOTS_ROOM: &[u8] = b"save_game_room";
const TITLE_ROOM: &[u8] = b"room_title_screen_and_options";
const MAPS: &[u8] = b"room_map_";

thread_local! {
    /// None in other games. It's taken out while it's in use.
    static STATE: Cell<Option<Box<State>>> = const { Cell::new(None) };
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Checkpoint {
    /// The level it's in, as it was chosen on the map. The game forgets the checkpoint when another one is chosen.
    level: i32,
    /// The flag. 0 means there is no checkpoint.
    flag: i32,
    room: i32,
    /// What finishing the level completes on the map. The game only sets this when another level than the last is chosen.
    completes: i32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Slot {
    /// Hashes of the slot in the game's save file: what it was, and what it is now
    saves: [u64; 2],
    power: i32,
    /// How long Mario can still be a ghost
    ghost_energy: f64,
    checkpoint: Checkpoint,
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Extras {
    language: Option<u8>,
    slots: [Option<Slot>; SLOTS],
}

/// Numbers the engine has for names of the game
#[derive(Clone, Copy)]
struct Ids {
    globals: [usize; GLOBALS.len()],
    /// Set once a language was chosen
    chosen: usize,
    after_death: [usize; AFTER_DEATH.len()],
    taken_along: [usize; TAKEN_ALONG.len()],
    language_screen: i32,
    /// Counts down to when the map saves the game
    time_until_save: usize,
    /// Whether Mario stands on the map
    walking: usize,
    map_player: i32,
    player: i32,
    curtain: i32,
    explosions: [i32; EXPLOSIONS.len()],
    explosion_system: usize,
    explosion_types: [usize; EXPLOSION_TYPES.len()],
    checkpoint: i32,
    death: i32,
}

/// A slot in the game's save file
#[derive(Clone, Copy, Default)]
struct Save {
    hash: u64,
    empty: bool,
    items: [u32; GLOBALS.len() - FIRST_ITEM],
}

struct State {
    ids: Ids,
    extras: Extras,
    /// What's in the file
    written: Extras,
    last_write: Option<Instant>,
    saves: [Save; SLOTS],
    room: i32,
    /// The slot that is being played
    slot: Option<usize>,
    /// How long the power-up has been one that is worth less than the one that is kept
    lost_for: u32,
    /// The global variables as they are when the game gets to the slots for the first time
    fresh: Option<DummyFieldHolder>,
    /// Whether the title screen was opened from the slots. The options can be changed there.
    from_title: bool,
    /// How many particle systems and types there were then: those the game keeps using
    particles: (usize, usize),
    frames: u32,
    /// How long Escape has been held, in frames. None if it isn't, or if it already did something.
    held: Option<u32>,
    /// What to restore once the map is loaded
    taken_along: Option<[f64; TAKEN_ALONG.len()]>,
    /// What was the same when the map last saved the game: the power-up, whether a level was completed, and the lives
    settled: Option<([f64; 2], f64)>,
    /// The lives in the last frame, and for how many frames they have been the same
    lives: (f64, u32),
}

fn with_state(function: impl FnOnce(&mut State)) {
    if let Some(mut state) = STATE.take() {
        function(&mut state);
        STATE.set(Some(state));
    }
}

impl Save {
    fn all(file: &[u8]) -> [Self; SLOTS] {
        std::array::from_fn(|slot| Self::new(file.chunks(SLOT_BYTES).nth(slot).unwrap_or(&[])))
    }

    fn new(slot: &[u8]) -> Self {
        // The game adds zeros to the file when it writes a later slot
        let slot = &slot[..slot.iter().rposition(|&b| b != 0).map_or(0, |last| last + 1)];
        let number = |i: usize| (0..4).fold(0, |n, byte| n | u32::from(*slot.get(i * 4 + byte).unwrap_or(&0)) << (byte * 8));
        Self {
            // FNV-1a
            hash: slot.iter().fold(0xcbf29ce484222325, |hash, &b| (hash ^ u64::from(b)).wrapping_mul(0x100000001b3)),
            empty: (0..8).all(|world| number(WORLDS + world) == 0),
            items: std::array::from_fn(|item| number(ITEMS + item)),
        }
    }
}

impl Extras {
    fn to_bytes(self) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        out.extend([VERSION, self.language.unwrap_or(0xFF)]);
        for slot in self.slots {
            out.push(slot.is_some().into());
            let slot = slot.unwrap_or(Slot { saves: [0; 2], power: 0, ghost_energy: 0.0, checkpoint: Default::default() });
            slot.saves.iter().for_each(|hash| out.extend(hash.to_le_bytes()));
            out.extend(slot.power.to_le_bytes());
            out.extend(slot.ghost_energy.to_le_bytes());
            let Checkpoint { level, flag, room, completes } = slot.checkpoint;
            [level, flag, room, completes].iter().for_each(|number| out.extend(number.to_le_bytes()));
        }
        out.extend(checksum(&out).to_le_bytes());
        out
    }

    /// None if the file is damaged or from another version
    fn from_bytes(file: &[u8]) -> Option<Self> {
        let (data, sum) = file.split_at(file.len().checked_sub(4)?);
        if checksum(data).to_le_bytes() != sum {
            return None
        }
        let mut rest = data.strip_prefix(MAGIC)?.strip_prefix(&[VERSION])?;
        fn take<const N: usize>(rest: &mut &[u8]) -> Option<[u8; N]> {
            let (taken, left) = (rest.get(..N)?, rest.get(N..)?);
            *rest = left;
            taken.try_into().ok()
        }
        let [language] = take(&mut rest)?;
        let mut extras = Self { language: (language <= 1).then_some(language), slots: [None; SLOTS] };
        for slot in &mut extras.slots {
            let used = take(&mut rest)? != [0];
            let entry = Slot {
                saves: [u64::from_le_bytes(take(&mut rest)?), u64::from_le_bytes(take(&mut rest)?)],
                power: i32::from_le_bytes(take(&mut rest)?),
                ghost_energy: f64::from_le_bytes(take(&mut rest)?),
                checkpoint: Checkpoint {
                    level: i32::from_le_bytes(take(&mut rest)?),
                    flag: i32::from_le_bytes(take(&mut rest)?),
                    room: i32::from_le_bytes(take(&mut rest)?),
                    completes: i32::from_le_bytes(take(&mut rest)?),
                },
            };
            *slot = used.then_some(entry);
        }
        rest.is_empty().then_some(extras)
    }
}

fn checksum(data: &[u8]) -> u32 {
    let mut crc = flate2::Crc::new();
    crc.update(data);
    crc.sum()
}

impl State {
    fn write(&mut self) {
        self.written = self.extras;
        if let Err(error) = storage::write(to_path(FILE).as_ref(), self.extras.to_bytes()) {
            storage::log(&format!("could not write {}: {}", FILE, error));
        }
    }

    /// Keeps a power-up, if the items the player has now are those in the save. Otherwise, an item that was used would
    /// be there again.
    fn keep_power(&mut self, game: &Game, slot: usize) {
        let get = |variable| self.ids.get(game, variable);
        if (FIRST_ITEM..).zip(self.saves[slot].items).all(|(item, saved)| get(item) == f64::from(saved)) {
            let (power, energy) = (get(POWER), get(GHOST_ENERGY));
            if let Some(entry) = &mut self.extras.slots[slot] {
                (entry.power, entry.ghost_energy) = (power as i32, energy);
            }
        }
    }
}

/// Called before a file of the game is saved, with what will be in it.
fn before_save(path: &Path, data: &[u8]) {
    if !SAVES.iter().any(|save| path.ends_with(save)) {
        return
    }
    with_state(|state| {
        let saves = Save::all(data);
        for ((entry, save), old) in state.extras.slots.iter_mut().zip(saves).zip(state.saves) {
            if save.empty {
                // Deleted
                *entry = None;
            } else if let Some(entry) = entry {
                entry.saves = [old.hash, save.hash];
            }
        }
        state.saves = saves;
        if state.extras != state.written {
            state.write();
        }
    });
}

impl Ids {
    fn new(game: &mut Game) -> Self {
        let object = |name: &str| {
            let found = game.assets.objects.iter().position(|o| o.as_ref().map_or(false, |o| o.name.as_ref() == name.as_bytes()));
            found.map_or(-1, |id| id as i32)
        };
        Self {
            language_screen: object("o_plansza_flagi"),
            map_player: object("o_map_player_1"),
            player: object("obj_mario"),
            curtain: object("o_BLANKER_MARIO_HEAD_OUT"),
            explosions: EXPLOSIONS.map(object),
            explosion_system: game.compiler.get_field_id(EXPLOSION_SYSTEM.as_bytes()),
            explosion_types: EXPLOSION_TYPES.map(|name| game.compiler.get_field_id(name.as_bytes())),
            checkpoint: object("o_check_point_1"),
            death: object("o_mario_dies"),
            globals: GLOBALS.map(|name| game.compiler.get_field_id(name.as_bytes())),
            after_death: AFTER_DEATH.map(|(name, _)| game.compiler.get_field_id(name.as_bytes())),
            taken_along: TAKEN_ALONG.map(|name| game.compiler.get_field_id(name.as_bytes())),
            chosen: game.compiler.get_field_id(b"wybrano"),
            time_until_save: game.compiler.get_field_id(b"time_until_save"),
            walking: game.compiler.get_field_id(b"idzie"),
        }
    }

    fn get(&self, game: &Game, variable: usize) -> f64 {
        global(game, self.globals[variable])
    }

    fn set(&self, game: &mut Game, variable: usize, value: f64) {
        set_global(game, self.globals[variable], value);
    }
}

fn global(game: &Game, id: usize) -> f64 {
    game.globals.fields.get(&id).and_then(|field| field.get(0)).map_or(0.0, f64::from)
}

fn set_global(game: &mut Game, id: usize, value: f64) {
    if let Some(field) = game.globals.fields.get_mut(&id) {
        field.set(0, value.into());
    }
}

/// A variable of the first instance of an object
fn variable(game: &Game, object: i32, id: usize) -> Option<f64> {
    let instances = &game.room.instance_list;
    let instance = instances.get(instances.iter_by_object(object).next(instances)?);
    let fields = instance.fields.borrow();
    fields.get(&id).and_then(|field| field.get(0)).map(f64::from)
}

fn count(game: &Game, object: i32) -> usize {
    game.room.instance_list.count(object)
}

/// Whether the flag of a checkpoint is in the room it should be in
fn exists(game: &Game, ids: Ids, checkpoint: Checkpoint) -> bool {
    let room = usize::try_from(checkpoint.room).ok().and_then(|room| game.assets.rooms.get(room)?.as_ref());
    room.map_or(false, |room| room.instances.iter().any(|i| i.id == checkpoint.flag && i.object == ids.checkpoint))
}

/// Starts this if `game` is the right one. To be called before the game runs.
pub fn start(game: &mut Game) {
    // Without a save folder, there's no telling when the game saves
    if storage::get().is_none() {
        return
    }
    let named = |name: &str| game.assets.rooms.iter().flatten().any(|room| room.name.as_ref() == name.as_bytes());
    if !["save_game_room", "room_wybierz_jezyk", "room_rozdzielacz_gdzie_isc", "room_FIRST_FIRST_LEVEL"].into_iter().all(named) {
        return
    }
    // The font is a sprite with the letters in the order of the Polish Windows
    game.encoding = encoding_rs::WINDOWS_1250;
    let ids = Ids::new(game);
    let extras = match storage::read(to_path(FILE).as_ref()) {
        Ok(file) => Extras::from_bytes(&file).unwrap_or_else(|| {
            storage::log(&format!("{} is damaged or from another version, starting without it", FILE));
            Default::default()
        }),
        Err(_) => Default::default(),
    };
    STATE.set(Some(Box::new(State {
        ids,
        extras,
        written: extras,
        last_write: None,
        saves: Default::default(),
        room: -1,
        slot: None,
        lost_for: 0,
        fresh: None,
        from_title: false,
        particles: (0, 0),
        frames: 0,
        held: None,
        taken_along: None,
        settled: None,
        lives: (0.0, 0),
    })));
    storage::before_save(before_save);
}

/// To be called when a room is ready, right before the events that rooms start with. There the game sets up its window,
/// after reading its settings again.
pub fn before_room_start(game: &mut Game) {
    with_state(|state| {
        state.ids.set(game, WIDESCREEN, 1.0);
        if room_name(game) == LANGUAGE_ROOM {
            // Tab is also a button of the controller (Triangle on the PS5)
            if let (Some(language), false) = (state.extras.language, game.input.keyboard_check(Button::Tab as u8)) {
                state.ids.set(game, LANGUAGE, language.into());
                let next = game.room_order.iter().skip_while(|&&room| room != game.room.id).nth(1);
                game.scene_change = next.map(|&room| SceneChange::Room(room));
            }
        }
    });
}

fn room_name(game: &Game) -> &[u8] {
    let room = usize::try_from(game.room.id).ok().and_then(|room| game.assets.rooms.get(room)?.as_ref());
    room.map_or(&[], |room| room.name.as_ref())
}

fn room_named(game: &Game, name: &[u8]) -> Option<i32> {
    game.assets.rooms.iter().position(|room| room.as_ref().map_or(false, |room| room.name.as_ref() == name)).map(|id| id as i32)
}

/// To be called before every frame. Takes the keys away from the game that it shouldn't see.
pub fn before_frame(game: &mut Game) {
    with_state(|state| take_keys(game, state));
}

fn take_keys(game: &mut Game, state: &mut State) {
    // F7 turns the widescreen mode on and off
    game.input.keyboard_clear(Button::F7 as u8);

    let escape = Button::Escape as u8;
    let pressed = game.input.keyboard_check(escape) || game.input.keyboard_check_pressed(escape);
    let released = game.input.keyboard_check_released(escape);
    if pressed || released {
        game.input.keyboard_clear(escape);
        // The engine ends the game if this is the last key
        game.input.set_keyboard_lastkey(0);
    }
    if pressed {
        state.held = Some(0);
    }
    if released {
        state.held = None;
    }
    if let Some(frames) = &mut state.held {
        *frames += 1;
        if f64::from(*frames) >= HOLD * f64::from(game.room.speed) && go_back(game, state) {
            state.held = None;
        }
    }
}

/// Goes from a level to the map, from there to the slots, or from there to the title screen. Returns false if that isn't possible now.
fn go_back(game: &mut Game, state: &mut State) -> bool {
    let ids = state.ids;
    if room_name(game) == SLOTS_ROOM && game.scene_change.is_none() && count(game, ids.curtain) == 0 {
        let (Some(fresh), Some(title)) = (&state.fresh, room_named(game, TITLE_ROOM)) else { return false };
        game.globals = fresh.clone();
        game.audio.sxms.stop_sounds();
        game.audio.sxms.play_music(to_path(TITLE_MUSIC).as_ref());
        state.from_title = true;
        game.scene_change = Some(SceneChange::Room(title));
        return true
    }
    if state.slot.is_none() || game.scene_change.is_some() || count(game, ids.curtain) > 0 || ids.get(game, PAUSE) != 0.0 {
        return false
    }
    if room_name(game).starts_with(MAPS) {
        // While Mario walks, comes back, or enters a level, what the game would save isn't settled
        let busy = [ENTERING, KNOCKED_BACK, GAME_OVER, MAP_LOADS].into_iter().any(|variable| ids.get(game, variable) != 0.0);
        if busy || ids.get(game, MAP_TIME) < 1000.0 || variable(game, ids.map_player, ids.walking) != Some(0.0) {
            return false
        }
        game.scene_change = room_named(game, SLOTS_ROOM).map(SceneChange::Room);
    } else {
        let map = ids.get(game, MAP_ROOM) as i32;
        let is_map = usize::try_from(map)
            .ok()
            .and_then(|map| game.assets.rooms.get(map)?.as_ref())
            .map_or(false, |room| room.name.as_ref().starts_with(MAPS));
        let over = count(game, ids.death) > 0 || ids.get(game, LEVEL_WON) != 0.0;
        // A new game starts with a story, before there is a map
        if !is_map || over || count(game, ids.player) == 0 || ids.get(game, MAP_LOADS) != 0.0 || state.saves[state.slot.unwrap_or(0)].empty {
            return false
        }
        state.taken_along = Some(ids.taken_along.map(|id| global(game, id)));
        for (id, (_, value)) in ids.after_death.into_iter().zip(AFTER_DEATH) {
            set_global(game, id, value);
        }
        game.scene_change = Some(SceneChange::Room(map));
    }
    true
}

/// Has the map save the game when something changed that it otherwise only saves when Mario enters a level: a completed
/// level, an item that was used, or the lives after a game over. (The original doesn't have the variable for it.)
fn save_map(game: &mut Game, state: &mut State) {
    let ids = state.ids;
    let busy = [KNOCKED_BACK, GAME_OVER, MAP_LOADS].into_iter().any(|variable| ids.get(game, variable) != 0.0);
    if busy || ids.get(game, ENTERING) != 0.0 || variable(game, ids.map_player, ids.walking) != Some(0.0) {
        state.settled = None;
        return
    }
    let now = [POWER, COMPLETED].map(|variable| ids.get(game, variable));
    // After a game over, the game gives the lives one by one
    let lives = ids.get(game, LIVES);
    state.lives = if state.lives.0 == lives { (lives, state.lives.1 + 1) } else { (lives, 0) };
    let changed = state.settled.map_or(true, |(before, _)| before != now)
        || (state.lives.1 == SETTLED && state.settled.map_or(true, |(_, before)| before != lives));
    if changed && lives >= 0.0 {
        state.settled = Some((now, lives));
        let instances = &game.room.instance_list;
        if let Some(player) = instances.iter_by_object(ids.map_player).next(instances) {
            if let Some(field) = instances.get(player).fields.borrow_mut().get_mut(&ids.time_until_save) {
                field.set(0, 1.0.into());
            }
        }
    }
}

/// To be called after every frame, once the room has changed if it does.
pub fn after_frame(game: &mut Game) {
    with_state(|state| update(game, state));
}

fn update(game: &mut Game, state: &mut State) {
    let entered = state.room != game.room.id;
    state.room = game.room.id;

    match room_name(game) {
        LANGUAGE_ROOM => language(game, state),
        SLOTS_ROOM if entered => {
            state.slot = None;
            state.taken_along = None;
            match &state.fresh {
                Some(_) if state.from_title => {
                    state.from_title = false;
                    state.fresh = Some(game.globals.clone());
                },
                // Nothing of the slot that was played may be in another one
                Some(fresh) => {
                    game.globals = fresh.clone();
                    game.audio.sxms.stop_sounds();
                },
                None => {
                    state.fresh = Some(game.globals.clone());
                    state.particles = game.particles.allocated();
                },
            }
        },
        b"room_rozdzielacz_gdzie_isc" if entered => load_slot(game, state),
        room => {
            let on_map = room.starts_with(MAPS);
            if let Some(slot) = state.slot {
                play(game, state, slot, on_map, entered);
            }
        },
    }

    state.frames += 1;
    if state.frames % CLEANING == 0 && state.fresh.is_some() {
        clean_particles(game, state);
    }

    if state.extras != state.written && state.last_write.map_or(true, |last| last.elapsed() >= MIN_PAUSE) {
        state.last_write = Some(Instant::now());
        state.write();
    }
}

fn clean_particles(game: &mut Game, state: &State) {
    let ids = state.ids;
    let (mut systems, mut types) = (Vec::new(), Vec::new());
    let instances = &game.room.instance_list;
    for object in ids.explosions {
        let mut iter = instances.iter_by_object(object);
        while let Some(instance) = iter.next(instances) {
            let fields = instances.get(instance).fields.borrow();
            let id = |field: &usize| fields.get(field).and_then(|field| field.get(0)).map(|id| f64::from(id) as i32);
            systems.extend(id(&ids.explosion_system));
            types.extend(ids.explosion_types.iter().filter_map(id));
        }
    }
    game.particles.destroy_unused(state.particles, &systems, &types);
}

/// The room with the two flags
fn language(game: &Game, state: &mut State) {
    let chosen = variable(game, state.ids.language_screen, state.ids.chosen).map_or(false, |chosen| chosen >= 1.0);
    if chosen {
        state.extras.language = Some(state.ids.get(game, LANGUAGE) as u8);
    }
}

/// The player has chosen a slot
fn load_slot(game: &mut Game, state: &mut State) {
    let ids = state.ids;
    let file = SAVES.iter().find_map(|save| storage::read(to_path(save).as_ref()).ok()).unwrap_or_default();
    state.saves = Save::all(&file);
    let slot = (ids.get(game, SLOT) as usize).min(SLOTS - 1);
    state.slot = Some(slot);
    state.lost_for = 0;
    let save = state.saves[slot];
    let entry = state.extras.slots[slot].filter(|entry| !save.empty && entry.saves.contains(&save.hash));
    state.extras.slots[slot] = entry;
    if let Some(entry) = entry.filter(|entry| (0..=POWERS).contains(&entry.power)) {
        ids.set(game, POWER, entry.power.into());
        ids.set(game, GHOST_ENERGY, entry.ghost_energy);
    }
    // The game leaves the checkpoint of the slot that was played before
    let checkpoint = entry.map(|entry| entry.checkpoint).filter(|&checkpoint| exists(game, ids, checkpoint)).unwrap_or_default();
    ids.set(game, CHECKPOINT_LEVEL, checkpoint.level.into());
    ids.set(game, CHECKPOINT_FLAG, checkpoint.flag.into());
    ids.set(game, CHECKPOINT_ROOM, checkpoint.room.into());
    ids.set(game, LEVEL_COMPLETES, checkpoint.completes.into());
    // This makes Mario start at the flag, as after losing a life
    ids.set(game, CHECKPOINT_USED, f64::from(checkpoint.flag != 0));
}

/// The player is on a map or in a level
fn play(game: &mut Game, state: &mut State, slot: usize, on_map: bool, entered: bool) {
    let ids = state.ids;
    if on_map && !entered {
        if ids.get(game, MAP_LOADS) == 0.0 {
            if let Some(taken) = state.taken_along.take() {
                ids.taken_along.into_iter().zip(taken).for_each(|(id, value)| set_global(game, id, value));
            }
        }
        save_map(game, state);
    } else {
        state.settled = None;
    }
    let save = state.saves[slot];
    if save.empty {
        // A new game, which the game hasn't saved yet
        return
    }
    let checkpoint = Checkpoint {
        level: ids.get(game, CHECKPOINT_LEVEL) as i32,
        flag: ids.get(game, CHECKPOINT_FLAG) as i32,
        room: ids.get(game, CHECKPOINT_ROOM) as i32,
        completes: ids.get(game, LEVEL_COMPLETES) as i32,
    };
    let power = ids.get(game, POWER) as i32;
    let new = state.extras.slots[slot].is_none();
    let entry = state.extras.slots[slot].get_or_insert(Slot {
        saves: [save.hash; 2],
        power: 1,
        ghost_energy: ids.get(game, GHOST_ENERGY),
        checkpoint: Default::default(),
    });
    let checkpoint = if checkpoint.flag == 0 { Default::default() } else { checkpoint };
    let reached = checkpoint.flag != 0 && entry.checkpoint != checkpoint;
    let before = (entry.power, entry.checkpoint);
    entry.checkpoint = checkpoint;

    let dying = count(game, ids.death) > 0;
    // Without the first frame, in which some rooms still set things up
    if (on_map && !entered) || (reached && !dying) || (new && !dying) {
        state.keep_power(game, slot);
        state.lost_for = 0;
    } else if !on_map && !dying && power < entry.power.min(2) {
        // Hit. What Mario gets in a level only counts from the next checkpoint or the map on, but not what he loses.
        state.lost_for += 1;
        if state.lost_for >= SETTLED {
            entry.power = power;
        }
    } else {
        state.lost_for = 0;
    }
    if state.extras.slots[slot].map(|entry| (entry.power, entry.checkpoint)) != Some(before) {
        // Happens rarely, so this doesn't have to wait
        state.write();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> Extras {
        let checkpoint = Checkpoint { level: 7, flag: 123456, room: 12, completes: 654321 };
        let slot = Slot { saves: [1, u64::MAX], power: 5, ghost_energy: 412.5, checkpoint };
        Extras { language: Some(1), slots: [None, Some(slot), None] }
    }

    #[test]
    fn damaged_files_are_refused() {
        let file = example().to_bytes();
        assert_eq!(Extras::from_bytes(&file), Some(example()));
        for i in 0..file.len() {
            assert_eq!(Extras::from_bytes(&file[..i]), None);
            let mut damaged = file.clone();
            damaged[i] ^= 4;
            assert_eq!(Extras::from_bytes(&damaged), None);
        }
    }

    #[test]
    fn slots_of_a_save() {
        let mut file = vec![0; SLOT_BYTES + WORLDS * 4 + 1];
        file[SLOT_BYTES + WORLDS * 4] = 1;
        file[SLOT_BYTES + ITEMS * 4 + 4] = 3;
        let saves = Save::all(&file);
        assert_eq!(saves.map(|save| save.empty), [true, false, true]);
        assert_eq!(saves[1].items[..3], [0, 3, 0]);
        // Zeros that come after it don't change a slot
        file.resize(SLOT_BYTES * 2 + 10, 0);
        assert_eq!(Save::all(&file)[1].hash, saves[1].hash);
        file[SLOT_BYTES] = 1;
        assert_ne!(Save::all(&file)[1].hash, saves[1].hash);
    }
}
